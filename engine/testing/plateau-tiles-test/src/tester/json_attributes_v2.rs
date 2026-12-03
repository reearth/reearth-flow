use crate::compare_attributes::analyze_attributes;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize)]
pub struct JsonFileV2Config {
    pub path: String,
    /// Path of a `tileset.json` `properties` object in the document, `""` for the document
    /// itself. Flow lists only the columns with a value range there, so the entries of the truth
    /// without `minimum` and `maximum` are left out of the comparison.
    pub ranged_properties: Option<String>,
    /// Whether an empty string of a feature in the truth may be absent in Flow. The document
    /// maps feature keys to feature attributes. Flow leaves a text column out of a tile when all
    /// of its values there are empty.
    #[serde(default)]
    pub empty_strings_optional: bool,
}

/// Removes from each feature of `truth` the empty strings that the same feature of `flow` lacks,
/// and from its recorded key order.
fn drop_absent_empty_strings(truth: &mut Value, flow: &Value) {
    let features = truth.as_object_mut().into_iter().flatten();
    for (feature_key, attributes) in features {
        let (Some(attributes), Some(flow)) = (
            attributes.as_object_mut(),
            flow.get(feature_key).and_then(Value::as_object),
        ) else {
            continue;
        };
        let absent = |key: &str, value: &Value| value == "" && !flow.contains_key(key);
        let dropped: Vec<Value> = attributes
            .iter()
            .filter(|(key, value)| absent(key, value))
            .map(|(key, _)| Value::String(key.clone()))
            .collect();
        attributes.retain(|key, value| !absent(key, value));
        if let Some(Value::Array(order)) = attributes.get_mut("__key_order") {
            order.retain(|key| !dropped.contains(key));
        }
    }
}

/// Removes the entries without a value range from the `properties` object at `path` of `value`,
/// and from its recorded key order.
pub(super) fn drop_unranged_properties(value: &mut Value, path: &str) -> Result<(), String> {
    let properties = path
        .split('.')
        .filter(|token| !token.is_empty())
        .try_fold(value, |cur, token| cur.get_mut(token))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| format!("no properties object at {path:?}"))?;
    let has_range =
        |entry: &Value| entry.get("minimum").is_some() && entry.get("maximum").is_some();
    properties.retain(|key, entry| key == "__key_order" || has_range(entry));
    let kept: Vec<Value> = properties.keys().cloned().map(Value::String).collect();
    if let Some(Value::Array(order)) = properties.get_mut("__key_order") {
        order.retain(|key| kept.contains(key));
    }
    Ok(())
}

pub fn test_json_attributes_v2(
    output_dir: &Path,
    testcase_dir: &Path,
    config: &HashMap<String, JsonFileV2Config>,
) -> Result<(), String> {
    for (name, cfg) in config {
        let flow_file = output_dir.join("flow_extracted").join(&cfg.path);
        assert!(flow_file.exists(), "missing flow file {:?}", flow_file);

        let truth_file = testcase_dir.join("truth").join(&cfg.path);
        assert!(truth_file.exists(), "missing truth file {:?}", truth_file);

        let flow_content = fs::read(&flow_file).map_err(|e| e.to_string())?;
        let flow_data: Value = serde_json::from_slice(&flow_content)
            .map_err(|e| format!("Failed to parse flow JSON {}: {}", cfg.path, e))?;

        let truth_content = fs::read(&truth_file).map_err(|e| e.to_string())?;
        let mut truth_data: Value = serde_json::from_slice(&truth_content)
            .map_err(|e| format!("Failed to parse truth JSON {}: {}", cfg.path, e))?;
        if cfg.empty_strings_optional {
            drop_absent_empty_strings(&mut truth_data, &flow_data);
        }
        if let Some(path) = &cfg.ranged_properties {
            drop_unranged_properties(&mut truth_data, path)
                .map_err(|e| format!("truth JSON {}: {}", cfg.path, e))?;
        }

        tracing::debug!("Comparing JSON (v2): {} path={}", name, cfg.path);

        analyze_attributes(
            name,
            &truth_data,
            &flow_data,
            HashMap::new(),
            HashMap::new(),
        )?;

        tracing::debug!("OK: json_attributes_v2 '{}'", name);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unranged_properties_are_dropped_with_their_order() {
        let mut truth = json!({
            "properties": {
                "gml_id": {},
                "height": {"minimum": 1.0, "maximum": 9.0},
                "usage": {},
                "storeys": {"minimum": 1, "maximum": 4},
                "__key_order": ["gml_id", "height", "usage", "storeys"],
            }
        });

        drop_unranged_properties(&mut truth, ".properties").unwrap();

        assert_eq!(
            truth,
            json!({
                "properties": {
                    "height": {"minimum": 1.0, "maximum": 9.0},
                    "storeys": {"minimum": 1, "maximum": 4},
                    "__key_order": ["height", "storeys"],
                }
            })
        );
        assert!(drop_unranged_properties(&mut truth, ".missing").is_err());
    }

    #[test]
    fn empty_strings_that_flow_lacks_are_dropped_with_their_order() {
        let mut truth = json!({
            "a": {"note": "", "kind": "", "name": "x", "__key_order": ["note", "kind", "name"]},
            "b": {"note": ""},
        });
        let flow = json!({
            "a": {"kind": "", "name": "x", "__key_order": ["kind", "name"]},
        });

        drop_absent_empty_strings(&mut truth, &flow);

        assert_eq!(
            truth,
            json!({
                "a": {"kind": "", "name": "x", "__key_order": ["kind", "name"]},
                "b": {"note": ""},
            })
        );
    }
}
