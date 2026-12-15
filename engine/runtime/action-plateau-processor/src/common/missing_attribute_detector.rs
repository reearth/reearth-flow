use crate::object_list::ObjectListMap;

use super::PlateauProfile;
use super::errors::PlateauProcessorError;
use super::object_list_extractor::OBJECT_LIST_ATTRIBUTE;
use super::profile::{
    DATA_QUALITY_ATTRIBUTE, EXTERIOR_DATA_QUALITY_ATTRIBUTE, INTERIOR_DATA_QUALITY_ATTRIBUTE,
};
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
use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

static SUMMARY_PORT: Lazy<Port> = Lazy::new(|| Port::new("summary"));
static REQUIRED_PORT: Lazy<Port> = Lazy::new(|| Port::new("required"));
static TARGET_PORT: Lazy<Port> = Lazy::new(|| Port::new("target"));
static DATA_QUALITY_C07_PORT: Lazy<Port> = Lazy::new(|| Port::new("dataQualityC07"));
static DATA_QUALITY_C08_PORT: Lazy<Port> = Lazy::new(|| Port::new("dataQualityC08"));

static LOD_TAG_PATTERN: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"lod([0-4])").expect("Failed to compile LOD tag pattern"));

static GEOMETRY_TAG_PATTERN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^lod([0-3])(Point|MultiCurve|MultiSurface|Solid|ImplicitRepresentation)$")
        .expect("Failed to compile geometry tag pattern")
});

/// Local names of the CityGML 3.0 feature types that only an interior model
/// has. Furniture may be outside a room, e.g. in a `bldg:Storey`.
const INTERIOR_FEATURE_TYPES: &[&str] = &[
    "BuildingRoom",
    "BridgeRoom",
    "HollowSpace",
    "BuildingFurniture",
    "BridgeFurniture",
    "TunnelFurniture",
];

/// Local names of the CityGML 3.0 installation (付属物) types, which either
/// model has. `con:relationToConstruction` tells which.
const INSTALLATION_FEATURE_TYPES: &[&str] = &[
    "BuildingInstallation",
    "BridgeInstallation",
    "TunnelInstallation",
];

/// The models that a geometry belongs to.
#[derive(Debug, Clone, Copy)]
enum ModelSide {
    Exterior,
    Interior,
    Both,
}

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

#[derive(Debug, Clone)]
struct MissingAttributeBuffer {
    // Subject Attributes, etc. to be created (except required)
    feature_types_to_target_attributes: HashMap<String, HashSet<String>>,
    feature_types_to_required_attributes: HashMap<String, Vec<Vec<String>>>,
    feature_types_to_conditional_attributes: HashMap<String, Vec<Vec<String>>>,
    required_counter: usize,
    c07_counter: usize,
    c08_counter: usize,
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
            self.buffer.insert(
                package.to_string(),
                MissingAttributeBuffer {
                    feature_types_to_target_attributes: HashMap::new(),
                    feature_types_to_required_attributes: HashMap::new(),
                    feature_types_to_conditional_attributes: HashMap::new(),
                    required_counter: 0,
                    c07_counter: 0,
                    c08_counter: 0,
                },
            );
            true
        } else {
            false
        };

        let (required_features, c07_features, c08_features) =
            self.detect_missing_attributes(package, feature)?;

        for feature in required_features {
            fw.send(ctx.new_with_feature_and_port(feature, REQUIRED_PORT.clone()));
        }

        for feature in c07_features {
            fw.send(ctx.new_with_feature_and_port(feature, DATA_QUALITY_C07_PORT.clone()));
        }

        for feature in c08_features {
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
            for (feature_type, names) in buffer.feature_types_to_target_attributes.iter() {
                target_counter += names.len();
                for name in names {
                    let mut feature = Feature::new_with_attributes(Default::default());
                    feature.insert(
                        "package".to_string(),
                        AttributeValue::String(package.to_string()),
                    );
                    feature.insert(
                        "featureType".to_string(),
                        AttributeValue::String(feature_type.clone()),
                    );
                    feature.insert("missing".to_string(), AttributeValue::String(name.clone()));
                    targets.push(feature);
                }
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
                                buffer.required_counter,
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
                                buffer.c07_counter,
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
                                buffer.c08_counter,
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
    ) -> super::errors::Result<(Vec<Feature>, Vec<Feature>, Vec<Feature>)> {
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

        let collected = collect_all_info(xml_content)?;
        let gml_id = collected.root_gml_id.clone().ok_or(
            PlateauProcessorError::MissingAttributeDetector("Failed to get gml id".to_string()),
        )?;
        let feature_type = collected.root_qname.clone();
        if !buffer
            .feature_types_to_target_attributes
            .contains_key(&feature_type)
        {
            let targets = object_list
                .get(&feature_type)
                .map(|object_list_value| {
                    object_list_value
                        .target
                        .iter()
                        .cloned()
                        .collect::<HashSet<_>>()
                })
                .unwrap_or_default();
            buffer
                .feature_types_to_target_attributes
                .insert(feature_type.clone(), targets);
        }
        if !buffer
            .feature_types_to_required_attributes
            .contains_key(&feature_type)
        {
            let mut paths: Vec<Vec<String>> = Vec::new();
            if let Some(object_list_value) = object_list.get(&feature_type) {
                for xpath in object_list_value.required.iter() {
                    let mut items: Vec<String> = Vec::new();
                    let mut s: Vec<&str> = xpath.split('/').collect();

                    while !s.is_empty() {
                        let p1 = s.remove(0);
                        if !s.is_empty() {
                            let p2 = s.remove(0);
                            items.push(format!("{p1}/{p2}"));
                        } else {
                            items.push(p1.to_string());
                            break;
                        }
                    }
                    paths.push(items);
                }
            }
            buffer
                .feature_types_to_required_attributes
                .insert(feature_type.clone(), paths);
        }

        if !buffer
            .feature_types_to_conditional_attributes
            .contains_key(&feature_type)
        {
            let mut paths: Vec<Vec<String>> = Vec::new();
            if let Some(object_list_value) = object_list.get(&feature_type) {
                for xpath in object_list_value.conditional.iter() {
                    let mut items: Vec<String> = Vec::new();
                    let mut s: Vec<&str> = xpath.split('/').collect();

                    while !s.is_empty() {
                        let p1 = s.remove(0);
                        if !s.is_empty() {
                            let p2 = s.remove(0);
                            items.push(format!("{p1}/{p2}"));
                        } else {
                            items.push(p1.to_string());
                            break;
                        }
                    }
                    paths.push(items);
                }
            }
            buffer
                .feature_types_to_conditional_attributes
                .insert(feature_type.clone(), paths);
        }
        if let Some(target_attributes) = buffer
            .feature_types_to_target_attributes
            .get_mut(&feature_type)
        {
            for xpath in target_attributes.clone().iter() {
                if path_exists(xpath, &collected.all_qnames, &collected.contiguous_paths) {
                    target_attributes.remove(xpath);
                }
            }
        }

        let mut missing_required = Vec::new();
        if let Some(required_attributes) = buffer
            .feature_types_to_required_attributes
            .get(&feature_type)
            && !required_attributes.is_empty()
        {
            for paths in required_attributes.iter() {
                match paths.len() {
                    0 => {}
                    1 => {
                        if !path_exists(
                            &paths[0],
                            &collected.all_qnames,
                            &collected.contiguous_paths,
                        ) {
                            missing_required.push(paths[0].clone());
                        }
                    }
                    2.. => {
                        let mut hit = true;
                        for p in &paths[..paths.len() - 1] {
                            if !path_exists(p, &collected.all_qnames, &collected.contiguous_paths) {
                                hit = false;
                                break;
                            }
                        }
                        if hit
                            && !path_exists(
                                &paths[paths.len() - 1],
                                &collected.all_qnames,
                                &collected.contiguous_paths,
                            )
                        {
                            let joined = paths.join("/");
                            missing_required.push(joined);
                        }
                    }
                }
            }
            buffer.required_counter += missing_required.len();
        }

        let mut missing_conditional = Vec::new();
        if let Some(conditional_attributes) = buffer
            .feature_types_to_conditional_attributes
            .get(&feature_type)
            && !conditional_attributes.is_empty()
        {
            for paths in conditional_attributes.iter() {
                match paths.len() {
                    0 => {}
                    1 => {
                        if !path_exists(
                            &paths[0],
                            &collected.all_qnames,
                            &collected.contiguous_paths,
                        ) {
                            missing_conditional.push(paths[0].clone());
                        }
                    }
                    2.. => {
                        let mut hit = true;
                        for p in &paths[..paths.len() - 1] {
                            if !path_exists(p, &collected.all_qnames, &collected.contiguous_paths) {
                                hit = false;
                                break;
                            }
                        }
                        if hit
                            && !path_exists(
                                &paths[paths.len() - 1],
                                &collected.all_qnames,
                                &collected.contiguous_paths,
                            )
                        {
                            let joined = paths.join("/");
                            missing_conditional.push(joined);
                        }
                    }
                }
            }
        }
        let severity = if let Some(part_property) = profile.part_property(&feature_type) {
            if collected.root_child_qnames.contains(part_property) {
                "Warn"
            } else {
                "Error"
            }
        } else {
            "Warn"
        };

        // C07/C08 Data Quality Attribute validation
        let data_quality_errors = validate_data_quality(&collected, package, &profile);

        // Update counters
        buffer.c07_counter += data_quality_errors.c07.len();
        buffer.c08_counter += data_quality_errors.c08.len();

        let mut result: Vec<(String, &str)> = Vec::new();

        for rquired in &missing_required {
            result.push((rquired.clone(), "Error"));
        }
        for condition in &missing_conditional {
            result.push((condition.clone(), severity));
        }

        let required_features = result
            .into_iter()
            .map(|(xpath, severity)| {
                let mut f = create_error_feature(feature, &gml_id, &feature_type);
                f.insert(
                    "severity".to_string(),
                    AttributeValue::String(severity.to_string()),
                );
                f.insert(
                    "missing".to_string(),
                    AttributeValue::String(xpath.to_string()),
                );
                f
            })
            .collect::<Vec<_>>();

        // Generate C07 features
        let c07_features = data_quality_errors
            .c07
            .into_iter()
            .map(|DataQualityError { lod, missing }| {
                let mut f = create_error_feature(feature, &gml_id, &feature_type);
                f.insert(
                    "lod".to_string(),
                    AttributeValue::String(format!("LOD{lod}")),
                );
                f.insert("missing".to_string(), AttributeValue::String(missing));
                f
            })
            .collect::<Vec<_>>();

        // Generate C08 features
        let c08_features = data_quality_errors
            .c08
            .into_iter()
            .map(|DataQualityError { lod, missing }| {
                let mut f = create_error_feature(feature, &gml_id, &feature_type);
                f.insert(
                    "lod".to_string(),
                    AttributeValue::String(format!("LOD{lod}")),
                );
                f.insert("missing".to_string(), AttributeValue::String(missing));
                f
            })
            .collect::<Vec<_>>();

        Ok((required_features, c07_features, c08_features))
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

/// All information collected in a single StreamTransformer pass over the XML.
#[derive(Debug, Default)]
struct CollectedInfo {
    /// Root element qualified name (e.g. "dem:ReliefFeature")
    root_qname: String,
    /// Root element gml:id
    root_gml_id: Option<String>,
    /// Qualified names of root's direct children (for `/*/*` LOD detection)
    root_child_names: Vec<String>,
    /// Qualified names of root's direct children (for `/*/child` existence)
    root_child_qnames: HashSet<String>,
    /// Text content of dem:lod root child (for DEM package LOD)
    dem_lod_text: Option<String>,
    /// All element qualified names found in the document (for `//qname` checks)
    all_qnames: HashSet<String>,
    /// All contiguous ancestor paths found in the document (e.g. "a/b", "a/b/c").
    /// Each entry represents an actual nesting chain, avoiding false positives from
    /// independently-existing parent-child pairs in different parts of the tree.
    contiguous_paths: HashSet<String>,
    /// All element local names found (for `local-name()='X'` checks)
    all_local_names: HashSet<String>,
    /// Text contents indexed by local name (only for data quality attributes)
    local_name_texts: HashMap<String, Vec<String>>,
    /// Local names of the `geometrySrcDescLod{N}` elements, by the local name
    /// of the data quality attribute that holds them
    geometry_src_descs: HashMap<String, HashSet<String>>,
    /// LODs of the geometries nested in the feature that belong to the exterior
    /// model, e.g. in the `tran:TrafficArea` of a `tran:Road`
    exterior_lods: HashSet<usize>,
    /// LODs of the geometries nested in the feature that belong to the interior
    /// model
    interior_lods: HashSet<usize>,
}

/// Collect all needed information in a single streaming pass.
fn collect_all_info(raw_xml: &str) -> Result<CollectedInfo, PlateauProcessorError> {
    use std::cell::RefCell;

    let collected: RefCell<CollectedInfo> = RefCell::new(CollectedInfo::default());

    let transformer = Transformer::from(raw_xml)
        .with_root_namespaces()
        .map_err(|e| {
            PlateauProcessorError::MissingAttributeDetector(format!(
                "Failed to parse root namespaces: {e:?}"
            ))
        })?;

    // Process root element to collect basic info and all descendants
    transformer
        .on("/*", |node| {
            let mut info = collected.borrow_mut();
            let attrs = node.get_attributes();
            info.root_gml_id = attrs.get("id").or_else(|| attrs.get("gml:id")).cloned();
            let root_qname = node.qname();
            info.all_qnames.insert(root_qname.clone());
            info.all_local_names.insert(node.name());
            info.root_qname = root_qname.clone();

            // Collect direct children of root and recurse into all descendants
            for child in node.children() {
                let child_qname = child.qname();
                let child_name = child.name();
                info.root_child_names.push(child_name.clone());
                info.root_child_qnames.insert(child_qname.clone());
                info.contiguous_paths
                    .insert(format!("{root_qname}/{child_qname}"));

                // DEM lod text
                if child_qname == "dem:lod" {
                    info.dem_lod_text = child.get_content();
                }

                // Collect this child and all its descendants
                info.all_qnames.insert(child_qname.clone());
                info.all_local_names.insert(child_name);
                let mut ancestors = vec![root_qname.clone(), child_qname];
                let side = model_side(&child, ModelSide::Exterior);
                collect_descendants(&child, &mut info, &mut ancestors, side);
            }
        })
        .for_each()
        .map_err(|e| {
            PlateauProcessorError::MissingAttributeDetector(format!(
                "Failed to collect element info: {e:?}"
            ))
        })?;

    Ok(collected.into_inner())
}

/// Recursively collect information from all descendant elements.
/// `ancestors` tracks the qname stack from root to `node` (inclusive), and
/// `side` is the model that `node` belongs to.
fn collect_descendants(
    node: &fastxml::transform::EditableNodeRef,
    info: &mut CollectedInfo,
    ancestors: &mut Vec<String>,
    side: ModelSide,
) {
    for child in node.children() {
        let qname = child.qname();
        let local_name = child.name();

        // Collect basic info
        info.all_qnames.insert(qname.clone());
        info.all_local_names.insert(local_name.clone());

        // Record all contiguous ancestor-to-child paths.
        // For ancestors [root, a, b] and child c, this inserts:
        //   "b/c", "a/b/c", "root/a/b/c"
        for start in (0..ancestors.len()).rev() {
            let path = ancestors[start..]
                .iter()
                .map(String::as_str)
                .chain(std::iter::once(qname.as_str()))
                .collect::<Vec<_>>()
                .join("/");
            info.contiguous_paths.insert(path);
        }

        if let Some(lod) = GEOMETRY_TAG_PATTERN
            .captures(&local_name)
            .and_then(|captures| captures[1].parse().ok())
        {
            if matches!(side, ModelSide::Exterior | ModelSide::Both) {
                info.exterior_lods.insert(lod);
            }
            if matches!(side, ModelSide::Interior | ModelSide::Both) {
                info.interior_lods.insert(lod);
            }
        }

        // Collect text content for data quality local-name based checks
        if local_name.starts_with("geometrySrcDesc")
            || local_name.starts_with("srcScale")
            || local_name.starts_with("publicSurveySrcDesc")
        {
            if local_name.starts_with("geometrySrcDesc")
                && let Some(parent) = ancestors.last()
            {
                info.geometry_src_descs
                    .entry(self::local_name(parent).to_string())
                    .or_default()
                    .insert(local_name.clone());
            }
            let content = child.get_content().unwrap_or_default();
            info.local_name_texts
                .entry(local_name)
                .or_default()
                .push(content);
        }

        // Recurse into children
        ancestors.push(qname);
        collect_descendants(&child, info, ancestors, model_side(&child, side));
        ancestors.pop();
    }
}

/// Check if a path expression exists in collected data.
/// For single element names, checks `all_qnames`.
/// For multi-segment paths (e.g. "a/b/c"), verifies an actual contiguous nesting
/// chain exists in the document via `contiguous_paths`.
fn path_exists(
    path: &str,
    all_qnames: &HashSet<String>,
    contiguous_paths: &HashSet<String>,
) -> bool {
    if path.contains('/') {
        contiguous_paths.contains(path)
    } else {
        all_qnames.contains(path)
    }
}

/// Local name of a qualified name.
fn local_name(qname: &str) -> &str {
    qname.rsplit(':').next().unwrap_or(qname)
}

/// The model that `node` belongs to: that of its parent, unless `node` is a
/// feature that tells its own.
fn model_side(node: &fastxml::transform::EditableNodeRef, parent: ModelSide) -> ModelSide {
    let name = node.name();
    if INTERIOR_FEATURE_TYPES.contains(&name.as_str()) {
        return ModelSide::Interior;
    }
    if !INSTALLATION_FEATURE_TYPES.contains(&name.as_str()) {
        return parent;
    }
    let relation = node
        .children()
        .iter()
        .find(|child| child.name() == "relationToConstruction")
        .and_then(|child| child.get_content());
    match relation.as_deref().map(str::trim) {
        Some("inside") => ModelSide::Interior,
        Some("bothInsideAndOutside") => ModelSide::Both,
        _ => parent,
    }
}

fn count_lod_from_collected(collected: &CollectedInfo, package: &str) -> [usize; 5] {
    let mut lod_count = [0; 5];

    if package == "dem" {
        if let Some(text) = &collected.dem_lod_text
            && let Ok(lod) = text.trim().parse::<usize>()
            && lod <= 4
        {
            lod_count[lod] += 1;
        }
    } else {
        for tag in &collected.root_child_names {
            if let Some(captures) = LOD_TAG_PATTERN.captures(tag)
                && let Some(lod_match) = captures.get(1)
                && let Ok(lod) = lod_match.as_str().parse::<usize>()
                && lod <= 4
            {
                lod_count[lod] += 1;
            }
        }
    }

    lod_count
}

/// A C07 or C08 error of a feature.
struct DataQualityError {
    lod: usize,
    /// Path of what the LOD lacks
    missing: String,
}

/// The C07 and C08 errors of a feature.
#[derive(Default)]
struct DataQualityErrors {
    /// Missing data quality attribute (品質属性の漏れ): an LOD with a geometry
    /// lacks `geometrySrcDescLod{N}`
    c07: Vec<DataQualityError>,
    /// Missing public survey data quality attribute (公共測量品質属性の漏れ):
    /// an LOD whose `geometrySrcDescLod{N}` is `000` lacks the kind of the
    /// survey results used
    c08: Vec<DataQualityError>,
}

fn validate_data_quality(
    collected: &CollectedInfo,
    package: &str,
    profile: &PlateauProfile,
) -> DataQualityErrors {
    if !is_data_quality_checked(collected, profile) {
        return DataQualityErrors::default();
    }
    let lod_count = count_lod_from_collected(collected, package);
    DataQualityErrors {
        c07: validate_c07(collected, &lod_count, profile),
        c08: validate_c08(collected, &lod_count, profile.dataquality_prefix()),
    }
}

/// Whether C07 and C08 apply to the feature.
fn is_data_quality_checked(collected: &CollectedInfo, profile: &PlateauProfile) -> bool {
    profile
        .dataquality_attributes()
        .iter()
        .any(|name| collected.all_local_names.contains(*name))
        || profile.requires_dataquality_attribute(&collected.root_qname)
}

/// C07 (missing data quality attribute): the exterior attribute describes the
/// geometry of the feature and its parts, the interior one that of its rooms,
/// furniture and installations inside.
/// `DataQualityAttribute` describes both.
fn validate_c07(
    collected: &CollectedInfo,
    lod_count: &[usize; 5],
    profile: &PlateauProfile,
) -> Vec<DataQualityError> {
    let dataquality_prefix = profile.dataquality_prefix();
    let has_attribute = |name: &str| collected.all_local_names.contains(name);
    let has_src_desc = |attribute: &str, geom_key: &str| {
        collected
            .geometry_src_descs
            .get(attribute)
            .is_some_and(|names| names.contains(geom_key))
    };
    // Errors name the attribute of each side only when the feature uses them.
    let is_split = !has_attribute(DATA_QUALITY_ATTRIBUTE)
        && (has_attribute(EXTERIOR_DATA_QUALITY_ATTRIBUTE)
            || has_attribute(INTERIOR_DATA_QUALITY_ATTRIBUTE));

    let mut errors = Vec::new();
    for (lod, &count) in lod_count.iter().enumerate() {
        let geom_key = format!("geometrySrcDescLod{lod}");
        // CityGML 3.0 only: there a feature may leave its geometry to its
        // parts, and the interior has an attribute of its own.
        let has_nested = |lods: &HashSet<usize>| profile.is_citygml3() && lods.contains(&lod);
        let sides = [
            (
                count > 0 || has_nested(&collected.exterior_lods),
                EXTERIOR_DATA_QUALITY_ATTRIBUTE,
            ),
            (
                has_nested(&collected.interior_lods),
                INTERIOR_DATA_QUALITY_ATTRIBUTE,
            ),
        ];
        let mut missing: Vec<&str> = sides
            .into_iter()
            .filter(|(has_geometry, attribute)| {
                *has_geometry
                    && !has_src_desc(attribute, &geom_key)
                    && !has_src_desc(DATA_QUALITY_ATTRIBUTE, &geom_key)
            })
            .map(|(_, attribute)| {
                if is_split {
                    attribute
                } else {
                    DATA_QUALITY_ATTRIBUTE
                }
            })
            .collect();
        // The same attribute may be missing for both sides.
        missing.dedup();
        if !missing.is_empty() {
            // One error for each pair of a feature and an LOD.
            let missing = missing
                .iter()
                .map(|name| format!("{dataquality_prefix}:{name}/{dataquality_prefix}:{geom_key}"))
                .collect::<Vec<_>>()
                .join(",");
            errors.push(DataQualityError { lod, missing });
        }
    }
    errors
}

/// C08 (missing public survey data quality attribute).
fn validate_c08(
    collected: &CollectedInfo,
    lod_count: &[usize; 5],
    dataquality_prefix: &str,
) -> Vec<DataQualityError> {
    let mut c08_errors = Vec::new();

    for (lod, &count) in lod_count.iter().enumerate() {
        if count == 0 {
            continue;
        }

        let geom_key = format!("geometrySrcDescLod{lod}");
        match collected.local_name_texts.get(&geom_key) {
            Some(texts) if texts.len() == 1 => {
                let text = &texts[0];
                if !text.is_empty() && text.trim() == "000" {
                    // C08: Check srcScaleLod{N}
                    let src_scale_key = format!("srcScaleLod{lod}");
                    if !collected.all_local_names.contains(&src_scale_key) {
                        c08_errors.push(DataQualityError {
                            lod,
                            missing: format!(
                                "{dataquality_prefix}:PublicSurveyDataQualityAttribute/{dataquality_prefix}:srcScaleLod{lod}"
                            ),
                        });
                    }

                    // C08: Check publicSurveySrcDescLod{N}
                    let public_survey_key = format!("publicSurveySrcDescLod{lod}");
                    if !collected.all_local_names.contains(&public_survey_key) {
                        c08_errors.push(DataQualityError {
                            lod,
                            missing: format!(
                                "{dataquality_prefix}:PublicSurveyDataQualityAttribute/{dataquality_prefix}:publicSurveySrcDescLod{lod}"
                            ),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    c08_errors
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
    static TEST_PROFILE: PlateauProfile = PlateauProfile {
        citygml: &crate::citygml::CITYGML2,
        iur_namespaces: crate::common::IUR3_NAMESPACES,
        action_prefix: "PLATEAU",
    };

    static TEST_PROFILE_CITYGML3: PlateauProfile = PlateauProfile {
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

    /// The `missing` of the C07 and C08 errors.
    struct MissingPaths {
        c07: Vec<String>,
        c08: Vec<String>,
    }

    /// The C07 and C08 errors of a CityGML 3.0 feature.
    fn citygml3_data_quality_errors(root: &str, content: &str) -> Result<MissingPaths, BoxedError> {
        let xml = format!(
            r#"<{root} gml:id="id1" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:brid="http://www.opengis.net/citygml/bridge/3.0" xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:tran="http://www.opengis.net/citygml/transportation/3.0" xmlns:tun="http://www.opengis.net/citygml/tunnel/3.0" xmlns:urc="https://www.geospatial.jp/iur/urc/4.0" xmlns:wtr="http://www.opengis.net/citygml/waterbody/3.0">{content}</{root}>"#
        );
        let feature = create_feature_with_custom_object_list(
            "test",
            "bldg",
            &xml,
            "id1",
            vec![],
            vec![],
            vec![],
        );
        let fw = run_processor_with_profile(feature, &TEST_PROFILE_CITYGML3)?;
        let missing = |port: &str| -> Result<Vec<String>, BoxedError> {
            Ok(extract_outputs_by_port(&fw, port)?
                .iter()
                .filter_map(|f| f.get("missing").and_then(|v| v.as_string()))
                .collect())
        };
        Ok(MissingPaths {
            c07: missing("dataQualityC07")?,
            c08: missing("dataQualityC08")?,
        })
    }

    /// A data quality attribute with a `geometrySrcDescLod{N}` for each LOD.
    fn quality(name: &str, lods: &[usize]) -> String {
        let descs: String = lods
            .iter()
            .map(|n| format!("<urc:geometrySrcDescLod{n}>999</urc:geometrySrcDescLod{n}>"))
            .collect();
        format!(
            "<core:adeOfAbstractCityObject><urc:{name}>{descs}</urc:{name}></core:adeOfAbstractCityObject>"
        )
    }

    const LOD1_ROOM: &str = r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="room1"><core:lod1Solid/></bldg:BuildingRoom></bldg:buildingRoom>"#;

    #[test]
    // The geometry of the building itself needs the exterior attribute.
    fn test_c07_citygml3_exterior_geometry() -> Result<(), BoxedError> {
        let geometries = "<core:lod1Solid/><core:lod2Solid/>";
        let exterior = |lods: &[usize]| quality("ExteriorDataQualityAttribute", lods);
        let interior = quality("InteriorDataQualityAttribute", &[1, 2]);
        let missing = |lod| format!("urc:ExteriorDataQualityAttribute/urc:geometrySrcDescLod{lod}");
        let part = format!(
            r#"<bldg:buildingPart><bldg:BuildingPart gml:id="part1">{}</bldg:BuildingPart></bldg:buildingPart>"#,
            exterior(&[1, 2])
        );
        for (attributes, expected) in [
            (exterior(&[1, 2]), vec![]),
            (exterior(&[1]), vec![missing(2)]),
            (format!("{}{interior}", exterior(&[1])), vec![missing(2)]),
            (interior.clone(), vec![missing(1), missing(2)]),
            (quality("DataQualityAttribute", &[1, 2]), vec![]),
            // The attribute of a part describes the building as well.
            (part, vec![]),
        ] {
            let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                "bldg:Building",
                &format!("{attributes}{geometries}"),
            )?;
            assert_eq!(c07, expected, "{attributes}");
        }
        Ok(())
    }

    #[test]
    // The geometry of a room needs the interior attribute.
    fn test_c07_citygml3_interior_geometry() -> Result<(), BoxedError> {
        let exterior = quality("ExteriorDataQualityAttribute", &[1, 2]);
        let interior = |lods: &[usize]| quality("InteriorDataQualityAttribute", lods);
        let missing = "urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod1".to_string();
        for (attributes, expected) in [
            (format!("{exterior}{}", interior(&[1])), vec![]),
            (
                format!("{exterior}{}", interior(&[2])),
                vec![missing.clone()],
            ),
            (exterior.clone(), vec![missing]),
            (quality("DataQualityAttribute", &[1, 2]), vec![]),
        ] {
            let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                "bldg:Building",
                &format!("{attributes}<core:lod2Solid/>{LOD1_ROOM}"),
            )?;
            assert_eq!(c07, expected, "{attributes}");
        }
        Ok(())
    }

    #[test]
    // One error for an LOD that both attributes lack.
    fn test_c07_citygml3_both_sides() -> Result<(), BoxedError> {
        let MissingPaths { c07, .. } = citygml3_data_quality_errors(
            "bldg:Building",
            &format!(
                "{}{}<core:lod1Solid/>{LOD1_ROOM}",
                quality("ExteriorDataQualityAttribute", &[2]),
                quality("InteriorDataQualityAttribute", &[2]),
            ),
        )?;
        assert_eq!(
            c07,
            vec![
                "urc:ExteriorDataQualityAttribute/urc:geometrySrcDescLod1,urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod1"
            ]
        );
        Ok(())
    }

    #[test]
    // Each side needs only the LODs of its own geometry.
    fn test_c07_citygml3_different_lods() -> Result<(), BoxedError> {
        let geometries = format!("<core:lod2Solid/>{LOD1_ROOM}");
        let MissingPaths { c07, .. } = citygml3_data_quality_errors(
            "bldg:Building",
            &format!(
                "{}{}{geometries}",
                quality("ExteriorDataQualityAttribute", &[2]),
                quality("InteriorDataQualityAttribute", &[1]),
            ),
        )?;
        assert!(c07.is_empty(), "{c07:?}");

        // The attributes of the two sides swapped.
        let MissingPaths { c07, .. } = citygml3_data_quality_errors(
            "bldg:Building",
            &format!(
                "{}{}{geometries}",
                quality("ExteriorDataQualityAttribute", &[1]),
                quality("InteriorDataQualityAttribute", &[2]),
            ),
        )?;
        assert_eq!(
            c07,
            vec![
                "urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod1",
                "urc:ExteriorDataQualityAttribute/urc:geometrySrcDescLod2",
            ]
        );
        Ok(())
    }

    #[test]
    // Without the attribute of either side, both lack `DataQualityAttribute`.
    fn test_c07_citygml3_both_sides_unsplit() -> Result<(), BoxedError> {
        for attributes in [String::new(), quality("DataQualityAttribute", &[2])] {
            let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                "bldg:Building",
                &format!("{attributes}<core:lod1Solid/>{LOD1_ROOM}"),
            )?;
            assert_eq!(
                c07,
                vec!["urc:DataQualityAttribute/urc:geometrySrcDescLod1"],
                "{attributes}"
            );
        }
        Ok(())
    }

    #[test]
    fn test_c07_citygml3_interior_spaces() -> Result<(), BoxedError> {
        let exterior = quality("ExteriorDataQualityAttribute", &[1]);
        for (root, space) in [
            (
                "brid:Bridge",
                "<brid:bridgeRoom><brid:BridgeRoom><core:lod1Solid/></brid:BridgeRoom></brid:bridgeRoom>",
            ),
            (
                "tun:Tunnel",
                "<tun:hollowSpace><tun:HollowSpace><core:lod1Solid/></tun:HollowSpace></tun:hollowSpace>",
            ),
            // Only the boundary surface of the room has a geometry.
            (
                "bldg:Building",
                "<bldg:buildingRoom><bldg:BuildingRoom><core:boundary><con:FloorSurface><core:lod1MultiSurface/></con:FloorSurface></core:boundary></bldg:BuildingRoom></bldg:buildingRoom>",
            ),
        ] {
            let MissingPaths { c07, .. } =
                citygml3_data_quality_errors(root, &format!("{exterior}{space}"))?;
            assert_eq!(
                c07,
                vec!["urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod1"],
                "{root}"
            );
        }
        Ok(())
    }

    #[test]
    // Furniture outside a room needs the interior attribute.
    fn test_c07_citygml3_furniture_outside_room() -> Result<(), BoxedError> {
        for (root, furniture) in [
            (
                "bldg:Building",
                "<bldg:buildingSubdivision><bldg:Storey><bldg:buildingFurniture><bldg:BuildingFurniture><core:lod2MultiSurface/></bldg:BuildingFurniture></bldg:buildingFurniture></bldg:Storey></bldg:buildingSubdivision>",
            ),
            (
                "brid:Bridge",
                "<brid:bridgeFurniture><brid:BridgeFurniture><core:lod2MultiSurface/></brid:BridgeFurniture></brid:bridgeFurniture>",
            ),
            (
                "tun:Tunnel",
                "<tun:tunnelFurniture><tun:TunnelFurniture><core:lod2MultiSurface/></tun:TunnelFurniture></tun:tunnelFurniture>",
            ),
        ] {
            for (exterior, interior, expected) in [
                (&[1][..], &[2][..], vec![]),
                (
                    &[1, 2][..],
                    &[1][..],
                    vec!["urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod2"],
                ),
            ] {
                let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                    root,
                    &format!(
                        "{}{}<core:lod1Solid/>{furniture}",
                        quality("ExteriorDataQualityAttribute", exterior),
                        quality("InteriorDataQualityAttribute", interior),
                    ),
                )?;
                assert_eq!(c07, expected, "{root}");
            }
        }
        Ok(())
    }

    #[test]
    // `con:relationToConstruction` tells the attribute an installation needs.
    fn test_c07_citygml3_installation() -> Result<(), BoxedError> {
        let exterior = "urc:ExteriorDataQualityAttribute/urc:geometrySrcDescLod2";
        let interior = "urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod2";
        let both = format!("{exterior},{interior}");
        for (root, property, installation) in [
            (
                "bldg:Building",
                "bldg:buildingInstallation",
                "bldg:BuildingInstallation",
            ),
            (
                "brid:Bridge",
                "brid:bridgeInstallation",
                "brid:BridgeInstallation",
            ),
            (
                "tun:Tunnel",
                "tun:tunnelInstallation",
                "tun:TunnelInstallation",
            ),
        ] {
            for (relation, expected) in [
                (Some("inside"), interior),
                (Some("outside"), exterior),
                (Some("bothInsideAndOutside"), both.as_str()),
                (None, exterior),
            ] {
                let relation = relation
                    .map(|value| {
                        format!("<con:relationToConstruction>{value}</con:relationToConstruction>")
                    })
                    .unwrap_or_default();
                let content = format!(
                    "<core:lod1Solid/><{property}><{installation}>{relation}<core:lod2MultiSurface/></{installation}></{property}>"
                );
                let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                    root,
                    &format!(
                        "{}{}{content}",
                        quality("ExteriorDataQualityAttribute", &[1]),
                        quality("InteriorDataQualityAttribute", &[1]),
                    ),
                )?;
                assert_eq!(c07, vec![expected], "{content}");
            }
        }
        Ok(())
    }

    #[test]
    // Without the property, an installation of a room is inside.
    fn test_c07_citygml3_installation_in_room() -> Result<(), BoxedError> {
        let MissingPaths { c07, .. } = citygml3_data_quality_errors(
            "bldg:Building",
            &format!(
                "{}{}<core:lod1Solid/><bldg:buildingRoom><bldg:BuildingRoom><bldg:buildingInstallation><bldg:BuildingInstallation><core:lod2MultiSurface/></bldg:BuildingInstallation></bldg:buildingInstallation></bldg:BuildingRoom></bldg:buildingRoom>",
                quality("ExteriorDataQualityAttribute", &[1]),
                quality("InteriorDataQualityAttribute", &[2]),
            ),
        )?;
        assert!(c07.is_empty(), "{c07:?}");
        Ok(())
    }

    #[test]
    // Only a part of the feature has a geometry.
    fn test_c07_citygml3_nested_geometry() -> Result<(), BoxedError> {
        for (root, part) in [
            (
                "tran:Road",
                "<tran:trafficSpace><tran:TrafficSpace><core:boundary><tran:TrafficArea><core:lod1MultiSurface/></tran:TrafficArea></core:boundary></tran:TrafficSpace></tran:trafficSpace>",
            ),
            (
                "wtr:WaterBody",
                "<core:boundary><wtr:WaterSurface><core:lod1MultiSurface/></wtr:WaterSurface></core:boundary>",
            ),
        ] {
            for (attributes, expected) in [
                (
                    String::new(),
                    vec!["urc:DataQualityAttribute/urc:geometrySrcDescLod1"],
                ),
                (quality("DataQualityAttribute", &[1]), vec![]),
            ] {
                let MissingPaths { c07, .. } =
                    citygml3_data_quality_errors(root, &format!("{attributes}{part}"))?;
                assert_eq!(c07, expected, "{root} {attributes}");
            }
        }
        Ok(())
    }

    #[test]
    fn test_c08_citygml3_exterior() -> Result<(), BoxedError> {
        let MissingPaths { c07, c08 } = citygml3_data_quality_errors(
            "bldg:Building",
            "<core:adeOfAbstractCityObject><urc:ExteriorDataQualityAttribute><urc:geometrySrcDescLod1>000</urc:geometrySrcDescLod1></urc:ExteriorDataQualityAttribute></core:adeOfAbstractCityObject><core:lod1Solid/>",
        )?;
        assert!(c07.is_empty());
        assert_eq!(
            c08,
            vec![
                "urc:PublicSurveyDataQualityAttribute/urc:srcScaleLod1",
                "urc:PublicSurveyDataQualityAttribute/urc:publicSurveySrcDescLod1",
            ]
        );
        Ok(())
    }

    #[test]
    fn test_c07_citygml3_without_data_quality_attribute() -> Result<(), BoxedError> {
        let MissingPaths { c07, c08 } = citygml3_data_quality_errors(
            "bldg:Building",
            "<core:lod0MultiSurface/><core:lod1Solid/>",
        )?;
        assert_eq!(
            c07,
            vec![
                "urc:DataQualityAttribute/urc:geometrySrcDescLod0",
                "urc:DataQualityAttribute/urc:geometrySrcDescLod1",
            ]
        );
        assert!(c08.is_empty());
        // No geometry, nothing to describe the source of.
        let MissingPaths { c07, .. } =
            citygml3_data_quality_errors("bldg:Building", "<bldg:class>1</bldg:class>")?;
        assert!(c07.is_empty());
        // A surface is not a top level feature.
        let MissingPaths { c07, .. } =
            citygml3_data_quality_errors("con:RoofSurface", "<core:lod2MultiSurface/>")?;
        assert!(c07.is_empty());
        Ok(())
    }

    #[test]
    fn test_c07_citygml2_without_data_quality_attribute() -> Result<(), BoxedError> {
        let xml = r#"<bldg:Building gml:id="id1" xmlns:bldg="http://www.opengis.net/citygml/building/2.0" xmlns:gml="http://www.opengis.net/gml"><bldg:lod1Solid/></bldg:Building>"#;
        let feature = create_feature_with_custom_object_list(
            "test",
            "bldg",
            xml,
            "id1",
            vec![],
            vec![],
            vec![],
        );
        let fw = run_processor_with_feature(feature)?;
        assert!(extract_outputs_by_port(&fw, "dataQualityC07")?.is_empty());
        Ok(())
    }

    #[test]
    // CityGML 2.0 checks the geometry of the feature itself only.
    fn test_c07_citygml2_nested_geometry() -> Result<(), BoxedError> {
        let xml = r#"<bldg:Building gml:id="id1" xmlns:bldg="http://www.opengis.net/citygml/building/2.0" xmlns:gml="http://www.opengis.net/gml" xmlns:uro="https://www.geospatial.jp/iur/uro/3.1"><bldg:lod1Solid/><bldg:boundedBy><bldg:RoofSurface><bldg:lod2MultiSurface/></bldg:RoofSurface></bldg:boundedBy><uro:bldgDataQualityAttribute><uro:DataQualityAttribute><uro:geometrySrcDescLod1>999</uro:geometrySrcDescLod1></uro:DataQualityAttribute></uro:bldgDataQualityAttribute></bldg:Building>"#;
        let feature = create_feature_with_custom_object_list(
            "test",
            "bldg",
            xml,
            "id1",
            vec![],
            vec![],
            vec![],
        );
        let fw = run_processor_with_feature(feature)?;
        assert!(extract_outputs_by_port(&fw, "dataQualityC07")?.is_empty());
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

    /// Verify that `path_exists` rejects multi-segment paths whose parent-child
    /// pairs exist in different parts of the tree but never as a contiguous chain.
    #[test]
    fn test_path_exists_rejects_non_contiguous_chain() {
        // XML where uro:aaa has child uro:BBB, and uro:ccc has child uro:BBB
        // with child uro:ddd.  The pair (uro:aaa, uro:BBB) exists and
        // (uro:BBB, uro:ddd) exists, but NOT as a contiguous chain under uro:aaa.
        let xml = r#"
<bldg:Building xmlns:bldg="http://www.opengis.net/citygml/building/2.0"
    xmlns:gml="http://www.opengis.net/gml"
    xmlns:uro="https://www.geospatial.jp/iur/uro/3.0"
    gml:id="test1">
  <uro:aaa>
    <uro:BBB/>
  </uro:aaa>
  <uro:ccc>
    <uro:BBB>
      <uro:ddd>value</uro:ddd>
    </uro:BBB>
  </uro:ccc>
</bldg:Building>"#;

        let collected = collect_all_info(xml).unwrap();

        // Individual elements exist
        assert!(path_exists(
            "uro:aaa",
            &collected.all_qnames,
            &collected.contiguous_paths
        ));
        assert!(path_exists(
            "uro:BBB",
            &collected.all_qnames,
            &collected.contiguous_paths
        ));
        assert!(path_exists(
            "uro:ddd",
            &collected.all_qnames,
            &collected.contiguous_paths
        ));

        // Two-segment paths that actually exist
        assert!(path_exists(
            "uro:aaa/uro:BBB",
            &collected.all_qnames,
            &collected.contiguous_paths
        ));
        assert!(path_exists(
            "uro:ccc/uro:BBB",
            &collected.all_qnames,
            &collected.contiguous_paths
        ));
        assert!(path_exists(
            "uro:BBB/uro:ddd",
            &collected.all_qnames,
            &collected.contiguous_paths
        ));

        // Three-segment contiguous chain that DOES exist: ccc > BBB > ddd
        assert!(path_exists(
            "uro:ccc/uro:BBB/uro:ddd",
            &collected.all_qnames,
            &collected.contiguous_paths,
        ));

        // Three-segment path that does NOT exist as contiguous chain:
        // aaa > BBB exists, BBB > ddd exists, but aaa's BBB has no child ddd.
        assert!(!path_exists(
            "uro:aaa/uro:BBB/uro:ddd",
            &collected.all_qnames,
            &collected.contiguous_paths,
        ));
    }
}
