use std::collections::{HashMap, HashSet};

use itertools::Itertools;
use once_cell::sync::Lazy;
use reearth_flow_runtime::{
    errors::BoxedError,
    event::EventHub,
    executor_operation::{ExecutorContext, NodeContext},
    forwarder::ProcessorChannelForwarder,
    node::{Port, Processor, ProcessorFactory, DEFAULT_PORT},
};
use reearth_flow_types::{metadata::Metadata, Attribute, AttributeValue, Attributes, Feature};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::plateau4::errors::PlateauProcessorError;

/// Attribute keys to skip during attribute filtering.
/// Based on FME reference implementation's SKIPPABLE_TAGS (usually the inner tag of the FME skippable tag)
static SKIPPABLE_KEYS: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    HashSet::from([
        "brid:BridgeInstallation",
        "bldg:RoofSurface",
        "bldg:WallSurface",
        "bldg:GroundSurface",
        "bldg:ClosureSurface",
        "bldg:OuterCeilingSurface",
        "bldg:OuterFloorSurface",
        "bldg:InteriorWallSurface",
        "bldg:CeilingSurface",
        "bldg:FloorSurface",
        // TODO: add other tags
    ])
});

/// DM Geometric Attribute keys to extract to toplevel.
/// Based on FME reference implementation's DmGeometricAttributeExtractor ATTRS list.
static DM_GEOMETRIC_ATTRS: &[&str] = &[
    "uro:dmCode",
    "uro:dmCode_code",
    "uro:geometryType",
    "uro:geometryType_code",
    "uro:mapLevel",
    "uro:mapLevel_code",
    "uro:shapeType",
    "uro:shapeType_code",
];

/// Feature types that inherit their root ancestor's attributes they lack.
static PART_FEATURE_TYPES: &[&str] = &["bldg:BuildingPart", "brid:BridgePart", "tun:TunnelPart"];

/// Packages whose LOD4 sub-features take their top-level ancestor's attributes in place of their own.
static LOD4_V2_PACKAGES: &[&str] = &["bldg", "tun"];

/// Flattening-rule columns of a bldg root that its LOD4 sub-features inherit; its other rule columns are not inherited.
static BLDG_LOD4_INHERITED_COLUMNS: &[&str] = &[
    "gml:name",
    "core:creationDate",
    "bldg:class",
    "bldg:usage",
    "_bldg:usage_code",
    "bldg:yearOfConstruction",
    "bldg:measuredHeight",
    "bldg:storeysAboveGround",
    "bldg:storeysBelowGround",
    "bldg:address",
    "uro:BuildingIDAttribute_uro:buildingID",
    "uro:BuildingIDAttribute_uro:branchID",
    "uro:BuildingIDAttribute_uro:partID",
    "uro:BuildingIDAttribute_uro:prefecture",
    "uro:BuildingIDAttribute_uro:city",
];

/// Keys set per feature by `insert_common_attributes`, never inherited from an ancestor.
static COMMON_ATTRIBUTE_KEYS: &[&str] = &["gml:id", "meshcode", "feature_type"];

static SCHEMA_PORT: Lazy<Port> = Lazy::new(|| Port::new("schema"));
static FLAT_SCHEMA_PORT: Lazy<Port> = Lazy::new(|| Port::new("flatSchema"));
static BASE_SCHEMA_KEYS: Lazy<Vec<(String, AttributeValue)>> = Lazy::new(|| {
    vec![
        ("meshcode".to_string(), AttributeValue::default_string()),
        ("feature_type".to_string(), AttributeValue::default_string()),
        ("city_code".to_string(), AttributeValue::default_string()),
        ("city_name".to_string(), AttributeValue::default_string()),
        ("gml_id".to_string(), AttributeValue::default_string()),
        ("attributes".to_string(), AttributeValue::default_string()),
    ]
});
static BLDG_SCHEMA_KEYS: Lazy<Vec<(String, AttributeValue)>> = Lazy::new(|| {
    vec![
        ("_lod".to_string(), AttributeValue::default_number()),
        ("_x".to_string(), AttributeValue::default_float()),
        ("_y".to_string(), AttributeValue::default_float()),
        ("_xmin".to_string(), AttributeValue::default_float()),
        ("_xmax".to_string(), AttributeValue::default_float()),
        ("_ymin".to_string(), AttributeValue::default_float()),
        ("_ymax".to_string(), AttributeValue::default_float()),
        ("_zmin".to_string(), AttributeValue::default_float()),
        ("_zmax".to_string(), AttributeValue::default_float()),
    ]
});

/// # AttributeFlattener Parameters
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AttributeFlattenerParam {
    /// When true, only include attributes that were actually used during processing in the schema output.
    /// When false (default), include all defined attributes in the schema regardless of usage.
    #[serde(default)]
    existing_flatten_attributes: bool,
    /// An attribute name to split processing into chunks by. Features sharing a
    /// value must already be adjacent, and every feature must have it set.
    /// Parent/child relationships and cross-file references must not span chunks.
    #[serde(default)]
    chunk_by_attribute: Option<String>,
    /// Keys removed at any depth from the nested `attributes` output, together with
    /// their `_code` and `_uom` companions. Flattened columns are not affected.
    #[serde(default)]
    exclude_nested_attributes: Vec<String>,
    /// When true, the flattened columns have keys that are valid identifiers of 3D Tiles metadata
    /// properties: `:` is written `__` (`bldg__usage`), a risk column is keyed by its codes
    /// (`fld_1_1_2_rank`) and a generic attribute column by a number (`gen_1`). The schema outputs
    /// state the display name of each such column. When false (default), the columns are keyed by
    /// their attribute names.
    #[serde(default)]
    spec_valid_keys: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct AttributeFlattenerFactory;

impl ProcessorFactory for AttributeFlattenerFactory {
    fn name(&self) -> &str {
        "PLATEAU4.AttributeFlattener"
    }

    fn description(&self) -> &str {
        "Flatten attributes for building feature"
    }

    fn parameter_schema(&self) -> Option<schemars::schema::RootSchema> {
        Some(schemars::schema_for!(AttributeFlattenerParam))
    }

    fn categories(&self) -> &[&'static str] {
        &["PLATEAU"]
    }

    fn get_input_ports(&self) -> Vec<Port> {
        vec![DEFAULT_PORT.clone()]
    }

    fn get_output_ports(&self) -> Vec<Port> {
        vec![
            DEFAULT_PORT.clone(),
            SCHEMA_PORT.clone(),
            FLAT_SCHEMA_PORT.clone(),
        ]
    }

    fn build(
        &self,
        _ctx: NodeContext,
        _event_hub: EventHub,
        _action: String,
        with: Option<HashMap<String, Value>>,
    ) -> Result<Box<dyn Processor>, BoxedError> {
        let params: AttributeFlattenerParam = if let Some(with) = with {
            let value: Value = serde_json::to_value(with).map_err(|e| {
                PlateauProcessorError::AttributeFlattenerFactory(format!(
                    "Failed to serialize `with` parameter: {e}"
                ))
            })?;
            serde_json::from_value(value).map_err(|e| {
                PlateauProcessorError::AttributeFlattenerFactory(format!(
                    "Failed to deserialize `with` parameter: {e}"
                ))
            })?
        } else {
            AttributeFlattenerParam::default()
        };
        let process = AttributeFlattener {
            filter_existing_flatten_attributes: params.existing_flatten_attributes,
            chunk_by_attribute: params.chunk_by_attribute,
            nested_excluded_keys: params
                .exclude_nested_attributes
                .iter()
                .flat_map(|key| [key.clone(), format!("{key}_code"), format!("{key}_uom")])
                .collect(),
            ..AttributeFlattener::with_spec_valid_keys(params.spec_valid_keys)
        };
        Ok(Box::new(process))
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct AttributeFlattener {
    /// See `AttributeFlattenerParam::spec_valid_keys`
    spec_valid_keys: bool,
    filter_existing_flatten_attributes: bool,
    existing_flatten_attributes: HashMap<String, HashSet<String>>, // feature_type_key -> attribute names
    encountered_feature_types: HashSet<String>,
    flattener: super::flattener::Flattener,
    common_attribute_processor: super::flattener::CommonAttributeProcessor,
    // storing processed features' citygml attributes for ancestor lookup
    // does not include pending features in children_buffer
    gmlid_to_citygml_attributes: HashMap<String, Attributes>,
    // storing processed features' citygml attributes for subfeature auto-inheriting toplevel attributes
    // corresponding to two-round processing in FME:
    // 1. PythonCaller produces toplevel attributes
    // 2. The toplevel attributes are copied to all its subfeatures
    // 3. These subfeatures are then processed by PythonCaller2 without toplevel as ancestor
    gmlid_to_subfeature_inherited: HashMap<String, Attributes>,
    // blocking ancestor gml_id -> children features
    children_buffer: HashMap<String, Vec<Feature>>,
    // LOD4 feature_type_key -> ancestor feature_type_key mapping for schema generation
    lod4_to_ancestor_type: HashMap<String, String>,
    // risk attribute keys per feature, for excluding from LOD4 inheritance
    gmlid_to_risk_attr_keys: HashMap<String, HashSet<String>>,
    // attribute name that chunks incoming features (see AttributeFlattenerParam::chunk_by_attribute)
    chunk_by_attribute: Option<String>,
    // last seen value of chunk_by_attribute; a change means the previous chunk is
    // complete and its ancestor-lookup caches can be dropped
    current_chunk: Option<AttributeValue>,
    // keys removed from the nested `attributes` output (see AttributeFlattenerParam::exclude_nested_attributes)
    nested_excluded_keys: HashSet<String>,
}

// remove parentId and parentType created by FeatureCitygmlReader's FlattenTreeTransform
fn strip_parent_info(map: &mut Attributes) {
    map.shift_remove("parentId");
    map.shift_remove("parentType");
}

// GYear fields that should be converted from string to number
static GYEAR_FIELDS: &[&str] = &[
    "uro:surveyYear",
    "uro:year",
    "bldg:yearOfConstruction",
    "bldg:yearOfDemolition",
    "uro:yearOpened",
    "uro:yearClosed",
    "uro:enactmentFiscalYear",
    "uro:expirationFiscalYear",
    "uro:fiscalYearOfPublication",
    "uro:assessmentFiscalYear",
    "uro:installationYear",
    "urf:enactmentFiscalYear",
];

/// Convert GYear string fields to numbers recursively in the attribute map
fn convert_gyear_fields(mut map: Attributes) -> Attributes {
    for (key, value) in map.iter_mut() {
        *value = convert_gyear_value(key.as_str(), std::mem::take(value));
    }
    map
}

fn convert_gyear_value(key: &str, value: AttributeValue) -> AttributeValue {
    match value {
        AttributeValue::String(s) if GYEAR_FIELDS.contains(&key) => {
            if let Ok(n) = s.parse::<i64>() {
                AttributeValue::Number(serde_json::Number::from(n))
            } else {
                AttributeValue::String(s)
            }
        }
        AttributeValue::Array(arr) => AttributeValue::Array(
            arr.into_iter()
                .map(|v| convert_gyear_value(key, v))
                .collect(),
        ),
        AttributeValue::Map(inner_map) => AttributeValue::Map(convert_gyear_fields(inner_map)),
        other => other,
    }
}

/// Recursively filters skippable keys from citygml attributes.
/// Skippable keys are PLATEAU-specific sub-features and geometry boundaries
/// that shouldn't be included as simple attributes.
fn filter_skippable_keys(map: Attributes) -> Attributes {
    remove_keys_recursive(map, &|key| SKIPPABLE_KEYS.contains(key))
}

/// Removes every key matching `is_removed` from `map`, descending into nested maps
/// and maps held in arrays.
fn remove_keys_recursive(mut map: Attributes, is_removed: &impl Fn(&str) -> bool) -> Attributes {
    map.retain(|key, value| {
        if is_removed(key.as_str()) {
            return false;
        }
        match value {
            AttributeValue::Map(nested_map) => {
                *value = AttributeValue::Map(remove_keys_recursive(
                    std::mem::take(nested_map),
                    is_removed,
                ));
            }
            AttributeValue::Array(arr) => {
                *value = AttributeValue::Array(
                    std::mem::take(arr)
                        .into_iter()
                        .map(|item| match item {
                            AttributeValue::Map(nested_map) => {
                                AttributeValue::Map(remove_keys_recursive(nested_map, is_removed))
                            }
                            other => other,
                        })
                        .collect(),
                );
            }
            _ => {}
        }
        true
    });
    map
}

/// Returns `attributes` with every `:` in their keys replaced by `__`, keeping the order.
fn with_output_keys(attributes: Attributes) -> Attributes {
    attributes
        .into_iter()
        .map(|(key, value)| match key.as_ref().contains(':') {
            true => (Attribute::new(key.as_ref().replace(':', "__")), value),
            false => (key, value),
        })
        .collect()
}

/// Placeholder value carrying the schema type of a flatten-list `data_type`, or `None` for unknown types.
fn schema_value(data_type: &str) -> Option<AttributeValue> {
    match data_type {
        "string" | "date" | "buffer" => Some(AttributeValue::default_string()),
        "int" | "int16" | "int32" | "uint16" | "uint64" => Some(AttributeValue::default_number()),
        "double" | "real64" | "measure" => Some(AttributeValue::default_float()),
        _ => None,
    }
}

impl AttributeFlattener {
    /// A flattener that keys its columns as `AttributeFlattenerParam::spec_valid_keys` says.
    fn with_spec_valid_keys(spec_valid_keys: bool) -> Self {
        Self {
            spec_valid_keys,
            flattener: super::flattener::Flattener {
                spec_valid_keys,
                ..Default::default()
            },
            common_attribute_processor:
                super::flattener::CommonAttributeProcessor::with_spec_valid_keys(spec_valid_keys),
            ..Default::default()
        }
    }

    fn process_and_add_risk_attributes(
        &mut self,
        feature: &mut Feature,
        citygml_attributes: &Attributes,
    ) -> HashSet<String> {
        if self.should_flatten_generic_attributes(feature) {
            feature.extend(
                self.common_attribute_processor
                    .flatten_generic_attributes(citygml_attributes),
            );
        }

        let mut risk_keys = HashSet::new();

        let fld = self
            .flattener
            .extract_fld_risk_attribute(citygml_attributes);
        risk_keys.extend(fld.keys().map(|k| k.to_string()));
        feature.extend(fld);

        let tnm = self
            .flattener
            .extract_tnm_htd_ifld_risk_attribute(citygml_attributes);
        risk_keys.extend(tnm.keys().map(|k| k.to_string()));
        feature.extend(tnm);

        let lsld = self
            .flattener
            .extract_lsld_risk_attribute(citygml_attributes);
        risk_keys.extend(lsld.keys().map(|k| k.to_string()));
        feature.extend(lsld);

        risk_keys
    }

    fn get_parent_attr(&self, citygml_attributes: &Attributes) -> Attributes {
        if let Some(AttributeValue::String(parent_id)) = citygml_attributes.get("parentId") {
            if let Some(parent_attr) = self.gmlid_to_citygml_attributes.get(parent_id) {
                // use parent attributes as inner attributes for DmGeometricAttribute
                return parent_attr.clone();
            }
        }
        // should be unreachable since parentId lookup and error handling is handled in process()
        tracing::error!("Unreachable code: parent ID not found for DmGeometricAttribute");
        Attributes::new()
    }

    // LOD4 subfeatures inherit top-level ancestor's extracted attributes
    // They also do not have toplevel ancestor in their ancestors list (popped here)
    fn inherit_lod4_attributes(
        &mut self,
        feature: &mut Feature,
        ancestors: &mut Vec<AttributeValue>,
        lookup_key: &str,
    ) {
        let is_lod4 = matches!(feature.get("lod"), Some(AttributeValue::String(lod)) if lod == "4");
        if !is_lod4 {
            return;
        }

        let Some(AttributeValue::Map(toplevel_ancestor)) = ancestors.pop() else {
            return;
        };
        let Some(AttributeValue::String(toplevel_gml_id)) = toplevel_ancestor.get("gml:id") else {
            return;
        };
        let Some(toplevel_attrs) = self.gmlid_to_subfeature_inherited.get(toplevel_gml_id) else {
            return;
        };

        // Track LOD4 -> ancestor type mapping for schema generation
        if let Some(AttributeValue::String(ancestor_feature_type)) =
            toplevel_ancestor.get("feature_type")
        {
            if let Some(package) = feature.get("package").and_then(|v| v.as_string()) {
                let ancestor_lookup_key = format!("{}/{}", package, ancestor_feature_type);
                self.lod4_to_ancestor_type
                    .insert(lookup_key.to_string(), ancestor_lookup_key);
            }
        }

        // Inherit attributes that the subfeature doesn't have
        for (key, value) in toplevel_attrs.iter() {
            let attr_key = Attribute::new(key.clone());
            if !feature.attributes.contains_key(&attr_key) {
                feature.insert(key.clone(), value.clone());
            }
        }
    }

    /// Walks the parent chain from a cached feature to find the root (toplevel) ancestor's gml:id.
    fn find_toplevel_ancestor_id(&self, feature_id: &str) -> Option<String> {
        let attr = self.gmlid_to_citygml_attributes.get(feature_id)?;
        let mut toplevel_id = None;
        let mut current_id = Self::get_parent_id(attr);
        let mut seen_ids = HashSet::new();
        while let Some(id) = current_id {
            if seen_ids.contains(&id) {
                break;
            }
            seen_ids.insert(id.clone());
            let Some(attr) = self.gmlid_to_citygml_attributes.get(&id) else {
                break;
            };
            toplevel_id = Some(id);
            current_id = Self::get_parent_id(attr);
        }
        toplevel_id
    }

    /// LOD4 v2: overrides the feature's inner attributes with the toplevel ancestor's
    /// citygml_attributes, and inherits toplevel's extracted feature-level attributes.
    /// Called after normal processing to override results for LOD4 features.
    fn inherit_lod4_attributes_v2(&mut self, feature: &mut Feature, lookup_key: &str) {
        let is_lod4 = matches!(feature.get("lod"), Some(AttributeValue::String(lod)) if lod == "4");
        if !is_lod4 {
            return;
        }
        let uses_v2 = feature
            .get("package")
            .and_then(|v| v.as_string())
            .is_some_and(|p| LOD4_V2_PACKAGES.contains(&p.as_str()));
        if !uses_v2 {
            return;
        }

        let Some(feature_id) = feature.feature_id() else {
            return;
        };
        let Some(toplevel_id) = self.find_toplevel_ancestor_id(&feature_id) else {
            return;
        };

        // Override inner attributes with toplevel's citygml_attributes,
        // but keep the surface's own feature_type and gml:id
        let own_citygml = self.gmlid_to_citygml_attributes.get(&feature_id);
        let own_feature_type = own_citygml.and_then(|a| a.get("feature_type").cloned());
        let own_gml_id = own_citygml.and_then(|a| a.get("gml:id").cloned());

        if let Some(toplevel_citygml) = self.gmlid_to_citygml_attributes.get(&toplevel_id) {
            let mut attrs = toplevel_citygml.clone();
            strip_parent_info(&mut attrs);
            if let Some(v) = own_feature_type {
                attrs.insert(Attribute::new("feature_type"), v);
            }
            if let Some(v) = own_gml_id {
                attrs.insert(Attribute::new("gml:id"), v);
            }
            let attrs = convert_gyear_fields(attrs);
            let json = self.nested_attributes_json(attrs);
            feature.insert("attributes".to_string(), AttributeValue::String(json));
        }

        // Track LOD4 -> ancestor type mapping for schema generation
        if let Some(toplevel_citygml) = self.gmlid_to_citygml_attributes.get(&toplevel_id) {
            if let Some(AttributeValue::String(ancestor_feature_type)) =
                toplevel_citygml.get("feature_type")
            {
                if let Some(package) = feature.get("package").and_then(|v| v.as_string()) {
                    let ancestor_lookup_key = format!("{}/{}", package, ancestor_feature_type);
                    self.lod4_to_ancestor_type
                        .insert(lookup_key.to_string(), ancestor_lookup_key);
                }
            }
        }

        // Inherit toplevel's extracted feature-level attributes. bldg keeps the toplevel's risk
        // attributes and only BLDG_LOD4_INHERITED_COLUMNS of its flattening-rule columns; other
        // packages skip the risk attributes.
        let toplevel_attrs = self
            .gmlid_to_subfeature_inherited
            .get(&toplevel_id)
            .cloned();
        let toplevel_risk_keys = self.gmlid_to_risk_attr_keys.get(&toplevel_id);
        let is_bldg = feature
            .get("package")
            .and_then(|v| v.as_string())
            .is_some_and(|p| p == "bldg");
        let ancestor_rules = self
            .lod4_to_ancestor_type
            .get(lookup_key)
            .and_then(|key| super::constants::FLATTEN_ATTRIBUTES.get(key));
        if let Some(toplevel_attrs) = toplevel_attrs {
            for (key, value) in toplevel_attrs.iter() {
                if !is_bldg && toplevel_risk_keys.is_some_and(|keys| keys.contains(key.as_str())) {
                    continue;
                }
                let is_rule_column = ancestor_rules
                    .is_some_and(|rules| rules.iter().any(|rule| rule.attribute == key.as_str()));
                if is_bldg && is_rule_column && !BLDG_LOD4_INHERITED_COLUMNS.contains(&key.as_str())
                {
                    continue;
                }
                if !feature.attributes.contains_key(key) {
                    feature.insert(key.clone(), value.clone());
                }
            }
        }
    }

    /// Serializes `attrs` as the JSON of the nested `attributes` output, without the excluded keys.
    fn nested_attributes_json(&self, attrs: Attributes) -> String {
        let attrs = if self.nested_excluded_keys.is_empty() {
            attrs
        } else {
            remove_keys_recursive(attrs, &|key| self.nested_excluded_keys.contains(key))
        };
        serde_json::to_string(&serde_json::Value::from(AttributeValue::Map(attrs))).unwrap()
    }

    fn insert_common_attributes(feature: &Feature, citygml_attributes: &mut Attributes) {
        // Check if this is a risk feature type that should exclude gml_id and meshcode
        let is_risk_package = feature
            .get("package")
            .and_then(|p| p.as_string())
            .map(|pkg| ["fld", "tnm", "htd", "ifld", "rfld"].contains(&pkg.as_str()))
            .unwrap_or(false);

        if !is_risk_package {
            if let Some(gml_id) = feature.get("gml_id").or_else(|| feature.get("gmlId")) {
                citygml_attributes.insert(Attribute::new("gml:id"), gml_id.clone());
            }

            // meshcode: extract from path attribute (e.g., "55371111_bldg_6697_op.gml" -> 55371111)
            if let Some(AttributeValue::String(path)) = feature.get("path") {
                if let Some(filename) = path.rsplit('/').next() {
                    if let Some(meshcode_str) = filename.split('_').next() {
                        citygml_attributes.insert(
                            Attribute::new("meshcode"),
                            AttributeValue::String(meshcode_str.to_string()),
                        );
                    }
                }
            }
        }

        // feature_type
        if let Some(feature_type) = feature.get("featureType") {
            citygml_attributes.insert(Attribute::new("feature_type"), feature_type.clone());
        }
    }

    fn process_inner_attributes(
        &mut self,
        feature: &mut Feature,
        mut citygml_attributes: Attributes,
        lookup_key: &str,
    ) {
        let mut ancestors = vec![];
        let feature_type = feature.feature_type().unwrap_or_default();
        let mut citygml_attributes = if feature_type == "uro:DmGeometricAttribute" {
            // get parent attributes before stripping parent info
            let mut parent_attr = self.get_parent_attr(&citygml_attributes);
            strip_parent_info(&mut citygml_attributes);
            // extract attributes to toplevel
            for (key, value) in citygml_attributes.iter() {
                if !DM_GEOMETRIC_ATTRS.contains(&key.as_str()) {
                    continue;
                }
                let key = key.as_str().replace("uro:", "dm_");
                feature.insert(key.clone(), value.clone());
            }
            let dm_attributes_value = AttributeValue::Map(citygml_attributes);
            let json_string =
                serde_json::to_string(&serde_json::Value::from(dm_attributes_value)).unwrap();
            feature.insert(
                "dm_attributes".to_string(),
                AttributeValue::String(json_string),
            );
            if let Some(feature_type) = feature.metadata.feature_type.as_ref() {
                feature.insert(
                    "dm_feature_type".to_string(),
                    AttributeValue::String(
                        feature_type
                            .strip_prefix("uro:")
                            .unwrap_or(feature_type)
                            .to_string(),
                    ),
                );
            }
            // DmGeometricAttribute uses parent attributes (the real feature) as inner attributes
            // add common attributes AFTER swapping with parent attributes
            Self::insert_common_attributes(feature, &mut parent_attr);
            // replace feature_type with attributes["featureType"]
            if let Some(feature_type) = feature.get("featureType") {
                feature.update_feature_type(feature_type.to_string());
            }
            parent_attr
        } else {
            // add common attributes BEFORE caching and building ancestors
            Self::insert_common_attributes(feature, &mut citygml_attributes);
            // attribute must be cached BEFORE inserting ancestors, AFTER inserting common attributes
            if let Some(feature_id) = feature.feature_id() {
                self.gmlid_to_citygml_attributes
                    .insert(feature_id, citygml_attributes.clone());
            }
            if feature_type.starts_with("urf:") {
                // skip ancestor building for urf features
            } else {
                ancestors = self.build_ancestors_attribute(&citygml_attributes);
            }
            citygml_attributes
        };
        strip_parent_info(&mut citygml_attributes);

        // For LOD4 subfeatures, inherit top-level ancestor's extracted attributes
        // PLATEAU v5 uses a different lod4 inheritance implementation (implemented in inherit_lod4_attributes_v2)
        // The proper fix is to implement PLATEAU5.attribute_flattener. For now, only LOD4_V2_PACKAGES use v2
        let package = feature
            .get("package")
            .and_then(|v| v.as_string())
            .unwrap_or_default();
        if !LOD4_V2_PACKAGES.contains(&package.as_str()) {
            self.inherit_lod4_attributes(feature, &mut ancestors, lookup_key);
        }

        if !ancestors.is_empty() {
            citygml_attributes.insert(
                Attribute::new("ancestors"),
                AttributeValue::Array(ancestors.iter().rev().cloned().collect()),
            );
        }

        // json path must be extracted AFTER building ancestors attribute
        if let Some(flatten_attributes) = super::constants::FLATTEN_ATTRIBUTES.get(lookup_key) {
            for attribute in flatten_attributes {
                let mut json_path: Vec<&str> = vec![];
                json_path.extend(attribute.json_path.split(" "));
                let Some(new_attribute) =
                    super::flattener::get_value_from_json_path(&json_path, &citygml_attributes)
                else {
                    continue;
                };
                // Convert string to number if data_type is "int" or "int16"
                let new_attribute = match attribute.data_type.as_str() {
                    "int" | "int16" => {
                        if let AttributeValue::String(s) = &new_attribute {
                            if let Ok(n) = s.parse::<i64>() {
                                AttributeValue::Number(serde_json::Number::from(n))
                            } else {
                                new_attribute
                            }
                        } else {
                            new_attribute
                        }
                    }
                    _ => new_attribute,
                };

                // Attribute value 9999/-9999 will be filtered to match FME implementation
                let is_unknown_value = match &new_attribute {
                    AttributeValue::Number(n) => {
                        n.as_i64() == Some(9999)
                            || n.as_i64() == Some(-9999)
                            || n.as_f64()
                                .map(|f| f == 9999.0 || f == -9999.0)
                                .unwrap_or(false)
                    }
                    _ => false,
                };

                if is_unknown_value {
                    continue;
                }

                feature.insert(attribute.attribute.clone(), new_attribute);
            }
        }

        // Convert GYear string fields to numbers in citygml_attributes before serialization
        let citygml_attributes = convert_gyear_fields(citygml_attributes);

        // Cache attributes only for top-level + LOD4 features (for LOD4 subfeature inheritance)
        let is_toplevel = !citygml_attributes.contains_key("parentId");
        let is_lod4 = matches!(feature.get("lod"), Some(AttributeValue::String(lod)) if lod == "4");
        if let Some(feature_id) = feature.feature_id() {
            if is_toplevel || is_lod4 {
                let flattened_attrs = (*feature.attributes).clone();
                self.gmlid_to_subfeature_inherited
                    .insert(feature_id, flattened_attrs);
            }
        }

        // save the whole `citygml_attributes` values as `attributes`
        let citygml_attributes_json = self.nested_attributes_json(citygml_attributes);

        feature.insert(
            "attributes".to_string(),
            AttributeValue::String(citygml_attributes_json),
        );

        // For LOD4 subfeatures, override with toplevel ancestor's attributes
        self.inherit_lod4_attributes_v2(feature, lookup_key);
    }

    fn get_parent_id(map: &Attributes) -> Option<String> {
        if let Some(AttributeValue::String(parent_id)) = map.get("parentId") {
            return Some(parent_id.clone());
        }
        None
    }

    fn build_ancestors_attribute(&self, attr: &Attributes) -> Vec<AttributeValue> {
        let mut ancestors = Vec::new();
        let mut parent_id: Option<String> = Self::get_parent_id(attr);
        let mut seen_ids = HashSet::new();
        while let Some(id) = parent_id {
            if seen_ids.contains(&id) {
                tracing::warn!(
                    "Detected cyclic ancestor reference for ID {id}. Stopping ancestor building."
                );
                break;
            }
            seen_ids.insert(id.clone());
            let Some(attr) = self.gmlid_to_citygml_attributes.get(&id) else {
                tracing::warn!("Parent ID {id} not found. Children sent before parents?");
                break;
            };
            parent_id = Self::get_parent_id(attr);
            let mut attr = attr.clone();
            strip_parent_info(&mut attr);
            ancestors.push(AttributeValue::Map(attr));
        }
        ancestors
    }

    /// Returns the cached attributes of the root ancestor reached by following `parentId` from `attr`.
    fn root_ancestor_attributes(&self, attr: &Attributes) -> Option<&Attributes> {
        let mut root = None;
        let mut parent_id = Self::get_parent_id(attr);
        let mut seen_ids = HashSet::new();
        while let Some(id) = parent_id {
            if !seen_ids.insert(id.clone()) {
                break;
            }
            let Some(parent) = self.gmlid_to_citygml_attributes.get(&id) else {
                break;
            };
            parent_id = Self::get_parent_id(parent);
            root = Some(parent);
        }
        root
    }

    /// Copies the root ancestor's top-level attributes that `citygml_attributes` lacks into it.
    fn inherit_root_attributes(&self, citygml_attributes: &mut Attributes) {
        let Some(root) = self.root_ancestor_attributes(citygml_attributes) else {
            return;
        };
        let inherited = root
            .iter()
            .filter(|(key, _)| {
                !COMMON_ATTRIBUTE_KEYS.contains(&key.as_str())
                    && !citygml_attributes.contains_key(*key)
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect_vec();
        citygml_attributes.extend(inherited);
    }

    fn process_buffered_children(
        &mut self,
        ctx: &ExecutorContext,
        fw: &ProcessorChannelForwarder,
        parent_id: &str,
    ) -> Result<(), BoxedError> {
        if let Some(children) = self.children_buffer.remove(parent_id) {
            for child in children {
                let flattened_child = self.flatten_feature(child)?;
                fw.send(
                    ctx.new_with_feature_and_port(flattened_child.clone(), DEFAULT_PORT.clone()),
                );

                // Recursively process this child's buffered children
                if let Some(child_id) = flattened_child.feature_id() {
                    self.process_buffered_children(ctx, fw, &child_id)?;
                }
            }
        }
        Ok(())
    }

    /// Called when chunk_by_attribute's value changes: drops the ancestor-lookup
    /// caches accumulated for the chunk that just ended. Anything still in
    /// children_buffer at this point never found its parent within the chunk,
    /// so it's logged the same way finish() logs true end-of-run orphans.
    fn flush_chunk_state(&mut self, ending_chunk: &AttributeValue) {
        let orphan_count: usize = self.children_buffer.values().map(|v| v.len()).sum();
        if orphan_count > 0 {
            tracing::error!(
                "Found {orphan_count} orphaned features without parents in buffer at end of chunk {ending_chunk:?}",
            );
        }
        self.children_buffer.clear();
        self.gmlid_to_citygml_attributes.clear();
        self.gmlid_to_subfeature_inherited.clear();
        self.gmlid_to_risk_attr_keys.clear();
    }

    /// Schema feature of `feature_type_key` with output column keys.
    fn generate_schema_feature(&self, feature_type_key: &str) -> Feature {
        self.with_output_columns(self.schema_feature(feature_type_key))
    }

    /// Returns the schema feature `feature` with output column keys: with `spec_valid_keys`, the
    /// converted keys and the display names of the columns, and `feature` as it is otherwise.
    fn with_output_columns(&self, feature: Feature) -> Feature {
        match self.spec_valid_keys {
            true => self.with_display_names(Self::with_named_output_columns(feature)),
            false => feature,
        }
    }

    /// Returns the schema feature `feature` with each of its risk and generic attribute columns
    /// under a `{column}@{name}` key, which states the column's display name.
    fn with_display_names(&self, mut feature: Feature) -> Feature {
        let generic_names = self.common_attribute_processor.generic_column_names();
        let mut attributes = Attributes::new();
        for (key, value) in std::mem::take(feature.attributes_mut()) {
            let name = self
                .flattener
                .risk_column_names
                .get(key.as_ref())
                .or_else(|| generic_names.get(key.as_ref()));
            let key = match name {
                Some(name) => {
                    Attribute::new(reearth_flow_types::named_column_key(key.as_ref(), name))
                }
                None => key,
            };
            attributes.insert(key, value);
        }
        *feature.attributes_mut() = attributes;
        feature
    }

    /// Returns the schema feature `feature` with its column keys converted as `with_output_keys`
    /// does. A column whose key changes is under a `{column}@{name}` key, where `name` is the key
    /// it had, which is its display name.
    fn with_named_output_columns(mut feature: Feature) -> Feature {
        let mut attributes = Attributes::new();
        for (key, value) in std::mem::take(feature.attributes_mut()) {
            let key = match key.as_ref().contains(':') {
                true => Attribute::new(reearth_flow_types::named_column_key(
                    &key.as_ref().replace(':', "__"),
                    key.as_ref(),
                )),
                false => key,
            };
            attributes.insert(key, value);
        }
        *feature.attributes_mut() = attributes;
        feature
    }

    /// Returns `feature` with its column keys converted by `with_output_keys`.
    fn with_output_column_keys(mut feature: Feature) -> Feature {
        let attributes = std::mem::take(feature.attributes_mut());
        *feature.attributes_mut() = with_output_keys(attributes);
        feature
    }

    /// Schema feature of `feature_type_key` with the flattening-rule column names.
    fn schema_feature(&self, feature_type_key: &str) -> Feature {
        let mut attributes = Attributes::new();
        for (key, value) in BASE_SCHEMA_KEYS.clone().into_iter() {
            attributes.insert(Attribute::new(key), value);
        }
        let mut feature = Feature::new_with_attributes(attributes);

        // For LOD4 features, use ancestor's feature_type_key for schema lookup
        let schema_lookup_key = self
            .lod4_to_ancestor_type
            .get(feature_type_key)
            .map(|s| s.as_str())
            .unwrap_or(feature_type_key);

        let package = feature_type_key.split('/').next().unwrap_or_default();
        let package_schema = super::constants::PACKAGE_SCHEMAS
            .get(package)
            .filter(|_| super::constants::FLATTEN_ATTRIBUTES.contains_key(schema_lookup_key));
        if let Some(columns) = package_schema {
            self.add_package_columns(&mut feature, package, columns);
        } else {
            self.add_flattened_columns(&mut feature, feature_type_key, schema_lookup_key);
        }
        // Extract the feature_type without package prefix to match actual feature metadata
        // feature_type_key is "{package}/{feature_type}" e.g., "bldg/bldg:Building"
        // but actual features have metadata.feature_type = "bldg:Building"
        let schema_feature_type = feature_type_key
            .split('/')
            .nth(1)
            .unwrap_or(feature_type_key)
            .to_string();
        feature.metadata = Metadata {
            feature_id: None,
            feature_type: Some(schema_feature_type),
            lod: None,
        };
        feature
    }

    /// Adds the package's fixed column list, keeping only attributes used by some feature of the package
    /// when `filter_existing_flatten_attributes` is set.
    fn add_package_columns(
        &self,
        feature: &mut Feature,
        package: &str,
        columns: &[super::constants::SchemaColumn],
    ) {
        let used: HashSet<&String> = self
            .existing_flatten_attributes
            .iter()
            .filter(|(key, _)| key.split('/').next() == Some(package))
            .flat_map(|(_, names)| names)
            .collect();
        for column in columns {
            if self.filter_existing_flatten_attributes && !used.contains(&column.attribute) {
                continue;
            }
            if let Some(data_type) = schema_value(&column.data_type) {
                feature.insert(column.attribute.clone(), data_type);
            }
        }
    }

    /// Adds the per-type flattened attributes, then generic, risk and (for bldg) LOD and bounds columns.
    fn add_flattened_columns(
        &self,
        feature: &mut Feature,
        feature_type_key: &str,
        schema_lookup_key: &str,
    ) {
        // Add attributes specific to this feature type that were actually used
        if let Some(flatten_attributes) =
            super::constants::FLATTEN_ATTRIBUTES.get(schema_lookup_key)
        {
            let used_attributes = self.existing_flatten_attributes.get(feature_type_key);
            for attribute in flatten_attributes {
                if self.filter_existing_flatten_attributes
                    && !used_attributes
                        .map(|attrs| attrs.contains(&attribute.attribute))
                        .unwrap_or(false)
                {
                    continue;
                }
                let Some(data_type) = schema_value(&attribute.data_type) else {
                    continue;
                };
                feature.insert(attribute.attribute.clone(), data_type);
            }
        }
        let generic_schema = self.common_attribute_processor.get_generic_schema();
        feature.extend(generic_schema);

        // fld attributes use sorted order (by desc_code, admin_code, scale_code, order)
        if let Some(fld_definitions) = self.flattener.risk_to_attribute_definitions.get("fld") {
            let mut entries = self.flattener.fld_sort_entries.clone();
            super::flattener::sort_fld_entries(&mut entries);
            for entry in &entries {
                if let Some(value_type) = fld_definitions.get(&entry.attr_name) {
                    feature.insert(entry.attr_name.clone(), value_type.clone());
                }
            }
        }
        for typ in ["tnm", "htd", "ifld", "rfld", "lsld"] {
            if let Some(definition) = self.flattener.risk_to_attribute_definitions.get(typ) {
                feature.extend(
                    definition
                        .clone()
                        .into_iter()
                        .map(|(k, v)| (Attribute::new(k), v)),
                );
            }
        }
        if feature_type_key.starts_with("bldg/") {
            feature.extend(
                BLDG_SCHEMA_KEYS
                    .clone()
                    .into_iter()
                    .map(|(k, v)| (Attribute::new(k), v)),
            );
        }
    }

    /// Schema without the nested `attributes` column, reduced further by `FLAT_SCHEMA_ATTRIBUTES`.
    /// LOD4 sub-features are reduced by their top-level ancestor's entry.
    fn generate_flat_schema_feature(&self, feature_type_key: &str) -> Feature {
        let mut feature = self.schema_feature(feature_type_key);
        let attributes = feature.attributes_mut();
        attributes.shift_remove(&Attribute::new("attributes".to_string()));
        let flat_lookup_key = self
            .lod4_to_ancestor_type
            .get(feature_type_key)
            .map(|s| s.as_str())
            .unwrap_or(feature_type_key);
        if let Some(flat) = super::constants::FLAT_SCHEMA_ATTRIBUTES.get(flat_lookup_key) {
            let definitions = &self.flattener.risk_to_attribute_definitions;
            let kept_risk_keys: HashSet<&str> = flat
                .risk_attributes
                .iter()
                .filter_map(|(package, suffixes)| {
                    definitions.get(*package).map(|defs| (defs, *suffixes))
                })
                .flat_map(|(defs, suffixes)| {
                    defs.keys().map(String::as_str).filter(move |name| {
                        suffixes.is_empty() || suffixes.iter().any(|s| name.ends_with(s))
                    })
                })
                .collect();
            attributes.retain(|key, _| {
                let key = key.as_ref();
                flat.attributes.contains(&key) || kept_risk_keys.contains(key)
            });
        }
        self.with_output_columns(feature)
    }

    fn flatten_feature(&mut self, mut feature: Feature) -> Result<Feature, BoxedError> {
        let Some(AttributeValue::Map(citygml_attributes)) = feature.remove("cityGmlAttributes")
        else {
            return Err(PlateauProcessorError::AttributeFlattener(format!(
                "No cityGmlAttributes found with feature id = {:?}",
                feature.id
            ))
            .into());
        };

        // Filter out PLATEAU-specific skippable keys (sub-features, geometry boundaries)
        let mut citygml_attributes = filter_skippable_keys(citygml_attributes);

        // Extract bldg:address from core:Address nested structure and remove core:Address
        // This mirrors FME's behavior where bldg:address is extracted but core:Address is not included
        if !citygml_attributes.contains_key("bldg:address") {
            if let Some(address) = super::flattener::Flattener::extract_address(&citygml_attributes)
            {
                citygml_attributes.insert(Attribute::new("bldg:address"), address);
            }
        }
        citygml_attributes.shift_remove("core:Address");

        if feature
            .get("featureType")
            .and_then(|v| v.as_string())
            .is_some_and(|feature_type| PART_FEATURE_TYPES.contains(&feature_type.as_str()))
        {
            self.inherit_root_attributes(&mut citygml_attributes);
        }

        // Build lookup key from package and attribute feature type
        // for example dmGeometricAttribute should find attributes from their parent feature type
        let lookup_key = feature
            .get("featureType")
            .and_then(|v| v.as_string())
            .and_then(|feature_type| {
                if let Some(AttributeValue::String(package)) = feature.get("package") {
                    Some(format!("{package}/{feature_type}"))
                } else {
                    None
                }
            })
            .ok_or_else(|| {
                PlateauProcessorError::AttributeFlattener(
                    "Cannot build lookup key for flatten attributes".to_string(),
                )
            })?;

        // Track encountered feature type
        self.encountered_feature_types.insert(lookup_key.clone());

        // Process risk attributes before consuming citygml_attributes
        let risk_keys = self.process_and_add_risk_attributes(&mut feature, &citygml_attributes);
        if let Some(feature_id) = feature.feature_id() {
            self.gmlid_to_risk_attr_keys.insert(feature_id, risk_keys);
        }

        // Process inner attributes
        self.process_inner_attributes(&mut feature, citygml_attributes, &lookup_key);

        let keys = feature.attributes.keys().cloned().collect_vec();
        let attributes = feature.attributes_mut();
        for key in keys.iter() {
            if (key.to_string().starts_with("uro:") || key.to_string().starts_with("bldg:"))
                && key.to_string().ends_with("_type")
            {
                attributes.swap_remove(key);
            }
            if ["gen:genericAttribute", "uro:buildingDisasterRiskAttribute"]
                .contains(&key.to_string().as_str())
            {
                attributes.swap_remove(key);
            }
        }

        // Collect all attribute keys that ended up on the feature for schema generation
        // This is done in one place after all processing (flattening, inheritance, etc.) is complete
        let attribute_keys: HashSet<String> =
            feature.attributes.keys().map(|k| k.to_string()).collect();
        self.existing_flatten_attributes
            .entry(lookup_key)
            .or_default()
            .extend(attribute_keys);

        Ok(match self.spec_valid_keys {
            true => Self::with_output_column_keys(feature),
            false => feature,
        })
    }

    /// Determines whether generic attributes should be flattened for the given package and feature type.
    ///
    /// The flattening rules are defined in the following spreadsheet:
    /// https://docs.google.com/spreadsheets/d/1c_sn2GkUR7f5zfXGxQdx9g22UlIGdyWP/edit?gid=1962278825
    ///
    /// However, looking at the FME workflow implementation, it appears that the bldg package
    /// always flattens gen:genericAttribute, so the actual implementation does not necessarily
    /// follow the definition strictly.
    ///
    /// For now, the bldg and gen packages always flattens generic attributes.
    /// Support for other packages needs to be added later.
    fn should_flatten_generic_attributes(&self, feature: &Feature) -> bool {
        let package = feature
            .get("package")
            .and_then(|v| v.as_string())
            .unwrap_or("".to_string());
        if package == "bldg" || package == "gen" {
            return true;
        }
        false
    }
}

impl Processor for AttributeFlattener {
    fn process(
        &mut self,
        ctx: ExecutorContext,
        fw: &ProcessorChannelForwarder,
    ) -> Result<(), BoxedError> {
        if let Some(chunk_attr) = self.chunk_by_attribute.clone() {
            let Some(chunk) = ctx.feature.get(chunk_attr.as_str()) else {
                return Err(PlateauProcessorError::AttributeFlattener(format!(
                    "chunkByAttribute {chunk_attr:?} is set but feature is missing that attribute"
                ))
                .into());
            };
            if self.current_chunk.as_ref() != Some(chunk) {
                if let Some(prev) = self.current_chunk.take() {
                    self.flush_chunk_state(&prev);
                }
                self.current_chunk = Some(chunk.clone());
            }
        }

        let feature = ctx.feature.clone();

        // Get cityGmlAttributes to check for parent
        let Some(AttributeValue::Map(citygml_attributes)) = feature.get("cityGmlAttributes") else {
            return Err(PlateauProcessorError::AttributeFlattener(format!(
                "No cityGmlAttributes found with feature id = {:?}",
                feature.id
            ))
            .into());
        };

        // Check if this feature has a parent and if the parent exists in cache
        let parent_id = Self::get_parent_id(citygml_attributes);
        let parent_ready = parent_id
            .as_ref()
            .map(|id| self.gmlid_to_citygml_attributes.contains_key(id))
            .unwrap_or(true); // No parent means it's a root feature

        if !parent_ready {
            // Buffer this child feature until its parent is processed
            if let Some(parent_id) = parent_id {
                self.children_buffer
                    .entry(parent_id)
                    .or_default()
                    .push(feature);
            }
            return Ok(());
        }

        // Process this feature immediately
        let flattened_feature = self.flatten_feature(feature)?;
        fw.send(ctx.new_with_feature_and_port(flattened_feature.clone(), DEFAULT_PORT.clone()));

        // Check if this feature has any buffered children and process them recursively
        if let Some(feature_id) = flattened_feature.feature_id() {
            self.process_buffered_children(&ctx, fw, &feature_id)?;
        }

        Ok(())
    }

    fn finish(
        &mut self,
        ctx: NodeContext,
        fw: &ProcessorChannelForwarder,
    ) -> Result<(), BoxedError> {
        // Warn about any remaining buffered children (orphans without parents)
        if !self.children_buffer.is_empty() {
            tracing::error!(
                "Found {} orphaned features without parents in buffer",
                self.children_buffer
                    .values()
                    .map(|v| v.len())
                    .sum::<usize>()
            );
        }

        // Generate a schema feature for each encountered feature type
        for feature_type_key in &self.encountered_feature_types {
            let feature = self.generate_schema_feature(feature_type_key);
            fw.send(ExecutorContext::new_with_node_context_feature_and_port(
                &ctx,
                feature,
                SCHEMA_PORT.clone(),
            ));
            let flat_feature = self.generate_flat_schema_feature(feature_type_key);
            fw.send(ExecutorContext::new_with_node_context_feature_and_port(
                &ctx,
                flat_feature,
                FLAT_SCHEMA_PORT.clone(),
            ));
        }
        Ok(())
    }

    fn name(&self) -> &str {
        "AttributeFlattener"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper to create a citygml_attributes map from JSON
    fn citygml_attrs_from_json(json: &str) -> Attributes {
        let value: serde_json::Value = serde_json::from_str(json).unwrap();
        match AttributeValue::from(value) {
            AttributeValue::Map(map) => map,
            _ => panic!("Expected map"),
        }
    }

    /// Helper to create a Feature with required attributes for flatten_feature
    fn create_test_feature(
        gml_id: &str,
        feature_type: &str,
        package: &str,
        citygml_attributes: Attributes,
        path: &str,
    ) -> Feature {
        let mut feature = Feature::new_with_attributes(Attributes::new());
        feature.id = uuid::Uuid::new_v4();
        feature.insert("gmlId", AttributeValue::String(gml_id.to_string()));
        feature.insert(
            "featureType",
            AttributeValue::String(feature_type.to_string()),
        );
        feature.insert("package", AttributeValue::String(package.to_string()));
        feature.insert("path", AttributeValue::String(path.to_string()));
        feature.insert("cityGmlAttributes", AttributeValue::Map(citygml_attributes));
        feature.metadata.feature_type = Some(feature_type.to_string());
        feature
    }

    /// Test that _lod is number type
    #[test]
    fn test_lod_is_number_in_schema() {
        let citygml_attrs = citygml_attrs_from_json(r#"{}"#);

        let feature = create_test_feature(
            "bldg_test-006",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "51393186_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let _ = flattener.flatten_feature(feature).unwrap();

        // Generate schema feature
        let schema_feature = flattener.generate_schema_feature("bldg/bldg:Building");
        let lod_schema = schema_feature.get("_lod").unwrap();

        // Schema should indicate number type (default_number returns Number(0))
        match lod_schema {
            AttributeValue::Number(n) => {
                assert!(n.is_i64(), "_lod schema should be integer type");
            }
            _ => panic!("_lod schema should be Number, got {:?}", lod_schema),
        }
    }

    /// Test that the bldg schema ends with the _lod and bounds columns, after flattened and risk attributes
    #[test]
    fn test_lod_columns_last_in_schema() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "bldg:class": "普通建物",
            "uro:RiverFloodingRiskAttribute": [{
                "uro:description": "重信川水系重信川",
                "uro:description_code": "1",
                "uro:adminType": "国",
                "uro:adminType_code": "1",
                "uro:scale": "L1（計画規模）",
                "uro:scale_code": "1",
                "uro:rank": "0.5m未満",
                "uro:rank_code": "1",
                "uro:depth": 0.3
            }]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-013",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "51393186_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let _ = flattener.flatten_feature(feature).unwrap();

        let schema_feature = flattener.generate_schema_feature("bldg/bldg:Building");
        let keys = schema_keys(&schema_feature);
        let bldg_keys: Vec<String> = BLDG_SCHEMA_KEYS.iter().map(|(k, _)| k.clone()).collect();
        assert_eq!(keys[keys.len() - bldg_keys.len()..], bldg_keys[..]);
        assert!(keys.iter().any(|k| k == "fld_1_1_1_depth"), "{keys:?}");
    }

    /// Test that every tran feature type gets the package's fixed column list after the base columns,
    /// leaving the display name keys aside
    #[test]
    fn test_tran_types_share_package_schema() {
        let flattener = AttributeFlattener::with_spec_valid_keys(true);
        let keys_of = |key: &str| -> Vec<String> {
            flattener
                .generate_schema_feature(key)
                .attributes
                .keys()
                .map(|k| {
                    reearth_flow_types::split_named_column_key(k.as_ref())
                        .0
                        .to_string()
                })
                .collect()
        };
        let traffic = keys_of("tran/tran:TrafficArea");
        let auxiliary = keys_of("tran/tran:AuxiliaryTrafficArea");
        assert_eq!(traffic, auxiliary);

        let mut expected: Vec<String> = BASE_SCHEMA_KEYS.iter().map(|(k, _)| k.clone()).collect();
        expected.extend(
            super::super::constants::PACKAGE_SCHEMAS["tran"]
                .iter()
                .map(|c| c.attribute.replace(':', "__")),
        );
        assert_eq!(traffic, expected);
        assert_eq!(traffic[BASE_SCHEMA_KEYS.len()], "gml__name");
        let lanes = traffic.iter().position(|k| k == "uro__numberOfLanes");
        let material = traffic.iter().position(|k| k == "tran__surfaceMaterial");
        assert!(lanes < material);
    }

    /// Test that each tran-family per-type flatten list is its package list restricted to that type, so
    /// writers with one layer per feature type keep the per-type order
    #[test]
    fn test_package_schemas_restrict_to_per_type_lists() {
        for (package, columns) in super::super::constants::PACKAGE_SCHEMAS.iter() {
            let prefix = format!("{package}/");
            for (key, flatten) in super::super::constants::FLATTEN_ATTRIBUTES.iter() {
                if !key.starts_with(&prefix) {
                    continue;
                }
                let per_type: Vec<&str> = flatten.iter().map(|a| a.attribute.as_str()).collect();
                let restricted: Vec<&str> = columns
                    .iter()
                    .map(|c| c.attribute.as_str())
                    .filter(|a| per_type.contains(a))
                    .collect();
                assert_eq!(per_type, restricted, "{key}");
            }
        }
    }

    /// Test that bldg:measuredHeight is converted to float (measure type)
    #[test]
    fn test_measured_height_is_float() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "bldg:measuredHeight": 7.883,
            "bldg:measuredHeight_uom": "m"
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-001",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "51393186_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        // Check that bldg:measuredHeight is a float
        let measured_height = result.get("bldg__measuredHeight").unwrap();
        match measured_height {
            AttributeValue::Number(n) => {
                assert!(n.is_f64(), "bldg:measuredHeight should be float");
                assert!((n.as_f64().unwrap() - 7.883).abs() < 0.0001);
            }
            _ => panic!(
                "bldg:measuredHeight should be Number, got {:?}",
                measured_height
            ),
        }
    }

    /// Test that uro:surveyYear (GYear field) is converted from string to integer
    #[test]
    fn test_survey_year_converted_to_integer() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
                "uro:BuildingDetailAttribute": [{
                    "uro:surveyYear": "2022"
                }]
            }"#,
        );

        let feature = create_test_feature(
            "bldg_test-003",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "51393186_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        // Check flattened attribute
        let survey_year = result.get("uro__BuildingDetailAttribute_uro__surveyYear");
        match survey_year {
            Some(AttributeValue::Number(n)) => {
                assert!(n.is_i64(), "uro:surveyYear should be integer");
                assert_eq!(n.as_i64().unwrap(), 2022);
            }
            _ => panic!(
                "uro:BuildingDetailAttribute_uro:surveyYear should be Number, got {:?}",
                survey_year
            ),
        }

        // Also check it's converted in the attributes JSON
        let attributes_json = result.get("attributes");
        match attributes_json {
            Some(AttributeValue::String(json_str)) => {
                let parsed: serde_json::Value = serde_json::from_str(json_str).unwrap();
                let survey_year_in_json =
                    &parsed["uro:BuildingDetailAttribute"][0]["uro:surveyYear"];
                assert!(
                    survey_year_in_json.is_i64(),
                    "uro:surveyYear in attributes JSON should be integer, got {:?}",
                    survey_year_in_json
                );
                assert_eq!(survey_year_in_json.as_i64().unwrap(), 2022);
            }
            _ => panic!("attributes should be String, got {:?}", attributes_json),
        }
    }

    /// Test that generic attributes become `gen_{i}` columns numbered by first appearance
    #[test]
    fn test_generic_attributes_flattened() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "gen:genericAttribute": [
                {
                    "type": "string",
                    "name": "延べ面積換算係数",
                    "value": "0.65"
                },
                {
                    "type": "string",
                    "name": "大字・町コード",
                    "value": "2"
                }
            ]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-007",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "51393186_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        let string = |s: &str| Some(AttributeValue::String(s.to_string()));
        assert_eq!(result.get("gen_1").cloned(), string("0.65"));
        assert_eq!(result.get("gen_2").cloned(), string("2"));
        assert!(result.get("延べ面積換算係数").is_none());

        let schema = flattener.generate_schema_feature("bldg/bldg:Building");
        assert_eq!(
            schema_name(&schema, "gen_1"),
            Some("延べ面積換算係数".to_string())
        );
        assert_eq!(
            schema_name(&schema, "gen_2"),
            Some("大字・町コード".to_string())
        );
    }

    /// Test that a name keeps its column number across features, measures get a unit column, attribute
    /// set members are flattened, and a name seen with different types gets a string column
    #[test]
    fn test_generic_attribute_groups_across_features() {
        let first = citygml_attrs_from_json(
            r#"{
            "gen:genericAttribute": [
                {"type": "measure", "name": "建物高さ", "value": 12.5, "uom": "m"},
                {"type": "int", "name": "更新年", "value": 2020}
            ]
        }"#,
        );
        let second = citygml_attrs_from_json(
            r#"{
            "gen:genericAttribute": [
                {"type": "string", "name": "更新年", "value": "不明"},
                {"type": "attributeSet", "name": "商業施設", "value": [
                    {"type": "string", "name": "NAME", "value": "店"}
                ]}
            ]
        }"#,
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let _ = flattener
            .flatten_feature(create_test_feature(
                "bldg_a",
                "bldg:Building",
                "bldg",
                first,
                "m.gml",
            ))
            .unwrap();
        let result = flattener
            .flatten_feature(create_test_feature(
                "bldg_b",
                "bldg:Building",
                "bldg",
                second,
                "m.gml",
            ))
            .unwrap();

        let string = |s: &str| Some(AttributeValue::String(s.to_string()));
        assert_eq!(result.get("gen_2").cloned(), string("不明"));
        assert_eq!(result.get("gen_3").cloned(), string("店"));

        let schema = flattener.generate_schema_feature("bldg/bldg:Building");
        let gen_keys: Vec<String> = schema_keys(&schema)
            .into_iter()
            .filter(|k| k.starts_with("gen_"))
            .collect();
        assert_eq!(gen_keys, ["gen_1", "gen_1_uom", "gen_2", "gen_3"]);
        assert!(matches!(
            schema_value(&schema, "gen_1"),
            Some(AttributeValue::Number(_))
        ));
        assert!(matches!(
            schema_value(&schema, "gen_2"),
            Some(AttributeValue::String(_))
        ));
        assert_eq!(schema_name(&schema, "gen_1"), Some("建物高さ".to_string()));
        assert_eq!(
            schema_name(&schema, "gen_1_uom"),
            Some("建物高さ_uom".to_string())
        );
        assert_eq!(
            schema_name(&schema, "gen_3"),
            Some("商業施設_NAME".to_string())
        );
    }

    /// Test that bldg:address is extracted from nested core:Address structure
    #[test]
    fn test_address_extracted_from_nested_structure() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "core:Address": [{
                "xAL:AddressDetails": [{
                    "xAL:Country": [{
                        "xAL:Locality": [{
                            "xAL:LocalityName": "東京都新島村式根島"
                        }]
                    }]
                }]
            }]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-008",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "51393186_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        // Check top-level flattened attribute
        let address = result.get("bldg__address");
        match address {
            Some(AttributeValue::String(s)) => {
                assert_eq!(s, "東京都新島村式根島");
            }
            _ => panic!("bldg:address should be String, got {:?}", address),
        }

        // Check attributes JSON also contains bldg:address
        let attributes_json = result.get("attributes");
        match attributes_json {
            Some(AttributeValue::String(json_str)) => {
                let parsed: serde_json::Value = serde_json::from_str(json_str).unwrap();
                let address_in_json = &parsed["bldg:address"];
                assert!(
                    address_in_json.is_string(),
                    "bldg:address in attributes JSON should be string, got {:?}",
                    address_in_json
                );
                assert_eq!(
                    address_in_json.as_str().unwrap(),
                    "東京都新島村式根島",
                    "bldg:address in attributes should match"
                );
            }
            _ => panic!("attributes should be String, got {:?}", attributes_json),
        }
    }

    /// Test that bldg:address is concatenated when multiple xAL:LocalityName elements exist
    /// (e.g. Fukushima data with Type="prefecture" and Type="city")
    #[test]
    fn test_address_concatenated_from_multiple_locality_names() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "core:Address": [{
                "xAL:AddressDetails": [{
                    "xAL:Country": [{
                        "xAL:Locality": [{
                            "xAL:LocalityName": ["福島県", "福島市"]
                        }]
                    }]
                }]
            }]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-011",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "56403376_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        let address = result.get("bldg__address");
        match address {
            Some(AttributeValue::String(s)) => {
                assert_eq!(s, "福島県福島市");
            }
            _ => panic!("bldg:address should be String, got {:?}", address),
        }
    }

    /// Test that the district (xAL:DependentLocality Type="district") is appended after the
    /// locality names
    #[test]
    fn test_address_includes_district() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "core:Address": [{
                "xAL:AddressDetails": [{
                    "xAL:Country": [{
                        "xAL:Locality": [{
                            "xAL:LocalityName": ["福島県", "福島市"],
                            "xAL:DependentLocality": [{
                                "locality_type": "district",
                                "xAL:DependentLocalityName": "下野寺字薬師堂"
                            }]
                        }]
                    }]
                }]
            }]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-012",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "56405303_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        assert_eq!(
            result.get("bldg__address"),
            Some(&AttributeValue::String(
                "福島県福島市下野寺字薬師堂".to_string()
            ))
        );
    }

    /// Test that xAL:DependentLocalityNumber follows the district name (official PLATEAU example)
    #[test]
    fn test_address_includes_dependent_locality_number() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "core:Address": [{
                "xAL:AddressDetails": [{
                    "xAL:Country": [{
                        "xAL:Locality": [{
                            "xAL:LocalityName": ["東京都", "○○区"],
                            "xAL:DependentLocality": [{
                                "locality_type": "district",
                                "xAL:DependentLocalityName": "××",
                                "xAL:DependentLocalityNumber": "2-2-3"
                            }]
                        }]
                    }]
                }]
            }]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-014",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "56405303_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        assert_eq!(
            result.get("bldg__address"),
            Some(&AttributeValue::String("東京都○○区××2-2-3".to_string()))
        );
    }

    /// Test that only the first Type="district" DependentLocality is used and other types are
    /// ignored
    #[test]
    fn test_address_uses_only_first_district() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "core:Address": [{
                "xAL:AddressDetails": [{
                    "xAL:Country": [{
                        "xAL:Locality": [{
                            "xAL:LocalityName": ["福島県", "福島市"],
                            "xAL:DependentLocality": [
                                {
                                    "locality_type": "other",
                                    "xAL:DependentLocalityName": "その他"
                                },
                                {
                                    "locality_type": "district",
                                    "xAL:DependentLocalityName": "下野寺字薬師堂"
                                },
                                {
                                    "locality_type": "district",
                                    "xAL:DependentLocalityName": "二番目"
                                }
                            ]
                        }]
                    }]
                }]
            }]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-013",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "56405303_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        assert_eq!(
            result.get("bldg__address"),
            Some(&AttributeValue::String(
                "福島県福島市下野寺字薬師堂".to_string()
            ))
        );
    }

    /// Test that meshcode is extracted from path
    #[test]
    fn test_meshcode_extracted_from_path() {
        let citygml_attrs = citygml_attrs_from_json(r#"{}"#);

        let feature = create_test_feature(
            "bldg_test-009",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "/path/to/51393186_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        // Check in attributes JSON
        let attributes_json = result.get("attributes");
        match attributes_json {
            Some(AttributeValue::String(json_str)) => {
                let parsed: serde_json::Value = serde_json::from_str(json_str).unwrap();
                let meshcode = &parsed["meshcode"];
                assert_eq!(meshcode.as_str().unwrap(), "51393186");
            }
            _ => panic!("attributes should be String, got {:?}", attributes_json),
        }
    }

    /// Test comprehensive building attributes matching expected output format
    #[test]
    fn test_comprehensive_building_attributes() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "core:creationDate": "2025-03-14",
            "bldg:class": "普通建物",
            "bldg:class_code": "3001",
            "bldg:usage": "供給処理施設",
            "bldg:usage_code": "452",
            "bldg:measuredHeight": 7.883,
            "bldg:measuredHeight_uom": "m",
            "bldg:storeysAboveGround": 2,
            "bldg:storeysBelowGround": 0,
            "uro:BuildingIDAttribute": [{
                "uro:buildingID": "13363-bldg-5013",
                "uro:prefecture": "東京都",
                "uro:prefecture_code": "13",
                "uro:city": "東京都新島村",
                "uro:city_code": "13363"
            }],
            "uro:BuildingDetailAttribute": [{
                "uro:buildingRoofEdgeArea": 336.3913,
                "uro:buildingRoofEdgeArea_uom": "m2",
                "uro:fireproofStructureType": "耐火",
                "uro:fireproofStructureType_code": "1001",
                "uro:urbanPlanType": "都市計画区域",
                "uro:urbanPlanType_code": "21",
                "uro:landUseType": "公益施設用地（官公庁施設、文教厚生施設、供給処理施設）",
                "uro:landUseType_code": "214",
                "uro:surveyYear": "2022"
            }],
            "uro:DataQualityAttribute": [{
                "uro:geometrySrcDescLod1": "公共測量成果又は基本測量成果",
                "uro:lod1HeightType": "点群から取得_中央値"
            }],
            "core:Address": [{
                "xAL:AddressDetails": [{
                    "xAL:Country": [{
                        "xAL:Locality": [{
                            "xAL:LocalityName": "東京都新島村式根島"
                        }]
                    }]
                }]
            }],
            "gen:genericAttribute": [
                {"type": "string", "name": "延べ面積換算係数", "value": "0.65"},
                {"type": "string", "name": "大字・町コード", "value": "2"}
            ]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_0a8a9e20-38b5-481c-8153-d08622007198",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "51393186_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        // Verify date types - core:creationDate is parsed as String
        let creation_date = result.get("core__creationDate");
        match creation_date {
            Some(AttributeValue::String(dt)) => {
                assert_eq!(
                    dt, "2025-03-14",
                    "core:creationDate should be 2025-03-14, got {dt}",
                );
            }
            _ => panic!(
                "core:creationDate should be DateTime, got {:?}",
                creation_date
            ),
        }
        assert_eq!(
            result.get("bldg__class"),
            Some(&AttributeValue::String("普通建物".to_string()))
        );
        assert_eq!(
            result.get("bldg__usage"),
            Some(&AttributeValue::String("供給処理施設".to_string()))
        );
        assert_eq!(
            result.get("bldg__address"),
            Some(&AttributeValue::String("東京都新島村式根島".to_string()))
        );

        // Verify integer types
        let storeys_above = result.get("bldg__storeysAboveGround");
        match storeys_above {
            Some(AttributeValue::Number(n)) => {
                assert!(n.is_i64());
                assert_eq!(n.as_i64().unwrap(), 2);
            }
            _ => panic!(
                "bldg:storeysAboveGround should be Number, got {:?}",
                storeys_above
            ),
        }

        let storeys_below = result.get("bldg__storeysBelowGround");
        match storeys_below {
            Some(AttributeValue::Number(n)) => {
                assert!(n.is_i64());
                assert_eq!(n.as_i64().unwrap(), 0);
            }
            _ => panic!(
                "bldg:storeysBelowGround should be Number, got {:?}",
                storeys_below
            ),
        }

        // Verify float types (measure)
        let measured_height = result.get("bldg__measuredHeight");
        match measured_height {
            Some(AttributeValue::Number(n)) => {
                assert!(n.is_f64(), "bldg:measuredHeight should be float");
                assert!((n.as_f64().unwrap() - 7.883).abs() < 0.0001);
            }
            _ => panic!(
                "bldg:measuredHeight should be Number, got {:?}",
                measured_height
            ),
        }

        // Verify nested attributes are flattened
        assert_eq!(
            result.get("uro__BuildingIDAttribute_uro__buildingID"),
            Some(&AttributeValue::String("13363-bldg-5013".to_string()))
        );
        assert_eq!(
            result.get("uro__BuildingIDAttribute_uro__prefecture"),
            Some(&AttributeValue::String("東京都".to_string()))
        );
        assert_eq!(
            result.get("uro__BuildingIDAttribute_uro__city"),
            Some(&AttributeValue::String("東京都新島村".to_string()))
        );

        // Verify surveyYear is integer
        let survey_year = result.get("uro__BuildingDetailAttribute_uro__surveyYear");
        match survey_year {
            Some(AttributeValue::Number(n)) => {
                assert!(n.is_i64(), "surveyYear should be integer");
                assert_eq!(n.as_i64().unwrap(), 2022);
            }
            _ => panic!(
                "uro:BuildingDetailAttribute_uro:surveyYear should be Number, got {:?}",
                survey_year
            ),
        }

        // Verify buildingRoofEdgeArea is float
        let roof_area = result.get("uro__BuildingDetailAttribute_uro__buildingRoofEdgeArea");
        match roof_area {
            Some(AttributeValue::Number(n)) => {
                assert!(n.is_f64(), "buildingRoofEdgeArea should be float");
                assert!((n.as_f64().unwrap() - 336.3913).abs() < 0.0001);
            }
            _ => panic!(
                "uro:BuildingDetailAttribute_uro:buildingRoofEdgeArea should be Number, got {:?}",
                roof_area
            ),
        }

        // Verify DataQualityAttribute fields
        assert_eq!(
            result.get("uro__geometrySrcDescLod1"),
            Some(&AttributeValue::String(
                "公共測量成果又は基本測量成果".to_string()
            ))
        );
        assert_eq!(
            result.get("uro__lod1HeightType"),
            Some(&AttributeValue::String("点群から取得_中央値".to_string()))
        );

        // Verify generic attributes
        assert_eq!(
            result.get("gen_1"),
            Some(&AttributeValue::String("0.65".to_string()))
        );
        assert_eq!(
            result.get("gen_2"),
            Some(&AttributeValue::String("2".to_string()))
        );
    }

    /// Flattens a Building and one child of `child_type`, returning the flattened child.
    fn flatten_building_and_child(child_type: &str, child_attrs: &str) -> Feature {
        let path = "53392547_bldg_6697_op.gml";
        let mut building = create_test_feature(
            "bldg_parent",
            "bldg:Building",
            "bldg",
            citygml_attrs_from_json(
                r#"{
                "bldg:measuredHeight": 30.5,
                "uro:DataQualityAttribute": [{
                    "uro:lodType": "2.2",
                    "uro:lod1HeightType": "点群から取得_中央値"
                }]
            }"#,
            ),
            path,
        );
        building.metadata.feature_id = Some("bldg_parent".to_string());
        let mut child = create_test_feature(
            "bldg_parent",
            child_type,
            "bldg",
            citygml_attrs_from_json(child_attrs),
            path,
        );
        child.insert("gml_id", AttributeValue::String("bldg_child".to_string()));
        child.metadata.feature_id = Some("bldg_child".to_string());

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        flattener.flatten_feature(building).unwrap();
        flattener.flatten_feature(child).unwrap()
    }

    /// Flattens an LOD4 Building with `building_attrs` and one LOD4 Room under it, returning both.
    fn flatten_lod4_building_and_room(building_attrs: &str) -> (Feature, Feature) {
        let path = "53391368_bldg_6697_op.gml";
        let mut building = create_test_feature(
            "bldg_root",
            "bldg:Building",
            "bldg",
            citygml_attrs_from_json(building_attrs),
            path,
        );
        building.insert("lod", AttributeValue::String("4".to_string()));
        building.metadata.feature_id = Some("bldg_root".to_string());
        let mut room = create_test_feature(
            "bldg_root",
            "bldg:Room",
            "bldg",
            citygml_attrs_from_json(
                r#"{
                "parentId": "bldg_root",
                "parentType": "bldg:Building",
                "gml:name": "1F"
            }"#,
            ),
            path,
        );
        room.insert("lod", AttributeValue::String("4".to_string()));
        room.insert("gml_id", AttributeValue::String("room_1".to_string()));
        room.metadata.feature_id = Some("room_1".to_string());

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let building = flattener.flatten_feature(building).unwrap();
        let room = flattener.flatten_feature(room).unwrap();
        (building, room)
    }

    /// Test that an LOD4 bldg sub-feature takes only the root's major flattened columns
    #[test]
    fn test_lod4_bldg_subfeature_inherits_major_columns_only() {
        let (building, room) = flatten_lod4_building_and_room(
            r#"{
            "bldg:measuredHeight": 19.9,
            "uro:BuildingIDAttribute": [{"uro:buildingID": "14100-bldg-440865"}],
            "uro:DataQualityAttribute": [{
                "uro:lodType": "LOD4.1",
                "uro:lod1HeightType": "点群から取得_最高高さ"
            }]
        }"#,
        );

        assert!(building.get("uro__lodType").is_some());
        assert!(building.get("uro__lod1HeightType").is_some());
        match room.get("bldg__measuredHeight") {
            Some(AttributeValue::Number(n)) => assert_eq!(n.as_f64(), Some(19.9)),
            other => panic!("bldg:measuredHeight should be inherited, got {other:?}"),
        }
        assert_eq!(
            room.get("uro__BuildingIDAttribute_uro__buildingID"),
            Some(&AttributeValue::String("14100-bldg-440865".to_string()))
        );
        assert_eq!(room.get("uro__lodType"), None);
        assert_eq!(room.get("uro__lod1HeightType"), None);
    }

    /// Test that an LOD4 bldg sub-feature takes the root's risk attributes
    #[test]
    fn test_lod4_bldg_subfeature_inherits_risk_attributes() {
        let (building, room) = flatten_lod4_building_and_room(
            r#"{
            "uro:RiverFloodingRiskAttribute": [{
                "uro:description": "境川水系境川",
                "uro:description_code": "1",
                "uro:adminType": "都道府県",
                "uro:adminType_code": "2",
                "uro:scale": "L2（想定最大規模）",
                "uro:scale_code": "2",
                "uro:rank": "0.5m未満",
                "uro:rank_code": "1",
                "uro:depth": 0.3
            }]
        }"#,
        );

        let risk_keys: Vec<String> = building
            .attributes
            .keys()
            .map(|k| k.to_string())
            .filter(|k| k.starts_with("fld_"))
            .collect();
        assert!(!risk_keys.is_empty());
        for key in &risk_keys {
            assert_eq!(room.get(key.as_str()), building.get(key.as_str()), "{key}");
        }
    }

    /// Test that a BuildingPart takes the root Building's attributes it lacks
    #[test]
    fn test_part_inherits_missing_root_attributes() {
        let part = flatten_building_and_child(
            "bldg:BuildingPart",
            r#"{
            "parentId": "bldg_parent",
            "parentType": "bldg:Building",
            "bldg:measuredHeight": 12.0
        }"#,
        );

        assert_eq!(
            part.get("uro__lodType"),
            Some(&AttributeValue::String("2.2".to_string()))
        );
        assert_eq!(
            part.get("uro__lod1HeightType"),
            Some(&AttributeValue::String("点群から取得_中央値".to_string()))
        );
        match part.get("bldg__measuredHeight") {
            Some(AttributeValue::Number(n)) => assert_eq!(n.as_f64(), Some(12.0)),
            other => panic!("bldg:measuredHeight should be the part's own, got {other:?}"),
        }

        let Some(AttributeValue::String(json)) = part.get("attributes") else {
            panic!("attributes should be String");
        };
        let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(parsed["gml:id"], "bldg_child");
        assert_eq!(parsed["feature_type"], "bldg:BuildingPart");
        assert_eq!(parsed["uro:DataQualityAttribute"][0]["uro:lodType"], "2.2");
        assert_eq!(parsed["ancestors"][0]["gml:id"], "bldg_parent");
    }

    /// Test that a BuildingPart's own attribute is not merged with the root's same-named one
    #[test]
    fn test_part_keeps_own_attribute_whole() {
        let part = flatten_building_and_child(
            "bldg:BuildingPart",
            r#"{
            "parentId": "bldg_parent",
            "parentType": "bldg:Building",
            "uro:DataQualityAttribute": [{
                "uro:lod1HeightType": "航空写真図化_最高高さ"
            }]
        }"#,
        );

        assert_eq!(part.get("uro__lodType"), None);
        assert_eq!(
            part.get("uro__lod1HeightType"),
            Some(&AttributeValue::String("航空写真図化_最高高さ".to_string()))
        );
    }

    /// Test that a non-part child does not take the root Building's attributes
    #[test]
    fn test_non_part_child_does_not_inherit() {
        let installation = flatten_building_and_child(
            "bldg:BuildingInstallation",
            r#"{
            "parentId": "bldg_parent",
            "parentType": "bldg:Building"
        }"#,
        );

        let Some(AttributeValue::String(json)) = installation.get("attributes") else {
            panic!("attributes should be String");
        };
        let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
        assert!(parsed.get("uro:DataQualityAttribute").is_none());
        assert!(parsed.get("bldg:measuredHeight").is_none());
    }

    /// Test that sentinel values 9999 and -9999 are filtered out
    /// These values represent unknown/undefined data in PLATEAU and should not be set as attributes
    #[test]
    fn test_sentinel_values_filtered() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "uro:BuildingDetailAttribute": [{
                "uro:specifiedBuildingCoverageRate": -9999,
                "uro:specifiedFloorAreaRate": -9999,
                "uro:buildingStructureType": "鉄筋コンクリート造",
                "uro:buildingStructureType_code": "610",
                "uro:surveyYear": "2022"
            }]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-010",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "53404336_bldg_6697.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        // Verify that -9999 sentinel values are NOT present in the output
        assert_eq!(
            result.get("uro__BuildingDetailAttribute_uro__specifiedBuildingCoverageRate"),
            None,
            "Sentinel value -9999 for specifiedBuildingCoverageRate should be filtered out"
        );
        assert_eq!(
            result.get("uro__BuildingDetailAttribute_uro__specifiedFloorAreaRate"),
            None,
            "Sentinel value -9999 for specifiedFloorAreaRate should be filtered out"
        );

        // Verify that valid values are still present
        assert_eq!(
            result.get("uro__BuildingDetailAttribute_uro__buildingStructureType"),
            Some(&AttributeValue::String("鉄筋コンクリート造".to_string())),
            "Valid string attributes should still be present"
        );

        let survey_year = result.get("uro__BuildingDetailAttribute_uro__surveyYear");
        match survey_year {
            Some(AttributeValue::Number(n)) => {
                assert_eq!(n.as_i64().unwrap(), 2022);
            }
            _ => panic!(
                "Valid numeric attributes should still be present, got {:?}",
                survey_year
            ),
        }
    }

    /// Test that boundary surfaces carrying attributes are left out of the attributes JSON
    #[test]
    fn test_boundary_surfaces_skipped() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
            "bldg:class": "普通建物",
            "bldg:WallSurface": [{"gml:name": "桐生駅"}, {"gml:name": "桐生駅"}],
            "bldg:RoofSurface": [{"gml:name": "桐生駅"}],
            "bldg:GroundSurface": [{"gml:name": "桐生駅"}]
        }"#,
        );

        let feature = create_test_feature(
            "bldg_test-012",
            "bldg:Building",
            "bldg",
            citygml_attrs,
            "54391380_bldg_6697_op.gml",
        );

        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        let Some(AttributeValue::String(json_str)) = result.get("attributes") else {
            panic!("attributes should be String");
        };
        let parsed: serde_json::Value = serde_json::from_str(json_str).unwrap();
        assert_eq!(parsed["bldg:class"], "普通建物");
        for key in ["bldg:WallSurface", "bldg:RoofSurface", "bldg:GroundSurface"] {
            assert!(parsed.get(key).is_none(), "{key} should be skipped");
        }
    }

    /// Test attribute tracking is per feature type
    #[test]
    fn test_attribute_tracking_per_feature_type() {
        let building_attrs = citygml_attrs_from_json(r#"{"bldg:measuredHeight": 10.5}"#);
        let building = create_test_feature("b1", "bldg:Building", "bldg", building_attrs, "m.gml");
        let road_attrs = citygml_attrs_from_json(r#"{"tran:function": "道路"}"#);
        let road = create_test_feature("t1", "tran:Road", "tran", road_attrs, "m.gml");

        let mut flattener = AttributeFlattener {
            filter_existing_flatten_attributes: true,
            ..AttributeFlattener::with_spec_valid_keys(true)
        };
        let _ = flattener.flatten_feature(building).unwrap();
        let _ = flattener.flatten_feature(road).unwrap();

        let bldg_schema = flattener.generate_schema_feature("bldg/bldg:Building");
        let road_schema = flattener.generate_schema_feature("tran/tran:Road");

        assert!(schema_value(&bldg_schema, "bldg__measuredHeight").is_some());
        assert!(schema_value(&road_schema, "bldg__measuredHeight").is_none());
        assert!(schema_value(&road_schema, "tran__function").is_some());
        assert!(schema_value(&bldg_schema, "tran__function").is_none());
    }

    /// Test all attributes on processed feature are tracked
    #[test]
    fn test_all_final_attributes_tracked() {
        let attrs = citygml_attrs_from_json(r#"{"bldg:class": "普通建物", "bldg:usage": "住宅"}"#);
        let feature = create_test_feature("b1", "bldg:Building", "bldg", attrs, "m.gml");

        let mut flattener = AttributeFlattener {
            filter_existing_flatten_attributes: true,
            ..AttributeFlattener::with_spec_valid_keys(true)
        };
        let _ = flattener.flatten_feature(feature).unwrap();
        let schema = flattener.generate_schema_feature("bldg/bldg:Building");

        assert!(schema_value(&schema, "bldg__class").is_some());
        assert!(schema_value(&schema, "bldg__usage").is_some());
    }

    /// Column keys of the schema feature `feature`, without the display names they state.
    fn schema_keys(feature: &Feature) -> Vec<String> {
        feature
            .attributes
            .keys()
            .map(|k| {
                reearth_flow_types::split_named_column_key(k.as_ref())
                    .0
                    .to_string()
            })
            .collect()
    }

    /// Placeholder value of `column` in the schema feature `feature`.
    fn schema_value<'a>(feature: &'a Feature, column: &str) -> Option<&'a AttributeValue> {
        feature
            .attributes
            .iter()
            .find(|(k, _)| reearth_flow_types::split_named_column_key(k.as_ref()).0 == column)
            .map(|(_, v)| v)
    }

    /// Display name the schema feature `feature` states for `column`.
    fn schema_name(feature: &Feature, column: &str) -> Option<String> {
        feature.attributes.keys().find_map(|k| {
            let (key, name) = reearth_flow_types::split_named_column_key(k.as_ref());
            (key == column).then(|| name.map(str::to_string)).flatten()
        })
    }

    /// Test that the columns of a flood risk group keep their order when a feature has only some of
    /// them
    #[test]
    fn test_fld_columns_keep_their_order_with_a_partial_entry() {
        let entry = |columns: &str| {
            citygml_attrs_from_json(&format!(
                r#"{{
                "uro:RiverFloodingRiskAttribute": [{{
                    "uro:description": "鮫川水系鮫川",
                    "uro:description_code": "5",
                    "uro:adminType": "都道府県",
                    "uro:adminType_code": "2",
                    "uro:scale": "L2（想定最大規模）",
                    "uro:scale_code": "2",
                    {columns}
                }}]
            }}"#
            ))
        };
        let partial = entry(r#""uro:duration": 12.0"#);
        let full = entry(
            r#""uro:rank": "0.5m未満", "uro:rank_code": "1", "uro:depth": 0.4, "uro:duration": 6.0"#,
        );
        let expected = [
            "fld_5_2_2_rank",
            "fld_5_2_2_rank_code",
            "fld_5_2_2_depth",
            "fld_5_2_2_duration",
        ];

        for attrs in [[partial.clone(), full.clone()], [full, partial]] {
            let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
            for (i, attrs) in attrs.into_iter().enumerate() {
                let feature =
                    create_test_feature(&format!("b{i}"), "bldg:Building", "bldg", attrs, "m.gml");
                flattener.flatten_feature(feature).unwrap();
            }
            let schema = flattener.generate_schema_feature("bldg/bldg:Building");

            let fld: Vec<String> = schema_keys(&schema)
                .into_iter()
                .filter(|k| k.starts_with("fld_"))
                .collect();
            assert_eq!(fld, expected);
        }
    }

    /// Test that each risk entry becomes a column group keyed by its codes, with the display names
    /// on the schema feature
    #[test]
    fn test_risk_columns_keyed_by_codes() {
        let attrs = citygml_attrs_from_json(
            r#"{
            "uro:RiverFloodingRiskAttribute": [{
                "uro:description": "荒川水系神田川流域",
                "uro:description_code": "31",
                "uro:adminType": "都道府県",
                "uro:adminType_code": "2",
                "uro:scale": "L2（想定最大規模）",
                "uro:scale_code": "2",
                "uro:rankOrg": "0.5m未満",
                "uro:rankOrg_code": "1",
                "uro:depth": 0.402
            }],
            "uro:HighTideRiskAttribute": [{
                "uro:description": "東京都高潮浸水想定区域図",
                "uro:description_code": "2",
                "uro:rank": "0.5m以上3m未満",
                "uro:rank_code": "2",
                "uro:depth": 0.9
            }],
            "uro:LandSlideRiskAttribute": [{
                "uro:description": "土石流",
                "uro:description_code": "1",
                "uro:areaType": "警戒区域",
                "uro:areaType_code": "1"
            }]
        }"#,
        );
        let feature = create_test_feature("b1", "bldg:Building", "bldg", attrs, "m.gml");
        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        let string = |s: &str| Some(AttributeValue::String(s.to_string()));
        assert_eq!(result.get("fld_31_2_2_name"), None);
        assert_eq!(result.get("fld_31_2_2_rank").cloned(), string("0.5m未満"));
        assert_eq!(result.get("fld_31_2_2_rank_code").cloned(), string("1"));
        assert_eq!(result.get("fld_31_2_2_depth").cloned(), string("0.402"));
        assert_eq!(result.get("fld_31_2_2_duration"), None);
        assert_eq!(result.get("htd_2_rank_code").cloned(), string("2"));
        assert_eq!(
            result.get("lsld_1_area_type_code"),
            Some(&AttributeValue::Number(1.into()))
        );

        let schema = flattener.generate_schema_feature("bldg/bldg:Building");
        let keys = schema_keys(&schema);
        let fld: Vec<&String> = keys.iter().filter(|k| k.starts_with("fld_")).collect();
        assert_eq!(
            fld,
            [
                "fld_31_2_2_rank",
                "fld_31_2_2_rank_code",
                "fld_31_2_2_depth"
            ]
        );
        assert_eq!(
            schema_name(&schema, "fld_31_2_2_rank_code"),
            Some(
                "荒川水系神田川流域（都道府県管理区間）_L2（想定最大規模）_浸水ランクコード"
                    .to_string()
            )
        );
        assert_eq!(
            schema_name(&schema, "htd_2_depth"),
            Some("高潮浸水想定_東京都高潮浸水想定区域図_浸水深".to_string())
        );
        assert_eq!(
            schema_name(&schema, "lsld_1_area_type_code"),
            Some("土砂災害リスク_土石流_区域区分コード".to_string())
        );
    }

    /// Test that a risk entry whose codes cannot form a column key is dropped
    #[test]
    fn test_risk_entry_without_key_code_dropped() {
        let attrs = citygml_attrs_from_json(
            r#"{
            "uro:TsunamiRiskAttribute": [
                {"uro:description": "津波浸水想定図", "uro:rank": "0.5m未満"},
                {"uro:description": "3", "uro:rank": "0.5m未満"}
            ]
        }"#,
        );
        let feature = create_test_feature("b1", "bldg:Building", "bldg", attrs, "m.gml");
        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        let tnm: Vec<String> = result
            .attributes
            .keys()
            .map(|k| k.to_string())
            .filter(|k| k.starts_with("tnm_"))
            .collect();
        assert_eq!(tnm, ["tnm_3_rank"]);
    }

    /// Test that every column of the features and both schemas is a valid 3D Tiles property ID,
    /// while the nested `attributes` JSON keeps the CityGML keys. A display name key of a schema
    /// is under a `{column}@{name}` key, and a column whose CityGML key has a colon is named by
    /// that key
    #[test]
    fn test_output_keys_are_valid_property_ids() {
        let attrs = citygml_attrs_from_json(
            r#"{
            "bldg:class": "普通建物",
            "bldg:measuredHeight": 7.8,
            "uro:BuildingDetailAttribute": [{"uro:landUseType": "住宅用地"}],
            "uro:InlandFloodingRiskAttribute": [{
                "uro:description": "内水浸水想定区域図",
                "uro:description_code": "1",
                "uro:rank": "0.5m未満",
                "uro:rank_code": "1"
            }],
            "gen:genericAttribute": [{"type": "string", "name": "1/2500図郭", "value": "A"}]
        }"#,
        );
        let feature = create_test_feature("b1", "bldg:Building", "bldg", attrs, "m.gml");
        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let result = flattener.flatten_feature(feature).unwrap();

        let is_valid = |key: &str| {
            let mut chars = key.chars();
            chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        let flattened = [
            "bldg__class",
            "bldg__measuredHeight",
            "uro__BuildingDetailAttribute_uro__landUseType",
            "ifld_1_rank",
            "gen_1",
        ];
        for key in flattened {
            assert!(result.get(key).is_some(), "{key} should be set");
        }
        let schemas = [
            flattener.generate_schema_feature("bldg/bldg:Building"),
            flattener.generate_flat_schema_feature("bldg/bldg:Building"),
        ];
        for key in flattened
            .iter()
            .map(|k| k.to_string())
            .chain(schemas.iter().flat_map(schema_keys))
        {
            assert!(is_valid(&key), "{key} is not a valid property ID");
        }
        assert_eq!(
            schema_name(&schemas[0], "gen_1"),
            Some("1/2500図郭".to_string())
        );
        for schema in &schemas {
            assert_eq!(
                schema_name(schema, "bldg__class"),
                Some("bldg:class".to_string())
            );
            assert!(schema.get("bldg__class@bldg:class").is_some());
            assert_eq!(schema_name(schema, "gml_id"), None);
            assert!(schema.get("gml_id").is_some());
        }
        assert_eq!(
            schema_name(&schemas[0], "uro__BuildingDetailAttribute_uro__landUseType"),
            Some("uro:BuildingDetailAttribute_uro:landUseType".to_string())
        );
        assert!(result
            .attributes
            .keys()
            .all(|key| !key.as_ref().contains('@')));

        let Some(AttributeValue::String(json)) = result.get("attributes") else {
            panic!("attributes should be a JSON string");
        };
        let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(parsed["bldg:class"], "普通建物");
    }

    #[test]
    fn test_flat_schema_reduces_bldg_attributes() {
        let attrs = citygml_attrs_from_json(
            r#"{
            "bldg:usage": "住宅",
            "bldg:measuredHeight": 7.8,
            "uro:BuildingIDAttribute": [{"uro:buildingID": "13363-bldg-5013"}],
            "uro:BuildingDetailAttribute": [{"uro:landUseType": "住宅用地", "uro:surveyYear": "2022"}],
            "uro:RiverFloodingRiskAttribute": [{
                "uro:description": "荒川水系荒川",
                "uro:description_code": "1",
                "uro:adminType": "国",
                "uro:adminType_code": "1",
                "uro:scale": "L2（想定最大規模）",
                "uro:scale_code": "2",
                "uro:rank": "0.5m以上3m未満",
                "uro:rank_code": "2",
                "uro:depth": 1.2,
                "uro:duration": 3.0
            }],
            "uro:ReservoirFloodingRiskAttribute": [{
                "uro:description": "ため池",
                "uro:description_code": "1",
                "uro:rank": "0.5m未満"
            }],
            "uro:LandSlideRiskAttribute": [{
                "uro:description": "急傾斜地の崩落",
                "uro:description_code": "1",
                "uro:areaType": "警戒区域",
                "uro:areaType_code": "1"
            }],
            "gen:genericAttribute": [{"type": "string", "name": "大字・町コード", "value": "2"}]
        }"#,
        );
        let feature = create_test_feature("b1", "bldg:Building", "bldg", attrs, "m.gml");
        let mut flattener = AttributeFlattener {
            filter_existing_flatten_attributes: true,
            ..AttributeFlattener::with_spec_valid_keys(true)
        };
        let _ = flattener.flatten_feature(feature).unwrap();

        let full = schema_keys(&flattener.generate_schema_feature("bldg/bldg:Building"));
        let flat = schema_keys(&flattener.generate_flat_schema_feature("bldg/bldg:Building"));

        let expected_kept = [
            "gml_id",
            "_lod",
            "bldg__usage",
            "bldg__measuredHeight",
            "uro__BuildingDetailAttribute_uro__landUseType",
            "fld_1_1_2_rank",
            "fld_1_1_2_rank_code",
            "lsld_1_area_type",
            "lsld_1_area_type_code",
        ];
        for key in expected_kept {
            assert!(flat.iter().any(|k| k == key), "{key} should be kept");
        }
        let expected_dropped = [
            "attributes",
            "uro__BuildingIDAttribute_uro__buildingID",
            "uro__BuildingDetailAttribute_uro__surveyYear",
            "fld_1_1_2_depth",
            "fld_1_1_2_duration",
            "rfld_1_rank",
            "gen_1",
        ];
        for key in expected_dropped {
            assert!(
                full.iter().any(|k| k == key),
                "{key} should be in full schema"
            );
            assert!(!flat.iter().any(|k| k == key), "{key} should be dropped");
        }

        let full_order: Vec<&String> = full.iter().filter(|k| flat.contains(k)).collect();
        assert_eq!(full_order, flat.iter().collect::<Vec<_>>());
    }

    #[test]
    fn test_styling_code_columns() {
        let attrs = citygml_attrs_from_json(
            r#"{
            "bldg:usage": "住宅",
            "bldg:usage_code": "411",
            "uro:BuildingDetailAttribute": [{
                "uro:buildingStructureType": "鉄骨造",
                "uro:buildingStructureType_code": "604",
                "uro:fireproofStructureType": "耐火",
                "uro:fireproofStructureType_code": "1001"
            }]
        }"#,
        );
        let feature = create_test_feature("b1", "bldg:Building", "bldg", attrs, "m.gml");
        let mut flattener = AttributeFlattener {
            filter_existing_flatten_attributes: true,
            ..AttributeFlattener::with_spec_valid_keys(true)
        };
        let flattened = flattener.flatten_feature(feature).unwrap();

        let expected = [
            ("_bldg__usage_code", 411),
            (
                "_uro__BuildingDetailAttribute_uro__buildingStructureType_code",
                604,
            ),
            (
                "_uro__BuildingDetailAttribute_uro__fireproofStructureType_code",
                1001,
            ),
        ];
        let flat = flattener.generate_flat_schema_feature("bldg/bldg:Building");
        for (key, code) in expected {
            assert_eq!(
                flattened.get(key),
                Some(&AttributeValue::Number(code.into())),
                "{key}"
            );
            assert_eq!(
                schema_value(&flat, key),
                Some(&AttributeValue::default_number()),
                "{key} should be a numeric flat schema column"
            );
        }
    }

    #[test]
    fn test_flat_schema_reduces_lod4_subfeature_like_its_ancestor() {
        let attrs = citygml_attrs_from_json(
            r#"{
            "bldg:usage": "商業施設",
            "uro:BuildingIDAttribute": [{"uro:buildingID": "13106-bldg-28543"}]
        }"#,
        );
        let feature = create_test_feature("b1", "bldg:Building", "bldg", attrs, "m.gml");
        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let _ = flattener.flatten_feature(feature).unwrap();
        flattener.lod4_to_ancestor_type.insert(
            "bldg/bldg:Room".to_string(),
            "bldg/bldg:Building".to_string(),
        );

        let building = schema_keys(&flattener.generate_flat_schema_feature("bldg/bldg:Building"));
        let room = schema_keys(&flattener.generate_flat_schema_feature("bldg/bldg:Room"));
        assert_eq!(building, room);
        assert!(!room
            .iter()
            .any(|k| k == "uro__BuildingIDAttribute_uro__buildingID"));
    }

    #[test]
    fn test_flat_schema_drops_only_nested_attributes_for_other_types() {
        let attrs = citygml_attrs_from_json(r#"{"tran:function": "道路"}"#);
        let feature = create_test_feature("t1", "tran:Road", "tran", attrs, "m.gml");
        let mut flattener = AttributeFlattener::with_spec_valid_keys(true);
        let _ = flattener.flatten_feature(feature).unwrap();

        let mut full = schema_keys(&flattener.generate_schema_feature("tran/tran:Road"));
        let flat = schema_keys(&flattener.generate_flat_schema_feature("tran/tran:Road"));
        full.retain(|k| k != "attributes");
        assert_eq!(full, flat);
    }

    /// Excluded keys and their `_code`/`_uom` companions are dropped from the nested
    /// `attributes` at any depth, while flattened columns and key order are kept.
    #[test]
    fn test_exclude_nested_attributes() {
        let citygml_attrs = citygml_attrs_from_json(
            r#"{
                "core:creationDate": "2024-03-22",
                "luse:class": "田（水田）",
                "luse:class_code": "201",
                "uro:LandUseDetailAttribute": [{
                    "uro:orgLandUse": "田",
                    "uro:nominalArea": 6000.0,
                    "uro:nominalArea_uom": "m2",
                    "uro:areaInSquareMeter": 6271.48,
                    "uro:areaInSquareMeter_uom": "m2",
                    "uro:areaInHa": 0.62,
                    "uro:areaInHa_uom": "ha",
                    "uro:city": "熊本県玉名市"
                }]
            }"#,
        );
        let feature = create_test_feature(
            "luse_test-001",
            "luse:LandUse",
            "luse",
            citygml_attrs,
            "493033_luse_6697_op.gml",
        );

        let mut flattener = AttributeFlattener {
            nested_excluded_keys: [
                "gml:id",
                "uro:areaInSquareMeter",
                "uro:areaInHa",
                "uro:nominalArea",
            ]
            .iter()
            .flat_map(|key| [key.to_string(), format!("{key}_code"), format!("{key}_uom")])
            .collect(),
            ..AttributeFlattener::with_spec_valid_keys(true)
        };
        let result = flattener.flatten_feature(feature).unwrap();

        let Some(AttributeValue::String(json_str)) = result.get("attributes") else {
            panic!("attributes should be a JSON string");
        };
        let parsed: serde_json::Value = serde_json::from_str(json_str).unwrap();
        let top_keys: Vec<&str> = parsed
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert!(!top_keys.contains(&"gml:id"));
        assert!(top_keys.contains(&"luse:class_code"));
        let detail_keys: Vec<&str> = parsed["uro:LandUseDetailAttribute"][0]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(detail_keys, vec!["uro:orgLandUse", "uro:city"]);

        assert!(result
            .get("uro__LandUseDetailAttribute_uro__areaInSquareMeter")
            .is_some());
    }
}
