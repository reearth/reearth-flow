//! The rules of the validator, and their evaluation on a
//! `core:cityObjectMember`.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::fmt;

use fastxml::xpath::XPathResult;
use fastxml::{NodeType, Query, XmlDocument, XmlNode};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::common::PlateauProfile;

/// The identifier of a rule, reported with each of its violations.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash, JsonSchema)]
#[serde(transparent)]
pub(super) struct RuleId(String);

impl RuleId {
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// # Rule
/// A constraint the elements selected by `context` must satisfy. Every XPath
/// uses the standard prefixes of CityGML 3.0 and i-UR 4.0, whatever prefixes
/// the document binds.
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum RuleParam {
    /// # Allowed Children
    /// Requires each property of a context element to contain only elements of
    /// the allowed types; each property containing another type is one
    /// violation. A property that refers to its value by `xlink:href` is not
    /// checked.
    #[serde(rename_all = "camelCase")]
    AllowedChildren {
        /// # Rule ID
        /// Identifier reported with each violation of the rule.
        id: RuleId,
        /// # Context
        /// XPath selecting the elements to check, from the
        /// `core:cityObjectMember` element.
        context: String,
        /// # Property
        /// XPath selecting the properties to check, from each context element.
        property: String,
        /// # Allowed Types
        /// Prefixed names of the elements a property may contain, such as
        /// `con:WallSurface`.
        allowed: Vec<String>,
    },
    /// # Count
    /// Requires the number of nodes `select` finds from a context element to be
    /// within `min` and `max`.
    #[serde(rename_all = "camelCase")]
    Count {
        /// # Rule ID
        /// Identifier reported with each violation of the rule.
        id: RuleId,
        /// # Context
        /// XPath selecting the elements to check, from the
        /// `core:cityObjectMember` element.
        context: String,
        /// # Condition
        /// XPath evaluated as a boolean from each context element; only the
        /// elements for which it is true are checked. All are checked when
        /// omitted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        when: Option<String>,
        /// # Select
        /// XPath selecting the elements or attributes to count, from each
        /// context element.
        select: String,
        /// # Minimum
        /// Smallest number allowed. No lower bound when omitted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<usize>,
        /// # Maximum
        /// Largest number allowed. No upper bound when omitted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<usize>,
        /// # Report Per
        /// Whether a violation is counted once per context element or once per
        /// selected node.
        #[serde(default)]
        report_per: ReportPer,
    },
    /// # Referenced By
    /// Requires each context element to be referenced, directly or through one
    /// intermediate element, by a property in the same city object member. A
    /// property references the element it contains or the element whose
    /// `gml:id` its `xlink:href` names after `#`.
    #[serde(rename_all = "camelCase")]
    ReferencedBy {
        /// # Rule ID
        /// Identifier reported with each violation of the rule.
        id: RuleId,
        /// # Context
        /// XPath selecting the elements to check, from the
        /// `core:cityObjectMember` element.
        context: String,
        /// # Referrers
        /// XPaths selecting, from the `core:cityObjectMember` element, the
        /// properties that reference a context element directly.
        #[serde(default)]
        referrers: Vec<String>,
        /// # Indirect Referrers
        /// Paths that reference a context element through an intermediate
        /// element.
        #[serde(default)]
        via: Vec<IndirectReference>,
    },
    /// # No Mutual Reference
    /// Forbids a context element and an element it references through
    /// `forward` from referencing each other back through `backward`; each
    /// such pair is one violation.
    #[serde(rename_all = "camelCase")]
    NoMutualReference {
        /// # Rule ID
        /// Identifier reported with each violation of the rule.
        id: RuleId,
        /// # Context
        /// XPath selecting the elements to check, from the
        /// `core:cityObjectMember` element.
        context: String,
        /// # Forward Property
        /// XPath selecting, from each context element, the properties that
        /// reference the other element.
        forward: String,
        /// # Backward Property
        /// XPath selecting, from the other element, the properties that would
        /// reference the context element back.
        backward: String,
    },
}

/// # Indirect Reference
/// A reference through an intermediate element.
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct IndirectReference {
    /// # From
    /// XPath selecting, from the `core:cityObjectMember` element, the
    /// properties that reference the intermediate elements.
    from: String,
    /// # Then
    /// XPath selecting, from each intermediate element, the properties that
    /// reference a context element.
    then: String,
}

/// # Report Per
/// What one violation of a count rule stands for.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) enum ReportPer {
    /// # Context Element
    /// One violation for each context element whose count is out of range.
    #[default]
    Context,
    /// # Selected Node
    /// One violation for each selected node when the count exceeds `max`.
    /// Requires `max` and no `min`.
    Match,
}

/// An error of a rule, found when it is compiled or evaluated.
#[derive(thiserror::Error, Debug)]
pub(super) enum Error {
    #[error("rule {id}: invalid XPath `{xpath}`: {source}")]
    InvalidXPath {
        id: RuleId,
        xpath: String,
        #[source]
        source: Box<fastxml::Error>,
    },
    #[error("rule {id}: `{name}` is not a prefixed name of a known namespace")]
    UnknownName { id: RuleId, name: String },
    #[error("rule {id}: a count rule needs `min` or `max`")]
    CountWithoutBound { id: RuleId },
    #[error("rule {id}: `reportPer: match` needs `max` and no `min`")]
    MatchWithoutMaxOnly { id: RuleId },
    #[error("rule {id} is defined more than once")]
    DuplicateId { id: RuleId },
    #[error("rule {id}: failed to evaluate `{xpath}`: {source}")]
    Evaluation {
        id: RuleId,
        xpath: String,
        #[source]
        source: Box<fastxml::Error>,
    },
    #[error("rule {id}: `{xpath}` does not select nodes")]
    NotNodeSet { id: RuleId, xpath: String },
}

pub(super) type Result<T, E = Error> = std::result::Result<T, E>;

/// An XPath of a rule, compiled once with the standard prefixes bound.
#[derive(Clone)]
struct XPath {
    source: String,
    query: Query,
}

/// An element name in the standard prefix of its namespace.
#[derive(Clone)]
struct ElementName {
    prefix: &'static str,
    local: String,
}

/// A rule ready to evaluate.
#[derive(Clone)]
pub(super) struct Rule {
    pub(super) id: RuleId,
    context: XPath,
    check: Check,
}

#[derive(Clone)]
enum Check {
    AllowedChildren {
        property: XPath,
        allowed: Vec<ElementName>,
    },
    Count {
        when: Option<XPath>,
        select: XPath,
        min: Option<usize>,
        max: Option<usize>,
        report_per: ReportPer,
    },
    ReferencedBy {
        referrers: Vec<XPath>,
        via: Vec<(XPath, XPath)>,
    },
    NoMutualReference {
        forward: XPath,
        backward: XPath,
    },
}

/// A violation of a rule: `context` is the checked element, `node` the
/// offending element or attribute, if the rule names one.
pub(super) struct Violation {
    pub(super) context: XmlNode,
    pub(super) node: Option<XmlNode>,
}

/// Compiles the rules, rejecting a rule id used twice.
pub(super) fn compile_rules(profile: &PlateauProfile, params: Vec<RuleParam>) -> Result<Vec<Rule>> {
    let mut ids = HashSet::new();
    params
        .into_iter()
        .map(|param| {
            let rule = Rule::compile(profile, param)?;
            if !ids.insert(rule.id.clone()) {
                return Err(Error::DuplicateId { id: rule.id });
            }
            Ok(rule)
        })
        .collect()
}

impl Rule {
    fn compile(profile: &PlateauProfile, param: RuleParam) -> Result<Self> {
        let xpath = |id: &RuleId, source: String| -> Result<XPath> {
            let query = profile.namespaces().fold(
                Query::compile(&source).map_err(|e| Error::InvalidXPath {
                    id: id.clone(),
                    xpath: source.clone(),
                    source: Box::new(e),
                })?,
                |query, (prefix, uri)| query.namespace(prefix, uri),
            );
            Ok(XPath { source, query })
        };
        let (id, context, check) = match param {
            RuleParam::AllowedChildren {
                id,
                context,
                property,
                allowed,
            } => {
                let allowed = allowed
                    .into_iter()
                    .map(|name| element_name(profile, &id, name))
                    .collect::<Result<_>>()?;
                let check = Check::AllowedChildren {
                    property: xpath(&id, property)?,
                    allowed,
                };
                (id, context, check)
            }
            RuleParam::Count {
                id,
                context,
                when,
                select,
                min,
                max,
                report_per,
            } => {
                if min.is_none() && max.is_none() {
                    return Err(Error::CountWithoutBound { id });
                }
                if report_per == ReportPer::Match && (min.is_some() || max.is_none()) {
                    return Err(Error::MatchWithoutMaxOnly { id });
                }
                let check = Check::Count {
                    when: when.map(|when| xpath(&id, when)).transpose()?,
                    select: xpath(&id, select)?,
                    min,
                    max,
                    report_per,
                };
                (id, context, check)
            }
            RuleParam::ReferencedBy {
                id,
                context,
                referrers,
                via,
            } => {
                let check = Check::ReferencedBy {
                    referrers: referrers
                        .into_iter()
                        .map(|referrer| xpath(&id, referrer))
                        .collect::<Result<_>>()?,
                    via: via
                        .into_iter()
                        .map(|via| Ok((xpath(&id, via.from)?, xpath(&id, via.then)?)))
                        .collect::<Result<_>>()?,
                };
                (id, context, check)
            }
            RuleParam::NoMutualReference {
                id,
                context,
                forward,
                backward,
            } => {
                let check = Check::NoMutualReference {
                    forward: xpath(&id, forward)?,
                    backward: xpath(&id, backward)?,
                };
                (id, context, check)
            }
        };
        Ok(Self {
            context: xpath(&id, context)?,
            id,
            check,
        })
    }

    /// The violations of the rule in `member`.
    pub(super) fn check(&self, member: &Member) -> Result<Vec<Violation>> {
        let mut violations = Vec::new();
        let contexts = self.nodes(member, &self.context, &member.root)?;
        match &self.check {
            Check::AllowedChildren { property, allowed } => {
                for context in contexts {
                    for property in self.nodes(member, property, &context)? {
                        let offending = property
                            .get_child_elements()
                            .into_iter()
                            .find(|child| !allowed.iter().any(|name| member.has_name(child, name)));
                        if let Some(child) = offending {
                            violations.push(Violation {
                                context: context.clone(),
                                node: Some(child),
                            });
                        }
                    }
                }
            }
            Check::Count {
                when,
                select,
                min,
                max,
                report_per,
            } => {
                for context in contexts {
                    if let Some(when) = when
                        && !self.evaluate(member, when, &context)?.to_boolean()
                    {
                        continue;
                    }
                    let selected = self.nodes(member, select, &context)?;
                    let count = selected.len();
                    let too_few = min.is_some_and(|min| count < min);
                    let too_many = max.is_some_and(|max| count > max);
                    match report_per {
                        ReportPer::Context if too_few || too_many => violations.push(Violation {
                            context: context.clone(),
                            node: None,
                        }),
                        ReportPer::Match if too_many => {
                            violations.extend(selected.into_iter().map(|node| Violation {
                                context: context.clone(),
                                node: Some(node),
                            }))
                        }
                        _ => {}
                    }
                }
            }
            Check::ReferencedBy { referrers, via } => {
                let mut referenced = HashSet::new();
                for referrer in referrers {
                    for property in self.nodes(member, referrer, &member.root)? {
                        referenced.extend(member.referenced(&property).iter().map(XmlNode::id));
                    }
                }
                for (from, then) in via {
                    for property in self.nodes(member, from, &member.root)? {
                        for intermediate in member.referenced(&property) {
                            for property in self.nodes(member, then, &intermediate)? {
                                referenced
                                    .extend(member.referenced(&property).iter().map(XmlNode::id));
                            }
                        }
                    }
                }
                violations.extend(
                    contexts
                        .into_iter()
                        .filter(|context| !referenced.contains(&context.id()))
                        .map(|context| Violation {
                            context,
                            node: None,
                        }),
                );
            }
            Check::NoMutualReference { forward, backward } => {
                for context in contexts {
                    let mut reported = HashSet::new();
                    for property in self.nodes(member, forward, &context)? {
                        for other in member.referenced(&property) {
                            if reported.contains(&other.id()) {
                                continue;
                            }
                            let refers_back =
                                self.nodes(member, backward, &other)?.iter().any(|back| {
                                    member
                                        .referenced(back)
                                        .iter()
                                        .any(|node| node.id() == context.id())
                                });
                            if refers_back {
                                reported.insert(other.id());
                                violations.push(Violation {
                                    context: context.clone(),
                                    node: Some(other),
                                });
                            }
                        }
                    }
                }
            }
        }
        Ok(violations)
    }

    fn evaluate(&self, member: &Member, xpath: &XPath, from: &XmlNode) -> Result<XPathResult> {
        xpath
            .query
            .eval_from(member.doc, from)
            .map_err(|source| Error::Evaluation {
                id: self.id.clone(),
                xpath: xpath.source.clone(),
                source: Box::new(source),
            })
    }

    fn nodes(&self, member: &Member, xpath: &XPath, from: &XmlNode) -> Result<Vec<XmlNode>> {
        match self.evaluate(member, xpath, from)? {
            XPathResult::Nodes(nodes) => Ok(nodes),
            _ => Err(Error::NotNodeSet {
                id: self.id.clone(),
                xpath: xpath.source.clone(),
            }),
        }
    }
}

/// Parses a prefixed name of `allowed` into the standard prefix and the local
/// name.
fn element_name(profile: &PlateauProfile, id: &RuleId, name: String) -> Result<ElementName> {
    let unknown = || Error::UnknownName {
        id: id.clone(),
        name: name.clone(),
    };
    let (prefix, local) = name.split_once(':').ok_or_else(unknown)?;
    let prefix = profile
        .namespace(prefix)
        .and_then(|uri| profile.prefix_of(uri))
        .ok_or_else(unknown)?;
    Ok(ElementName {
        prefix,
        local: local.to_string(),
    })
}

/// A `core:cityObjectMember` the rules are evaluated on.
pub(super) struct Member<'a> {
    profile: &'a PlateauProfile,
    doc: &'a XmlDocument,
    /// The `core:cityObjectMember` element.
    pub(super) root: XmlNode,
    /// The elements with a `gml:id`, built when a rule first resolves an
    /// `xlink:href`.
    by_gml_id: OnceCell<HashMap<String, XmlNode>>,
}

impl<'a> Member<'a> {
    pub(super) fn new(profile: &'a PlateauProfile, doc: &'a XmlDocument, root: XmlNode) -> Self {
        Self {
            profile,
            doc,
            root,
            by_gml_id: OnceCell::new(),
        }
    }

    /// The city object of the member: its first child element.
    pub(super) fn city_object(&self) -> Option<XmlNode> {
        self.root.get_child_elements().into_iter().next()
    }

    pub(super) fn gml_id(&self, node: &XmlNode) -> Option<String> {
        node.get_attribute_ns("id", self.profile.citygml.gml_ns)
    }

    /// The name of `node` in the standard prefix of its namespace, or as the
    /// document writes it for a namespace the generation does not accept. An
    /// attribute is prefixed with `@`.
    pub(super) fn shown_name(&self, node: &XmlNode) -> String {
        let name = match node
            .get_namespace_uri()
            .and_then(|ns| self.profile.prefix_of(&ns))
        {
            Some(prefix) => format!("{prefix}:{}", node.get_name()),
            None => node.qname(),
        };
        if node.get_type() == NodeType::Attribute {
            format!("@{name}")
        } else {
            name
        }
    }

    /// The XPath of `node` from the city object of the member, such as
    /// `bldg:Building[@gml:id='b1']/core:boundary[2]/con:WallSurface[@gml:id='w1']`.
    /// An element is identified by its `gml:id`, or else by its position among
    /// the siblings of the same name when there are several. An attribute is
    /// placed under the first element, in document order from `context`, that
    /// has an attribute of the same name and value: the attribute nodes an
    /// XPath selects do not know their element.
    pub(super) fn path(&self, node: &XmlNode, context: &XmlNode) -> String {
        let mut steps = Vec::new();
        let mut current = Some(node.clone());
        if node.get_type() == NodeType::Attribute {
            steps.push(self.shown_name(node));
            current = self.owner_of_attribute(node, context);
        }
        while let Some(node) = current {
            if node.id() == self.root.id() {
                break;
            }
            steps.push(self.step(&node));
            current = node.get_parent();
        }
        steps.reverse();
        steps.join("/")
    }

    /// The step of the XPath of `element`, with the predicate that tells it
    /// from its siblings.
    fn step(&self, element: &XmlNode) -> String {
        let name = self.shown_name(element);
        if let Some(id) = self.gml_id(element) {
            let quote = if id.contains('\'') { '"' } else { '\'' };
            return format!("{name}[@gml:id={quote}{id}{quote}]");
        }
        let Some(parent) = element.get_parent() else {
            return name;
        };
        let same_name: Vec<_> = parent
            .get_child_elements()
            .into_iter()
            .filter(|sibling| {
                sibling.get_name() == element.get_name()
                    && sibling.get_namespace_uri() == element.get_namespace_uri()
            })
            .collect();
        match same_name
            .iter()
            .position(|sibling| sibling.id() == element.id())
        {
            Some(index) if same_name.len() > 1 => format!("{name}[{}]", index + 1),
            _ => name,
        }
    }

    /// The line of `node` in the city GML; an attribute takes the line of its
    /// element, found as in [`Self::path`].
    pub(super) fn line(&self, node: &XmlNode, context: &XmlNode) -> Option<usize> {
        if node.get_type() == NodeType::Attribute {
            self.owner_of_attribute(node, context)?.line()
        } else {
            node.line()
        }
    }

    fn owner_of_attribute(&self, attribute: &XmlNode, context: &XmlNode) -> Option<XmlNode> {
        let name = attribute.get_name();
        let ns = attribute.get_namespace_uri().unwrap_or_default();
        let value = attribute.get_content();
        let mut stack = vec![context.clone()];
        while let Some(element) = stack.pop() {
            if element.get_attribute_ns(&name, &ns) == value {
                return Some(element);
            }
            let mut children = element.get_child_elements();
            children.reverse();
            stack.extend(children);
        }
        None
    }

    fn has_name(&self, node: &XmlNode, name: &ElementName) -> bool {
        node.get_name() == name.local
            && node
                .get_namespace_uri()
                .and_then(|ns| self.profile.prefix_of(&ns))
                == Some(name.prefix)
    }

    /// The elements `property` references: those it contains, and the one
    /// whose `gml:id` its `xlink:href` names after `#`. A reference to another
    /// file is not followed.
    fn referenced(&self, property: &XmlNode) -> Vec<XmlNode> {
        let mut nodes = property.get_child_elements();
        let href = self
            .profile
            .namespace("xlink")
            .and_then(|xlink| property.get_attribute_ns("href", xlink));
        if let Some(target) = href
            .as_deref()
            .and_then(|href| href.strip_prefix('#'))
            .and_then(|id| self.by_gml_id().get(id))
        {
            nodes.push(target.clone());
        }
        nodes
    }

    fn by_gml_id(&self) -> &HashMap<String, XmlNode> {
        self.by_gml_id.get_or_init(|| {
            let mut by_gml_id = HashMap::new();
            let mut stack = vec![self.root.clone()];
            while let Some(node) = stack.pop() {
                if let Some(id) = self.gml_id(&node) {
                    by_gml_id.entry(id).or_insert_with(|| node.clone());
                }
                stack.extend(node.get_child_elements());
            }
            by_gml_id
        })
    }
}
