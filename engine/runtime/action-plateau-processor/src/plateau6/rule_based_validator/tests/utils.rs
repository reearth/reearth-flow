//! Helpers shared by the tests of the validator.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use pretty_assertions::assert_eq;

use reearth_flow_runtime::errors::BoxedError;
use reearth_flow_runtime::event::EventHub;
use reearth_flow_runtime::forwarder::{NoopChannelForwarder, ProcessorChannelForwarder};
use reearth_flow_runtime::node::{Processor, ProcessorFactory};
use reearth_flow_types::{Attribute, AttributeValue, Feature};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::super::RuleBasedValidatorFactory;
use crate::plateau6::PLATEAU6;
use crate::tests::utils::{create_default_execute_context, create_default_node_context};

/// The root element of a city GML binding the standard prefixes, except
/// `bldg`, which is bound to `b` to show the rules match by namespace.
pub(crate) fn city_model(members: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:core="http://www.opengis.net/citygml/3.0"
  xmlns:b="http://www.opengis.net/citygml/building/3.0"
  xmlns:con="http://www.opengis.net/citygml/construction/3.0"
  xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:urc="https://www.geospatial.jp/iur/urc/4.0"
  xmlns:xlink="http://www.w3.org/1999/xlink">
{members}
</core:CityModel>"##
    )
}

pub(crate) fn member(city_object: &str) -> String {
    format!("<core:cityObjectMember>{city_object}</core:cityObjectMember>")
}

/// Runs the action with `rules` on a file of `content`, returning the
/// port and attributes of each output in send order.
pub(crate) fn run(rules: Value, content: Option<&str>) -> Result<Vec<(String, Value)>, BoxedError> {
    let dir = TempDir::with_prefix("rule_based_validator_test_")?;
    let path = dir.path().join("f1.gml");
    if let Some(content) = content {
        fs::write(&path, content)?;
    }
    run_on(rules, &path)
}

fn run_on(rules: Value, path: &Path) -> Result<Vec<(String, Value)>, BoxedError> {
    let mut processor = build(rules)?;
    let file = json!({"index": 0, "udxDirs": "bldg", "name": "f1.gml", "path": format!("file://{}", path.display())});
    let feature = Feature::new_with_attributes(
        serde_json::from_value::<HashMap<String, Value>>(file.clone())?
            .into_iter()
            .map(|(key, value)| (Attribute::new(key), AttributeValue::from(value)))
            .collect(),
    );
    let fw = ProcessorChannelForwarder::Noop(NoopChannelForwarder::default());
    processor.process(create_default_execute_context(feature), &fw)?;
    let ProcessorChannelForwarder::Noop(noop) = &fw else {
        unreachable!()
    };
    let ports = noop.send_ports.lock().unwrap();
    let features = noop.send_features.lock().unwrap();
    Ok(ports
        .iter()
        .zip(features.iter())
        .map(|(port, feature)| {
            let attributes = feature
                .attributes
                .iter()
                .map(|(key, value)| (key.to_string(), value.clone().into()))
                .collect::<serde_json::Map<_, _>>();
            (port.to_string(), Value::Object(attributes))
        })
        .collect())
}

pub(crate) fn build(rules: Value) -> Result<Box<dyn Processor>, BoxedError> {
    let with = HashMap::from([("rules".to_string(), rules)]);
    RuleBasedValidatorFactory::new(&PLATEAU6).build(
        create_default_node_context(),
        EventHub::new(1024),
        "test".to_string(),
        Some(with),
    )
}

/// The fields `keys` of the outputs of the `violations` port.
pub(crate) fn violations(outputs: &[(String, Value)], keys: &[&str]) -> Vec<Vec<String>> {
    outputs
        .iter()
        .filter(|(port, _)| port == "violations")
        .map(|(_, value)| {
            keys.iter()
                .map(|key| value[key].as_str().unwrap_or_default().to_string())
                .collect()
        })
        .collect()
}

pub(crate) fn rule_violations(outputs: &[(String, Value)]) -> Value {
    let features: Vec<_> = outputs
        .iter()
        .filter(|(port, _)| port == "features")
        .collect();
    assert_eq!(features.len(), 1);
    features[0].1["ruleViolations"].clone()
}

pub(crate) fn building(gml_id: &str, body: &str) -> String {
    member(&format!(
        r#"<b:Building gml:id="{gml_id}">{body}</b:Building>"#
    ))
}
