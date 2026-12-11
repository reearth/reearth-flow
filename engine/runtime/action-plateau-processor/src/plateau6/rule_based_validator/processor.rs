use std::collections::HashMap;
use std::str::FromStr;

use fastxml::Parser;
use once_cell::sync::Lazy;
use reearth_flow_common::uri::Uri;
use reearth_flow_runtime::{
    errors::BoxedError,
    event::EventHub,
    executor_operation::{ExecutorContext, NodeContext},
    forwarder::ProcessorChannelForwarder,
    node::{FEATURES_PORT, Port, Processor, ProcessorFactory, REJECTED_PORT},
};
use reearth_flow_types::{Attribute, AttributeValue, Attributes, Feature};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::member_reader::MemberReader;
use super::rule::{self, Member, Rule, RuleId, RuleParam};
use crate::common::PlateauProfile;
use crate::plateau6::errors::Plateau6ProcessorError;

static VIOLATIONS_PORT: Lazy<Port> = Lazy::new(|| Port::new("violations"));

/// The attributes of the input feature copied to each violation.
const FILE_ATTRIBUTES: [&str; 4] = ["index", "udxDirs", "name", "path"];

/// An error of processing an input feature.
#[derive(thiserror::Error, Debug)]
enum Error {
    #[error("the input feature has no `path` attribute")]
    MissingPath,
    #[error("invalid city GML path {path}: {source}")]
    CityGmlPath {
        path: String,
        #[source]
        source: reearth_flow_common::Error,
    },
    #[error("failed to resolve the storage of the city GML {path}: {source}")]
    CityGmlStorage {
        path: String,
        #[source]
        source: reearth_flow_storage::Error,
    },
    #[error("failed to read the city GML {path}: {source}")]
    CityGmlRead {
        path: String,
        #[source]
        source: object_store::Error,
    },
    #[error("the city GML {path} is not UTF-8: {source}")]
    CityGmlNotUtf8 {
        path: String,
        #[source]
        source: std::str::Utf8Error,
    },
    #[error(transparent)]
    Rule(#[from] rule::Error),
}

impl Error {
    /// The input feature goes to the `rejected` port: its city GML cannot be
    /// checked. An error of a rule stops the workflow instead.
    fn is_rejection(&self) -> bool {
        !matches!(self, Self::Rule(_))
    }
}

/// # Rule Based Validator Parameters
/// Rules the city objects of each city GML must satisfy.
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RuleBasedValidatorParam {
    /// # Rules
    /// Rules evaluated on every `core:cityObjectMember` of the city GML. Each
    /// rule has a unique ID.
    rules: Vec<RuleParam>,
}

#[derive(Debug, Clone)]
pub(crate) struct RuleBasedValidatorFactory {
    profile: &'static PlateauProfile,
    name: String,
}

impl RuleBasedValidatorFactory {
    pub(crate) fn new(profile: &'static PlateauProfile) -> Self {
        Self {
            name: profile.action_name("RuleBasedValidator"),
            profile,
        }
    }
}

impl ProcessorFactory for RuleBasedValidatorFactory {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        "Checks whether the city objects in a CityGML file satisfy the constraints of the \
         conceptual model that its XML schema cannot express, given as rules on XPath \
         selections, and emits each violation as a feature."
    }

    fn parameter_schema(&self) -> Option<schemars::schema::RootSchema> {
        Some(schemars::schema_for!(RuleBasedValidatorParam))
    }

    fn categories(&self) -> &[&'static str] {
        &["PLATEAU"]
    }

    fn get_input_ports(&self) -> Vec<Port> {
        vec![FEATURES_PORT.clone()]
    }

    fn get_output_ports(&self) -> Vec<Port> {
        vec![
            FEATURES_PORT.clone(),
            VIOLATIONS_PORT.clone(),
            REJECTED_PORT.clone(),
        ]
    }

    fn build(
        &self,
        _ctx: NodeContext,
        _event_hub: EventHub,
        _action: String,
        with: Option<HashMap<String, Value>>,
    ) -> Result<Box<dyn Processor>, BoxedError> {
        let factory_error =
            |message: String| Plateau6ProcessorError::RuleBasedValidatorFactory(message);
        let with = with.ok_or_else(|| factory_error("Missing required parameter `with`".into()))?;
        let value = serde_json::to_value(with)
            .map_err(|e| factory_error(format!("Failed to serialize `with` parameter: {e}")))?;
        let params: RuleBasedValidatorParam = serde_json::from_value(value)
            .map_err(|e| factory_error(format!("Failed to deserialize `with` parameter: {e}")))?;
        let rules = rule::compile_rules(self.profile, params.rules)
            .map_err(|e| factory_error(e.to_string()))?;
        Ok(Box::new(RuleBasedValidator {
            profile: self.profile,
            rules,
        }))
    }
}

#[derive(Clone)]
pub struct RuleBasedValidator {
    profile: &'static PlateauProfile,
    rules: Vec<Rule>,
}

impl std::fmt::Debug for RuleBasedValidator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuleBasedValidator")
            .field("rules", &self.rules.len())
            .finish()
    }
}

impl Processor for RuleBasedValidator {
    fn process(
        &mut self,
        ctx: ExecutorContext,
        fw: &ProcessorChannelForwarder,
    ) -> Result<(), BoxedError> {
        match self.check_file(&ctx) {
            Ok(violations) => {
                for violation in &violations {
                    let feature = violation.to_feature(&ctx.feature);
                    fw.send(ctx.new_with_feature_and_port(feature, VIOLATIONS_PORT.clone()));
                }
                let mut feature = ctx.feature.clone();
                feature.insert("ruleViolations", self.counts(&violations));
                fw.send(ctx.new_with_feature_and_port(feature, FEATURES_PORT.clone()));
            }
            Err(e) if e.is_rejection() => {
                tracing::debug!(error = %e, "RuleBasedValidator: rejected the input feature");
                fw.send(ctx.new_with_feature_and_port(ctx.feature.clone(), REJECTED_PORT.clone()));
            }
            Err(e) => {
                return Err(Plateau6ProcessorError::RuleBasedValidator(e.to_string()).into());
            }
        }
        Ok(())
    }

    fn finish(
        &mut self,
        _ctx: NodeContext,
        _fw: &ProcessorChannelForwarder,
    ) -> Result<(), BoxedError> {
        Ok(())
    }

    fn name(&self) -> &str {
        "RuleBasedValidator"
    }
}

/// A violation of a rule, with what the `violations` port reports of it.
struct ViolationRecord<'r> {
    rule: &'r RuleId,
    /// The gml:id of the city object of the member, or empty.
    gml_id: String,
    /// The local name of the city object of the member, or empty for a
    /// namespace the generation does not accept.
    feature_type: String,
    context_tag: String,
    context_gml_id: String,
    /// The path of the context element.
    context_xpath: String,
    /// The offending element or attribute, or empty when the rule names none.
    tag: String,
    /// The path of the offending node, or of the context element.
    xpath: String,
    /// The line in the city GML of the offending element, or of the context
    /// element.
    line: Option<usize>,
}

impl ViolationRecord<'_> {
    fn to_feature(&self, file: &Feature) -> Feature {
        let mut attributes = Attributes::new();
        for key in FILE_ATTRIBUTES {
            if let Some(value) = file.get(key) {
                attributes.insert(Attribute::new(key), value.clone());
            }
        }
        for (key, value) in [
            ("gmlId", &self.gml_id),
            ("featureType", &self.feature_type),
            ("ruleId", &self.rule.as_str().to_string()),
            ("contextTag", &self.context_tag),
            ("contextGmlId", &self.context_gml_id),
            ("contextXpath", &self.context_xpath),
            ("tag", &self.tag),
            ("xpath", &self.xpath),
        ] {
            attributes.insert(Attribute::new(key), AttributeValue::String(value.clone()));
        }
        attributes.insert(
            Attribute::new("line"),
            self.line
                .map(|line| AttributeValue::Number((line as u64).into()))
                .unwrap_or(AttributeValue::Null),
        );
        Feature::new_with_attributes(attributes)
    }
}

impl RuleBasedValidator {
    /// The number of violations of each rule, zero included, in rule order.
    fn counts(&self, violations: &[ViolationRecord]) -> AttributeValue {
        let mut counts: Attributes = self
            .rules
            .iter()
            .map(|rule| (Attribute::new(rule.id.as_str()), 0u64))
            .map(|(key, count)| (key, AttributeValue::Number(count.into())))
            .collect();
        let mut tally: HashMap<&RuleId, u64> = HashMap::new();
        for violation in violations {
            *tally.entry(violation.rule).or_default() += 1;
        }
        for (rule, count) in tally {
            counts.insert(
                Attribute::new(rule.as_str()),
                AttributeValue::Number(count.into()),
            );
        }
        AttributeValue::Map(counts)
    }

    /// The violations of the rules in the city GML of the input feature.
    fn check_file(&self, ctx: &ExecutorContext) -> Result<Vec<ViolationRecord<'_>>, Error> {
        let path = ctx
            .feature
            .get("path")
            .ok_or(Error::MissingPath)?
            .to_string();
        let uri = Uri::from_str(&path).map_err(|source| Error::CityGmlPath {
            path: path.clone(),
            source,
        })?;
        let storage =
            ctx.storage_resolver
                .resolve(&uri)
                .map_err(|source| Error::CityGmlStorage {
                    path: path.clone(),
                    source,
                })?;
        let content =
            storage
                .get_sync(uri.path().as_path())
                .map_err(|source| Error::CityGmlRead {
                    path: path.clone(),
                    source,
                })?;
        let xml = std::str::from_utf8(&content)
            .map_err(|source| Error::CityGmlNotUtf8 { path, source })?;
        self.check_xml(xml)
    }

    fn check_xml(&self, xml: &str) -> Result<Vec<ViolationRecord<'_>>, Error> {
        let mut members = MemberReader::new(self.profile.citygml.core_ns);
        let mut violations = Vec::new();
        let mut rule_error = None;
        let parsed = Parser::from(xml).for_each_event(|event| {
            let Some(doc) = members.push(event) else {
                return Ok(());
            };
            let Ok(root) = doc.get_root_element() else {
                return Ok(());
            };
            let member = Member::new(self.profile, &doc, root);
            self.check_member(&member, &mut violations).map_err(|e| {
                rule_error = Some(e);
                // Stops reading; the error of the rule is returned instead.
                fastxml::Error::InvalidOperation("a rule failed".into())
            })
        });
        if let Some(e) = rule_error {
            return Err(e.into());
        }
        // A document that is not well-formed is reported as L01 upstream; the
        // violations before the stop are kept, as the domain-of-definition
        // check keeps its findings.
        if let Err(e) = parsed {
            tracing::debug!(
                error = ?e,
                "RuleBasedValidator: stopped checking the city GML; the violations before the stop are kept"
            );
        }
        Ok(violations)
    }

    fn check_member<'r>(
        &'r self,
        member: &Member,
        violations: &mut Vec<ViolationRecord<'r>>,
    ) -> Result<(), rule::Error> {
        let city_object = member.city_object();
        let gml_id = city_object
            .as_ref()
            .and_then(|node| member.gml_id(node))
            .unwrap_or_default();
        let feature_type = city_object
            .as_ref()
            .filter(|node| {
                node.get_namespace_uri()
                    .is_some_and(|ns| self.profile.prefix_of(&ns).is_some())
            })
            .map(|node| node.get_name())
            .unwrap_or_default();
        for rule in &self.rules {
            for violation in rule.check(member)? {
                let at = violation.node.as_ref().unwrap_or(&violation.context);
                violations.push(ViolationRecord {
                    rule: &rule.id,
                    gml_id: gml_id.clone(),
                    feature_type: feature_type.clone(),
                    context_tag: member.shown_name(&violation.context),
                    context_gml_id: member.gml_id(&violation.context).unwrap_or_default(),
                    context_xpath: member.path(&violation.context, &violation.context),
                    tag: violation
                        .node
                        .as_ref()
                        .map(|node| member.shown_name(node))
                        .unwrap_or_default(),
                    xpath: member.path(at, &violation.context),
                    line: member.line(at, &violation.context),
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use serde_json::json;

    use super::{BoxedError, Value};
    use crate::plateau6::rule_based_validator::tests::utils::{
        build, building, city_model, member, rule_violations, run,
    };

    #[test]
    // The line of the offending element, of the context element when the rule
    // names none, and of the element of an offending attribute.
    fn test_line() -> Result<(), BoxedError> {
        let rules = json!([
            {"kind": "allowedChildren", "id": "A", "context": ".//bldg:Building", "property": "core:boundary", "allowed": ["con:WallSurface"]},
            {"kind": "count", "id": "C", "context": ".//bldg:Building", "select": "core:lod1Solid", "min": 1},
            {"kind": "count", "id": "X", "context": ".//bldg:BuildingRoom", "select": "@gml:id", "max": 0, "reportPer": "match"},
        ]);
        // The members start on lines 7 and 8.
        let content = city_model(
            &[
                building("bldg1", "<core:lod1Solid/>"),
                "\n".to_string(),
                building(
                    "bldg2",
                    r#"
<core:boundary>
  <con:RoofSurface gml:id="r1"/>
</core:boundary>
<b:buildingRoom>
  <b:BuildingRoom gml:id="room1"/>
</b:buildingRoom>"#,
                ),
            ]
            .concat(),
        );
        let outputs = run(rules, Some(&content))?;
        let lines: Vec<_> = outputs
            .iter()
            .filter(|(port, _)| port == "violations")
            .map(|(_, value)| (value["ruleId"].clone(), value["line"].clone()))
            .collect();
        assert_eq!(
            lines,
            vec![
                (json!("A"), json!(10)),
                (json!("C"), json!(8)),
                (json!("X"), json!(13)),
            ]
        );
        Ok(())
    }

    #[test]
    // Every rule has a count, zero included, in rule order.
    fn test_rule_violations_without_violations() -> Result<(), BoxedError> {
        let rules = json!([
            {"kind": "count", "id": "B", "context": ".//bldg:Building", "select": "core:lod1Solid", "max": 1},
            {"kind": "count", "id": "A", "context": ".//bldg:Building", "select": "core:lod2Solid", "max": 1},
        ]);
        let outputs = run(rules, Some(&city_model(&building("bldg1", ""))))?;
        assert_eq!(outputs.len(), 1);
        let counts = rule_violations(&outputs);
        assert_eq!(counts, json!({"B": 0, "A": 0}));
        let keys: Vec<_> = counts.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, vec!["B", "A"]);
        Ok(())
    }

    fn simple_rule() -> Value {
        json!([{"kind": "count", "id": "R", "context": ".//bldg:Building", "select": "core:lod1Solid", "min": 1}])
    }

    #[test]
    // A file that cannot be read goes to `rejected` without violations.
    fn test_rejected() -> Result<(), BoxedError> {
        let outputs = run(simple_rule(), None)?;
        let ports: Vec<_> = outputs.iter().map(|(port, _)| port.as_str()).collect();
        assert_eq!(ports, vec!["rejected"]);
        assert_eq!(outputs[0].1["name"], json!("f1.gml"));
        assert!(outputs[0].1.get("ruleViolations").is_none());
        Ok(())
    }

    #[test]
    // A file that is not well-formed keeps the violations before the stop.
    fn test_not_well_formed() -> Result<(), BoxedError> {
        let content = city_model(
            &[
                building("bldg1", ""),
                member("<b:Building></b:BuildingPart>"),
            ]
            .concat(),
        );
        let outputs = run(simple_rule(), Some(&content))?;
        let ports: Vec<_> = outputs.iter().map(|(port, _)| port.as_str()).collect();
        assert_eq!(ports, vec!["violations", "features"]);
        assert_eq!(rule_violations(&outputs), json!({"R": 1}));
        Ok(())
    }

    #[test]
    fn test_invalid_rules() {
        let invalid = [
            json!([{"kind": "count", "id": "R", "context": ".//bldg:Building[", "select": "x", "min": 1}]),
            json!([{"kind": "allowedChildren", "id": "R", "context": ".", "property": "core:boundary", "allowed": ["WallSurface"]}]),
            json!([{"kind": "allowedChildren", "id": "R", "context": ".", "property": "core:boundary", "allowed": ["foo:WallSurface"]}]),
            json!([{"kind": "count", "id": "R", "context": ".", "select": "x"}]),
            json!([{"kind": "count", "id": "R", "context": ".", "select": "x", "min": 0, "max": 0, "reportPer": "match"}]),
            json!([{"kind": "count", "id": "R", "context": ".", "select": "x", "min": 1, "reportPer": "match"}]),
            json!([
                {"kind": "count", "id": "R", "context": ".", "select": "x", "min": 1},
                {"kind": "count", "id": "R", "context": ".", "select": "y", "min": 1},
            ]),
        ];
        for rules in invalid {
            assert!(build(rules.clone()).is_err(), "{rules}");
        }
        assert!(build(simple_rule()).is_ok());
    }

    #[test]
    // A rule that cannot be evaluated stops the action instead of rejecting
    // the file.
    fn test_rule_evaluation_error() {
        let rules = json!([{"kind": "count", "id": "R", "context": ".//foo:Building", "select": "x", "min": 1}]);
        let content = city_model(&building("bldg1", ""));
        assert!(run(rules, Some(&content)).is_err());
        let rules = json!([{"kind": "count", "id": "R", "context": "count(.//bldg:Building)", "select": "x", "min": 1}]);
        assert!(run(rules, Some(&content)).is_err());
    }
}
