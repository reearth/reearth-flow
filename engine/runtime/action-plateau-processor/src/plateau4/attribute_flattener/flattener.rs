use std::collections::HashMap;

use indexmap::IndexMap;
use reearth_flow_types::{Attribute, AttributeValue, Attributes};

/// Sort key for river flooding risk schema columns, matching FME's fldAttrsSorter.
/// Sorted by (desc_code, admin_code, scale_code, order) where desc_code
/// is compared numerically when parseable as i64.
#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct FldSortEntry {
    /// `uro:description_code`: the river system identifier, e.g. "1" for "利根川水系利根川"
    pub desc_code: String,
    /// `uro:adminType_code`: the admin jurisdiction code, e.g. "1" for "国", "2" for "都道府県"
    pub admin_code: String,
    /// `uro:scale_code`: the flood scale code, e.g. "1" for "L1（計画規模）", "2" for "L2（想定最大規模）"
    pub scale_code: String,
    /// Position of the column among the columns its group can have: rank, rank_code, depth,
    /// duration. A column keeps its position when others of the group are absent.
    pub order: u8,
    /// Full column name, e.g. `fld_1_1_2_rank`
    pub attr_name: String,
}

impl FldSortEntry {
    fn sort_key(&self) -> impl Ord + '_ {
        let desc_num = self.desc_code.parse::<i64>().ok();
        (
            desc_num,
            &self.desc_code,
            &self.admin_code,
            &self.scale_code,
            self.order,
        )
    }
}

/// Sort fld entries by (desc_code numeric, desc_code string, admin_code, scale_code, order)
pub(super) fn sort_fld_entries(entries: &mut [FldSortEntry]) {
    entries.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
}

/// Push a string, or each string of an array, onto `out`.
fn push_strings(value: &AttributeValue, out: &mut Vec<String>) {
    match value {
        AttributeValue::String(s) => out.push(s.clone()),
        AttributeValue::Array(arr) => {
            for v in arr {
                if let AttributeValue::String(s) = v {
                    out.push(s.clone());
                }
            }
        }
        _ => {}
    }
}

/// Returns the code of the code-typed attribute `key` in `obj`: its `{key}_code` companion,
/// or the value itself when the codelist was not resolved.
fn code_of(obj: &Attributes, key: &str) -> Option<String> {
    obj.get(format!("{key}_code").as_str())
        .or_else(|| obj.get(key))
        .map(|v| v.to_string())
}

/// Whether `code` can be used as a part of a column key.
fn is_key_code(code: &str) -> bool {
    !code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Returns the codes as they are if all of them can be used in a column key, logging a warning
/// that names the dropped risk entry otherwise.
fn key_codes<const N: usize>(tag: &str, codes: [Option<String>; N]) -> Option<[String; N]> {
    if codes.iter().all(|c| c.as_deref().is_some_and(is_key_code)) {
        return Some(codes.map(Option::unwrap_or_default));
    }
    tracing::warn!("Dropping {tag} entry whose codes {codes:?} cannot form a column key");
    None
}

/// Display label of a risk column, by its key suffix.
fn risk_column_label(suffix: &str) -> &'static str {
    match suffix {
        "rank" => "浸水ランク",
        "rank_code" => "浸水ランクコード",
        "depth" => "浸水深",
        "duration" => "浸水継続時間",
        "area_type" => "区域区分",
        "area_type_code" => "区域区分コード",
        _ => unreachable!("unknown risk column suffix {suffix}"),
    }
}

/// One column of a risk group.
struct RiskColumn {
    /// Column key, e.g. "fld_1_1_2_rank"
    key: String,
    /// Position among the columns its group can have, whether or not the others are present
    position: u8,
    /// Display name, e.g. "利根川水系利根川（国管理区間）_L2（想定最大規模）_浸水ランク"
    name: String,
    /// Placeholder value carrying the schema type
    typ: AttributeValue,
    value: AttributeValue,
}

/// The columns of one risk group.
struct RiskGroup<'a> {
    /// Column key prefix, e.g. "fld_1_1_2"
    key: String,
    /// Display name prefix, e.g. "利根川水系利根川（国管理区間）_L2（想定最大規模）"
    name: String,
    /// (column suffix, schema type, value) of each column
    columns: Vec<(&'a str, AttributeValue, Option<AttributeValue>)>,
}

impl RiskGroup<'_> {
    /// Returns the present columns in order. A column is keyed by its display name unless
    /// `spec_valid_keys` is set.
    fn into_columns(self, spec_valid_keys: bool) -> Vec<RiskColumn> {
        let (key, name) = (self.key, self.name);
        self.columns
            .into_iter()
            .enumerate()
            .filter_map(|(position, (suffix, typ, value))| {
                value.map(|value| {
                    let name = format!("{name}_{}", risk_column_label(suffix));
                    RiskColumn {
                        key: match spec_valid_keys {
                            true => format!("{key}_{suffix}"),
                            false => name.clone(),
                        },
                        position: position as u8,
                        name,
                        typ,
                        value,
                    }
                })
            })
            .collect()
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Flattener {
    /// Whether the risk columns are keyed by codes, with their names as display names. They are
    /// keyed by their names otherwise.
    pub(super) spec_valid_keys: bool,
    pub(super) risk_to_attribute_definitions: HashMap<String, IndexMap<String, AttributeValue>>,
    /// Unsorted entries for fld risk attributes; sorted once at schema generation time.
    pub(super) fld_sort_entries: Vec<FldSortEntry>,
    /// Risk column key -> its display name
    pub(super) risk_column_names: HashMap<String, String>,
}

impl Flattener {
    /// Returns the codes that key a risk entry. With `spec_valid_keys`, an entry with a code that
    /// cannot be used in a column key has none.
    fn group_codes<const N: usize>(
        &self,
        tag: &str,
        codes: [Option<String>; N],
    ) -> Option<[String; N]> {
        match self.spec_valid_keys {
            true => key_codes(tag, codes),
            false => Some(codes.map(Option::unwrap_or_default)),
        }
    }

    /// Records the schema type and display name of `column` under `package`, keeping the first
    /// display name when the key is seen with another one.
    fn define_risk_column(&mut self, package: &str, column: &RiskColumn) {
        self.risk_to_attribute_definitions
            .entry(package.to_string())
            .or_default()
            .insert(column.key.clone(), column.typ.clone());
        match self.risk_column_names.get(&column.key) {
            None => {
                self.risk_column_names
                    .insert(column.key.clone(), column.name.clone());
            }
            Some(name) if *name != column.name => tracing::warn!(
                "Risk column {} is named {name:?}, ignoring its other name {:?}",
                column.key,
                column.name
            ),
            Some(_) => {}
        }
    }

    /// Flattens `uro:RiverFloodingRiskAttribute` into one column group per entry: keyed by codes as
    /// `fld_{description}_{adminType}_{scale}` with `spec_valid_keys`, by name otherwise.
    pub(super) fn extract_fld_risk_attribute(
        &mut self,
        attributes: &Attributes,
    ) -> IndexMap<Attribute, AttributeValue> {
        let Some(disaster_risks) = attributes.get("uro:RiverFloodingRiskAttribute") else {
            return IndexMap::new();
        };
        let disaster_risks = match disaster_risks {
            AttributeValue::Array(disaster_risks) => disaster_risks,
            AttributeValue::Map(disaster_risks) => {
                &vec![AttributeValue::Map(disaster_risks.clone())]
            }
            _ => return IndexMap::new(),
        };
        let mut result = IndexMap::new();
        for risk in disaster_risks {
            let risk_obj = match risk.as_map() {
                Some(obj) => obj,
                None => continue,
            };
            let desc = risk_obj.get("uro:description").map(|v| v.to_string());
            let admin = risk_obj.get("uro:adminType").map(|v| v.to_string());
            let scale = risk_obj.get("uro:scale").map(|v| v.to_string());
            let (Some(desc), Some(admin), Some(scale)) = (desc, admin, scale) else {
                continue;
            };
            let Some([desc_code, admin_code, scale_code]) = self.group_codes(
                "uro:RiverFloodingRiskAttribute",
                [
                    code_of(&risk_obj, "uro:description"),
                    code_of(&risk_obj, "uro:adminType"),
                    code_of(&risk_obj, "uro:scale"),
                ],
            ) else {
                continue;
            };

            let mut rank = risk_obj.get("uro:rank").map(|v| v.to_string());
            let mut rank_code = risk_obj.get("uro:rank_code").map(|v| v.to_string());
            if rank.is_none() {
                rank = risk_obj.get("uro:rankOrg").map(|v| v.to_string());
                rank_code = risk_obj.get("uro:rankOrg_code").map(|v| v.to_string());
            }
            let depth = risk_obj.get("uro:depth").map(|v| v.to_string());
            let duration = risk_obj.get("uro:duration").map(|v| v.to_string());

            let group = RiskGroup {
                key: format!("fld_{desc_code}_{admin_code}_{scale_code}"),
                name: format!("{desc}（{admin}管理区間）_{scale}"),
                columns: vec![
                    ("rank", AttributeValue::default_string(), rank),
                    ("rank_code", AttributeValue::default_number(), rank_code),
                    ("depth", AttributeValue::default_float(), depth),
                    ("duration", AttributeValue::default_float(), duration),
                ]
                .into_iter()
                .map(|(suffix, typ, value)| (suffix, typ, value.map(AttributeValue::String)))
                .collect(),
            };
            for column in group.into_columns(self.spec_valid_keys) {
                self.define_risk_column("fld", &column);
                self.fld_sort_entries.push(FldSortEntry {
                    desc_code: desc_code.clone(),
                    admin_code: admin_code.clone(),
                    scale_code: scale_code.clone(),
                    order: column.position,
                    attr_name: column.key.clone(),
                });
                result.insert(Attribute::new(column.key), column.value);
            }
        }
        result
    }

    /// Flattens the tsunami, high tide, inland flooding and reservoir flooding risk attributes into
    /// one column group per entry: keyed by the description code as `{package}_{description}` with
    /// `spec_valid_keys`, by name otherwise.
    pub(super) fn extract_tnm_htd_ifld_risk_attribute(
        &mut self,
        attributes: &Attributes,
    ) -> IndexMap<Attribute, AttributeValue> {
        let src = [
            ("uro:TsunamiRiskAttribute", "津波浸水想定", "tnm"),
            ("uro:HighTideRiskAttribute", "高潮浸水想定", "htd"),
            ("uro:InlandFloodingRiskAttribute", "内水浸水想定", "ifld"),
            (
                "uro:ReservoirFloodingRiskAttribute",
                "ため池浸水想定",
                "rfld",
            ),
        ];

        let mut result = IndexMap::new();
        for (tag, title, package) in src.iter() {
            let Some(disaster_risks) = attributes.get(*tag) else {
                continue;
            };
            let disaster_risks = match disaster_risks {
                AttributeValue::Array(disaster_risks) => disaster_risks,
                AttributeValue::Map(disaster_risks) => {
                    &vec![AttributeValue::Map(disaster_risks.clone())]
                }
                _ => return IndexMap::new(),
            };

            for risk_value in disaster_risks {
                let risk_obj = match risk_value.as_map() {
                    Some(obj) => obj,
                    None => continue,
                };

                let Some(desc) = risk_obj.get("uro:description").map(|v| v.to_string()) else {
                    continue;
                };
                let Some([desc_code]) =
                    self.group_codes(tag, [code_of(&risk_obj, "uro:description")])
                else {
                    continue;
                };

                let mut rank_opt = risk_obj.get("uro:rank").map(|v| v.to_string());
                let mut rank_code_opt = risk_obj.get("uro:rank_code").map(|v| v.to_string());
                if rank_opt.is_none() {
                    rank_opt = risk_obj.get("uro:rankOrg").map(|v| v.to_string());
                    rank_code_opt = risk_obj.get("uro:rankOrg_code").map(|v| v.to_string());
                }
                let depth_opt = risk_obj.get("uro:depth").map(|v| v.to_string());

                let group = RiskGroup {
                    key: format!("{package}_{desc_code}"),
                    name: format!("{title}_{desc}"),
                    columns: vec![
                        ("rank", AttributeValue::default_string(), rank_opt),
                        ("rank_code", AttributeValue::default_number(), rank_code_opt),
                        ("depth", AttributeValue::default_float(), depth_opt),
                    ]
                    .into_iter()
                    .map(|(suffix, typ, value)| (suffix, typ, value.map(AttributeValue::String)))
                    .collect(),
                };
                for column in group.into_columns(self.spec_valid_keys) {
                    self.define_risk_column(package, &column);
                    result.insert(Attribute::new(column.key), column.value);
                }
            }
        }
        result
    }

    /// Flattens `uro:LandSlideRiskAttribute` into one column group per entry: keyed by the
    /// description code as `lsld_{description}` with `spec_valid_keys`, by name otherwise.
    pub(super) fn extract_lsld_risk_attribute(
        &mut self,
        attributes: &Attributes,
    ) -> IndexMap<Attribute, AttributeValue> {
        let Some(disaster_risks) = attributes.get("uro:LandSlideRiskAttribute") else {
            return IndexMap::new();
        };
        let disaster_risks = match disaster_risks {
            AttributeValue::Array(disaster_risks) => disaster_risks,
            AttributeValue::Map(disaster_risks) => {
                &vec![AttributeValue::Map(disaster_risks.clone())]
            }
            _ => return IndexMap::new(),
        };
        let mut result = IndexMap::new();
        for risk_value in disaster_risks {
            let risk_obj = match risk_value.as_map() {
                Some(obj) => obj,
                None => continue,
            };

            let desc_opt = risk_obj.get("uro:description").map(|v| v.to_string());
            let area_type_opt = risk_obj.get("uro:areaType").map(|v| v.to_string());
            let type_code_opt = risk_obj.get("uro:areaType_code").map(|v| v.to_string());

            let (Some(desc), Some(type_code_str)) = (desc_opt, type_code_opt) else {
                continue;
            };

            let type_code_int: i32 = match type_code_str.parse() {
                Ok(n) => n,
                Err(_) => continue,
            };
            if type_code_int > 2 {
                continue;
            }
            let Some([desc_code]) = self.group_codes(
                "uro:LandSlideRiskAttribute",
                [code_of(&risk_obj, "uro:description")],
            ) else {
                continue;
            };

            let group = RiskGroup {
                key: format!("lsld_{desc_code}"),
                name: format!("土砂災害リスク_{desc}"),
                columns: vec![
                    (
                        "area_type",
                        AttributeValue::default_string(),
                        area_type_opt
                            .filter(|v| !v.is_empty())
                            .map(AttributeValue::String),
                    ),
                    (
                        "area_type_code",
                        AttributeValue::default_number(),
                        Some(AttributeValue::Number(type_code_int.into())),
                    ),
                ],
            };
            for column in group.into_columns(self.spec_valid_keys) {
                self.define_risk_column("lsld", &column);
                result.insert(Attribute::new(column.key), column.value);
            }
        }
        result
    }

    /// Extract bldg:address from core:Address nested structure: every xAL:LocalityName in order,
    /// then the xAL:DependentLocalityName and xAL:DependentLocalityNumber of the first
    /// xAL:DependentLocality whose Type is "district".
    /// core:Address[0].xAL:AddressDetails[0].xAL:Country[0].xAL:Locality[*] -> bldg:address
    pub(super) fn extract_address(attributes: &Attributes) -> Option<AttributeValue> {
        let address_array = attributes.get("core:Address")?;
        let address_list = address_array.as_vec()?;
        let address_obj = address_list.first()?.as_map()?;

        let details_array = address_obj.get("xAL:AddressDetails")?;
        let details_list = details_array.as_vec()?;
        let details_obj = details_list.first()?.as_map()?;

        let country_array = details_obj.get("xAL:Country")?;
        let country_list = country_array.as_vec()?;
        let country_obj = country_list.first()?.as_map()?;

        let localities = country_obj.get("xAL:Locality")?.as_vec()?;

        let mut parts: Vec<String> = Vec::new();
        let mut district: Option<Vec<String>> = None;
        for locality in localities.iter().filter_map(|l| l.as_map()) {
            if let Some(names) = locality.get("xAL:LocalityName") {
                push_strings(names, &mut parts);
            }
            if district.is_some() {
                continue;
            }
            let Some(dependents) = locality
                .get("xAL:DependentLocality")
                .and_then(|d| d.as_vec())
            else {
                continue;
            };
            for dependent in dependents.iter().filter_map(|d| d.as_map()) {
                let is_district = matches!(
                    dependent.get("locality_type"),
                    Some(AttributeValue::String(t)) if t == "district"
                );
                if !is_district {
                    continue;
                }
                let mut names = Vec::new();
                if let Some(v) = dependent.get("xAL:DependentLocalityName") {
                    push_strings(v, &mut names);
                }
                if let Some(v) = dependent.get("xAL:DependentLocalityNumber") {
                    push_strings(v, &mut names);
                }
                district = Some(names);
                break;
            }
        }
        parts.extend(district.unwrap_or_default());

        let joined = parts.join("");
        if joined.is_empty() {
            None
        } else {
            Some(AttributeValue::String(joined))
        }
    }
}

/// Column group assigned to one generic attribute name.
#[derive(Debug, Clone)]
struct GenericColumn {
    /// Group number, starting at 1 in the order the names are first seen
    index: usize,
    /// Generic attribute type of the values, or "string" when the name is seen with different types
    value_type: String,
    /// Whether some value of this name has a unit
    has_uom: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub(super) struct CommonAttributeProcessor {
    max_lod: i64,
    gml_path_to_max_lod: HashMap<String, i64>,
    /// Whether the generic attribute columns are keyed `gen_{i}`, with the attribute names as
    /// display names. They are keyed by the attribute names otherwise.
    pub(super) spec_valid_keys: bool,
    /// Generic attribute name, prefixed by its attribute set names -> its column group. Used with
    /// `spec_valid_keys`.
    generic_columns: IndexMap<String, GenericColumn>,
    /// Column of a generic attribute, keyed by name -> the generic attribute type last seen for it.
    /// Used without `spec_valid_keys`.
    attribute_to_attribute_type: IndexMap<String, String>,
}

impl CommonAttributeProcessor {
    /// A processor that keys the generic attribute columns as `spec_valid_keys` says.
    pub(super) fn with_spec_valid_keys(spec_valid_keys: bool) -> Self {
        Self {
            spec_valid_keys,
            ..Default::default()
        }
    }

    /// Schema of the generic attribute columns seen so far: `gen_{i}` and, for measures,
    /// `gen_{i}_uom` with `spec_valid_keys`, the attribute name and `{name}_uom` otherwise.
    pub(super) fn get_generic_schema(&self) -> IndexMap<Attribute, AttributeValue> {
        let mut result = IndexMap::new();
        if !self.spec_valid_keys {
            for (key, value) in self.attribute_to_attribute_type.iter() {
                let value_type = match value.as_str() {
                    "string" | "date" | "buffer" => AttributeValue::default_string(),
                    "int" => AttributeValue::default_number(),
                    "double" | "measure" => AttributeValue::default_float(),
                    _ => continue,
                };
                result.insert(Attribute::new(key.clone()), value_type);
            }
            return result;
        }
        for column in self.generic_columns.values() {
            let i = column.index;
            let value_type = match column.value_type.as_str() {
                "string" | "date" | "buffer" => Some(AttributeValue::default_string()),
                "int" => Some(AttributeValue::default_number()),
                "double" | "measure" => Some(AttributeValue::default_float()),
                _ => None,
            };
            if let Some(value_type) = value_type {
                result.insert(Attribute::new(format!("gen_{i}")), value_type);
            }
            if column.has_uom {
                result.insert(
                    Attribute::new(format!("gen_{i}_uom")),
                    AttributeValue::default_string(),
                );
            }
        }
        result
    }

    /// Display name of each generic attribute column: the attribute name for `gen_{i}` and
    /// `{name}_uom` for `gen_{i}_uom`.
    pub(super) fn generic_column_names(&self) -> HashMap<String, String> {
        let mut result = HashMap::new();
        for (name, column) in self.generic_columns.iter() {
            let i = column.index;
            result.insert(format!("gen_{i}"), name.clone());
            if column.has_uom {
                result.insert(format!("gen_{i}_uom"), format!("{name}_uom"));
            }
        }
        result
    }

    /// Returns the column group of the generic attribute `name` of type `typ`, assigning the next
    /// group number to a new name.
    fn generic_column(&mut self, name: &str, typ: &str, has_uom: bool) -> usize {
        let next_index = self.generic_columns.len() + 1;
        let column = self
            .generic_columns
            .entry(name.to_string())
            .or_insert_with(|| GenericColumn {
                index: next_index,
                value_type: typ.to_string(),
                has_uom: false,
            });
        if column.value_type != typ {
            column.value_type = "string".to_string();
        }
        column.has_uom |= has_uom;
        column.index
    }

    fn flatten_generic_attribute(
        &mut self,
        attribute: &Attributes,
        prefix: &str,
    ) -> IndexMap<Attribute, AttributeValue> {
        let mut result = IndexMap::new();
        if let (Some(AttributeValue::String(name)), Some(AttributeValue::String(typ))) =
            (attribute.get("name"), attribute.get("type"))
        {
            let name = format!("{prefix}{name}");
            let value = attribute.get("value").unwrap_or(&AttributeValue::Null);
            if typ == "attributeSet" {
                if let AttributeValue::Array(attribute_set) = value {
                    for attribute in attribute_set {
                        if let AttributeValue::Map(attribute) = attribute {
                            let prefix = format!("{name}_");
                            let members =
                                self.flatten_generic_attribute(attribute, prefix.as_str());
                            // The members of an attribute set are declared in the schema but have
                            // no values without `spec_valid_keys`
                            if self.spec_valid_keys {
                                result.extend(members);
                            }
                        }
                    }
                    return result;
                }
            } else if matches!(value, AttributeValue::Null) {
                return result;
            }
            let uom = attribute.get("uom").filter(|_| typ == "measure");
            if !self.spec_valid_keys {
                result.insert(Attribute::new(name.clone()), value.clone());
                self.attribute_to_attribute_type
                    .insert(name.clone(), typ.clone());
                if let Some(uom) = uom {
                    let name = format!("{name}_uom");
                    result.insert(Attribute::new(name.clone()), uom.clone());
                    self.attribute_to_attribute_type
                        .insert(name, "string".to_string());
                }
                return result;
            }
            let i = self.generic_column(&name, typ, uom.is_some());
            result.insert(Attribute::new(format!("gen_{i}")), value.clone());
            if let Some(uom) = uom {
                result.insert(Attribute::new(format!("gen_{i}_uom")), uom.clone());
            }
        }
        result
    }

    /// Flattens `gen:genericAttribute` into one column group per distinct name: `gen_{i}` and
    /// `gen_{i}_uom` with `spec_valid_keys`, the name and `{name}_uom` otherwise.
    pub(super) fn flatten_generic_attributes(
        &mut self,
        attributes: &Attributes,
    ) -> IndexMap<Attribute, AttributeValue> {
        let mut result = IndexMap::new();

        // Extract gen:genericAttribute array from the citygml attributes
        let Some(generic_attrs) = attributes.get("gen:genericAttribute") else {
            return result;
        };

        let generic_attrs = match generic_attrs {
            AttributeValue::Array(arr) => arr,
            AttributeValue::Map(map) => {
                // Single attribute case
                result.extend(self.flatten_generic_attribute(map, ""));
                return result;
            }
            _ => return result,
        };

        // Process each generic attribute in the array
        for attr in generic_attrs {
            if let AttributeValue::Map(attr_map) = attr {
                result.extend(self.flatten_generic_attribute(attr_map, ""));
            }
        }

        result
    }

    #[allow(dead_code)]
    fn extract_lod_types(
        &self,
        attrib: &Attributes,
        parent_tag: &str,
    ) -> HashMap<Attribute, AttributeValue> {
        let mut result = HashMap::new();
        let parent_attr = match attrib.get(parent_tag) {
            Some(AttributeValue::Array(parent_attr)) => parent_attr,
            _ => return result,
        };
        if parent_attr.is_empty() {
            return result;
        }
        let first_element = match &parent_attr[0] {
            AttributeValue::Map(first_element) => first_element,
            _ => return result,
        };
        let lod_types = match first_element.get("uro:lodType") {
            Some(AttributeValue::Array(lod_types)) => lod_types,
            _ => return result,
        };
        for lod_type in lod_types {
            let s = match lod_type.to_string().chars().next() {
                Some(s) => s,
                None => continue,
            };
            if s.to_string() == "2" || s.to_string() == "3" || s.to_string() == "4" {
                let key = format!("lod_type_{s}");
                let attribute_name = Attribute::new(key.clone());
                result.insert(attribute_name, lod_type.clone());
            }
        }
        result
    }
}

pub(super) fn get_value_from_json_path(
    paths: &[&str],
    attrib: &Attributes,
) -> Option<AttributeValue> {
    let key = paths.first()?;
    let value = attrib.get(*key)?;
    let value = if let AttributeValue::Array(array) = value {
        if let Some(AttributeValue::Map(map)) = &array.first() {
            get_value_from_json_path(&paths[1..], map)
        } else if *key == "uro:lodType" {
            // joined with a bare comma, as in the reference implementation
            let joined = array
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",");
            Some(AttributeValue::String(joined))
        } else {
            // take first element
            Some(array.first()?.clone())
        }
    } else if let AttributeValue::Number(num) = value {
        match num.as_i64() {
            Some(num) if num == 9999 || num == -9999 => None,
            _ => Some(value.clone()),
        }
    } else if let AttributeValue::Map(value) = value {
        get_value_from_json_path(&paths[1..], value)
    } else {
        Some(value.clone())
    };
    value
}
