//! Detects missing attributes: C05 and C06 in [`object_list_attributes`], C07
//! and C08 in [`data_quality_attributes`].

mod data_quality_attributes;
mod object_list_attributes;

use crate::object_list::ObjectListMap;

use data_quality_attributes::{DataQualityAttributes, DataQualityError};
use object_list_attributes::{
    ElementPaths, MissingAttribute, ObjectListAttributes, UnseenAttribute,
};

use super::PlateauProfile;
use super::errors::PlateauProcessorError;
use super::object_list_extractor::OBJECT_LIST_ATTRIBUTE;
use fastxml::transform::Transformer;
use once_cell::sync::Lazy;
use reearth_flow_runtime::{
    errors::BoxedError,
    event::EventHub,
    executor_operation::{Context, ExecutorContext, NodeContext},
    forwarder::ProcessorChannelForwarder,
    node::{FEATURES_PORT, Port, Processor, ProcessorFactory},
};
use reearth_flow_types::{Attribute, AttributeValue, Attributes, CitygmlFeatureExt, Feature};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

static SUMMARY_PORT: Lazy<Port> = Lazy::new(|| Port::new("summary"));
static REQUIRED_PORT: Lazy<Port> = Lazy::new(|| Port::new("required"));
static TARGET_PORT: Lazy<Port> = Lazy::new(|| Port::new("target"));
static DATA_QUALITY_C07_PORT: Lazy<Port> = Lazy::new(|| Port::new("dataQualityC07"));
static DATA_QUALITY_C08_PORT: Lazy<Port> = Lazy::new(|| Port::new("dataQualityC08"));

#[derive(Debug, Clone)]
pub(crate) struct MissingAttributeDetectorFactory {
    name: String,
    profile: PlateauProfile,
}

impl MissingAttributeDetectorFactory {
    pub(crate) fn new(profile: &PlateauProfile) -> Self {
        Self {
            name: profile.action_name("MissingAttributeDetector"),
            profile: *profile,
        }
    }
}

impl ProcessorFactory for MissingAttributeDetectorFactory {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        "Detect missing attributes in PLATEAU features"
    }

    fn parameter_schema(&self) -> Option<schemars::schema::RootSchema> {
        Some(schemars::schema_for!(MissingAttributeDetectorParam))
    }

    fn categories(&self) -> &[&'static str] {
        &["PLATEAU"]
    }

    fn get_input_ports(&self) -> Vec<Port> {
        vec![FEATURES_PORT.clone()]
    }

    fn get_output_ports(&self) -> Vec<Port> {
        vec![
            SUMMARY_PORT.clone(),
            REQUIRED_PORT.clone(),
            TARGET_PORT.clone(),
            DATA_QUALITY_C07_PORT.clone(),
            DATA_QUALITY_C08_PORT.clone(),
        ]
    }

    fn build(
        &self,
        _ctx: NodeContext,
        _event_hub: EventHub,
        _action: String,
        with: Option<HashMap<String, Value>>,
    ) -> Result<Box<dyn Processor>, BoxedError> {
        let params: MissingAttributeDetectorParam = if let Some(with) = with {
            let value: Value = serde_json::to_value(with).map_err(|e| {
                PlateauProcessorError::MissingAttributeDetectorFactory(format!(
                    "Failed to serialize `with` parameter: {e}"
                ))
            })?;
            serde_json::from_value(value).map_err(|e| {
                PlateauProcessorError::MissingAttributeDetectorFactory(format!(
                    "Failed to deserialize `with` parameter: {e}"
                ))
            })?
        } else {
            return Err(PlateauProcessorError::MissingAttributeDetectorFactory(
                "Missing required parameter `with`".to_string(),
            )
            .into());
        };
        let process = MissingAttributeDetector {
            package_attribute: params.package_attribute,
            profile: self.profile,
            buffer: HashMap::new(),
        };
        Ok(Box::new(process))
    }
}

/// # MissingAttributeDetector Parameters
///
/// Configuration for detecting missing attributes in PLATEAU features.
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MissingAttributeDetectorParam {
    package_attribute: Attribute,
}

/// The results of a package.
#[derive(Debug, Clone, Default)]
struct MissingAttributeBuffer {
    object_list_attributes: ObjectListAttributes,
    c07_count: usize,
    c08_count: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct MissingAttributeDetector {
    package_attribute: Attribute,
    profile: PlateauProfile,
    buffer: HashMap<String, MissingAttributeBuffer>,
}

impl Processor for MissingAttributeDetector {
    fn process(
        &mut self,
        ctx: ExecutorContext,
        fw: &ProcessorChannelForwarder,
    ) -> Result<(), BoxedError> {
        let feature = &ctx.feature;
        let AttributeValue::String(package) = feature
            .attributes
            .get(&self.package_attribute)
            .ok_or(PlateauProcessorError::MissingAttributeDetector(
                "package attribute empty".to_string(),
            ))?
        else {
            return Err(PlateauProcessorError::MissingAttributeDetector(
                "package attribute empty".to_string(),
            )
            .into());
        };
        let flush = if !self.buffer.contains_key(package) {
            self.buffer
                .insert(package.to_string(), MissingAttributeBuffer::default());
            true
        } else {
            false
        };

        let errors = self.detect_missing_attributes(package, feature)?;

        for feature in errors.c05 {
            fw.send(ctx.new_with_feature_and_port(feature, REQUIRED_PORT.clone()));
        }

        for feature in errors.c07 {
            fw.send(ctx.new_with_feature_and_port(feature, DATA_QUALITY_C07_PORT.clone()));
        }

        for feature in errors.c08 {
            fw.send(ctx.new_with_feature_and_port(feature, DATA_QUALITY_C08_PORT.clone()));
        }

        if flush {
            self.process_group(ctx.as_context(), fw, package.to_string())?;
        }

        Ok(())
    }

    fn finish(
        &mut self,
        ctx: NodeContext,
        fw: &ProcessorChannelForwarder,
    ) -> Result<(), BoxedError> {
        let features = self.sumary_features(None);
        for (port, features) in features {
            for feature in features {
                fw.send(ExecutorContext::new_with_node_context_feature_and_port(
                    &ctx,
                    feature,
                    port.clone(),
                ));
            }
        }
        Ok(())
    }

    fn name(&self) -> &str {
        "MissingAttributeDetector"
    }
}

impl MissingAttributeDetector {
    fn sumary_features(&self, ignore_package: Option<String>) -> HashMap<Port, Vec<Feature>> {
        let mut summaries = Vec::new();
        let mut targets = Vec::new();
        let ignore_package = ignore_package.unwrap_or_default();
        for (package, buffer) in self
            .buffer
            .iter()
            .filter(|(package, _)| (*package).clone() != ignore_package)
        {
            let mut target_counter = 0;
            for UnseenAttribute { feature_type, path } in buffer.object_list_attributes.unseen() {
                target_counter += 1;
                let mut feature = Feature::new_with_attributes(Default::default());
                for (key, value) in [
                    ("package", package.as_str()),
                    ("featureType", feature_type),
                    ("missing", path),
                ] {
                    feature.insert(key, AttributeValue::String(value.to_string()));
                }
                targets.push(feature);
            }
            let mut feature = Feature::new_with_attributes(Default::default());
            feature.insert(
                "package".to_string(),
                AttributeValue::String(package.to_string()),
            );
            feature.insert(
                "dataFileData".to_string(),
                AttributeValue::Array(vec![
                    AttributeValue::Map(Attributes::from([
                        (
                            Attribute::new("name"),
                            AttributeValue::String("C05_必須属性等の欠落_Error".to_string()),
                        ),
                        (
                            Attribute::new("count"),
                            AttributeValue::Number(serde_json::value::Number::from(
                                buffer.object_list_attributes.required_count,
                            )),
                        ),
                    ])),
                    AttributeValue::Map(Attributes::from([
                        (
                            Attribute::new("name"),
                            AttributeValue::String("C06_現われない属性等".to_string()),
                        ),
                        (
                            Attribute::new("count"),
                            AttributeValue::Number(serde_json::value::Number::from(target_counter)),
                        ),
                    ])),
                    AttributeValue::Map(Attributes::from([
                        (
                            Attribute::new("name"),
                            AttributeValue::String("C07_品質属性".to_string()),
                        ),
                        (
                            Attribute::new("count"),
                            AttributeValue::Number(serde_json::value::Number::from(
                                buffer.c07_count,
                            )),
                        ),
                    ])),
                    AttributeValue::Map(Attributes::from([
                        (
                            Attribute::new("name"),
                            AttributeValue::String("C08_公共測量品質属性".to_string()),
                        ),
                        (
                            Attribute::new("count"),
                            AttributeValue::Number(serde_json::value::Number::from(
                                buffer.c08_count,
                            )),
                        ),
                    ])),
                ]),
            );
            summaries.push(feature);
        }
        HashMap::from([
            (SUMMARY_PORT.clone(), summaries),
            (TARGET_PORT.clone(), targets),
        ])
    }

    fn process_group(
        &mut self,
        ctx: Context,
        fw: &ProcessorChannelForwarder,
        ignore_package: String,
    ) -> super::errors::Result<()> {
        let package = ignore_package.clone();
        let features = self.sumary_features(Some(ignore_package));
        for (port, features) in features {
            for feature in features {
                fw.send(ExecutorContext::new_with_context_feature_and_port(
                    &ctx,
                    feature,
                    port.clone(),
                ));
            }
        }
        let keys = self
            .buffer
            .keys()
            .filter(|key| (*key).clone() != package)
            .cloned()
            .collect::<Vec<_>>();
        for key in keys {
            self.buffer.remove(&key);
        }
        Ok(())
    }

    fn detect_missing_attributes(
        &mut self,
        package: &String,
        feature: &Feature,
    ) -> super::errors::Result<ErrorFeatures> {
        let object_list: ObjectListMap = feature
            .get(OBJECT_LIST_ATTRIBUTE)
            .ok_or(PlateauProcessorError::MissingAttributeDetector(
                "object list attribute empty".to_string(),
            ))?
            .clone()
            .into();
        let object_list =
            object_list
                .get(package)
                .ok_or(PlateauProcessorError::MissingAttributeDetector(
                    "object list attribute empty".to_string(),
                ))?;
        let profile = self.profile;
        let buffer =
            self.buffer
                .get_mut(package)
                .ok_or(PlateauProcessorError::MissingAttributeDetector(
                    "Failed to get buffer".to_string(),
                ))?;
        let AttributeValue::String(xml_content) =
            feature
                .get("xmlFragment")
                .ok_or(PlateauProcessorError::MissingAttributeDetector(
                    "xml fragment attribute empty".to_string(),
                ))?
        else {
            return Err(PlateauProcessorError::MissingAttributeDetector(
                "xml fragment attribute empty".to_string(),
            ));
        };

        let fragment = FeatureFragment::read(xml_content, package, &profile)?;
        let gml_id = fragment
            .gml_id
            .ok_or(PlateauProcessorError::MissingAttributeDetector(
                "Failed to get gml id".to_string(),
            ))?;
        let feature_type = fragment.feature_type;

        let c05 = buffer.object_list_attributes.check(
            &feature_type,
            object_list.get(&feature_type),
            &fragment.element_paths,
            &profile,
        );
        let c07 = fragment.data_quality_attributes.check_c07(&profile);
        let c08 = fragment.data_quality_attributes.check_c08(&profile);
        buffer.c07_count += c07.len();
        buffer.c08_count += c08.len();

        let data_quality_feature = |DataQualityError { lod, missing }| {
            let mut f = create_error_feature(feature, &gml_id, &feature_type);
            f.insert("lod", AttributeValue::String(format!("LOD{lod}")));
            f.insert("missing", AttributeValue::String(missing));
            f
        };
        Ok(ErrorFeatures {
            c05: c05
                .into_iter()
                .map(|MissingAttribute { path, severity }| {
                    let mut f = create_error_feature(feature, &gml_id, &feature_type);
                    f.insert("severity", AttributeValue::String(severity.to_string()));
                    f.insert("missing", AttributeValue::String(path));
                    f
                })
                .collect(),
            c07: c07.into_iter().map(data_quality_feature).collect(),
            c08: c08.into_iter().map(data_quality_feature).collect(),
        })
    }
}

/// The error features of a feature. C06 has none: its errors belong to the
/// package.
struct ErrorFeatures {
    c05: Vec<Feature>,
    c07: Vec<Feature>,
    c08: Vec<Feature>,
}

/// What the checks need of the XML fragment of a feature.
#[derive(Debug, Default)]
struct FeatureFragment {
    gml_id: Option<String>,
    /// Qualified name of the feature (e.g. `bldg:Building`)
    feature_type: String,
    /// For C05 and C06
    element_paths: ElementPaths,
    /// For C07 and C08
    data_quality_attributes: DataQualityAttributes,
}

impl FeatureFragment {
    fn read(
        xml: &str,
        package: &str,
        profile: &PlateauProfile,
    ) -> Result<Self, PlateauProcessorError> {
        let mut fragment = Self::default();
        Transformer::from(xml)
            .with_root_namespaces()
            .map_err(|e| {
                PlateauProcessorError::MissingAttributeDetector(format!(
                    "Failed to parse root namespaces: {e:?}"
                ))
            })?
            .on("/*", |root| {
                let attributes = root.get_attributes();
                fragment = Self {
                    gml_id: attributes
                        .get("id")
                        .or_else(|| attributes.get("gml:id"))
                        .cloned(),
                    feature_type: root.qname(),
                    element_paths: ElementPaths::collect(root),
                    data_quality_attributes: DataQualityAttributes::collect(root, package, profile),
                };
            })
            .for_each()
            .map_err(|e| {
                PlateauProcessorError::MissingAttributeDetector(format!(
                    "Failed to collect element info: {e:?}"
                ))
            })?;
        Ok(fragment)
    }
}

/// Create a lightweight error Feature by copying only the attributes needed by
/// downstream processors (`package`, `udxDirs`, `path`) from the parent Feature
/// instead of cloning the entire (potentially large) parent.
fn create_error_feature(parent: &Feature, gml_id: &str, feature_type: &str) -> Feature {
    let mut attrs = Attributes::new();
    for key in ["package", "udxDirs", "path"] {
        if let Some(val) = parent.get(key) {
            attrs.insert(Attribute::new(key), val.clone());
        }
    }
    attrs.insert(
        Attribute::new("gmlId"),
        AttributeValue::String(gml_id.to_string()),
    );
    attrs.insert(
        Attribute::new("featureType"),
        AttributeValue::String(feature_type.to_string()),
    );
    let mut f = Feature::new_with_attributes(attrs);
    f.update_feature_type(feature_type.to_string());
    f.update_feature_id(gml_id.to_string());
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::PlateauProfile;
    use crate::object_list::{ObjectList, ObjectListValue};
    use crate::tests::utils::{create_default_execute_context, create_default_node_context};
    use indexmap::IndexMap;
    use reearth_flow_runtime::{
        event::EventHub,
        forwarder::{NoopChannelForwarder, ProcessorChannelForwarder},
        node::ProcessorFactory,
    };
    use reearth_flow_types::Feature;
    use std::collections::HashMap;

    // Test profile based on CityGML 2.0, so DataQuality labels use the `uro` prefix.
    pub(super) static TEST_PROFILE: PlateauProfile = PlateauProfile {
        citygml: &crate::citygml::CITYGML2,
        iur_namespaces: crate::common::IUR3_NAMESPACES,
        action_prefix: "PLATEAU",
    };

    pub(super) static TEST_PROFILE_CITYGML3: PlateauProfile = PlateauProfile {
        citygml: &crate::citygml::CITYGML3,
        iur_namespaces: crate::common::IUR4_NAMESPACES,
        action_prefix: "PLATEAU",
    };

    #[test]
    fn test_with_valid_input() -> Result<(), BoxedError> {
        // Arrange
        let feature = create_feature_with_valid_xml();

        // Act
        let fw = run_processor_with_feature(feature)?;
        let required_outputs = extract_outputs_by_port(&fw, "required")?;

        // Assert
        assert_eq!(required_outputs.len(), 0);
        Ok(())
    }

    #[test]
    fn test_c05_missing_required_attribute() -> Result<(), BoxedError> {
        // Arrange
        let feature = create_feature_with_missing_required_attribute();

        // Act
        let fw = run_processor_with_feature(feature)?;
        let required_outputs = extract_outputs_by_port(&fw, "required")?;

        // Assert
        // Verify that C05 error was detected for missing required attribute
        assert_eq!(
            required_outputs.len(),
            1,
            "Expected exactly one required attribute error"
        );

        let error_output = &required_outputs[0];
        assert_eq!(
            error_output.get("missing"),
            Some(&AttributeValue::String("core:creationDate".to_string())),
            "Expected missing attribute to be core:creationDate"
        );

        assert_eq!(
            error_output.get("featureType"),
            Some(&AttributeValue::String("bldg:Building".to_string())),
            "Expected feature type to be bldg:Building"
        );

        assert_eq!(
            error_output.get("severity"),
            Some(&AttributeValue::String("Error".to_string())),
            "Expected severity to be Error"
        );

        Ok(())
    }

    #[test]
    fn test_c06_missing_target_attribute() -> Result<(), BoxedError> {
        // Arrange
        let feature = create_feature_with_missing_target_attribute();

        // Act
        let fw = run_processor_with_feature(feature)?;
        let summary_outputs = extract_outputs_by_port(&fw, "summary")?;

        // Assert
        assert_eq!(
            summary_outputs.len(),
            1,
            "Expected exactly one summary output"
        );

        let summary = &summary_outputs[0];
        let data_file_data = match summary.get("dataFileData").unwrap() {
            AttributeValue::Array(arr) => arr,
            _ => panic!("Expected dataFileData to be an array"),
        };

        let expected = AttributeValue::Map(Attributes::from([
            (
                Attribute::new("name"),
                AttributeValue::String("C06_現われない属性等".to_string()),
            ),
            (
                Attribute::new("count"),
                AttributeValue::Number(serde_json::Number::from(1)),
            ),
        ]));
        data_file_data
            .iter()
            .find(|item| **item == expected)
            .expect("Expected C06 entry in summary");

        Ok(())
    }

    #[test]
    fn test_c07_missing_geometry_src_desc() -> Result<(), BoxedError> {
        // Arrange
        let feature = create_feature_with_missing_geometry_src_desc();

        // Act
        let fw = run_processor_with_feature(feature)?;
        let c07_outputs = extract_outputs_by_port(&fw, "dataQualityC07")?;

        // Assert
        assert_eq!(c07_outputs.len(), 1, "Expected exactly one C07 output");

        let c07_output = &c07_outputs[0];
        assert_eq!(
            c07_output.get("lod"),
            Some(&AttributeValue::String("LOD1".to_string())),
            "Expected LOD to be LOD1"
        );

        assert_eq!(
            c07_output.get("missing"),
            Some(&AttributeValue::String(
                "uro:DataQualityAttribute/uro:geometrySrcDescLod1".to_string()
            )),
            "Expected missing attribute to be geometrySrcDescLod1"
        );

        assert_eq!(
            c07_output.get("featureType"),
            Some(&AttributeValue::String("bldg:Building".to_string())),
            "Expected feature type to be bldg:Building"
        );

        Ok(())
    }

    #[test]
    fn test_c08_missing_public_survey_attribute() -> Result<(), BoxedError> {
        // Arrange
        let feature = create_feature_with_missing_public_survey_attribute();

        // Act
        let fw = run_processor_with_feature(feature)?;
        let c08_outputs = extract_outputs_by_port(&fw, "dataQualityC08")?;

        // Assert
        assert_eq!(c08_outputs.len(), 2, "Expected exactly two C08 outputs");

        c08_outputs
            .iter()
            .find(|output| {
                matches!(
                    output.get("missing"),
                    Some(AttributeValue::String(missing))
                    if missing == "uro:PublicSurveyDataQualityAttribute/uro:srcScaleLod1"
                )
            })
            .expect("Expected srcScaleLod1 error");

        c08_outputs
            .iter()
            .find(|output| {
                matches!(
                    output.get("missing"),
                    Some(AttributeValue::String(missing))
                    if missing == "uro:PublicSurveyDataQualityAttribute/uro:publicSurveySrcDescLod1"
                )
            })
            .expect("Expected publicSurveySrcDescLod1 error");

        Ok(())
    }

    //
    // Create test feature
    //

    // Feature creation functions for different test scenarios
    fn create_feature_with_valid_xml() -> Feature {
        let gml_id = format!("bldg_{}", uuid::Uuid::new_v4());
        let xml_fragment = format!(
            r#"
<bldg:Building xmlns:bldg="http://www.opengis.net/citygml/building/2.0"
    xmlns:core="http://www.opengis.net/citygml/2.0"
    xmlns:gml="http://www.opengis.net/gml"
    xmlns:uro="https://www.geospatial.jp/iur/uro/3.0"
    gml:id="{gml_id}">
  <core:creationDate>2025-03-21</core:creationDate>
  <bldg:class>3003</bldg:class>
  <bldg:usage>411</bldg:usage>
</bldg:Building>"#
        );

        create_feature_with_custom_object_list(
            "test.gml",
            "bldg",
            &xml_fragment,
            &gml_id,
            vec!["core:creationDate".to_string()],
            vec![],
            vec![],
        )
    }

    fn create_feature_with_missing_required_attribute() -> Feature {
        let gml_id = format!("bldg_{}", uuid::Uuid::new_v4());
        let xml_fragment = format!(
            r#"
<bldg:Building xmlns:bldg="http://www.opengis.net/citygml/building/2.0"
    xmlns:core="http://www.opengis.net/citygml/2.0"
    xmlns:gml="http://www.opengis.net/gml"
    xmlns:uro="https://www.geospatial.jp/iur/uro/3.0"
    gml:id="{gml_id}">
  <!-- Missing required attribute: core:creationDate -->
  <bldg:class>3003</bldg:class>
  <bldg:usage>411</bldg:usage>
</bldg:Building>"#
        );

        create_feature_with_custom_object_list(
            "test.gml",
            "bldg",
            &xml_fragment,
            &gml_id,
            vec!["core:creationDate".to_string()],
            vec![],
            vec![],
        )
    }

    fn create_feature_with_missing_target_attribute() -> Feature {
        let gml_id = format!("bldg_{}", uuid::Uuid::new_v4());
        let xml_fragment = format!(
            r#"
<bldg:Building xmlns:bldg="http://www.opengis.net/citygml/building/2.0"
    xmlns:core="http://www.opengis.net/citygml/2.0"
    xmlns:gml="http://www.opengis.net/gml"
    xmlns:uro="https://www.geospatial.jp/iur/uro/3.0"
    gml:id="{gml_id}">
  <core:creationDate>2025-03-21</core:creationDate>
  <bldg:class>3003</bldg:class>
  <bldg:usage>411</bldg:usage>
</bldg:Building>"#
        );

        create_feature_with_custom_object_list(
            "test.gml",
            "bldg",
            &xml_fragment,
            &gml_id,
            vec!["core:creationDate".to_string()],
            vec!["bldg:measuredHeight".to_string()], // This attribute is missing from XML
            vec![],
        )
    }

    // C07
    fn create_feature_with_missing_geometry_src_desc() -> Feature {
        let gml_id = format!("bldg_{}", uuid::Uuid::new_v4());
        let xml_fragment = format!(
            r#"
<bldg:Building xmlns:bldg="http://www.opengis.net/citygml/building/2.0"
    xmlns:core="http://www.opengis.net/citygml/2.0"
    xmlns:gml="http://www.opengis.net/gml"
    xmlns:uro="https://www.geospatial.jp/iur/uro/3.0"
    gml:id="{gml_id}">
  <core:creationDate>2025-03-21</core:creationDate>
  <bldg:class>3003</bldg:class>
  <bldg:usage>411</bldg:usage>
  <bldg:lod1Solid>
    <gml:Solid>
      <gml:exterior>
        <gml:CompositeSurface>
          <gml:surfaceMember>
            <gml:Polygon>
              <gml:exterior>
                <gml:LinearRing>
                  <gml:posList>0 0 0 1 0 0 1 1 0 0 1 0 0 0 0</gml:posList>
                </gml:LinearRing>
              </gml:exterior>
            </gml:Polygon>
          </gml:surfaceMember>
        </gml:CompositeSurface>
      </gml:exterior>
    </gml:Solid>
  </bldg:lod1Solid>
  <uro:bldgDataQualityAttribute>
    <uro:DataQualityAttribute>
      <!-- Missing geometrySrcDescLod1 -->
    </uro:DataQualityAttribute>
  </uro:bldgDataQualityAttribute>
</bldg:Building>"#
        );

        create_feature_with_custom_object_list(
            "test.gml",
            "bldg",
            &xml_fragment,
            &gml_id,
            vec!["core:creationDate".to_string()],
            vec![],
            vec![],
        )
    }

    // C08
    fn create_feature_with_missing_public_survey_attribute() -> Feature {
        let gml_id = format!("bldg_{}", uuid::Uuid::new_v4());
        let xml_fragment = format!(
            r#"
<bldg:Building xmlns:bldg="http://www.opengis.net/citygml/building/2.0"
    xmlns:core="http://www.opengis.net/citygml/2.0"
    xmlns:gml="http://www.opengis.net/gml"
    xmlns:uro="https://www.geospatial.jp/iur/uro/3.0"
    gml:id="{gml_id}">
  <core:creationDate>2025-03-21</core:creationDate>
  <bldg:class>3003</bldg:class>
  <bldg:usage>411</bldg:usage>
  <bldg:lod1Solid>
    <gml:Solid>
      <gml:exterior>
        <gml:CompositeSurface>
          <gml:surfaceMember>
            <gml:Polygon>
              <gml:exterior>
                <gml:LinearRing>
                  <gml:posList>0 0 0 1 0 0 1 1 0 0 1 0 0 0 0</gml:posList>
                </gml:LinearRing>
              </gml:exterior>
            </gml:Polygon>
          </gml:surfaceMember>
        </gml:CompositeSurface>
      </gml:exterior>
    </gml:Solid>
  </bldg:lod1Solid>
  <uro:bldgDataQualityAttribute>
    <uro:DataQualityAttribute>
      <uro:geometrySrcDescLod1>000</uro:geometrySrcDescLod1>
      <!-- Missing publicSurveyDataQualityAttribute with PublicSurveyDataQualityAttribute -->
    </uro:DataQualityAttribute>
  </uro:bldgDataQualityAttribute>
</bldg:Building>"#
        );

        create_feature_with_custom_object_list(
            "test.gml",
            "bldg",
            &xml_fragment,
            &gml_id,
            vec!["core:creationDate".to_string()],
            vec![],
            vec![],
        )
    }

    fn create_feature_with_custom_object_list(
        name: &str,
        package: &str,
        xml_content: &str,
        gml_id: &str,
        required: Vec<String>,
        target: Vec<String>,
        conditional: Vec<String>,
    ) -> Feature {
        let mut attributes = IndexMap::new();
        attributes.insert(
            Attribute::new("name"),
            AttributeValue::String(name.to_string()),
        );
        attributes.insert(
            Attribute::new("package"),
            AttributeValue::String(package.to_string()),
        );
        attributes.insert(
            Attribute::new("path"),
            AttributeValue::String("file:///test.gml".to_string()),
        );
        attributes.insert(
            Attribute::new("xmlFragment"),
            AttributeValue::String(xml_content.to_string()),
        );
        attributes.insert(
            Attribute::new("gmlId"),
            AttributeValue::String(gml_id.to_string()),
        );

        let object_list_value = ObjectListValue {
            required,
            target,
            conditional,
        };

        let mut object_list_types = HashMap::new();
        object_list_types.insert("bldg:Building".to_string(), object_list_value);
        let object_list = ObjectList::new(object_list_types);

        let object_list_map =
            Attributes::from([(Attribute::new(package), AttributeValue::from(object_list))]);

        attributes.insert(
            Attribute::new(OBJECT_LIST_ATTRIBUTE),
            AttributeValue::Map(object_list_map),
        );

        Feature::new_with_attributes(attributes)
    }

    //
    // Run processor
    //

    fn run_processor_with_feature(
        feature: Feature,
    ) -> Result<ProcessorChannelForwarder, BoxedError> {
        run_processor_with_profile(feature, &TEST_PROFILE)
    }

    fn run_processor_with_profile(
        feature: Feature,
        profile: &PlateauProfile,
    ) -> Result<ProcessorChannelForwarder, BoxedError> {
        let factory = MissingAttributeDetectorFactory::new(profile);
        let params_map = HashMap::from([(
            "packageAttribute".to_string(),
            serde_json::Value::String("package".to_string()),
        )]);

        let ctx = create_default_node_context();
        let mut processor: Box<dyn Processor> = factory.build(
            ctx,
            EventHub::new(1024),
            "test".to_string(),
            Some(params_map),
        )?;

        let fw = ProcessorChannelForwarder::Noop(NoopChannelForwarder::default());
        let ctx = create_default_execute_context(feature);
        processor.process(ctx, &fw)?;

        let ctx = create_default_node_context();
        processor.finish(ctx, &fw)?;

        Ok(fw)
    }

    fn extract_outputs_by_port(
        fw: &ProcessorChannelForwarder,
        port_name: &str,
    ) -> Result<Vec<Feature>, BoxedError> {
        match fw {
            ProcessorChannelForwarder::Noop(noop_fw) => {
                let send_ports = noop_fw.send_ports.lock().unwrap();
                let send_features = noop_fw.send_features.lock().unwrap();

                let outputs: Vec<Feature> = send_ports
                    .iter()
                    .enumerate()
                    .filter(|(_, port)| port.as_ref() == port_name)
                    .map(|(i, _)| send_features[i].clone())
                    .collect();

                Ok(outputs)
            }
            ProcessorChannelForwarder::ChannelManager(_) => {
                Err("Expected Noop forwarder for testing".into())
            }
        }
    }

    /// A CityGML 3.0 building holds its parts through `bldg:buildingPart`, so a
    /// missing conditional attribute is a warning.
    #[test]
    fn test_conditional_missing_on_citygml3_building_with_part_is_warn() -> Result<(), BoxedError> {
        let gml_id = format!("bldg_{}", uuid::Uuid::new_v4());
        let xml_fragment = format!(
            r#"
<bldg:Building xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
    xmlns:gml="http://www.opengis.net/gml/3.2"
    gml:id="{gml_id}">
  <bldg:buildingPart>
    <bldg:BuildingPart gml:id="bldg_{}"/>
  </bldg:buildingPart>
</bldg:Building>"#,
            uuid::Uuid::new_v4()
        );
        let feature = create_feature_with_custom_object_list(
            "test.gml",
            "bldg",
            &xml_fragment,
            &gml_id,
            vec![],
            vec![],
            vec!["core:creationDate".to_string()],
        );

        let fw = run_processor_with_profile(feature, &TEST_PROFILE_CITYGML3)?;
        let required_outputs = extract_outputs_by_port(&fw, "required")?;

        assert_eq!(required_outputs.len(), 1);
        assert_eq!(
            required_outputs[0].get("severity"),
            Some(&AttributeValue::String("Warn".to_string()))
        );
        Ok(())
    }
}
