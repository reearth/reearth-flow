//! Conversion of Flow's attribute keys to the legacy keys of truths marked `legacy_keys`.
//!
//! The legacy keys differ from the current ones as follows:
//! - A column with a display name is named by it, e.g. `bldg:usage` for `bldg__usage`,
//!   `荒川水系荒川（国管理区間）_L2（想定最大規模）_浸水ランク` for `fld_1_1_2_rank` and
//!   `延べ面積換算係数` for `gen_1`. The display names are read from `tileset.json` or
//!   `tilejson.json`. A column whose key has `__` for `:` must have one.
//! - In MVT, a column whose display name is its key with `:` has `_` there, e.g.
//!   `core_creationDate` for `core__creationDate`.
//!
//! The nested `attributes` and `dm_attributes` JSON has the same keys in both, with `:`.

use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Converts `__` between a name character and a letter to `:`, e.g. `uro__city` to `uro:city`.
/// Leading underscores are kept.
fn colon_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    let mut out = String::with_capacity(key.len());
    let mut i = 0;
    while i < chars.len() {
        let is_separator = chars[i] == '_'
            && chars.get(i + 1) == Some(&'_')
            && i > 0
            && chars[i - 1].is_ascii_alphanumeric()
            && chars.get(i + 2).is_some_and(|c| c.is_ascii_alphabetic());
        if is_separator {
            out.push(':');
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn reject_colon(key: &str) -> Result<(), String> {
    match key.contains(':') {
        true => Err(format!(
            "key {key:?} has a colon, which is not a valid property ID"
        )),
        false => Ok(()),
    }
}

/// Display names of the columns of one tileset, keyed by column key.
#[derive(Debug, Default)]
pub struct ColumnNames(HashMap<String, String>);

impl ColumnNames {
    /// Reads the display names of the tileset in `dir`: the `name` of each `properties` entry of
    /// its `tileset.json`, or the `fields` of each vector layer of its `tilejson.json`.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let read = |file: &str| -> Result<Option<Value>, String> {
            let path = dir.join(file);
            if !path.exists() {
                return Ok(None);
            }
            let content = fs::read(&path).map_err(|e| format!("Failed to read {path:?}: {e}"))?;
            serde_json::from_slice(&content)
                .map(Some)
                .map_err(|e| format!("Failed to parse {path:?}: {e}"))
        };
        let mut names = HashMap::new();
        if let Some(tileset) = read("tileset.json")? {
            for (key, entry) in tileset["properties"].as_object().into_iter().flatten() {
                if let Some(name) = entry["name"].as_str() {
                    names.insert(key.clone(), name.to_string());
                }
            }
        }
        if let Some(tilejson) = read("tilejson.json")? {
            for layer in tilejson["vector_layers"].as_array().into_iter().flatten() {
                for (key, name) in layer["fields"].as_object().into_iter().flatten() {
                    if let Some(name) = name.as_str() {
                        names.insert(key.clone(), name.to_string());
                    }
                }
            }
        }
        Ok(Self(names))
    }

    /// Returns the legacy key of `key`: its display name, or `key` itself. A key with `__` for
    /// `:` is an error when it has no display name.
    pub fn legacy_key(&self, key: &str) -> Result<String, String> {
        reject_colon(key)?;
        match self.0.get(key) {
            Some(name) => Ok(name.clone()),
            None if colon_key(key) != key => Err(format!(
                "key {key:?} has no display name, which should be {:?}",
                colon_key(key)
            )),
            None => Ok(key.to_string()),
        }
    }

    /// Returns `object` without the statements of display names, which the legacy outputs do
    /// not have: an object value loses the `name` entry that holds the display name of its key,
    /// and an entry whose value is the display name of its key is dropped.
    fn without_name_statements(&self, object: Map<String, Value>) -> Map<String, Value> {
        object
            .into_iter()
            .filter_map(|(key, mut value)| {
                if let Some(name) = self.0.get(&key) {
                    match &mut value {
                        Value::String(stated) if stated == name => return None,
                        Value::Object(entry)
                            if entry.get("name").and_then(Value::as_str) == Some(name.as_str()) =>
                        {
                            entry.remove("name");
                        }
                        _ => {}
                    }
                }
                Some((key, value))
            })
            .collect()
    }

    /// Returns `object` with legacy keys.
    pub fn legacy_object(&self, object: Map<String, Value>) -> Result<Map<String, Value>, String> {
        let mut out = Map::new();
        for (key, value) in object {
            let legacy = self.legacy_key(&key)?;
            if out.insert(legacy.clone(), value).is_some() {
                return Err(format!("legacy key {legacy:?} occurs twice"));
            }
        }
        Ok(out)
    }

    /// Returns the tileset metadata `value`, such as a `tileset.json` or the vector layers of a
    /// `tilejson.json`, with legacy keys in every object at any depth and without the statements
    /// of display names.
    pub fn legacy_value(&self, value: Value) -> Result<Value, String> {
        match value {
            Value::Object(object) => {
                let object = self.legacy_object(self.without_name_statements(object))?;
                Ok(Value::Object(
                    object
                        .into_iter()
                        .map(|(k, v)| Ok((k, self.legacy_value(v)?)))
                        .collect::<Result<_, String>>()?,
                ))
            }
            Value::Array(arr) => Ok(Value::Array(
                arr.into_iter()
                    .map(|v| self.legacy_value(v))
                    .collect::<Result<_, _>>()?,
            )),
            other => Ok(other),
        }
    }

    /// Returns the properties of one feature with legacy keys.
    pub fn legacy_feature(&self, props: Map<String, Value>) -> Result<Map<String, Value>, String> {
        self.legacy_object(props)
    }

    /// Returns the properties of one MVT feature with legacy keys: `legacy_feature`, except that
    /// a key whose display name is the key with `:` for `__` has `_` there.
    pub fn legacy_mvt_feature(
        &self,
        props: Map<String, Value>,
    ) -> Result<Map<String, Value>, String> {
        let mut out = Map::new();
        for (key, value) in props {
            let legacy = self.legacy_key(&key)?;
            let legacy = match legacy == colon_key(&key) {
                true => legacy.replace(':', "_"),
                false => legacy,
            };
            if out.insert(legacy.clone(), value).is_some() {
                return Err(format!("legacy key {legacy:?} occurs twice"));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use serde_json::json;

    fn object(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    fn names(pairs: &[(&str, &str)]) -> ColumnNames {
        ColumnNames(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        )
    }

    #[test]
    fn test_legacy_feature() {
        let names = names(&[
            (
                "fld_31_2_2_rank_code",
                "荒川水系神田川流域（都道府県管理区間）_L2（想定最大規模）_浸水ランクコード",
            ),
            (
                "lsld_1_area_type_code",
                "土砂災害リスク_土石流_区域区分コード",
            ),
            ("gen_1", "延べ面積換算係数"),
            ("gen_2", "高さ"),
            ("gen_2_uom", "高さ_uom"),
            ("bldg__class", "bldg:class"),
            (
                "uro__BuildingDetailAttribute_uro__landUseType",
                "uro:BuildingDetailAttribute_uro:landUseType",
            ),
        ]);
        let props = object(json!({
            "gml_id": "b1",
            "_lod": 1,
            "bldg__class": "普通建物",
            "uro__BuildingDetailAttribute_uro__landUseType": "住宅用地",
            "fld_31_2_2_rank_code": "1",
            "lsld_1_area_type_code": 1,
            "gen_1": "0.65",
            "gen_2": 1.5,
            "gen_2_uom": "m",
            "attributes": r#"{"gml:id":"b1","feature_type":"bldg:Building","ancestors":[{"uro:lodType":"2"}]}"#,
        }));
        assert_eq!(
            Value::Object(names.legacy_feature(props).unwrap()),
            json!({
                "gml_id": "b1",
                "_lod": 1,
                "bldg:class": "普通建物",
                "uro:BuildingDetailAttribute_uro:landUseType": "住宅用地",
                "荒川水系神田川流域（都道府県管理区間）_L2（想定最大規模）_浸水ランクコード": "1",
                "土砂災害リスク_土石流_区域区分コード": 1,
                "延べ面積換算係数": "0.65",
                "高さ": 1.5,
                "高さ_uom": "m",
                "attributes": r#"{"gml:id":"b1","feature_type":"bldg:Building","ancestors":[{"uro:lodType":"2"}]}"#,
            })
        );
    }

    #[test]
    fn test_legacy_mvt_feature() {
        let names = names(&[
            (
                "fld_10_2_2_rank_code",
                "荒川水系隅田川・新河岸川流域（都道府県管理区間）_L2（想定最大規模）_浸水ランクコード",
            ),
            ("gen_1", "図郭:番号"),
            ("core__creationDate", "core:creationDate"),
            (
                "uro__RoadStructureAttribute_uro__sectionType",
                "uro:RoadStructureAttribute_uro:sectionType",
            ),
        ]);
        let props = object(json!({
            "gml_id": "t1",
            "core__creationDate": "2024-03-15",
            "uro__RoadStructureAttribute_uro__sectionType": "交差部",
            "fld_10_2_2_rank_code": 4,
            "gen_1": "A",
            "attributes": r#"{"core:creationDate":"2024-03-15"}"#,
        }));
        assert_eq!(
            Value::Object(names.legacy_mvt_feature(props).unwrap()),
            json!({
                "gml_id": "t1",
                "core_creationDate": "2024-03-15",
                "uro_RoadStructureAttribute_uro_sectionType": "交差部",
                "荒川水系隅田川・新河岸川流域（都道府県管理区間）_L2（想定最大規模）_浸水ランクコード": 4,
                "図郭:番号": "A",
                "attributes": r#"{"core:creationDate":"2024-03-15"}"#,
            })
        );
    }

    #[test]
    fn test_colon_key_keeps_leading_underscores() {
        assert_eq!(colon_key("__feature_type"), "__feature_type");
        assert_eq!(colon_key("_lod"), "_lod");
        assert_eq!(colon_key("gml_id"), "gml_id");
        assert_eq!(colon_key("uro__rank_code"), "uro:rank_code");
    }

    #[test]
    fn test_colon_in_flow_key_is_rejected() {
        let names = ColumnNames::default();
        let props = object(json!({"bldg:class": "普通建物"}));
        assert!(names.legacy_feature(props).is_err());
    }

    #[test]
    fn test_key_without_display_name_is_rejected() {
        let props = object(json!({"bldg__class": "普通建物"}));
        assert!(ColumnNames::default()
            .legacy_feature(props.clone())
            .is_err());
        assert!(ColumnNames::default().legacy_mvt_feature(props).is_err());
    }

    #[test]
    fn test_tileset_properties_lose_their_name_entry() {
        let names = names(&[
            (
                "fld_1_1_1_depth",
                "利根川水系利根川（国管理区間）_L1（計画規模）_浸水深",
            ),
            ("bldg__class", "bldg:class"),
        ]);
        let properties = json!({
            "gml_id": {},
            "fld_1_1_1_depth": {
                "minimum": 0.1,
                "maximum": 2.0,
                "name": "利根川水系利根川（国管理区間）_L1（計画規模）_浸水深"
            },
            "bldg__class": {"name": "bldg:class"},
        });
        assert_eq!(
            names.legacy_value(properties).unwrap(),
            json!({
                "gml_id": {},
                "利根川水系利根川（国管理区間）_L1（計画規模）_浸水深": {"minimum": 0.1, "maximum": 2.0},
                "bldg:class": {},
            })
        );
    }

    #[test]
    fn test_tilejson_fields_lose_their_display_names() {
        let names = names(&[("gen_1", "告示番号")]);
        let layers = json!([{"id": "gen_20", "fields": {"gen_1": "告示番号"}}]);
        assert_eq!(
            names.legacy_value(layers).unwrap(),
            json!([{"id": "gen_20", "fields": {}}])
        );
        let feature = object(json!({"gen_1": "告示番号"}));
        assert_eq!(
            Value::Object(names.legacy_feature(feature).unwrap()),
            json!({"告示番号": "告示番号"})
        );
    }

    #[test]
    fn test_load_reads_tileset_and_tilejson_names() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("tileset.json"),
            json!({"properties": {"gen_1": {"name": "高さ"}, "gml_id": {}}}).to_string(),
        )
        .unwrap();
        fs::write(
            dir.path().join("tilejson.json"),
            json!({"vector_layers": [{"id": "a", "fields": {"gen_2": "幅"}}]}).to_string(),
        )
        .unwrap();
        let names = ColumnNames::load(dir.path()).unwrap();
        assert_eq!(names.legacy_key("gen_1").unwrap(), "高さ");
        assert_eq!(names.legacy_key("gen_2").unwrap(), "幅");
        assert_eq!(names.legacy_key("gml_id").unwrap(), "gml_id");
    }
}
