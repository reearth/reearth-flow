//! The tree of city objects one feature is written as.
//!
//! A feature read from CityGML carries its nested objects twice: their
//! geometry as members keyed by owner, and their data in the attribute tree,
//! nested as in the source. This module takes the nested objects out of the
//! attribute tree ([`split_nested_objects`]) and joins the two by key into one
//! tree of [`ObjectNode`]s ([`build_feature_objects`]). An object that cannot
//! be nested is returned as an orphan, to be written top-level. Across the
//! write, [`join`] then nests each feature under the object its parent key
//! names, which is another feature or an object nested in one.

use std::collections::{HashMap, HashSet};

use reearth_flow_citygml::schema::{CityGmlVersion, QName, SchemaSet};
use reearth_flow_diagnostics::ErrorCode;
use reearth_flow_types::{AttributeValue, Attributes};

use super::classes::{CityClass, ClassResolver, Prefixes, class_of_element};
use super::model::{GeometryEntry, GmlElement, GmlSolid, GmlSurface, NestedObject, ObjectNode};
use super::placement::{self, Placed, is_city_object};
use super::properties::{Skip, XmlProperty, with_gml_ids};
use super::writer::is_ncname;

const XLINK_HREF: &str = "xlink:href";

/// A property left empty where the reader took out an object it extracted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptiedHolder {
    pub property: QName,
    /// Whether the feature itself holds the property, rather than an object
    /// nested in it that was not extracted.
    pub own: bool,
}

/// A nested city object taken out of the attribute tree.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeObject {
    /// The property the source wrapped the object in, such as `bldg:boundedBy`.
    pub wrapper: QName,
    /// The object element, without the objects nested in it.
    pub element: XmlProperty,
    pub children: Vec<TreeObject>,
}

/// Takes the nested city objects out of `properties`. Returns the properties
/// left for placement and the objects, each with its own nested objects.
///
/// A reference property holding a city object, such as a group's
/// `grp:groupMember`, holds a copy: the reader inlines the object an
/// `xlink:href` named. It is turned back into a link to that object
/// ([`as_link`]), which the write resolves against the objects it writes.
pub fn split_nested_objects(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    properties: Vec<XmlProperty>,
) -> (Vec<XmlProperty>, Vec<TreeObject>) {
    let mut remaining = Vec::new();
    let mut tree = Vec::new();
    for property in properties {
        let wrapper = property.qname(prefixes);
        let holds_object = property
            .children
            .iter()
            .any(|child| is_city_object(schema, prefixes, &child.qname(prefixes)));
        if is_reference(prefixes, &wrapper) {
            remaining.push(if holds_object {
                as_link(schema, prefixes, property)
            } else {
                link_nested_references(schema, prefixes, property)
            });
            continue;
        }
        if !holds_object {
            remaining.push(link_nested_references(schema, prefixes, property));
            continue;
        }
        // The wrapper goes: the writer writes it around the object itself.
        for mut child in property.children {
            if !is_city_object(schema, prefixes, &child.qname(prefixes)) {
                continue;
            }
            let (rest, children) =
                split_nested_objects(schema, prefixes, std::mem::take(&mut child.children));
            child.children = rest;
            tree.push(TreeObject {
                wrapper: wrapper.clone(),
                element: child,
                children,
            });
        }
    }
    (remaining, tree)
}

/// Under 3.0, `property` with every reference property in its data that holds
/// a copy of a city object turned into a link ([`as_link`]), at any depth,
/// such as the member inside a group's `grp:Role`. Under 2.0 `property` is
/// returned as it is, so a copy nested in data stays inline.
fn link_nested_references(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    mut property: XmlProperty,
) -> XmlProperty {
    if prefixes.version() != CityGmlVersion::V3 {
        return property;
    }
    property.children = std::mem::take(&mut property.children)
        .into_iter()
        .map(|child| {
            let holds_object = child
                .children
                .iter()
                .any(|inner| is_city_object(schema, prefixes, &inner.qname(prefixes)));
            if holds_object && is_reference(prefixes, &child.qname(prefixes)) {
                as_link(schema, prefixes, child)
            } else {
                link_nested_references(schema, prefixes, child)
            }
        })
        .collect();
    property
}

/// `property`, a reference property holding a copy of a city object, as an
/// empty element with an `xlink:href` to the copy's `gml:id`, keeping its own
/// XML attributes, such as a group member's `role`. A copy without a `gml:id`
/// cannot be linked to, so the property is returned as it is, and placement
/// leaves it out and reports it as before.
fn as_link(schema: &SchemaSet, prefixes: &Prefixes, mut property: XmlProperty) -> XmlProperty {
    let target = property
        .children
        .iter()
        .find(|child| is_city_object(schema, prefixes, &child.qname(prefixes)))
        .and_then(|object| object.attr("gml:id"))
        .filter(|id| !id.is_empty())
        .map(|id| format!("#{id}"));
    let Some(href) = target else {
        return property;
    };
    property.children.clear();
    property.text = None;
    property.attrs.retain(|(name, _)| name != XLINK_HREF);
    property.attrs.push((XLINK_HREF.to_owned(), href));
    property
}

/// Whether `property` refers to a city object rather than nesting it, in
/// `prefixes`' CityGML version: `core:generalizesTo`, `grp:parent` and
/// `grp:groupMember`, plus `core:relatedTo` in 3.0, so these never place a
/// nested object. In 3.0 the outer `grp:groupMember` and `core:relatedTo`
/// hold a `grp:Role` or `core:CityObjectRelation`, which refers to the object
/// through an inner property of the same name.
pub fn is_reference(prefixes: &Prefixes, property: &QName) -> bool {
    let profile = prefixes.profile();
    let namespace = property.namespace.as_str();
    match property.local.as_str() {
        "generalizesTo" => namespace == profile.core,
        "parent" | "groupMember" => namespace == profile.group,
        "relatedTo" => namespace == profile.core && profile.version == CityGmlVersion::V3,
        _ => false,
    }
}

/// Whether `element` is a city object group: `grp:CityObjectGroup`, or an
/// element that substitutes for it, such as an ADE's group class.
pub fn is_group(schema: &SchemaSet, prefixes: &Prefixes, element: &QName) -> bool {
    let group = QName::new(prefixes.profile().group, "CityObjectGroup");
    let mut current = element.clone();
    // A substitution chain is short; the bound only guards a cyclic schema.
    for _ in 0..32 {
        if current == group {
            return true;
        }
        match schema.substitution_group(&current) {
            Some(head) => current = head.clone(),
            None => return false,
        }
    }
    false
}

/// The `gml:id` an `xlink:href` names in the same document: `#id` gives
/// `id`. A link into another document, or anything else, gives `None`.
pub fn local_link_target(href: &str) -> Option<&str> {
    href.strip_prefix('#').filter(|id| !id.is_empty())
}

/// The slot of `parent`'s class that nests a `child`, and the property
/// declared there. Reference properties never do.
pub fn containment_slot(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    parent: &QName,
    child: &QName,
) -> Option<(usize, QName)> {
    containment_slot_via(schema, prefixes, parent, child, None)
}

/// [`containment_slot`], taking the slot declared as `wrapper` when that one
/// can hold `child`.
///
/// The first slot that can hold a child is not always the one the source
/// used. In CityGML 2.0 each class nests a given child through one property,
/// but an ADE may declare a broader one ahead of it: i-UR's `urf:target`, on
/// every urban function and typed for any city object, precedes
/// `urf:districtDevelopmentPlan`. Both are valid, so the schema gate cannot
/// tell them apart; only the source's own wrapper keeps the meaning.
pub fn containment_slot_via(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    parent: &QName,
    child: &QName,
    wrapper: Option<&QName>,
) -> Option<(usize, QName)> {
    let class = schema.class_for_element(parent)?;
    let holding: Vec<(usize, QName)> = schema
        .slots_holding(parent, child)
        .into_iter()
        .filter_map(|index| {
            let property = class.slots()[index].declared.clone()?;
            (!is_reference(prefixes, &property)).then_some((index, property))
        })
        .collect();
    let preferred =
        wrapper.and_then(|wrapper| holding.iter().position(|(_, property)| property == wrapper));
    holding.into_iter().nth(preferred.unwrap_or(0))
}

/// Which properties nest a city object in which classes, each worked out
/// once per write.
#[derive(Debug, Default)]
pub struct ContainmentProperties {
    known: HashMap<(QName, QName), bool>,
}

impl ContainmentProperties {
    /// Whether `property`, in an object of class `parent`, is one that nests
    /// a city object, such as `bldg:opening` in a wall surface. Reference
    /// properties never are.
    pub fn holds_objects(
        &mut self,
        schema: &SchemaSet,
        prefixes: &Prefixes,
        parent: &QName,
        property: &QName,
    ) -> bool {
        let key = (parent.clone(), property.clone());
        if let Some(&holds) = self.known.get(&key) {
            return holds;
        }
        let holds = !is_reference(prefixes, property)
            && schema.class_for_element(parent).is_some_and(|class| {
                let slots: Vec<usize> = class
                    .slots()
                    .iter()
                    .enumerate()
                    .filter(|(_, slot)| slot.declared.as_ref() == Some(property))
                    .map(|(index, _)| index)
                    .collect();
                !slots.is_empty()
                    && schema.global_elements().any(|element| {
                        is_city_object(schema, prefixes, element)
                            && schema
                                .slots_holding(parent, element)
                                .iter()
                                .any(|slot| slots.contains(slot))
                    })
            });
        self.known.insert(key, holds);
        holds
    }
}

/// One feature, ready to be built into its object tree.
#[derive(Debug, Clone)]
pub struct FeatureParts {
    /// The feature's index in the write.
    pub source: usize,
    pub class: CityClass,
    pub gml_id: Option<String>,
    /// The key of the object the feature itself nests under.
    pub parent_key: Option<String>,
    /// The `gml:id` of the top-level object of the document the feature was
    /// extracted from, which tells copies of one feature apart from features
    /// that only share a key.
    pub document_root: Option<String>,
    pub geometries: Vec<GeometryEntry>,
    /// The feature's own properties, placed in its class.
    pub properties: Vec<Placed>,
    /// The nested objects of its attribute tree.
    pub tree: Vec<TreeObject>,
    /// The keys of the objects its attribute tree holds through a reference
    /// property, such as a group's `grp:groupMember`, at any depth.
    pub referenced: HashSet<String>,
    /// The city object holding each keyed object of its attribute tree that
    /// is not a city object ([`data_owners`]).
    pub data_owners: HashMap<String, Option<String>>,
    /// The empty properties in the feature that can nest a city object, which
    /// is where the reader took out the objects it extracted, in source order.
    pub emptied_holders: Vec<EmptiedHolder>,
}

/// One feature's object tree.
#[derive(Debug, Clone)]
pub struct FeatureObjects {
    pub key: Option<String>,
    pub parent_key: Option<String>,
    pub document_root: Option<String>,
    /// See [`FeatureParts::emptied_holders`].
    pub emptied_holders: Vec<EmptiedHolder>,
    pub root: ObjectNode,
    /// Objects that could not be nested, to be written top-level.
    pub orphans: Vec<ObjectNode>,
    /// The codes to report against the feature.
    pub reports: HashSet<ErrorCode>,
}

/// The feature itself, always node 0.
const ROOT: usize = 0;

/// One object while the tree is built.
struct Node {
    /// `None` for an object that names no city-object class; it is folded
    /// into the nearest object above it that has one.
    class: Option<CityClass>,
    key: Option<String>,
    /// The object's own data, for an object read from the attribute tree.
    data: Option<Vec<XmlProperty>>,
    /// The property the source wrapped the object in, for an object read
    /// from the attribute tree.
    wrapper: Option<QName>,
    /// `None` for the root.
    parent: Option<usize>,
    geometries: Vec<GeometryEntry>,
    /// Under 3.0, the repeats of objects held elsewhere in the tree that this
    /// object held, each to be written as a link.
    links: Vec<RepeatLink>,
    /// Cleared when the node is dropped or folded.
    kept: bool,
}

/// A repeat of an object, left out of the tree where it occurred.
struct RepeatLink {
    /// The property the source wrapped the repeat in.
    wrapper: QName,
    /// The repeat's class element, if it names a city-object class.
    element: Option<QName>,
    key: String,
}

impl Node {
    fn tree(class: Option<CityClass>, wrapper: QName, element: XmlProperty, parent: usize) -> Self {
        let XmlProperty {
            attrs, children, ..
        } = element;
        // The writer writes the object element itself, so of its XML
        // attributes only the identity is kept, as the key.
        let id = attrs
            .into_iter()
            .find(|(name, _)| name == "gml:id")
            .map(|(_, id)| id);
        Self {
            class,
            key: id,
            data: Some(children),
            wrapper: Some(wrapper),
            parent: Some(parent),
            geometries: Vec::new(),
            links: Vec::new(),
            kept: true,
        }
    }
}

/// Builds one feature's object tree from the nested objects of its attribute
/// tree and its geometry members.
///
/// Objects are matched by `gml:id` alone. Each member goes onto the attribute
/// tree's object its owner's `gml:id` names, or onto the city object whose
/// data holds the owner, such as an ADE object owning geometry inside a wall.
/// A member whose owner matches nothing goes onto the feature, and is
/// reported when the owner is another object: an owner without a `gml:id`, or
/// one the attribute tree does not hold, as when the reader does not hoist `gml:id`. An
/// object that is not a city object is folded into the nearest object above
/// it that is. Objects their parent cannot hold are returned as orphans, and
/// reported.
pub fn build_feature_objects(
    parts: FeatureParts,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    classes: &mut ClassResolver,
) -> FeatureObjects {
    let FeatureParts {
        source,
        class,
        gml_id,
        parent_key,
        document_root,
        geometries,
        properties,
        tree,
        referenced,
        data_owners,
        emptied_holders,
    } = parts;
    let mut reports = HashSet::new();

    // Nodes: the feature, then the attribute tree's objects in pre-order.
    let mut nodes = vec![Node {
        class: Some(class),
        key: gml_id.clone(),
        data: None,
        wrapper: None,
        parent: None,
        geometries: Vec::new(),
        links: Vec::new(),
        kept: true,
    }];
    let mut index: HashMap<String, usize> = HashMap::new();
    if let Some(id) = &gml_id {
        index.insert(id.clone(), ROOT);
    }
    let mut repeats = Repeats::new(&tree, prefixes.version() == CityGmlVersion::V3);
    add_tree_objects(
        &mut nodes,
        &mut index,
        &mut repeats,
        tree,
        ROOT,
        schema,
        prefixes,
    );
    // Under 3.0 each repeat is linked or reported where it is built.
    if !repeats.collapsed.is_empty() && prefixes.version() != CityGmlVersion::V3 {
        reports.insert(ErrorCode::CitygmlDuplicateObjectNotWritten);
    }

    // The geometry of an object the feature holds only through a reference,
    // such as a group's member, belongs to that object, which is written
    // where it lives. The reference itself is reported where it is placed.
    let geometries = without_referenced(geometries, &referenced, &index);

    for entry in geometries {
        let key = entry.owner.key.as_deref();
        // `matched` is whether the object the owner names receives the
        // geometry, which keeps the key; otherwise the key is cleared below.
        let (target, matched) = match (
            key.and_then(|key| index.get(key)),
            key.and_then(|key| data_owners.get(key)),
        ) {
            (Some(&node), _) => (node, true),
            (None, Some(holder)) => (
                holder
                    .as_deref()
                    .and_then(|holder| index.get(holder).copied())
                    .unwrap_or(ROOT),
                false,
            ),
            (None, None) => {
                reports.extend(report_unmatched_owner(
                    &entry,
                    &nodes[ROOT],
                    schema,
                    prefixes,
                    classes,
                ));
                (ROOT, false)
            }
        };
        // The reader emits a repeated object's geometry once per occurrence,
        // so the occurrences left out leave exact repeats behind.
        let repeated = key.is_some_and(|key| repeats.collapsed.contains(key));
        let mut entry = entry;
        if !matched {
            // Geometry written on another object than its owner's is that
            // object's own, so it keeps no key that names an object not written.
            // Cleared before the repeat check so both sides compare alike.
            entry.owner.key = None;
        }
        if repeated && nodes[target].geometries.contains(&entry) {
            continue;
        }
        nodes[target].geometries.push(entry);
    }

    // Fold every object that is not a city object.
    for node in 1..nodes.len() {
        if nodes[node].class.is_some() {
            continue;
        }
        let target = nearest_classed_ancestor(&nodes, node);
        if nodes[node]
            .data
            .as_ref()
            .is_some_and(|data| !data.is_empty())
        {
            reports.insert(ErrorCode::CitygmlNestedObjectNotWritten);
        }
        let mut entries = std::mem::take(&mut nodes[node].geometries);
        // The geometry is the ancestor's own from here on, as above.
        for entry in &mut entries {
            entry.owner.key = None;
        }
        nodes[target].geometries.extend(entries);
        let links = std::mem::take(&mut nodes[node].links);
        nodes[target].links.extend(links);
        for other in nodes.iter_mut() {
            if other.parent == Some(node) {
                other.parent = Some(target);
            }
        }
        nodes[node].kept = false;
    }

    // Place each object in its parent, in pre-order, then build the orphans.
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (node, entry) in nodes.iter().enumerate().skip(1) {
        if entry.kept
            && let Some(parent) = entry.parent
        {
            children[parent].push(node);
        }
    }
    let mut builder = Builder {
        schema,
        prefixes,
        source,
        nodes,
        children,
        root_properties: Some(properties),
        root_gml_id: gml_id.clone(),
        orphans: Vec::new(),
        reports,
    };
    let root = builder.object(ROOT);
    let mut built: Vec<(usize, ObjectNode)> = Vec::new();
    while let Some(node) = builder.orphans.pop() {
        built.push((node, builder.object(node)));
    }
    built.sort_by_key(|(node, _)| *node);

    FeatureObjects {
        key: gml_id,
        parent_key,
        document_root,
        emptied_holders,
        root,
        orphans: built.into_iter().map(|(_, object)| object).collect(),
        reports: builder.reports,
    }
}

/// The codes to report for a member whose owner `gml:id` matches no object,
/// written on the feature: the owner is a nested object the attribute tree
/// carries no key for, unless the member names no key and the feature's own
/// class. An owner type that names nothing, such as a misspelling, is
/// reported as such. An owner that is not a city object, such as an ADE
/// object left out of `adeSchemas`, is folded onto the feature by design.
fn report_unmatched_owner(
    entry: &GeometryEntry,
    root: &Node,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    classes: &mut ClassResolver,
) -> Vec<ErrorCode> {
    let mut codes = Vec::new();
    let class = match entry.owner.feature_type.as_deref() {
        Some(value) => {
            let class = classes.class_of(value);
            if class.is_none() && names_no_element(value, schema, prefixes) {
                codes.push(ErrorCode::CitygmlUnknownFeatureType);
            }
            class
        }
        None => None,
    };
    let another_object = entry.owner.key.is_some()
        || class.is_some_and(|class| {
            root.class.as_ref().map(|own| &own.element) != Some(&class.element)
        });
    if another_object {
        codes.push(ErrorCode::CitygmlNestedDataNotMatched);
    }
    codes
}

/// Objects the attribute tree holds more than once, as when the reader
/// inlines an `xlink:href` to an object of the same feature. Under 2.0 the
/// first occurrence is kept; under 3.0 the shallowest is, then the first, and
/// each other one becomes a link ([`RepeatLink`]).
struct Repeats {
    /// Keys met more than once in the tree.
    keys: HashSet<String>,
    /// Under 3.0, per repeated key, the depth of its shallowest occurrence and
    /// the first occurrence at that depth, which is the one kept.
    shallowest: HashMap<String, (usize, TreeObject)>,
    /// The occurrence kept of each repeated key, once it is met.
    first: HashMap<String, TreeObject>,
    /// Keys of the objects in the occurrences left out, nested ones included.
    collapsed: HashSet<String>,
}

impl Repeats {
    fn new(tree: &[TreeObject], shallowest_kept: bool) -> Self {
        fn count<'a>(
            tree: &'a [TreeObject],
            depth: usize,
            seen: &mut HashMap<&'a str, usize>,
            shallowest: &mut HashMap<&'a str, (usize, &'a TreeObject)>,
        ) {
            for object in tree {
                if let Some(key) = object.element.attr("gml:id") {
                    *seen.entry(key).or_insert(0) += 1;
                    let best = shallowest.entry(key).or_insert((depth, object));
                    if depth < best.0 {
                        *best = (depth, object);
                    }
                }
                count(&object.children, depth + 1, seen, shallowest);
            }
        }
        let mut seen = HashMap::new();
        let mut shallowest = HashMap::new();
        count(tree, 0, &mut seen, &mut shallowest);
        let keys: HashSet<String> = seen
            .into_iter()
            .filter(|&(_, n)| n > 1)
            .map(|(key, _)| key.to_owned())
            .collect();
        let shallowest = if shallowest_kept {
            shallowest
                .into_iter()
                .filter(|(key, _)| keys.contains(*key))
                .map(|(key, (depth, object))| (key.to_owned(), (depth, object.clone())))
                .collect()
        } else {
            HashMap::new()
        };
        Self {
            keys,
            shallowest,
            first: HashMap::new(),
            collapsed: HashSet::new(),
        }
    }

    /// Whether `object`, at `depth` in the tree, repeats the occurrence kept
    /// exactly, in whatever wrapper, so it is one object written twice rather
    /// than two objects sharing a key. A repeat's keys are recorded so the
    /// geometry it repeats is dropped with it.
    fn is_repeat(&mut self, object: &TreeObject, depth: usize) -> bool {
        fn collect(object: &TreeObject, keys: &mut HashSet<String>) {
            if let Some(key) = object.element.attr("gml:id") {
                keys.insert(key.to_owned());
            }
            for child in &object.children {
                collect(child, keys);
            }
        }
        fn same(a: &TreeObject, b: &TreeObject) -> bool {
            a.element == b.element && a.children == b.children
        }
        let Some(key) = object.element.attr("gml:id") else {
            return false;
        };
        if !self.keys.contains(key) {
            return false;
        }
        if let Some(first) = self.first.get(key) {
            if same(first, object) {
                collect(object, &mut self.collapsed);
                return true;
            }
            return false;
        }
        match self.shallowest.get(key) {
            // The first occurrence met at the shallowest depth is the one kept.
            Some((kept_depth, kept)) if same(kept, object) => {
                if depth == *kept_depth {
                    self.first.insert(key.to_owned(), object.clone());
                    false
                } else {
                    collect(object, &mut self.collapsed);
                    true
                }
            }
            Some(_) => false,
            None => {
                self.first.insert(key.to_owned(), object.clone());
                false
            }
        }
    }
}

fn add_tree_objects(
    nodes: &mut Vec<Node>,
    index: &mut HashMap<String, usize>,
    repeats: &mut Repeats,
    tree: Vec<TreeObject>,
    parent: usize,
    schema: &SchemaSet,
    prefixes: &Prefixes,
) {
    // The depth of `tree` in the attribute tree, objects the feature holds itself at 0.
    let depth = std::iter::successors(nodes[parent].parent, |&node| nodes[node].parent).count();
    for object in tree {
        if repeats.is_repeat(&object, depth) {
            if prefixes.version() == CityGmlVersion::V3
                && let Some(key) = object.element.attr("gml:id")
            {
                let element = class_of_element(&object.element.qname(prefixes), prefixes, schema)
                    .map(|class| class.element);
                nodes[parent].links.push(RepeatLink {
                    wrapper: object.wrapper,
                    element,
                    key: key.to_owned(),
                });
            }
            continue;
        }
        let class = class_of_element(&object.element.qname(prefixes), prefixes, schema);
        let node = nodes.len();
        nodes.push(Node::tree(class, object.wrapper, object.element, parent));
        if let Some(key) = &nodes[node].key {
            index.entry(key.clone()).or_insert(node);
        }
        add_tree_objects(
            nodes,
            index,
            repeats,
            object.children,
            node,
            schema,
            prefixes,
        );
    }
}

/// `geometries` without the members of objects held through a reference: a
/// member whose owner is `referenced` and not an object the feature holds
/// itself.
fn without_referenced(
    geometries: Vec<GeometryEntry>,
    referenced: &HashSet<String>,
    held: &HashMap<String, usize>,
) -> Vec<GeometryEntry> {
    geometries
        .into_iter()
        .filter(|entry| {
            entry
                .owner
                .key
                .as_deref()
                .is_none_or(|key| held.contains_key(key) || !referenced.contains(key))
        })
        .collect()
}

/// The `gml:id`s of every object `attributes` holds
/// through a reference property, such as `core:generalizesTo`, at any depth.
///
/// Read from the attributes themselves rather than the properties built from
/// them, as a reference property may be in a namespace the writer does not
/// bind, such as the group module's, and so never become a property. Such a
/// prefix is matched by the name the prefixes' CityGML version gives its namespace.
pub fn referenced_keys(attributes: &Attributes, prefixes: &Prefixes) -> HashSet<String> {
    let mut keys = HashSet::new();
    collect_referenced(attributes, false, prefixes, &mut keys);
    keys
}

fn collect_referenced(
    map: &Attributes,
    referenced: bool,
    prefixes: &Prefixes,
    keys: &mut HashSet<String>,
) {
    for (name, item, id) in with_gml_ids(map) {
        let referenced = referenced || is_reference_name(name, prefixes);
        if let (true, Some(id)) = (referenced, id) {
            keys.insert(id.to_owned());
        }
        if let AttributeValue::Map(child) = item {
            collect_referenced(child, referenced, prefixes, keys);
        }
    }
}

/// The city object holding each object of `attributes` that has a `gml:id`
/// and is not a city object, such as an ADE object, by the object's
/// `gml:id`: the `gml:id` of the nearest city object around it that has one,
/// or `None` for the feature itself.
/// Objects held through a reference property are left out.
///
/// Read from the attributes themselves, like [`referenced_keys`], so an
/// object whose namespace the writer does not bind, such as an ADE left out
/// of `adeSchemas`, still names its holder: the geometry it owns is written
/// on that city object, as the object itself is not.
pub fn data_owners(
    attributes: &Attributes,
    schema: &SchemaSet,
    prefixes: &Prefixes,
) -> HashMap<String, Option<String>> {
    let mut owners = HashMap::new();
    collect_data_owners(attributes, None, schema, prefixes, &mut owners);
    owners
}

fn collect_data_owners(
    map: &Attributes,
    holder: Option<&str>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    owners: &mut HashMap<String, Option<String>>,
) {
    for (name, item, key) in with_gml_ids(map) {
        if is_reference_name(name, prefixes) {
            continue;
        }
        let city_object = name
            .split_once(':')
            .and_then(|(prefix, local)| {
                prefixes
                    .namespace(prefix)
                    .map(|namespace| QName::new(namespace, local))
            })
            .is_some_and(|element| is_city_object(schema, prefixes, &element));
        let holder = match (city_object, key) {
            (true, Some(key)) => Some(key),
            (false, Some(key)) => {
                owners
                    .entry(key.to_owned())
                    .or_insert(holder.map(str::to_owned));
                holder
            }
            (_, None) => holder,
        };
        if let AttributeValue::Map(child) = item {
            collect_data_owners(child, holder, schema, prefixes, owners);
        }
    }
}

/// Whether an attribute named `prefix:local` is a reference property.
fn is_reference_name(name: &str, prefixes: &Prefixes) -> bool {
    let Some((prefix, local)) = name.split_once(':') else {
        return false;
    };
    let profile = prefixes.profile();
    let namespace = prefixes.namespace(prefix).or(match prefix {
        "core" => Some(profile.core),
        "grp" => Some(profile.group),
        _ => None,
    });
    namespace.is_some_and(|namespace| is_reference(prefixes, &QName::new(namespace, local)))
}

/// Whether an owner type that resolved to no class names nothing at all: a
/// bare name, or a bound prefix with a local name the schema does not
/// declare, such as a misspelling. An unbound prefix, such as an ADE left out
/// of `adeSchemas`, and a declared element that is not a city object are
/// owners the writer folds by design.
fn names_no_element(value: &str, schema: &SchemaSet, prefixes: &Prefixes) -> bool {
    let Some((prefix, local)) = value.split_once(':') else {
        return true;
    };
    let Some(namespace) = prefixes.namespace(prefix) else {
        return false;
    };
    let element = QName::new(namespace, local);
    !schema.global_elements().any(|known| *known == element)
}

/// The nearest node above `node` with a class, or the root. A parent key
/// that names no node, or a chain that never reaches one, ends at the root.
fn nearest_classed_ancestor(nodes: &[Node], node: usize) -> usize {
    let mut current = nodes[node].parent;
    for _ in 0..nodes.len() {
        match current {
            Some(parent) if nodes[parent].kept && nodes[parent].class.is_some() => return parent,
            Some(parent) => current = nodes[parent].parent,
            None => break,
        }
    }
    ROOT
}

struct Builder<'a> {
    schema: &'a SchemaSet,
    prefixes: &'a Prefixes,
    source: usize,
    nodes: Vec<Node>,
    children: Vec<Vec<usize>>,
    root_properties: Option<Vec<Placed>>,
    root_gml_id: Option<String>,
    orphans: Vec<usize>,
    reports: HashSet<ErrorCode>,
}

impl Builder<'_> {
    /// `node` and everything nested in it. A child its class cannot hold is
    /// queued as an orphan instead.
    fn object(&mut self, node: usize) -> ObjectNode {
        let class = self.nodes[node]
            .class
            .clone()
            .unwrap_or_else(|| CityClass::generic(self.prefixes.version()));
        let mut nested = Vec::new();
        for child in std::mem::take(&mut self.children[node]) {
            let child_class = self.nodes[child]
                .class
                .as_ref()
                .map(|class| class.element.clone());
            let wrapper = self.nodes[child].wrapper.as_ref();
            match child_class.and_then(|element| {
                containment_slot_via(
                    self.schema,
                    self.prefixes,
                    &class.element,
                    &element,
                    wrapper,
                )
            }) {
                Some((slot, property)) => nested.push(NestedObject {
                    slot,
                    property,
                    object: self.object(child),
                }),
                None => {
                    self.reports.insert(ErrorCode::CitygmlParentCannotHold);
                    self.orphans.push(child);
                }
            }
        }

        let mut properties = if node == ROOT {
            self.root_properties.take().unwrap_or_default()
        } else {
            match self.nodes[node].data.take() {
                Some(data) => {
                    let (placed, skipped) =
                        placement::place(self.schema, self.prefixes, &class.element, data);
                    self.reports.extend(skipped.into_iter().map(Skip::code));
                    placed
                }
                None => Vec::new(),
            }
        };
        let links = std::mem::take(&mut self.nodes[node].links);
        let mut linked = HashSet::new();
        for link in &links {
            let slot = link.element.as_ref().and_then(|element| {
                containment_slot_via(
                    self.schema,
                    self.prefixes,
                    &class.element,
                    element,
                    Some(&link.wrapper),
                )
            });
            if let Some((slot, property)) = slot
                && linked.insert((slot, link.key.as_str()))
            {
                properties.push(Placed {
                    slot,
                    property: copy_link(self.prefixes, &class, &property, &link.key),
                    link: true,
                });
            } else {
                self.reports
                    .insert(ErrorCode::CitygmlDuplicateObjectNotWritten);
            }
        }
        let entry = &mut self.nodes[node];
        let gml_id = if node == ROOT {
            self.root_gml_id.clone()
        } else {
            entry.key.clone().filter(|key| is_ncname(key))
        };
        ObjectNode {
            class,
            key: entry.key.clone(),
            gml_id,
            geometries: std::mem::take(&mut entry.geometries),
            properties,
            children: nested,
            source: self.source,
        }
    }
}

/// A city object to write as a `core:cityObjectMember`.
#[derive(Debug, Clone)]
pub struct TopLevel {
    pub object: ObjectNode,
    /// An object of its feature that could not be nested, rather than a
    /// feature itself.
    pub orphan: bool,
    /// The features whose own object this is or holds, nested at any depth.
    pub roots: Vec<usize>,
}

/// Every feature's objects, joined into the trees the document is written as.
#[derive(Debug, Clone, Default)]
pub struct Joined {
    pub top: Vec<TopLevel>,
    /// Per feature, whether it was left out whole as a copy of another
    /// feature.
    pub copies: Vec<bool>,
    /// Per feature left out whole as a copy, the feature kept in its place.
    pub copy_of: Vec<Option<usize>>,
    /// `(source, code)`, each pair once, in the order found.
    pub reports: Vec<(usize, ErrorCode)>,
}

/// Joins each feature into the object its parent key names, another feature
/// or an object nested in one, after keeping one of each set of copies
/// ([`whole_copies`], [`drop_copies`]). A copy left out is reported, except
/// that under 3.0 one placed worse than the kept copy, such as a unit's copy
/// of a room, is written in its parent as an `xlink:href` to the kept object
/// ([`link_whole_copy`]).
///
/// A feature whose parent key names no object or several, names an object
/// inside the feature itself, or names one whose class cannot hold it, stays
/// top-level and is reported. The result lists each top-level feature in
/// arrival order followed by its orphans; a nested feature's orphans stay
/// where the feature was.
///
/// `unplaced` marks the features the caller could not place by themselves,
/// such as one whose output path failed: of copies placed equally well, or
/// under 3.0 of any copies, one not marked is kept.
///
/// `excluded` marks the features the join treats as not given: none is
/// written, reported, chosen among copies or joined into.
pub fn join(
    features: Vec<FeatureObjects>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    unplaced: &[bool],
    excluded: &[bool],
) -> Joined {
    let mut features = features;
    let mut reports = Reports::default();

    let related = related_copies(&features, prefixes, excluded);
    let chosen = whole_copies(&features, schema, prefixes, unplaced, excluded, &related);
    let copy_of: Vec<Option<usize>> = chosen
        .iter()
        .map(|choice| choice.map(|(kept, _)| kept))
        .collect();
    let copies: Vec<bool> = copy_of.iter().map(Option::is_some).collect();
    let absent: Vec<bool> = copies.iter().zip(excluded).map(|(a, b)| *a || *b).collect();
    let mut nested_reports = Reports::default();
    // Linking a child can make two previously different parents identical.
    // Repeat only when a pass removed a child and some same-key objects differed.
    while drop_copies(
        &mut features,
        &absent,
        unplaced,
        schema,
        prefixes,
        &mut nested_reports,
    ) {}

    let index = object_index(&features, &absent);
    for (source, choice) in chosen.iter().enumerate() {
        let Some((kept, placed_worse)) = *choice else {
            continue;
        };
        // A copy placed as well as the kept one may be the real object, so
        // it is reported rather than linked from where it may not belong.
        if !placed_worse
            || !link_whole_copy(
                &mut features,
                source,
                kept,
                related[source],
                &index,
                schema,
                prefixes,
            )
        {
            report(
                &mut reports,
                source,
                ErrorCode::CitygmlDuplicateObjectNotWritten,
            );
        }
    }
    for (source, code) in nested_reports.list {
        report(&mut reports, source, code);
    }

    let attached = attachments(&features, &absent, &index, schema, prefixes, &mut reports);
    let nested: Vec<bool> = attached.iter().map(Option::is_some).collect();
    let mut held_by: HashMap<(usize, Option<usize>), Vec<usize>> = HashMap::new();
    for (child, attachment) in attached.iter().enumerate() {
        if let Some(Attachment { target, .. }) = attachment {
            held_by
                .entry((target.feature, target.orphan))
                .or_default()
                .push(child);
        }
    }
    let mut orphans = Vec::with_capacity(features.len());
    let mut assembly = Assembly {
        roots: Vec::with_capacity(features.len()),
        attached,
        held_by,
    };
    for feature in features {
        assembly.roots.push(Some(feature.root));
        orphans.push(feature.orphans);
    }

    let mut top = Vec::new();
    for (feature, feature_orphans) in orphans.into_iter().enumerate() {
        if absent[feature] {
            continue;
        }
        if !nested[feature]
            && let Some(root) = assembly.roots[feature].take()
        {
            let mut roots = vec![feature];
            let object = assembly.fill(root, feature, None, &mut roots);
            roots.sort_unstable();
            top.push(TopLevel {
                object,
                orphan: false,
                roots,
            });
        }
        for (i, orphan) in feature_orphans.into_iter().enumerate() {
            let mut roots = Vec::new();
            let object = assembly.fill(orphan, feature, Some(i), &mut roots);
            roots.sort_unstable();
            top.push(TopLevel {
                object,
                orphan: true,
                roots,
            });
        }
    }
    Joined {
        top,
        copies,
        copy_of,
        reports: reports.list,
    }
}

fn object_index(features: &[FeatureObjects], absent: &[bool]) -> HashMap<String, Vec<Location>> {
    let mut index: HashMap<String, Vec<Location>> = HashMap::new();
    for (feature, objects) in features.iter().enumerate() {
        if absent[feature] {
            continue;
        }
        let tops = std::iter::once((None, &objects.root)).chain(
            objects
                .orphans
                .iter()
                .enumerate()
                .map(|(i, o)| (Some(i), o)),
        );
        for (orphan, object) in tops {
            let location = Location {
                feature,
                orphan,
                path: Vec::new(),
            };
            index_objects(object, location, &mut index);
        }
    }
    index
}

fn attachments(
    features: &[FeatureObjects],
    absent: &[bool],
    index: &HashMap<String, Vec<Location>>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    reports: &mut Reports,
) -> Vec<Option<Attachment>> {
    let mut attached: Vec<Option<Attachment>> = (0..features.len()).map(|_| None).collect();
    for child in 0..features.len() {
        let Some(parent_key) = features[child].parent_key.as_deref() else {
            continue;
        };
        if absent[child] {
            continue;
        }
        let matches = index.get(parent_key).map(Vec::as_slice).unwrap_or_default();
        let [target] = matches else {
            report(reports, child, ErrorCode::CitygmlParentNotFound);
            continue;
        };
        // A target in the feature's own tree or orphans, or in a feature
        // already nested in it, would hold the feature inside itself.
        if target.feature == child
            || (target.orphan.is_none() && nests_in(&attached, target.feature, child))
        {
            report(reports, child, ErrorCode::CitygmlParentCycle);
            continue;
        }
        let parent = object_at(&features[target.feature], target);
        let Some((slot, property)) = containment_slot(
            schema,
            prefixes,
            &parent.class.element,
            &features[child].root.class.element,
        ) else {
            report(reports, child, ErrorCode::CitygmlParentCannotHold);
            continue;
        };
        attached[child] = Some(Attachment {
            target: target.clone(),
            slot,
            property,
        });
    }

    attached
}

/// Per feature, whether its objects would reach a document.
struct Writable {
    /// The feature's own object and everything nested in it.
    own: Vec<bool>,
    /// The feature's orphans, which need no geometry to be written.
    orphans: Vec<bool>,
}

/// Which features would be written under 3.0, before copies are left out: one
/// in a tree that has an output path, and that has geometry or is a group. A
/// joined feature follows the tree it is joined into, whatever its own path.
#[cfg(feature = "new-geometry")]
fn writable(
    features: &[FeatureObjects],
    absent: &[bool],
    unplaced: &[bool],
    schema: &SchemaSet,
    prefixes: &Prefixes,
) -> Writable {
    let has_geometry: Vec<bool> = features.iter().map(|f| f.root.has_geometry()).collect();
    if !unplaced.contains(&true) && !has_geometry.contains(&false) {
        return Writable {
            own: vec![true; features.len()],
            orphans: vec![true; features.len()],
        };
    }
    let places = FeaturePlaces::new(features, absent, schema, prefixes);
    let holders: Vec<Vec<(usize, bool)>> = (0..features.len()).map(|f| places.parents(f)).collect();
    // The top-level features each one may be joined into, and whether through
    // an orphan. A parent with copies gives several.
    let tops: Vec<Vec<(usize, bool)>> = (0..features.len())
        .map(|feature| {
            let mut tops = Vec::new();
            let mut seen = HashSet::from([(feature, false)]);
            let mut open = vec![(feature, false)];
            while let Some((at, through_orphan)) = open.pop() {
                if holders[at].is_empty() {
                    tops.push((at, through_orphan));
                }
                for &(holder, orphan) in &holders[at] {
                    let next = (holder, through_orphan || orphan);
                    if seen.insert(next) {
                        open.push(next);
                    }
                }
            }
            // A cycle of parents is broken, which leaves the feature top-level.
            if tops.is_empty() {
                tops.push((feature, false));
            }
            tops
        })
        .collect();
    let mut has_content: Vec<bool> = features
        .iter()
        .map(|feature| is_group(schema, prefixes, &feature.root.class.element))
        .collect();
    for (feature, tops) in tops.iter().enumerate() {
        if has_geometry[feature] && !absent[feature] {
            for &(top, through_orphan) in tops {
                has_content[top] |= !through_orphan;
            }
        }
    }
    Writable {
        own: tops
            .iter()
            .map(|tops| {
                tops.iter().any(|&(top, through_orphan)| {
                    !unplaced[top] && (through_orphan || has_content[top])
                })
            })
            .collect(),
        orphans: tops
            .iter()
            .map(|tops| tops.iter().any(|&(top, _)| !unplaced[top]))
            .collect(),
    }
}

/// The legacy writer joins no feature into another, so each follows its own
/// output path.
#[cfg(not(feature = "new-geometry"))]
fn writable(
    _features: &[FeatureObjects],
    _absent: &[bool],
    unplaced: &[bool],
    _schema: &SchemaSet,
    _prefixes: &Prefixes,
) -> Writable {
    let placed: Vec<bool> = unplaced.iter().map(|unplaced| !unplaced).collect();
    Writable {
        own: placed.clone(),
        orphans: placed,
    }
}

/// Per feature, the feature that owns where it is written: a top-level
/// feature owns its tree and every feature joined into it, and an orphan,
/// with every feature joined into the orphan, is owned by the owner of the
/// feature it came from, however deep that chain runs.
///
/// Each tree is given as its top object's source and its `roots`.
pub fn owners<'a>(
    trees: impl IntoIterator<Item = (usize, &'a [usize])>,
    features: usize,
) -> Vec<usize> {
    let mut held_in: Vec<usize> = (0..features).collect();
    for (source, roots) in trees {
        for &root in roots {
            held_in[root] = source;
        }
    }
    resolve_owners(&held_in)
}

fn resolve_owners(held_in: &[usize]) -> Vec<usize> {
    let features = held_in.len();
    (0..features)
        .map(|mut feature| {
            // Bounded, so a cycle of orphans cannot loop forever.
            for _ in 0..features {
                let next = held_in[feature];
                if next == feature {
                    break;
                }
                feature = next;
            }
            feature
        })
        .collect()
}

/// Where an object sits before the join.
#[derive(Debug, Clone)]
struct Location {
    feature: usize,
    /// `None` in the feature's own tree, else the index of its orphan.
    orphan: Option<usize>,
    /// The child indices leading down to the object from the tree's top.
    path: Vec<usize>,
}

/// A feature's place in the object its parent key names.
struct Attachment {
    target: Location,
    slot: usize,
    property: QName,
}

/// `(source, code)` pairs, each kept once, in the order found.
#[derive(Default)]
struct Reports {
    list: Vec<(usize, ErrorCode)>,
    seen: HashSet<(usize, ErrorCode)>,
}

fn report(reports: &mut Reports, source: usize, code: ErrorCode) {
    if reports.seen.insert((source, code)) {
        reports.list.push((source, code));
    }
}

/// Whether two objects are one object written twice, as when the reader
/// inlines an `xlink:href` target or one document is read twice: the same
/// source `gml:id`, class and content (properties and geometry coordinates,
/// at every depth). Objects that share only a key, as built by hand, are two
/// objects, and the writer gives the second a generated id.
fn same_object(a: &ObjectNode, b: &ObjectNode) -> bool {
    a.key.is_some() && a.key == b.key && same_content(a, b)
}

/// Whether two objects have the same class, properties and geometry
/// coordinates, and hold the same objects: equal by content and source
/// `gml:id`, at every depth.
fn same_content(a: &ObjectNode, b: &ObjectNode) -> bool {
    a.class.element == b.class.element
        && same_properties(&a.properties, &b.properties)
        && a.geometries.len() == b.geometries.len()
        && a.geometries.iter().zip(&b.geometries).all(|(a, b)| {
            a.lod == b.lod && a.property == b.property && same_element(&a.element, &b.element)
        })
        && a.children.len() == b.children.len()
        && a.children.iter().zip(&b.children).all(|(a, b)| {
            a.property == b.property
                && a.object.key == b.object.key
                && same_content(&a.object, &b.object)
        })
}

/// Whether two objects have the same properties. The links the join wrote in
/// place of copies may differ in order, as each copy gained its own in turn;
/// one object never holds the same generated link twice.
fn same_properties(a: &[Placed], b: &[Placed]) -> bool {
    let links = |properties: &[Placed]| properties.iter().filter(|p| p.link).count();
    a.len() == b.len()
        && links(a) == links(b)
        && a.iter()
            .filter(|p| !p.link)
            .eq(b.iter().filter(|p| !p.link))
        && a.iter().filter(|p| p.link).all(|link| b.contains(link))
}

/// Whether two geometries have the same coordinates, whatever their ids and
/// appearance, which index each source's own palette.
fn same_element(a: &GmlElement, b: &GmlElement) -> bool {
    fn surfaces(a: &[GmlSurface], b: &[GmlSurface]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(a, b)| a.exterior == b.exterior && a.interiors == b.interiors)
    }
    fn solid(a: &GmlSolid, b: &GmlSolid) -> bool {
        surfaces(&a.exterior, &b.exterior)
            && a.interiors.len() == b.interiors.len()
            && a.interiors
                .iter()
                .zip(&b.interiors)
                .all(|(a, b)| surfaces(a, b))
    }
    match (a, b) {
        (GmlElement::Solid(a), GmlElement::Solid(b)) => solid(a, b),
        (GmlElement::MultiSolid { solids: a, .. }, GmlElement::MultiSolid { solids: b, .. }) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| solid(a, b))
        }
        (
            GmlElement::MultiSurface { surfaces: a, .. },
            GmlElement::MultiSurface { surfaces: b, .. },
        ) => surfaces(a, b),
        (GmlElement::MultiCurve { curves: a, .. }, GmlElement::MultiCurve { curves: b, .. }) => {
            a == b
        }
        (
            GmlElement::TriangulatedSurface { triangles: a },
            GmlElement::TriangulatedSurface { triangles: b },
        ) => a == b,
        _ => false,
    }
}

/// Where a copy of an object sits, best kept first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    /// A feature's own object; for a whole feature, one naming no parent.
    Own,
    /// Nested in an object that can hold it.
    Nested,
    /// Nested in an orphan.
    InOrphan,
    /// Top-level only because its parent is missing or cannot hold it.
    Orphan,
}

/// How a copy of a feature ranks against the others, lower kept first: where
/// it sits, then whether it is the weaker copy at that place, held by a
/// parent reached only through a reference property.
type CopyRank = (Place, bool);

/// Orders `copies` of one object best first: by rank, then arrival order,
/// which only breaks ties.
fn best_first(copies: &mut [usize], rank: impl Fn(usize) -> CopyRank) {
    copies.sort_by_key(|&copy| (rank(copy), copy));
}

/// Per feature that is a copy of another, to be left out whole, the copy
/// kept in its place and whether that copy is placed better than it, rather
/// than only arriving first. Features are one feature when their key and
/// document repeat, as when one document is read twice with `extractTags`, or when
/// they are the same object, orphans included; features that share only a
/// key may be different objects, so they stay.
///
/// Of each set of copies, the one kept is the one placed best
/// ([`FeaturePlaces`]), so a copy the reader extracted through a group's
/// `grp:groupMember` or `grp:parent` loses to the real object however the
/// two arrive. Of copies placed alike, one with an output path is kept, then
/// the first to arrive.
///
/// Under 3.0 a copy that would be written ([`writable`]) is kept ahead of any
/// that would not, however placed. Of copies placed alike, a direct holder
/// ([`DirectHolds::held_directly`]) comes before depth ([`feature_depths`]).
#[cfg(feature = "new-geometry")]
fn whole_copies(
    features: &[FeatureObjects],
    schema: &SchemaSet,
    prefixes: &Prefixes,
    unplaced: &[bool],
    excluded: &[bool],
    related: &[bool],
) -> Vec<Option<(usize, bool)>> {
    let same_feature = |a: &FeatureObjects, b: &FeatureObjects| {
        (a.document_root.is_some() && a.document_root == b.document_root)
            || (same_object(&a.root, &b.root)
                && a.orphans.len() == b.orphans.len()
                && a.orphans
                    .iter()
                    .zip(&b.orphans)
                    .all(|(a, b)| same_object(a, b)))
    };
    let mut sets: Vec<Vec<usize>> = Vec::new();
    let mut sets_by_key: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, feature) in features.iter().enumerate() {
        let Some(key) = feature.key.as_deref().filter(|_| !excluded[index]) else {
            continue;
        };
        let keyed = sets_by_key.entry(key).or_default();
        let found = keyed.iter().copied().find(|&set| {
            sets[set]
                .iter()
                .any(|&other| same_feature(&features[other], feature))
        });
        match found {
            Some(set) => sets[set].push(index),
            None => {
                keyed.push(sets.len());
                sets.push(vec![index]);
            }
        }
    }

    let mut copies = vec![None; features.len()];
    sets.retain(|set| set.len() > 1);
    if sets.is_empty() {
        return copies;
    }
    let mut places = FeaturePlaces::new(features, excluded, schema, prefixes);
    // A unit left inside a building can make its room look shallower
    // than the room held directly by an extracted building part.
    let (written, depths, mut direct) = if prefixes.version() == CityGmlVersion::V3 {
        (
            writable(features, excluded, unplaced, schema, prefixes).own,
            feature_depths(features, excluded, schema, prefixes),
            Some(DirectHolds::new(features, excluded, related, schema)),
        )
    } else {
        (vec![true; features.len()], vec![0; features.len()], None)
    };
    for mut set in sets {
        let placed: HashMap<usize, (bool, CopyRank, bool, bool, usize)> = set
            .iter()
            .map(|&feature| {
                let indirect = direct
                    .as_mut()
                    .is_some_and(|direct| !direct.held_directly(feature));
                (
                    feature,
                    (
                        !written[feature],
                        places.rank(feature),
                        unplaced[feature] && direct.is_none(),
                        indirect,
                        depths[feature],
                    ),
                )
            })
            .collect();
        set.sort_by_key(|&feature| (placed[&feature], feature));
        let kept = set[0];
        for &copy in &set[1..] {
            copies[copy] = Some((kept, placed[&kept] < placed[&copy]));
        }
    }
    copies
}

/// The features by key and by parent key, to tell whether a parent holds a
/// feature directly.
#[cfg(feature = "new-geometry")]
struct DirectHolds<'a> {
    features: &'a [FeatureObjects],
    /// See [`related_copies`].
    related: &'a [bool],
    schema: &'a SchemaSet,
    by_key: HashMap<&'a str, Vec<usize>>,
    by_parent: HashMap<&'a str, Vec<usize>>,
    /// Holding properties by holder class and child class.
    holding: HashMap<(QName, QName), Vec<QName>>,
    /// The keys of the children of a class a holder holds directly, by holder
    /// and class.
    held: HashMap<(usize, QName), HashSet<&'a str>>,
}

#[cfg(feature = "new-geometry")]
impl<'a> DirectHolds<'a> {
    /// A feature marked `excluded` is neither a parent nor a child.
    fn new(
        features: &'a [FeatureObjects],
        excluded: &[bool],
        related: &'a [bool],
        schema: &'a SchemaSet,
    ) -> Self {
        let mut by_key: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut by_parent: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, feature) in features.iter().enumerate() {
            if excluded[index] {
                continue;
            }
            if let Some(key) = feature.key.as_deref() {
                by_key.entry(key).or_default().push(index);
            }
            if let Some(parent) = feature.parent_key.as_deref() {
                by_parent.entry(parent).or_default().push(index);
            }
        }
        Self {
            features,
            related,
            schema,
            by_key,
            by_parent,
            holding: HashMap::new(),
            held: HashMap::new(),
        }
    }

    /// The properties of `holder` that can nest an object of class `child`.
    fn holding(&mut self, holder: &QName, child: &QName) -> &[QName] {
        let schema = self.schema;
        self.holding
            .entry((holder.clone(), child.clone()))
            .or_insert_with(|| {
                let Some(class) = schema.class_for_element(holder) else {
                    return Vec::new();
                };
                schema
                    .slots_holding(holder, child)
                    .into_iter()
                    .filter_map(|index| class.slots()[index].declared.clone())
                    .collect()
            })
    }

    /// Whether `feature`'s parent is known to hold it directly: a feature
    /// keyed as its parent has an emptied property for it. A copy the reader
    /// inlined through an object it did not extract, such as a unit
    /// referencing a room, leaves its emptied property in that object instead,
    /// and one inlined through `core:relatedTo` is only related.
    fn held_directly(&mut self, feature: usize) -> bool {
        let features = self.features;
        let (Some(key), Some(parent_key)) = (
            features[feature].key.as_deref(),
            features[feature].parent_key.as_deref(),
        ) else {
            return false;
        };
        if self.related[feature] {
            return false;
        }
        let class = &features[feature].root.class.element;
        let holders = self.by_key.get(parent_key).cloned().unwrap_or_default();
        holders
            .into_iter()
            .filter(|&holder| holder != feature)
            .any(|holder| self.held(holder, parent_key, class).contains(key))
    }

    /// The keys of the children `holder`, keyed `parent_key`, holds directly
    /// in a property that can hold `class`.
    ///
    /// The reader extracts in source order, leaving one emptied property per
    /// child, so each child is matched to the property at its position. When
    /// they do not match up, as after a filter removed a child, the first
    /// children to arrive are taken to fill the holder's own properties.
    fn held(&mut self, holder: usize, parent_key: &str, class: &QName) -> &HashSet<&'a str> {
        let cached = (holder, class.clone());
        if !self.held.contains_key(&cached) {
            let features = self.features;
            let holder_class = &features[holder].root.class.element;
            let emptied = &features[holder].emptied_holders;
            let properties = self.holding(holder_class, class).to_vec();
            let children: Vec<usize> = self
                .by_parent
                .get(parent_key)
                .into_iter()
                .flatten()
                .copied()
                .filter(|&child| !self.related[child])
                .collect();
            // A document read twice repeats its children in the same order.
            let matched = !emptied.is_empty()
                && children.len().is_multiple_of(emptied.len())
                && children
                    .iter()
                    .zip(emptied.iter().cycle())
                    .all(|(&child, emptied)| {
                        !emptied.own
                            || self
                                .holding(holder_class, &features[child].root.class.element)
                                .contains(&emptied.property)
                    });
            let mut keys = HashSet::new();
            if matched {
                for (&child, emptied) in children.iter().zip(emptied.iter().cycle()) {
                    if emptied.own && properties.contains(&emptied.property) {
                        keys.extend(features[child].key.as_deref());
                    }
                }
            } else {
                let own = emptied
                    .iter()
                    .filter(|emptied| emptied.own && properties.contains(&emptied.property))
                    .count();
                let mut filled = 0;
                for child in children {
                    if filled == own {
                        break;
                    }
                    let shares = self
                        .holding(holder_class, &features[child].root.class.element)
                        .iter()
                        .any(|property| properties.contains(property));
                    if shares
                        && features[child]
                            .key
                            .as_deref()
                            .is_none_or(|key| keys.insert(key))
                    {
                        filled += 1;
                    }
                }
            }
            self.held.insert(cached.clone(), keys);
        }
        &self.held[&cached]
    }
}

/// The legacy writer joins nothing, so it writes every feature, as before.
#[cfg(not(feature = "new-geometry"))]
fn whole_copies(
    features: &[FeatureObjects],
    _schema: &SchemaSet,
    _prefixes: &Prefixes,
    _unplaced: &[bool],
    _excluded: &[bool],
    _related: &[bool],
) -> Vec<Option<(usize, bool)>> {
    vec![None; features.len()]
}

/// Where each feature would be placed by its parent key, before copies are
/// left out, to rank copies of one feature.
#[cfg(feature = "new-geometry")]
struct FeaturePlaces<'a> {
    features: &'a [FeatureObjects],
    schema: &'a SchemaSet,
    prefixes: &'a Prefixes,
    /// Every keyed object: its feature, whether it sits in one of the
    /// feature's orphans, and its class element.
    objects: HashMap<&'a str, Vec<(usize, bool, &'a QName)>>,
    /// Per feature, whether it is placed soundly: it names no parent, or a
    /// parent that can hold it and is itself placed soundly. `None` until
    /// worked out.
    sound: Vec<Option<bool>>,
}

#[cfg(feature = "new-geometry")]
impl<'a> FeaturePlaces<'a> {
    /// Objects of a feature marked `excluded` hold nothing.
    fn new(
        features: &'a [FeatureObjects],
        excluded: &[bool],
        schema: &'a SchemaSet,
        prefixes: &'a Prefixes,
    ) -> Self {
        fn walk<'a>(
            object: &'a ObjectNode,
            feature: usize,
            orphan: bool,
            out: &mut HashMap<&'a str, Vec<(usize, bool, &'a QName)>>,
        ) {
            if let Some(key) = object.key.as_deref() {
                out.entry(key)
                    .or_default()
                    .push((feature, orphan, &object.class.element));
            }
            for child in &object.children {
                walk(&child.object, feature, orphan, out);
            }
        }
        let mut objects = HashMap::new();
        for (feature, parts) in features.iter().enumerate() {
            if excluded[feature] {
                continue;
            }
            walk(&parts.root, feature, false, &mut objects);
            for orphan in &parts.orphans {
                walk(orphan, feature, true, &mut objects);
            }
        }
        Self {
            features,
            schema,
            prefixes,
            objects,
            sound: vec![None; features.len()],
        }
    }

    /// The objects that `feature`'s parent key names and whose class can
    /// hold it, outside the feature itself, as `(feature, in an orphan)`.
    /// Those in the feature's own document are taken first, as that is where
    /// the reader found the parent.
    fn parents(&self, feature: usize) -> Vec<(usize, bool)> {
        let child = &self.features[feature];
        let Some(parent_key) = child.parent_key.as_deref() else {
            return Vec::new();
        };
        let mut parents: Vec<(usize, bool)> = self
            .objects
            .get(parent_key)
            .into_iter()
            .flatten()
            .filter(|(holder, _, class)| {
                *holder != feature
                    && containment_slot(
                        self.schema,
                        self.prefixes,
                        class,
                        &child.root.class.element,
                    )
                    .is_some()
            })
            .map(|&(holder, orphan, _)| (holder, orphan))
            .collect();
        if let Some(document) = child.document_root.as_deref() {
            let in_document = |&(holder, _): &(usize, bool)| {
                self.features[holder].document_root.as_deref() == Some(document)
            };
            if parents.iter().any(in_document) {
                parents.retain(in_document);
            }
        }
        parents
    }

    /// Whether a feature naming no parent was extracted from inside another
    /// object of its document rather than being the document's top-level
    /// object, as the room and building the reader reaches through a group's
    /// `grp:groupMember` and `grp:parent` are: the copies it inlines there
    /// name no parent, since the group they sit in was not extracted.
    fn inside_another(&self, feature: usize) -> bool {
        let feature = &self.features[feature];
        feature
            .document_root
            .as_deref()
            .is_some_and(|root| feature.key.as_deref() != Some(root))
    }

    /// Whether `feature` is its document's top-level object, or names a
    /// parent that can hold it, nested in a feature's own tree, that is
    /// placed soundly in turn. A cycle is not.
    fn is_sound(&mut self, feature: usize) -> bool {
        if let Some(sound) = self.sound[feature] {
            return sound;
        }
        if self.features[feature].parent_key.is_none() {
            let sound = !self.inside_another(feature);
            self.sound[feature] = Some(sound);
            return sound;
        }
        // Guards a cycle of parent keys.
        self.sound[feature] = Some(false);
        let sound = self
            .parents(feature)
            .into_iter()
            .any(|(holder, orphan)| !orphan && self.is_sound(holder));
        self.sound[feature] = Some(sound);
        sound
    }

    /// `feature`'s rank among its copies: naming no parent, then held by a
    /// parent that can hold it, ahead of one whose parent is missing or
    /// cannot hold it. Among those held, one whose parent is itself placed
    /// soundly beats one whose parent is reached only through a reference,
    /// such as the room the reader extracts from the copy of its building it
    /// reaches through a group's `grp:parent`.
    ///
    /// A feature naming no parent [`Self::inside_another`] object ranks as
    /// one held through a reference, behind a copy held soundly.
    fn rank(&mut self, feature: usize) -> CopyRank {
        if self.features[feature].parent_key.is_none() {
            return if self.inside_another(feature) {
                (Place::Nested, true)
            } else {
                (Place::Own, false)
            };
        }
        let parents = self.parents(feature);
        if parents.is_empty() {
            return (Place::Orphan, true);
        }
        let sound = parents
            .into_iter()
            .any(|(holder, orphan)| !orphan && self.is_sound(holder));
        (Place::Nested, !sound)
    }
}

/// An object with a source key, which another object may be a copy of.
struct Candidate {
    location: Location,
    /// Lower is kept first: the feature's own object, nested in its tree,
    /// nested in an orphan, an orphan.
    place: Place,
    /// The candidates it is nested in, outermost first.
    ancestors: Vec<usize>,
}

/// Collapse identical nested copies outermost first, preferring [`Place`],
/// then arrival order. Under 3.0 a copy that would be written ([`writable`])
/// comes first of all, and a shallower one before an earlier one.
/// Returns whether linking children may have made their parents match.
fn drop_copies(
    features: &mut [FeatureObjects],
    left_out: &[bool],
    unplaced: &[bool],
    schema: &SchemaSet,
    prefixes: &Prefixes,
    reports: &mut Reports,
) -> bool {
    let mut candidates = Vec::new();
    for (feature, objects) in features.iter().enumerate() {
        if left_out[feature] {
            continue;
        }
        let tops = std::iter::once((None, &objects.root)).chain(
            objects
                .orphans
                .iter()
                .enumerate()
                .map(|(i, o)| (Some(i), o)),
        );
        for (orphan, object) in tops {
            let location = Location {
                feature,
                orphan,
                path: Vec::new(),
            };
            collect_candidates(object, location, &mut Vec::new(), &mut candidates);
        }
    }

    // Sets of two or more candidates that are one object, each in arrival
    // order, ordered by their first.
    let mut different_copies = false;
    let classes: Vec<Vec<usize>> = {
        let at = |id: usize| {
            let location: &Location = &candidates[id].location;
            object_at(&features[location.feature], location)
        };
        let mut by_key: HashMap<&str, Vec<usize>> = HashMap::new();
        for id in 0..candidates.len() {
            if let Some(key) = at(id).key.as_deref() {
                by_key.entry(key).or_default().push(id);
            }
        }
        let mut classes: Vec<Vec<usize>> = Vec::new();
        for ids in by_key.into_values().filter(|ids| ids.len() > 1) {
            let mut sets: Vec<Vec<usize>> = Vec::new();
            for id in ids {
                match sets.iter_mut().find(|set| same_object(at(set[0]), at(id))) {
                    Some(set) => set.push(id),
                    None => sets.push(vec![id]),
                }
            }
            different_copies |= sets.len() > 1;
            classes.extend(sets.into_iter().filter(|set| set.len() > 1));
        }
        classes.sort_unstable_by_key(|set| set[0]);
        classes
    };
    if classes.is_empty() {
        return false;
    }

    let mut class_of: Vec<Option<usize>> = vec![None; candidates.len()];
    for (class, members) in classes.iter().enumerate() {
        for &member in members {
            class_of[member] = Some(class);
        }
    }
    let links = prefixes.version() == CityGmlVersion::V3;
    let depths = if links {
        feature_depths(features, left_out, schema, prefixes)
    } else {
        Vec::new()
    };
    let written = writable(features, left_out, unplaced, schema, prefixes);
    let mut alive = vec![true; candidates.len()];
    let mut settled = vec![false; classes.len()];
    let mut losers: Vec<usize> = Vec::new();
    loop {
        let open = |class: usize, alive: &[bool], settled: &[bool]| {
            !settled[class] && classes[class].iter().filter(|&&m| alive[m]).count() > 1
        };
        let open_classes: Vec<usize> = (0..classes.len())
            .filter(|&class| open(class, &alive, &settled))
            .collect();
        if open_classes.is_empty() {
            break;
        }
        // Outermost first: a class none of whose live members sits inside a
        // live member of a class still open.
        let mut ready: Vec<usize> = open_classes
            .iter()
            .copied()
            .filter(|&class| {
                classes[class].iter().all(|&member| {
                    !alive[member]
                        || candidates[member].ancestors.iter().all(|&ancestor| {
                            !alive[ancestor]
                                || class_of[ancestor]
                                    .is_none_or(|other| !open(other, &alive, &settled))
                        })
                })
            })
            .collect();
        // Copies nest alike, so some class always comes first; this only
        // guards the loop.
        if ready.is_empty() {
            ready.push(open_classes[0]);
        }
        for class in ready {
            if !open(class, &alive, &settled) {
                continue;
            }
            settled[class] = true;
            let mut members: Vec<usize> = classes[class]
                .iter()
                .copied()
                .filter(|&member| alive[member])
                .collect();
            if links {
                // The shallowest of copies placed alike in the joined tree, so
                // a building's own room beats a unit's copy of it whatever the order.
                members.sort_by_key(|&member| {
                    let location = &candidates[member].location;
                    let (above, written) = match location.orphan {
                        None => (depths[location.feature], written.own[location.feature]),
                        Some(_) => (0, written.orphans[location.feature]),
                    };
                    (
                        !written,
                        candidates[member].place,
                        above + location.path.len(),
                        member,
                    )
                });
            } else {
                best_first(&mut members, |member| (candidates[member].place, false));
            }
            for &loser in &members[1..] {
                // A feature's own object is left out only as a whole copy.
                if candidates[loser].place == Place::Own {
                    continue;
                }
                alive[loser] = false;
                for (other, candidate) in candidates.iter().enumerate() {
                    if candidate.ancestors.contains(&loser) {
                        alive[other] = false;
                    }
                }
                losers.push(loser);
            }
        }
    }

    // Generate links in source order so parents with multiple children
    // compare equally on the next pass. Remove children in reverse pre-order.
    losers.sort_unstable();
    let mut linked = false;
    for &loser in &losers {
        let location = &candidates[loser].location;
        let objects = &mut features[location.feature];
        if links && let Some((&last, path)) = location.path.split_last() {
            let parent = object_at_path_mut(objects, location.orphan, path);
            let child = &parent.children[last];
            if let Some(key) = child.object.key.as_deref() {
                let property = copy_link(prefixes, &parent.class, &child.property, key);
                linked = true;
                if add_copy_link(&mut parent.properties, child.slot, property) {
                    continue;
                }
            }
        }
        let source = object_at(objects, location).source;
        report(reports, source, ErrorCode::CitygmlDuplicateObjectNotWritten);
    }
    for loser in losers.into_iter().rev() {
        let location = &candidates[loser].location;
        let objects = &mut features[location.feature];
        if let Some((&last, path)) = location.path.split_last() {
            object_at_path_mut(objects, location.orphan, path)
                .children
                .remove(last);
        } else {
            let orphan = location
                .orphan
                .expect("a feature's own object is never left out here");
            objects.orphans.remove(orphan);
        }
    }
    linked && different_copies
}

/// Add a generated link once per parent and property. Authored roles may
/// name the same member more than once.
fn add_copy_link(properties: &mut Vec<Placed>, slot: usize, property: XmlProperty) -> bool {
    if properties
        .iter()
        .any(|placed| placed.link && placed.property == property)
    {
        return false;
    }
    properties.push(Placed {
        slot,
        property,
        link: true,
    });
    true
}

/// An empty `property` in an object of class `parent` with an `xlink:href`
/// to the object keyed `key`, written in place of a copy of that object.
fn copy_link(prefixes: &Prefixes, parent: &CityClass, property: &QName, key: &str) -> XmlProperty {
    let prefix = prefixes
        .prefix_of(&property.namespace)
        .unwrap_or(&parent.prefix);
    let mut link = XmlProperty::new(prefix, &property.local);
    link.attrs.push((XLINK_HREF.to_owned(), format!("#{key}")));
    link
}

/// The `gml:id`s an object's own `core:relatedTo` relations link to.
fn relation_targets<'a>(
    object: &'a ObjectNode,
    prefixes: &'a Prefixes,
) -> impl Iterator<Item = &'a str> {
    let is_related_to = |property: &XmlProperty| {
        property.local == "relatedTo"
            && property.qname(prefixes).namespace == prefixes.profile().core
    };
    object
        .properties
        .iter()
        .map(|placed| &placed.property)
        .filter(move |outer| is_related_to(outer))
        .flat_map(|outer| &outer.children)
        .flat_map(|relation| &relation.children)
        .filter(move |inner| is_related_to(inner))
        .filter_map(|inner| inner.attr(XLINK_HREF).and_then(local_link_target))
}

/// Under 3.0, per feature, whether it is the copy the reader inlined through
/// its parent's `core:relatedTo`, whose link the relation already carries. An
/// object its parent both relates to and holds arrives once for each, the
/// relation's first, as 3.0 puts `core:relatedTo` ahead of the properties that
/// hold objects.
fn related_copies(
    features: &[FeatureObjects],
    prefixes: &Prefixes,
    excluded: &[bool],
) -> Vec<bool> {
    let mut related = vec![false; features.len()];
    if prefixes.version() != CityGmlVersion::V3 {
        return related;
    }
    let mut relations: HashMap<(&str, &str), usize> = HashMap::new();
    for (feature, _) in features.iter().zip(excluded).filter(|(_, out)| !**out) {
        if let Some(key) = feature.key.as_deref() {
            for target in relation_targets(&feature.root, prefixes) {
                *relations.entry((key, target)).or_default() += 1;
            }
        }
    }
    for (index, feature) in features.iter().enumerate() {
        if let (false, Some(key), Some(parent)) = (
            excluded[index],
            feature.key.as_deref(),
            feature.parent_key.as_deref(),
        ) && let Some(left) = relations.get_mut(&(parent, key))
            && *left > 0
        {
            *left -= 1;
            related[index] = true;
        }
    }
    related
}

/// Under 3.0, whether the parent of the left-out feature `copy` links to the
/// object kept instead: through the relation the copy was `related` by, or a
/// new link in the property that held the copy.
fn link_whole_copy(
    features: &mut [FeatureObjects],
    copy: usize,
    kept: usize,
    related: bool,
    index: &HashMap<String, Vec<Location>>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
) -> bool {
    if prefixes.version() != CityGmlVersion::V3 {
        return false;
    }
    let (Some(key), Some(parent_key)) = (
        features[copy].root.key.clone(),
        features[copy].parent_key.as_deref(),
    ) else {
        return false;
    };
    // A copy whose kept feature names the same parent is reported, not linked:
    // one document read twice gives such a copy, and so does a unit's room
    // copy under `extractTags` without the unit, as the reader names the
    // building as its parent there.
    if !related && features[kept].parent_key.as_deref() == Some(parent_key) {
        return false;
    }
    let [target] = index.get(parent_key).map(Vec::as_slice).unwrap_or_default() else {
        return false;
    };
    if related {
        return true;
    }
    let child = features[copy].root.class.element.clone();
    let parent = object_at_path_mut(&mut features[target.feature], target.orphan, &target.path);
    let Some((slot, property)) = containment_slot(schema, prefixes, &parent.class.element, &child)
    else {
        return false;
    };
    let property = copy_link(prefixes, &parent.class, &property, &key);
    add_copy_link(&mut parent.properties, slot, property)
}

/// Under 3.0, per feature, how deep its own object sits once joined: 0 for
/// one naming no parent, else one below the shallowest object its parent key
/// names that can hold it. Features `left_out` hold no parent.
fn feature_depths(
    features: &[FeatureObjects],
    left_out: &[bool],
    schema: &SchemaSet,
    prefixes: &Prefixes,
) -> Vec<usize> {
    fn walk<'a>(
        object: &'a ObjectNode,
        feature: usize,
        orphan: bool,
        depth: usize,
        out: &mut HashMap<&'a str, Vec<(usize, bool, usize, &'a QName)>>,
    ) {
        if let Some(key) = object.key.as_deref() {
            out.entry(key)
                .or_default()
                .push((feature, orphan, depth, &object.class.element));
        }
        for child in &object.children {
            walk(&child.object, feature, orphan, depth + 1, out);
        }
    }
    fn depth_of(
        feature: usize,
        features: &[FeatureObjects],
        objects: &HashMap<&str, Vec<(usize, bool, usize, &QName)>>,
        schema: &SchemaSet,
        prefixes: &Prefixes,
        depths: &mut [Option<usize>],
    ) -> usize {
        if let Some(depth) = depths[feature] {
            return depth;
        }
        // Guards a cycle of parent keys.
        depths[feature] = Some(0);
        let child = &features[feature];
        let holders = child
            .parent_key
            .as_deref()
            .and_then(|key| objects.get(key))
            .into_iter()
            .flatten()
            .filter(|(holder, _, _, class)| {
                *holder != feature
                    && containment_slot(schema, prefixes, class, &child.root.class.element)
                        .is_some()
            });
        let mut shallowest: Option<usize> = None;
        for &(holder, orphan, depth, _) in holders {
            let above = if orphan {
                0
            } else {
                depth_of(holder, features, objects, schema, prefixes, depths)
            };
            let at = above + depth + 1;
            shallowest = Some(shallowest.map_or(at, |best| best.min(at)));
        }
        let depth = shallowest.unwrap_or(0);
        depths[feature] = Some(depth);
        depth
    }
    let mut objects = HashMap::new();
    for (feature, parts) in features.iter().enumerate() {
        if left_out[feature] {
            continue;
        }
        walk(&parts.root, feature, false, 0, &mut objects);
        for orphan in &parts.orphans {
            walk(orphan, feature, true, 0, &mut objects);
        }
    }
    let mut depths = vec![None; features.len()];
    (0..features.len())
        .map(|feature| depth_of(feature, features, &objects, schema, prefixes, &mut depths))
        .collect()
}

/// Adds `object` and the objects nested in it, in pre-order, to `out`.
fn collect_candidates(
    object: &ObjectNode,
    location: Location,
    ancestors: &mut Vec<usize>,
    out: &mut Vec<Candidate>,
) {
    let id = match &object.key {
        Some(_) => {
            let place = match (location.orphan, location.path.is_empty()) {
                (None, true) => Place::Own,
                (None, false) => Place::Nested,
                (Some(_), false) => Place::InOrphan,
                (Some(_), true) => Place::Orphan,
            };
            out.push(Candidate {
                location: location.clone(),
                place,
                ancestors: ancestors.clone(),
            });
            Some(out.len() - 1)
        }
        _ => None,
    };
    if let Some(id) = id {
        ancestors.push(id);
    }
    for (i, child) in object.children.iter().enumerate() {
        let mut path = location.path.clone();
        path.push(i);
        let child_location = Location {
            path,
            ..location.clone()
        };
        collect_candidates(&child.object, child_location, ancestors, out);
    }
    if id.is_some() {
        ancestors.pop();
    }
}

fn index_objects(
    object: &ObjectNode,
    location: Location,
    index: &mut HashMap<String, Vec<Location>>,
) {
    for (i, child) in object.children.iter().enumerate() {
        let mut path = location.path.clone();
        path.push(i);
        let child_location = Location {
            path,
            ..location.clone()
        };
        index_objects(&child.object, child_location, index);
    }
    if let Some(key) = &object.key {
        index.entry(key.clone()).or_default().push(location);
    }
}

fn object_at<'a>(feature: &'a FeatureObjects, location: &Location) -> &'a ObjectNode {
    let mut object = match location.orphan {
        None => &feature.root,
        Some(i) => &feature.orphans[i],
    };
    for &i in &location.path {
        object = &object.children[i].object;
    }
    object
}

fn object_at_path_mut<'a>(
    feature: &'a mut FeatureObjects,
    orphan: Option<usize>,
    path: &[usize],
) -> &'a mut ObjectNode {
    let mut object = match orphan {
        None => &mut feature.root,
        Some(i) => &mut feature.orphans[i],
    };
    for &i in path {
        object = &mut object.children[i].object;
    }
    object
}

/// Whether `feature`'s own tree is `ancestor`'s, or is nested in it through
/// the attachments made so far, which never form a cycle.
fn nests_in(attached: &[Option<Attachment>], mut feature: usize, ancestor: usize) -> bool {
    loop {
        if feature == ancestor {
            return true;
        }
        match &attached[feature] {
            Some(Attachment { target, .. }) if target.orphan.is_none() => feature = target.feature,
            _ => return false,
        }
    }
}

/// The features' objects, taken as each is placed.
struct Assembly {
    roots: Vec<Option<ObjectNode>>,
    attached: Vec<Option<Attachment>>,
    /// The features nested in each feature's own tree, keyed `(feature,
    /// None)`, or in one of its orphans, in arrival order.
    held_by: HashMap<(usize, Option<usize>), Vec<usize>>,
}

impl Assembly {
    /// `object`, the top of `feature`'s own tree or of its orphan, with every
    /// feature nested in it in place. The features placed are added to `roots`.
    fn fill(
        &mut self,
        mut object: ObjectNode,
        feature: usize,
        orphan: Option<usize>,
        roots: &mut Vec<usize>,
    ) -> ObjectNode {
        for child in self.held_by.remove(&(feature, orphan)).unwrap_or_default() {
            let (Some(root), Some(attachment)) =
                (self.roots[child].take(), self.attached[child].take())
            else {
                continue;
            };
            roots.push(child);
            let filled = self.fill(root, child, None, roots);
            // Placed objects are appended, so the path's indices still hold.
            let mut parent = &mut object;
            for &i in &attachment.target.path {
                parent = &mut parent.children[i].object;
            }
            parent.children.push(NestedObject {
                slot: attachment.slot,
                property: attachment.property,
                object: filled,
            });
        }
        object
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use pretty_assertions::assert_eq;
    use reearth_flow_citygml::schema::SchemaSet;
    use reearth_flow_diagnostics::ErrorCode;
    use reearth_flow_types::{AttributeValue, Attributes};
    use serde_json::json;

    use super::super::classes::{self, ClassResolver, Prefixes};
    use super::super::model::{EntryOwner, GeometryEntry, GmlElement, GmlSurface, ObjectNode};
    use super::super::placement;
    use super::super::properties::{self, XmlProperty};
    use super::*;

    const URO: &str = "https://www.geospatial.jp/iur/uro/3.1";

    fn schema() -> &'static SchemaSet {
        SchemaSet::core().unwrap()
    }

    fn entry(key: Option<&str>, ty: Option<&str>, lod: u8) -> GeometryEntry {
        GeometryEntry {
            crs: Default::default(),
            lod,
            property: None,
            element: GmlElement::MultiSurface {
                id: None,
                surfaces: Vec::new(),
            },
            owner: EntryOwner {
                key: key.map(str::to_owned),
                feature_type: ty.map(str::to_owned),
            },
        }
    }

    /// A member owned by `key`, of class `ty`, holding one triangle at
    /// height `z`.
    fn member_at(key: &str, ty: &str, z: f64) -> GeometryEntry {
        let mut entry = member(key, ty, 2);
        entry.element = GmlElement::MultiSurface {
            id: None,
            surfaces: vec![GmlSurface {
                id: None,
                exterior: vec![[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 1.0, z], [0.0, 0.0, z]],
                interiors: Vec::new(),
                material_idx: None,
                texture_idx: None,
                uv_exterior: Vec::new(),
                uv_interiors: Vec::new(),
            }],
        };
        entry
    }

    /// A member owned by `key`, of class `ty`.
    fn member(key: &str, ty: &str, lod: u8) -> GeometryEntry {
        entry(Some(key), Some(ty), lod)
    }

    /// The feature's own geometry.
    fn own() -> GeometryEntry {
        entry(Some("b1"), Some("bldg:Building"), 1)
    }

    fn object(
        prefix: &str,
        local: &str,
        id: Option<&str>,
        children: Vec<XmlProperty>,
    ) -> XmlProperty {
        let mut element = XmlProperty::new(prefix, local);
        if let Some(id) = id {
            element.attrs.push(("gml:id".to_owned(), id.to_owned()));
        }
        element.children = children;
        element
    }

    fn wrap(prefix: &str, local: &str, child: XmlProperty) -> XmlProperty {
        let mut wrapper = XmlProperty::new(prefix, local);
        wrapper.children.push(child);
        wrapper
    }

    fn name(text: &str) -> XmlProperty {
        let mut name = XmlProperty::new("gml", "name");
        name.text = Some(text.to_owned());
        name
    }

    /// `bldg:boundedBy` around a `bldg:WallSurface`.
    fn wall(id: Option<&str>, children: Vec<XmlProperty>) -> XmlProperty {
        wrap(
            "bldg",
            "boundedBy",
            object("bldg", "WallSurface", id, children),
        )
    }

    /// `bldg:opening` around a `bldg:Window`.
    fn window(id: Option<&str>, children: Vec<XmlProperty>) -> XmlProperty {
        wrap("bldg", "opening", object("bldg", "Window", id, children))
    }

    /// `bldg:consistsOfBuildingPart` around a `bldg:BuildingPart`.
    fn part(id: Option<&str>, children: Vec<XmlProperty>) -> XmlProperty {
        wrap(
            "bldg",
            "consistsOfBuildingPart",
            object("bldg", "BuildingPart", id, children),
        )
    }

    /// `bldg:interiorRoom` around a `bldg:Room`.
    fn room(id: &str) -> XmlProperty {
        wrap(
            "bldg",
            "interiorRoom",
            object("bldg", "Room", Some(id), Vec::new()),
        )
    }

    /// A room `id` in `bldg:opening`, where no class that has the property
    /// can hold it, so it is an orphan of its feature.
    fn misplaced_room(id: &str) -> XmlProperty {
        wrap(
            "bldg",
            "opening",
            object("bldg", "Room", Some(id), Vec::new()),
        )
    }

    fn parts_with(
        prefixes: &Prefixes,
        entries: Vec<GeometryEntry>,
        tree: Vec<XmlProperty>,
    ) -> FeatureParts {
        let (remaining, tree) = split_nested_objects(schema(), prefixes, tree);
        assert!(remaining.is_empty(), "{remaining:?}");
        FeatureParts {
            source: 0,
            class: classes::resolve("bldg:Building", prefixes, schema()).unwrap(),
            gml_id: Some("b1".to_owned()),
            parent_key: None,
            document_root: None,
            geometries: entries,
            properties: Vec::new(),
            tree,
            referenced: HashSet::new(),
            data_owners: HashMap::new(),
            emptied_holders: Vec::new(),
        }
    }

    /// `bldg:Building` `b1` with these members and attribute tree.
    fn building(entries: Vec<GeometryEntry>, tree: Vec<XmlProperty>) -> FeatureParts {
        parts_with(&Prefixes::citygml2(), entries, tree)
    }

    fn build_with(prefixes: &Prefixes, parts: FeatureParts) -> FeatureObjects {
        let mut classes = ClassResolver::new(prefixes, schema());
        build_feature_objects(parts, schema(), prefixes, &mut classes)
    }

    fn build(parts: FeatureParts) -> FeatureObjects {
        build_with(&Prefixes::citygml2(), parts)
    }

    fn child_ids(node: &ObjectNode) -> Vec<Option<&str>> {
        node.children
            .iter()
            .map(|child| child.object.gml_id.as_deref())
            .collect()
    }

    fn property_names(node: &ObjectNode) -> Vec<String> {
        node.properties
            .iter()
            .map(|placed| format!("{}:{}", placed.property.prefix, placed.property.local))
            .collect()
    }

    fn codes(codes: &[ErrorCode]) -> HashSet<ErrorCode> {
        codes.iter().copied().collect()
    }

    fn bldg(local: &str) -> QName {
        QName::new("http://www.opengis.net/citygml/building/2.0", local)
    }

    #[test]
    fn a_boundary_surface_is_split_out_of_its_wrapper_with_its_data() {
        let (remaining, tree) = split_nested_objects(
            schema(),
            &Prefixes::citygml2(),
            vec![wall(Some("w1"), vec![name("N")])],
        );
        assert!(remaining.is_empty());
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].element.local, "WallSurface");
        assert_eq!(tree[0].element.attr("gml:id"), Some("w1"));
        assert_eq!(tree[0].element.children, vec![name("N")]);
        assert!(tree[0].children.is_empty());
    }

    #[test]
    fn an_opening_is_split_into_its_walls_children() {
        let (_, tree) = split_nested_objects(
            schema(),
            &Prefixes::citygml2(),
            vec![wall(
                Some("w1"),
                vec![name("N"), window(Some("win1"), vec![name("W")])],
            )],
        );
        let wall = &tree[0];
        assert_eq!(wall.element.children, vec![name("N")]);
        assert_eq!(wall.children.len(), 1);
        assert_eq!(wall.children[0].element.local, "Window");
        assert_eq!(wall.children[0].element.attr("gml:id"), Some("win1"));
        assert_eq!(wall.children[0].element.children, vec![name("W")]);
    }

    /// `prefix:local` as an empty element with `attrs`.
    fn empty(prefix: &str, local: &str, attrs: &[(&str, &str)]) -> XmlProperty {
        let mut element = XmlProperty::new(prefix, local);
        element.attrs = attrs
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        element
    }

    #[test]
    fn a_reference_property_becomes_a_link_and_a_non_city_object_stays_for_placement() {
        let generalizes = wrap(
            "core",
            "generalizesTo",
            object("bldg", "Building", Some("x"), vec![name("N")]),
        );
        let address = wrap(
            "bldg",
            "address",
            object("core", "Address", None, Vec::new()),
        );
        let (remaining, tree) = split_nested_objects(
            schema(),
            &Prefixes::citygml2(),
            vec![generalizes, address.clone()],
        );
        assert_eq!(
            remaining,
            vec![
                empty("core", "generalizesTo", &[("xlink:href", "#x")]),
                address
            ]
        );
        assert!(tree.is_empty());
    }

    #[test]
    fn a_group_member_keeps_its_role_and_drops_the_copy_nested_in_it() {
        let mut member = wrap(
            "grp",
            "groupMember",
            object(
                "bldg",
                "Building",
                Some("b1"),
                vec![wall(Some("w1"), vec![name("N")])],
            ),
        );
        member
            .attrs
            .push(("role".to_owned(), "entrance".to_owned()));
        let parent = wrap(
            "grp",
            "parent",
            object("bldg", "Building", Some("b0"), Vec::new()),
        );
        let (remaining, tree) =
            split_nested_objects(schema(), &Prefixes::citygml2(), vec![member, parent]);
        assert_eq!(
            remaining,
            vec![
                empty(
                    "grp",
                    "groupMember",
                    &[("role", "entrance"), ("xlink:href", "#b1")]
                ),
                empty("grp", "parent", &[("xlink:href", "#b0")]),
            ]
        );
        // The wall is the copy's, and is written where the building lives.
        assert!(tree.is_empty());
    }

    #[test]
    fn a_reference_to_an_object_without_a_gml_id_is_left_for_placement() {
        let member = wrap(
            "grp",
            "groupMember",
            object("bldg", "Building", None, Vec::new()),
        );
        let (remaining, tree) =
            split_nested_objects(schema(), &Prefixes::citygml2(), vec![member.clone()]);
        assert_eq!(remaining, vec![member]);
        assert!(tree.is_empty());
    }

    #[test]
    fn only_a_local_href_names_a_target() {
        assert_eq!(local_link_target("#b1"), Some("b1"));
        assert_eq!(local_link_target("#"), None);
        assert_eq!(local_link_target("other.gml#b1"), None);
        assert_eq!(local_link_target("b1"), None);
    }

    #[test]
    fn a_group_class_is_recognised_through_its_substitution_group() {
        let prefixes = Prefixes::citygml2();
        let grp = |local: &str| QName::new(prefixes.profile().group, local);
        assert!(is_group(schema(), &prefixes, &grp("CityObjectGroup")));
        assert!(!is_group(schema(), &prefixes, &bldg("Building")));
    }

    #[test]
    fn reference_properties_follow_the_citygml_version() {
        let v3 = Prefixes::for_version(CityGmlVersion::V3);
        let p3 = v3.profile();
        let reference = |prefixes: &Prefixes, namespace: &str, local: &str| {
            is_reference(prefixes, &QName::new(namespace, local))
        };
        assert!(reference(&v3, p3.group, "groupMember"));
        assert!(reference(&v3, p3.group, "parent"));
        assert!(reference(&v3, p3.core, "generalizesTo"));
        assert!(reference(&v3, p3.core, "relatedTo"));
        let bldg3 = v3.namespace("bldg").unwrap();
        assert!(!reference(&v3, bldg3, "buildingRoom"));

        let v2 = Prefixes::citygml2();
        let p2 = v2.profile();
        assert!(reference(&v2, p2.group, "groupMember"));
        assert!(!reference(&v2, p2.core, "relatedTo"));
    }

    #[test]
    fn a_3_0_role_keeps_its_markup_and_links_its_member() {
        let v3 = Prefixes::for_version(CityGmlVersion::V3);
        let schema = SchemaSet::core_of(CityGmlVersion::V3).unwrap();
        let mut role = XmlProperty::new("grp", "Role");
        role.children.push(XmlProperty {
            text: Some("office".to_owned()),
            ..XmlProperty::new("grp", "role")
        });
        role.children.push(wrap(
            "grp",
            "groupMember",
            object("bldg", "BuildingRoom", Some("r1"), vec![name("room")]),
        ));
        let member = wrap("grp", "groupMember", role);

        let (remaining, tree) = split_nested_objects(schema, &v3, vec![member]);

        let mut linked = XmlProperty::new("grp", "Role");
        linked.children.push(XmlProperty {
            text: Some("office".to_owned()),
            ..XmlProperty::new("grp", "role")
        });
        linked
            .children
            .push(empty("grp", "groupMember", &[("xlink:href", "#r1")]));
        assert_eq!(remaining, vec![wrap("grp", "groupMember", linked)]);
        assert!(tree.is_empty());
    }

    #[test]
    fn a_2_0_reference_copy_nested_in_data_stays_inline() {
        let generalization = wrap(
            "core",
            "generalizesTo",
            object("bldg", "Building", Some("b0"), vec![name("B")]),
        );
        let container = wrap(
            "uro",
            "buildingDetailAttribute",
            wrap("uro", "BuildingDetailAttribute", generalization),
        );
        let prefixes = Prefixes::with_ade(&[("uro".to_owned(), URO.to_owned())]);

        let (remaining, tree) = split_nested_objects(schema(), &prefixes, vec![container.clone()]);

        assert_eq!(remaining, vec![container]);
        assert!(tree.is_empty());
    }

    #[test]
    fn containment_never_uses_a_reference_property() {
        let p = Prefixes::citygml2();
        assert_eq!(
            containment_slot(schema(), &p, &bldg("Building"), &bldg("WallSurface"))
                .map(|(_, property)| property),
            Some(bldg("boundedBy"))
        );
        assert_eq!(
            containment_slot(schema(), &p, &bldg("Building"), &bldg("Window")),
            None
        );
    }

    #[test]
    fn members_join_the_tree_objects_their_owner_keys_name() {
        let objects = build(building(
            vec![
                own(),
                member("w1", "bldg:WallSurface", 2),
                member("w2", "bldg:WallSurface", 2),
                member("w1", "bldg:WallSurface", 2),
            ],
            vec![wall(Some("w1"), Vec::new()), wall(Some("w2"), Vec::new())],
        ));
        let root = &objects.root;
        assert_eq!(root.geometries.len(), 1);
        assert_eq!(child_ids(root), [Some("w1"), Some("w2")]);
        for child in &root.children {
            assert_eq!(child.property, bldg("boundedBy"));
            assert_eq!(child.object.class.element, bldg("WallSurface"));
            assert_eq!(child.object.source, 0);
        }
        assert_eq!(root.children[0].object.geometries.len(), 2);
        assert_eq!(root.children[0].object.key.as_deref(), Some("w1"));
        assert!(objects.orphans.is_empty());
        assert_eq!(objects.key.as_deref(), Some("b1"));
        assert_eq!(root.key.as_deref(), Some("b1"));
    }

    #[test]
    fn a_member_joins_a_tree_object_at_any_depth() {
        let objects = build(building(
            vec![
                member("w1", "bldg:WallSurface", 2),
                member("win1", "bldg:Window", 3),
            ],
            vec![wall(Some("w1"), vec![window(Some("win1"), Vec::new())])],
        ));
        let wall = &objects.root.children[0].object;
        assert_eq!(wall.geometries.len(), 1);
        assert_eq!(wall.children.len(), 1);
        let window = &wall.children[0];
        assert_eq!(window.property, bldg("opening"));
        assert_eq!(window.object.class.element, bldg("Window"));
        assert_eq!(window.object.gml_id.as_deref(), Some("win1"));
        assert_eq!(window.object.geometries.len(), 1);
        assert!(objects.orphans.is_empty());
        assert!(objects.reports.is_empty());
    }

    #[test]
    fn an_owner_key_equal_to_the_features_id_is_the_feature_itself() {
        let objects = build(building(
            vec![own(), member("b1", "bldg:Building", 2)],
            Vec::new(),
        ));
        assert_eq!(objects.root.geometries.len(), 2);
        assert!(objects.root.children.is_empty());
        assert!(objects.orphans.is_empty());
        assert!(objects.reports.is_empty());
    }

    /// Objects are matched by `gml:id` alone: the geometry of a nested object
    /// without one names only its class, so it goes on the feature and is
    /// reported, and the object stays in place, keyless, with no geometry.
    #[test]
    fn an_id_less_objects_geometry_goes_on_the_feature_and_is_reported() {
        let objects = build(building(
            vec![own(), entry(None, Some("bldg:WallSurface"), 2)],
            vec![wall(None, vec![name("w")])],
        ));
        let root = &objects.root;
        assert_eq!(root.geometries.len(), 2);
        assert_eq!(root.children.len(), 1);
        let wall = &root.children[0].object;
        assert!(wall.geometries.is_empty());
        assert_eq!(wall.key, None);
        assert_eq!(wall.gml_id, None);
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlNestedDataNotMatched])
        );
    }

    #[test]
    fn an_owner_key_that_is_not_a_valid_xml_name_is_not_kept() {
        let objects = build(building(
            vec![
                member("1abc", "bldg:WallSurface", 2),
                member("a b", "bldg:WallSurface", 2),
            ],
            vec![
                wall(Some("1abc"), Vec::new()),
                wall(Some("a b"), Vec::new()),
            ],
        ));
        assert_eq!(child_ids(&objects.root), [None, None]);
        let keys: Vec<_> = objects
            .root
            .children
            .iter()
            .map(|child| child.object.key.as_deref())
            .collect();
        assert_eq!(keys, [Some("1abc"), Some("a b")]);
    }

    #[test]
    fn a_tree_object_without_geometry_is_kept_with_its_data() {
        let objects = build(building(
            vec![own()],
            vec![wall(Some("w1"), vec![name("N")])],
        ));
        let wall = &objects.root.children[0].object;
        assert_eq!(wall.gml_id.as_deref(), Some("w1"));
        assert_eq!(property_names(wall), ["gml:name"]);
        assert!(wall.geometries.is_empty());
        assert!(!wall.has_geometry());
        assert!(objects.reports.is_empty());
    }

    #[test]
    fn a_tree_object_loses_its_xml_attributes_to_the_written_element() {
        let objects = build(building(
            vec![member("w1", "bldg:WallSurface", 2)],
            vec![wall(Some("w1"), vec![name("N")])],
        ));
        let wall = &objects.root.children[0].object;
        assert_eq!(wall.geometries.len(), 1);
        assert_eq!(wall.properties[0].property, name("N"));
        assert!(objects.reports.is_empty());
    }

    #[test]
    fn a_member_whose_owner_is_not_in_the_tree_goes_on_the_feature_and_is_reported() {
        let objects = build(building(
            vec![member("w2", "bldg:WallSurface", 2)],
            vec![wall(Some("w1"), vec![name("N")])],
        ));
        let root = &objects.root;
        assert_eq!(child_ids(root), [Some("w1")]);
        assert_eq!(root.geometries.len(), 1);
        let w1 = &root.children[0].object;
        assert_eq!(property_names(w1), ["gml:name"]);
        assert!(w1.geometries.is_empty());
        assert!(objects.orphans.is_empty());
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlNestedDataNotMatched])
        );
    }

    #[test]
    fn the_tree_supplies_a_parent_that_owns_no_geometry() {
        let objects = build(building(
            vec![member("win1", "bldg:Window", 3)],
            vec![wall(Some("w1"), vec![window(Some("win1"), Vec::new())])],
        ));
        let wall = &objects.root.children[0].object;
        assert_eq!(wall.gml_id.as_deref(), Some("w1"));
        assert!(wall.geometries.is_empty());
        assert_eq!(child_ids(wall), [Some("win1")]);
        assert_eq!(wall.children[0].property, bldg("opening"));
        assert!(objects.root.has_geometry());
    }

    #[test]
    fn a_tree_object_of_no_class_hands_its_children_to_its_parent() {
        let abstract_object = wrap(
            "bldg",
            "opening",
            object(
                "core",
                "_CityObject",
                Some("c1"),
                vec![window(Some("win1"), Vec::new())],
            ),
        );
        let objects = build(building(
            vec![member("win1", "bldg:Window", 3)],
            vec![wall(Some("w1"), vec![abstract_object])],
        ));
        let wall = &objects.root.children[0].object;
        assert_eq!(child_ids(wall), [Some("win1")]);
        assert_eq!(wall.children[0].object.geometries.len(), 1);
        assert!(objects.reports.is_empty(), "{:?}", objects.reports);
    }

    #[test]
    fn an_unmatched_misspelt_owner_type_is_reported_and_its_geometry_kept_on_the_feature() {
        let objects = build(building(
            vec![member("s1", "bldg:WallSurfce", 2)],
            vec![wall(Some("w1"), Vec::new())],
        ));
        let root = &objects.root;
        assert_eq!(child_ids(root), [Some("w1")]);
        assert_eq!(root.geometries.len(), 1);
        assert!(root.children[0].object.geometries.is_empty());
        assert_eq!(
            objects.reports,
            codes(&[
                ErrorCode::CitygmlUnknownFeatureType,
                ErrorCode::CitygmlNestedDataNotMatched
            ])
        );
    }

    #[test]
    fn an_unmatched_owner_key_without_a_type_is_reported() {
        let objects = build(building(
            vec![entry(Some("x1"), None, 2)],
            vec![wall(Some("w1"), Vec::new())],
        ));
        assert_eq!(objects.root.geometries.len(), 1);
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlNestedDataNotMatched])
        );
    }

    #[test]
    fn a_key_less_owner_that_is_not_another_city_object_goes_quietly_on_the_feature() {
        for owner in [
            entry(None, None, 2),
            entry(None, Some("bldg:Building"), 2),
            entry(None, Some("core:Address"), 2),
            entry(None, Some("uro:DmGeometricAttribute"), 2),
        ] {
            let objects = build(building(vec![owner], vec![wall(Some("w1"), Vec::new())]));
            assert_eq!(objects.root.geometries.len(), 1);
            assert!(objects.root.children[0].object.geometries.is_empty());
            assert!(objects.reports.is_empty(), "{:?}", objects.reports);
        }
    }

    #[test]
    fn a_tree_object_of_no_class_is_reported_when_its_data_is_lost() {
        let abstract_object = |children| {
            wrap(
                "bldg",
                "boundedBy",
                object("core", "_CityObject", Some("c1"), children),
            )
        };
        let objects = build(building(
            vec![member("c1", "bldg:WallSurface", 2)],
            vec![abstract_object(vec![name("N")])],
        ));
        assert!(objects.root.children.is_empty());
        assert_eq!(objects.root.geometries.len(), 1);
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlNestedObjectNotWritten])
        );

        let objects = build(building(Vec::new(), vec![abstract_object(Vec::new())]));
        assert!(objects.root.children.is_empty());
        assert!(objects.reports.is_empty());
    }

    #[test]
    fn a_window_under_the_building_is_a_reported_orphan() {
        let objects = build(building(
            vec![own(), member("win1", "bldg:Window", 3)],
            vec![wrap(
                "bldg",
                "boundedBy",
                object("bldg", "Window", Some("win1"), Vec::new()),
            )],
        ));
        assert!(objects.root.children.is_empty());
        assert_eq!(objects.orphans.len(), 1);
        assert_eq!(objects.orphans[0].class.element, bldg("Window"));
        assert_eq!(objects.orphans[0].geometries.len(), 1);
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlParentCannotHold])
        );
    }

    #[test]
    fn without_a_tree_key_the_geometry_goes_on_the_feature_and_the_data_stays() {
        let objects = build(building(
            vec![member("w1", "bldg:WallSurface", 2)],
            vec![wall(None, vec![name("N")])],
        ));
        let root = &objects.root;
        assert_eq!(root.geometries.len(), 1);
        assert_eq!(child_ids(root), [None]);
        assert_eq!(property_names(&root.children[0].object), ["gml:name"]);
        assert!(root.children[0].object.geometries.is_empty());
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlNestedDataNotMatched])
        );
    }

    #[test]
    fn a_key_less_data_only_object_is_kept_beside_matched_ones() {
        let objects = build(building(
            vec![member("w1", "bldg:WallSurface", 2)],
            vec![wall(Some("w1"), Vec::new()), wall(None, vec![name("N")])],
        ));
        let root = &objects.root;
        assert_eq!(child_ids(root), [Some("w1"), None]);
        assert_eq!(root.children[0].object.geometries.len(), 1);
        assert_eq!(property_names(&root.children[1].object), ["gml:name"]);
        assert_eq!(root.children[1].object.key, None);
        assert!(objects.reports.is_empty());
    }

    #[test]
    fn nested_properties_are_placed_in_the_nested_classs_model() {
        let prefixes = Prefixes::with_ade(&[("uro".to_owned(), URO.to_owned())]);
        let mut ade = XmlProperty::new("uro", "buildingIDAttribute");
        ade.text = Some("x".to_owned());
        let objects = build_with(
            &prefixes,
            parts_with(
                &prefixes,
                vec![member("w1", "bldg:WallSurface", 2)],
                vec![wall(Some("w1"), vec![ade, name("N")])],
            ),
        );
        let wall = &objects.root.children[0].object;
        assert_eq!(property_names(wall), ["gml:name"]);
        assert!(
            objects
                .reports
                .contains(&ErrorCode::CitygmlAttributeNotPlaced)
        );
    }

    #[test]
    fn an_unambiguous_bare_owner_type_names_another_object() {
        let objects = build(building(vec![entry(None, Some("Room"), 4)], Vec::new()));
        assert_eq!(objects.root.geometries.len(), 1);
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlNestedDataNotMatched])
        );
    }

    #[test]
    fn an_ambiguous_bare_owner_type_is_reported() {
        let objects = build(building(
            vec![entry(None, Some("WallSurface"), 2)],
            Vec::new(),
        ));
        assert_eq!(objects.root.geometries.len(), 1);
        assert!(objects.root.children.is_empty());
        assert!(objects.orphans.is_empty());
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlUnknownFeatureType])
        );
    }

    fn attrs(value: serde_json::Value) -> Attributes {
        match AttributeValue::from(value) {
            AttributeValue::Map(map) => map,
            other => panic!("expected a map, got {other:?}"),
        }
    }

    /// Reads the attribute tree as the writer does, splits it and builds.
    fn read_and_build(
        tree: serde_json::Value,
        entries: Vec<GeometryEntry>,
    ) -> (FeatureObjects, Vec<properties::Skip>) {
        let prefixes = Prefixes::citygml2();
        let attributes = attrs(tree);
        let converted =
            properties::from_attributes(&attributes, &HashSet::new(), &prefixes, &|_, local| {
                properties::has_geometry_name(local)
            });
        let (remaining, tree) = split_nested_objects(schema(), &prefixes, converted.properties);
        let mut parts = building(entries, Vec::new());
        let (placed, skipped) = placement::place(schema(), &prefixes, &bldg("Building"), remaining);
        parts.properties = placed;
        parts.tree = tree;
        parts.data_owners = data_owners(&attributes, schema(), &prefixes);
        let mut skips = converted.skipped;
        skips.extend(skipped);
        (build(parts), skips)
    }

    #[test]
    fn a_data_less_object_read_with_its_id_matches_its_geometry() {
        let (objects, skipped) = read_and_build(
            json!({ "bldg:boundedBy": { "bldg:WallSurface": "", "bldg:WallSurface@gml:id": "w1" } }),
            vec![member("w1", "bldg:WallSurface", 2)],
        );
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(child_ids(&objects.root), [Some("w1")]);
        assert_eq!(objects.root.children[0].object.geometries.len(), 1);
        assert!(objects.reports.is_empty());
    }

    /// An id-less object read with data keeps its data in place; its
    /// geometry, which names no `gml:id`, goes on the feature and is reported.
    #[test]
    fn an_id_less_object_read_with_data_keeps_it_but_not_its_geometry() {
        let (objects, skipped) = read_and_build(
            json!({ "bldg:boundedBy": { "bldg:WallSurface": { "gml:name": "N" } } }),
            vec![entry(None, Some("bldg:WallSurface"), 2)],
        );
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(objects.root.children.len(), 1);
        let wall = &objects.root.children[0].object;
        assert_eq!(property_names(wall), ["gml:name"]);
        assert!(wall.geometries.is_empty());
        assert_eq!(objects.root.geometries.len(), 1);
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlNestedDataNotMatched])
        );
    }

    /// An object that is not a city object, such as an ADE object, stays in
    /// its city object's data, so its geometry goes on that city object,
    /// matched by the object's `gml:id`, even when the writer does not bind
    /// its namespace and leaves the object out.
    #[test]
    fn geometry_of_an_object_in_a_city_objects_data_goes_on_that_city_object() {
        let (objects, _) = read_and_build(
            json!({ "bldg:boundedBy": {
                "bldg:WallSurface": {
                    "uro:wallSurfaceDmAttribute": {
                        "uro:DmGeometricAttribute": { "uro:dmCode": "1" },
                        "uro:DmGeometricAttribute@gml:id": "dm1"
                    }
                },
                "bldg:WallSurface@gml:id": "w1"
            } }),
            vec![own(), member("dm1", "uro:DmGeometricAttribute", 0)],
        );
        let root = &objects.root;
        assert_eq!(root.geometries.len(), 1);
        assert_eq!(child_ids(root), [Some("w1")]);
        assert_eq!(root.children[0].object.geometries.len(), 1);
        assert!(
            !objects
                .reports
                .contains(&ErrorCode::CitygmlNestedDataNotMatched),
            "{:?}",
            objects.reports
        );
    }

    #[test]
    fn geometry_of_an_object_in_the_features_own_data_goes_on_the_feature() {
        let (objects, _) = read_and_build(
            json!({ "uro:buildingDmAttribute": {
                "uro:DmGeometricAttribute": "",
                "uro:DmGeometricAttribute@gml:id": "dm1"
            } }),
            vec![member("dm1", "uro:DmGeometricAttribute", 0)],
        );
        assert_eq!(objects.root.geometries.len(), 1);
        assert!(objects.reports.is_empty(), "{:?}", objects.reports);
    }

    #[test]
    fn a_key_held_through_a_reference_in_an_objects_data_is_not_that_objects() {
        let (objects, _) = read_and_build(
            json!({ "bldg:boundedBy": {
                "bldg:WallSurface": {
                    "core:generalizesTo": { "uro:Other": "", "uro:Other@gml:id": "g1" }
                },
                "bldg:WallSurface@gml:id": "w1"
            } }),
            vec![member("g1", "uro:Other", 2)],
        );
        assert!(objects.root.children[0].object.geometries.is_empty());
        assert_eq!(objects.root.geometries.len(), 1);
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlNestedDataNotMatched])
        );
    }

    /// Feature `source`: a `ty` keyed `id`, with geometry of its own and
    /// `entries` and `tree` besides, nesting under `parent`.
    fn feature_with(
        source: usize,
        ty: &str,
        id: &str,
        parent: Option<&str>,
        entries: Vec<GeometryEntry>,
        tree: Vec<XmlProperty>,
    ) -> FeatureObjects {
        let prefixes = Prefixes::citygml2();
        let (remaining, tree) = split_nested_objects(schema(), &prefixes, tree);
        assert!(remaining.is_empty(), "{remaining:?}");
        let mut geometries = vec![entry(Some(id), Some(ty), 2)];
        geometries.extend(entries);
        build(FeatureParts {
            source,
            class: classes::resolve(ty, &prefixes, schema()).unwrap(),
            gml_id: Some(id.to_owned()),
            parent_key: parent.map(str::to_owned),
            document_root: None,
            geometries,
            properties: Vec::new(),
            tree,
            referenced: HashSet::new(),
            data_owners: HashMap::new(),
            emptied_holders: Vec::new(),
        })
    }

    fn feature(source: usize, ty: &str, id: &str, parent: Option<&str>) -> FeatureObjects {
        feature_with(source, ty, id, parent, Vec::new(), Vec::new())
    }

    /// `key[property:child,...]`, with the property's local name.
    fn shape(node: &ObjectNode) -> String {
        let children: Vec<String> = node
            .children
            .iter()
            .map(|child| format!("{}:{}", child.property.local, shape(&child.object)))
            .collect();
        format!(
            "{}[{}]",
            node.key.as_deref().unwrap_or("-"),
            children.join(",")
        )
    }

    fn top_shapes(joined: &Joined) -> Vec<String> {
        joined
            .top
            .iter()
            .map(|top| {
                let orphan = if top.orphan { "orphan " } else { "" };
                format!("{orphan}{}", shape(&top.object))
            })
            .collect()
    }

    fn join_all(features: Vec<FeatureObjects>) -> Joined {
        let unmarked = vec![false; features.len()];
        join(
            features,
            schema(),
            &Prefixes::citygml2(),
            &unmarked,
            &unmarked,
        )
    }

    #[test]
    fn a_feature_joined_into_an_orphan_is_owned_with_its_orphans_by_the_orphans_owner() {
        // 0 is top-level; 1 joined into 0's orphan; 2 joined into 1's orphan;
        // 3 stays top-level on its own.
        let trees: [(usize, &[usize]); 4] = [(0, &[0]), (0, &[1]), (1, &[2]), (3, &[3])];
        assert_eq!(owners(trees, 4), [0, 0, 0, 3]);
    }

    #[test]
    fn an_orphan_cycle_still_ends() {
        let trees: [(usize, &[usize]); 2] = [(0, &[1]), (1, &[0])];
        assert_eq!(owners(trees, 2).len(), 2);
    }

    #[test]
    fn a_feature_naming_another_as_parent_is_nested_in_it() {
        let joined = join_all(vec![
            feature(0, "bldg:Building", "b1", None),
            feature(1, "bldg:WallSurface", "w1", Some("b1")),
            feature(2, "bldg:WallSurface", "w2", Some("b1")),
        ]);
        assert_eq!(joined.top.len(), 1);
        let b1 = &joined.top[0];
        assert!(!b1.orphan);
        assert_eq!(child_ids(&b1.object), [Some("w1"), Some("w2")]);
        assert_eq!(b1.object.children[0].property, bldg("boundedBy"));
        assert_eq!(b1.object.children[1].object.source, 2);
        assert_eq!(b1.roots, [0, 1, 2]);
        assert!(joined.reports.is_empty());
    }

    #[test]
    fn arrival_order_does_not_change_the_result() {
        let parent_first = join_all(vec![
            feature(0, "bldg:Building", "b1", None),
            feature(1, "bldg:WallSurface", "w1", Some("b1")),
            feature(2, "bldg:WallSurface", "w2", Some("b1")),
        ]);
        let children_first = join_all(vec![
            feature(0, "bldg:WallSurface", "w1", Some("b1")),
            feature(1, "bldg:WallSurface", "w2", Some("b1")),
            feature(2, "bldg:Building", "b1", None),
        ]);
        assert_eq!(
            top_shapes(&parent_first),
            ["b1[boundedBy:w1[],boundedBy:w2[]]"]
        );
        assert_eq!(top_shapes(&children_first), top_shapes(&parent_first));
        assert!(children_first.reports.is_empty());
    }

    #[test]
    fn a_feature_nests_under_an_object_inside_another_feature() {
        let joined = join_all(vec![
            feature_with(
                0,
                "bldg:Building",
                "b1",
                None,
                vec![member("WS1", "bldg:WallSurface", 2)],
                vec![wall(Some("WS1"), Vec::new())],
            ),
            feature(1, "bldg:Window", "win1", Some("WS1")),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[boundedBy:WS1[opening:win1[]]]"]);
        let wall = &joined.top[0].object.children[0].object;
        assert_eq!(wall.children[0].property, bldg("opening"));
        assert_eq!(wall.children[0].object.source, 1);
        assert!(joined.reports.is_empty());
    }

    #[test]
    fn a_chain_of_three_features_nests_at_every_depth() {
        let joined = join_all(vec![
            feature(0, "bldg:Window", "win1", Some("w1")),
            feature(1, "bldg:WallSurface", "w1", Some("b1")),
            feature(2, "bldg:Building", "b1", None),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[boundedBy:w1[opening:win1[]]]"]);
        assert_eq!(joined.top[0].roots, [0, 1, 2]);
        assert!(joined.reports.is_empty());
    }

    #[test]
    fn a_parent_key_matching_nothing_is_reported_and_left_top_level() {
        let joined = join_all(vec![
            feature(0, "bldg:Building", "b1", None),
            feature(1, "bldg:WallSurface", "w1", Some("b9")),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[]", "w1[]"]);
        assert_eq!(joined.reports, [(1, ErrorCode::CitygmlParentNotFound)]);
    }

    #[test]
    fn a_parent_key_matching_two_roots_is_ambiguous() {
        // Roots sharing a key but no document, as built by hand, or from two
        // different documents, may be two objects, as they are here: each
        // has geometry of its own.
        let own = |z| vec![member_at("b1", "bldg:Building", z)];
        for documents in [[None, None], [Some("d1"), Some("d2")]] {
            let mut features = vec![
                feature_with(0, "bldg:Building", "b1", None, own(0.0), Vec::new()),
                feature_with(1, "bldg:Building", "b1", None, own(1.0), Vec::new()),
                feature(2, "bldg:WallSurface", "w1", Some("b1")),
            ];
            for (feature, document) in features.iter_mut().zip(documents) {
                feature.document_root = document.map(str::to_owned);
            }
            let joined = join_all(features);
            assert_eq!(
                top_shapes(&joined),
                ["b1[]", "b1[]", "w1[]"],
                "{documents:?}"
            );
            assert_eq!(
                joined.reports,
                [(2, ErrorCode::CitygmlParentNotFound)],
                "{documents:?}"
            );
        }
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_second_copy_of_a_feature_from_its_document_is_left_out_whole() {
        let mut features = vec![
            feature(0, "bldg:Building", "b1", None),
            feature_with(
                1,
                "bldg:Building",
                "b1",
                None,
                vec![member("p9", "bldg:BuildingPart", 2)],
                vec![part(Some("p9"), Vec::new())],
            ),
            feature(2, "bldg:WallSurface", "w1", Some("b1")),
        ];
        for feature in &mut features {
            feature.document_root = Some("b1".to_owned());
        }
        let joined = join_all(features);
        assert_eq!(top_shapes(&joined), ["b1[boundedBy:w1[]]"]);
        assert_eq!(joined.top[0].roots, [0, 2]);
        assert_eq!(joined.copies, [false, true, false]);
        assert_eq!(
            joined.reports,
            [(1, ErrorCode::CitygmlDuplicateObjectNotWritten)]
        );
    }

    #[test]
    fn a_feature_naming_its_own_orphan_is_a_cycle() {
        let joined = join_all(vec![feature_with(
            0,
            "bldg:WallSurface",
            "w1",
            Some("r9"),
            vec![member("r9", "bldg:Room", 4)],
            vec![misplaced_room("r9")],
        )]);
        assert_eq!(top_shapes(&joined), ["w1[]", "orphan r9[]"]);
        assert_eq!(joined.reports, [(0, ErrorCode::CitygmlParentCycle)]);
    }

    #[test]
    fn only_a_property_that_nests_a_city_object_holds_objects() {
        let mut containment = ContainmentProperties::default();
        let p = Prefixes::citygml2();
        let core = |local: &str| QName::new("http://www.opengis.net/citygml/2.0", local);
        for (parent, property, holds) in [
            (bldg("WallSurface"), bldg("opening"), true),
            (bldg("Building"), bldg("boundedBy"), true),
            (bldg("Building"), bldg("consistsOfBuildingPart"), true),
            (bldg("Building"), bldg("measuredHeight"), false),
            (bldg("Building"), bldg("opening"), false),
            (bldg("Building"), core("generalizesTo"), false),
        ] {
            assert_eq!(
                containment.holds_objects(schema(), &p, &parent, &property),
                holds,
                "{parent:?} {property:?}"
            );
        }
    }

    #[test]
    fn a_parent_whose_class_cannot_hold_the_feature_is_reported() {
        let joined = join_all(vec![
            feature(0, "bldg:Building", "b1", None),
            feature(1, "bldg:Window", "win1", Some("b1")),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[]", "win1[]"]);
        assert_eq!(joined.reports, [(1, ErrorCode::CitygmlParentCannotHold)]);
    }

    #[test]
    fn a_cycle_between_features_is_broken_and_reported() {
        let joined = join_all(vec![
            feature(0, "bldg:BuildingPart", "p1", Some("p2")),
            feature(1, "bldg:BuildingPart", "p2", Some("p1")),
        ]);
        assert_eq!(top_shapes(&joined), ["p2[consistsOfBuildingPart:p1[]]"]);
        assert_eq!(joined.reports, [(1, ErrorCode::CitygmlParentCycle)]);
    }

    #[test]
    fn a_feature_naming_an_object_of_its_own_is_a_cycle() {
        let joined = join_all(vec![feature_with(
            0,
            "bldg:Building",
            "b1",
            Some("p1"),
            vec![member("p1", "bldg:BuildingPart", 2)],
            vec![part(Some("p1"), Vec::new())],
        )]);
        assert_eq!(top_shapes(&joined), ["b1[consistsOfBuildingPart:p1[]]"]);
        assert_eq!(joined.reports, [(0, ErrorCode::CitygmlParentCycle)]);
    }

    #[test]
    fn a_nested_copy_of_an_object_written_elsewhere_is_left_out() {
        let members = || vec![member("p1", "bldg:BuildingPart", 2)];
        let tree = || vec![part(Some("p1"), Vec::new())];
        let joined = join_all(vec![
            feature_with(0, "bldg:Building", "b1", None, members(), tree()),
            feature_with(1, "bldg:Building", "b2", None, members(), tree()),
        ]);
        assert_eq!(
            top_shapes(&joined),
            ["b1[consistsOfBuildingPart:p1[]]", "b2[]"]
        );
        assert_eq!(
            joined.reports,
            [(1, ErrorCode::CitygmlDuplicateObjectNotWritten)]
        );
    }

    #[test]
    fn a_nested_copy_of_a_feature_is_left_out_for_the_feature() {
        let joined = join_all(vec![
            feature_with(
                0,
                "bldg:Building",
                "b1",
                None,
                vec![member("w1", "bldg:WallSurface", 2)],
                vec![wall(Some("w1"), Vec::new())],
            ),
            feature(1, "bldg:WallSurface", "w1", Some("b1")),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[boundedBy:w1[]]"]);
        assert_eq!(joined.top[0].object.children[0].object.source, 1);
        assert_eq!(
            joined.reports,
            [(0, ErrorCode::CitygmlDuplicateObjectNotWritten)]
        );
    }

    #[test]
    fn a_nested_features_orphans_stay_top_level_in_its_place() {
        let joined = join_all(vec![
            feature(0, "bldg:Building", "b1", None),
            feature_with(
                1,
                "bldg:WallSurface",
                "w1",
                Some("b1"),
                vec![member("r9", "bldg:Room", 4)],
                vec![misplaced_room("r9")],
            ),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[boundedBy:w1[]]", "orphan r9[]"]);
        assert!(joined.top[1].roots.is_empty());
    }

    #[test]
    fn members_owned_by_an_object_held_through_a_reference_are_left_out() {
        // A group read with its members and its parent building inlined: their
        // geometry is the group's members, but they live elsewhere.
        let mut parts = building(
            vec![
                own(),
                member("r1", "bldg:Room", 4),
                member("b2", "bldg:Building", 2),
                member("r2", "bldg:Room", 4),
                member("i1", "bldg:IntBuildingInstallation", 4),
            ],
            Vec::new(),
        );
        parts.referenced = ["r1", "b2", "r2", "i1"].map(str::to_owned).into();

        let objects = build(parts);

        assert_eq!(objects.root.geometries.len(), 1);
        assert!(objects.root.children.is_empty());
        assert!(objects.orphans.is_empty());
        assert!(objects.reports.is_empty(), "{:?}", objects.reports);
    }

    #[test]
    fn a_referenced_key_the_feature_also_holds_keeps_its_members() {
        let mut parts = building(
            vec![own(), member("w1", "bldg:WallSurface", 2)],
            vec![wall(Some("w1"), vec![name("N")])],
        );
        parts.referenced = ["w1", "b1"].map(str::to_owned).into();

        let objects = build(parts);

        assert_eq!(objects.root.geometries.len(), 1);
        assert_eq!(child_ids(&objects.root), [Some("w1")]);
        assert_eq!(objects.root.children[0].object.geometries.len(), 1);
    }

    /// What the reader writes for id-less walls when it does not record the
    /// hierarchy: the walls' geometry goes on the feature, flattened as the
    /// legacy writer does, and is reported.
    #[test]
    fn a_key_less_member_of_another_city_object_class_goes_on_the_feature() {
        let objects = build(building(
            vec![
                own(),
                entry(None, Some("bldg:WallSurface"), 2),
                entry(None, Some("bldg:WallSurface"), 2),
                entry(None, Some("bldg:Building"), 2),
            ],
            vec![wall(None, Vec::new()), wall(None, Vec::new())],
        ));
        let root = &objects.root;
        assert_eq!(root.geometries.len(), 4);
        assert_eq!(child_ids(root), [None, None]);
        for child in &root.children {
            assert!(child.object.geometries.is_empty());
        }
        assert_eq!(
            objects.reports,
            codes(&[ErrorCode::CitygmlNestedDataNotMatched])
        );
    }

    #[test]
    fn a_nested_copy_beats_an_orphan_copy_in_either_order() {
        // b0 holds r1 under a wall, which cannot hold it, so r1 is its
        // orphan; b1 holds the same r1 as a room.
        let orphaned = |source| {
            feature_with(
                source,
                "bldg:Building",
                "b0",
                None,
                vec![member("r1", "bldg:Room", 4)],
                vec![wall(Some("w0"), vec![misplaced_room("r1")])],
            )
        };
        let nested = |source| {
            feature_with(
                source,
                "bldg:Building",
                "b1",
                None,
                vec![member("r1", "bldg:Room", 4)],
                vec![room("r1")],
            )
        };

        let orphan_first = join_all(vec![orphaned(0), nested(1)]);
        let nested_first = join_all(vec![nested(0), orphaned(1)]);

        assert_eq!(
            top_shapes(&orphan_first),
            ["b0[boundedBy:w0[]]", "b1[interiorRoom:r1[]]"]
        );
        assert_eq!(
            orphan_first.reports,
            [(0, ErrorCode::CitygmlDuplicateObjectNotWritten)]
        );
        assert_eq!(
            top_shapes(&nested_first),
            ["b1[interiorRoom:r1[]]", "b0[boundedBy:w0[]]"]
        );
        assert_eq!(
            nested_first.reports,
            [(1, ErrorCode::CitygmlDuplicateObjectNotWritten)]
        );
    }

    #[test]
    fn objects_sharing_a_key_but_not_their_content_are_both_kept() {
        let joined = join_all(vec![
            feature_with(
                0,
                "bldg:Building",
                "b1",
                None,
                vec![member_at("w1", "bldg:WallSurface", 0.0)],
                vec![wall(Some("w1"), Vec::new())],
            ),
            feature_with(
                1,
                "bldg:Building",
                "b2",
                None,
                vec![member_at("w1", "bldg:WallSurface", 3.0)],
                vec![wall(Some("w1"), Vec::new())],
            ),
            feature_with(
                2,
                "bldg:WallSurface",
                "w1",
                Some("b9"),
                vec![member_at("w1", "bldg:WallSurface", 5.0)],
                Vec::new(),
            ),
        ]);
        assert_eq!(
            top_shapes(&joined),
            ["b1[boundedBy:w1[]]", "b2[boundedBy:w1[]]", "w1[]"]
        );
        assert_eq!(joined.reports, [(2, ErrorCode::CitygmlParentNotFound)]);
        assert_eq!(joined.copies, [false, false, false]);
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_feature_equal_to_an_earlier_one_is_left_out_whole() {
        let building = |source| {
            feature_with(
                source,
                "bldg:Building",
                "b1",
                None,
                vec![member_at("w1", "bldg:WallSurface", 0.0)],
                vec![wall(Some("w1"), Vec::new())],
            )
        };
        let joined = join_all(vec![building(0), building(1)]);
        assert_eq!(top_shapes(&joined), ["b1[boundedBy:w1[]]"]);
        assert_eq!(joined.top[0].roots, [0]);
        assert_eq!(joined.copies, [false, true]);
        assert_eq!(
            joined.reports,
            [(1, ErrorCode::CitygmlDuplicateObjectNotWritten)]
        );
    }

    #[cfg(not(feature = "new-geometry"))]
    #[test]
    fn the_legacy_writer_leaves_no_feature_out_as_a_copy() {
        let mut features = vec![
            feature(0, "bldg:Building", "b1", None),
            feature(1, "bldg:Building", "b1", None),
        ];
        for feature in &mut features {
            feature.document_root = Some("b1".to_owned());
        }
        let joined = join_all(features);
        assert_eq!(top_shapes(&joined), ["b1[]", "b1[]"]);
        assert_eq!(joined.copies, [false, false]);
        assert!(joined.reports.is_empty());
    }

    /// Feature `source`, a `ty` keyed `id` under `parent`, read from the
    /// document whose top-level object is `document`.
    #[cfg(feature = "new-geometry")]
    fn in_document(
        source: usize,
        ty: &str,
        id: &str,
        parent: Option<&str>,
        document: &str,
    ) -> FeatureObjects {
        let mut objects = feature(source, ty, id, parent);
        objects.document_root = Some(document.to_owned());
        objects
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_whole_copy_its_parent_holds_beats_an_earlier_one_whose_parent_is_missing() {
        // A group g1 that is not among the features names room r1 as a member:
        // the reader extracts r1 from it first, naming g1 as its parent.
        let joined = join_all(vec![
            in_document(0, "bldg:Room", "r1", Some("g1"), "g1"),
            in_document(1, "bldg:Building", "b1", None, "b1"),
            in_document(2, "bldg:Room", "r1", Some("b1"), "b1"),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[interiorRoom:r1[]]"]);
        assert_eq!(joined.top[0].roots, [1, 2]);
        assert_eq!(joined.copies, [true, false, false]);
        assert_eq!(
            joined.reports,
            [(0, ErrorCode::CitygmlDuplicateObjectNotWritten)]
        );
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_whole_copy_whose_parent_is_reached_through_a_reference_loses() {
        // The group's `grp:parent` b1 is extracted from it with its room, both
        // ahead of the real ones; that b1 names the missing group as parent.
        let joined = join_all(vec![
            in_document(0, "bldg:Building", "b1", Some("g1"), "g1"),
            in_document(1, "bldg:Room", "r1", Some("b1"), "g1"),
            in_document(2, "bldg:Room", "r1", Some("b1"), "b1"),
            in_document(3, "bldg:Building", "b1", None, "b1"),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[interiorRoom:r1[]]"]);
        assert_eq!(joined.top[0].roots, [2, 3]);
        assert_eq!(joined.copies, [true, true, false, false]);
        assert_eq!(
            joined.reports,
            [
                (0, ErrorCode::CitygmlDuplicateObjectNotWritten),
                (1, ErrorCode::CitygmlDuplicateObjectNotWritten)
            ]
        );
    }

    /// The CityGML reader's shape for a group listed ahead of its building,
    /// read with extractTags: the copies it extracts through the group's
    /// `grp:groupMember` and `grp:parent` name no parent, as the group they
    /// sit in is not extracted, but are not their document's top-level
    /// object. They lose to the real ones.
    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_parentless_copy_from_inside_another_object_loses_to_a_nested_one() {
        let joined = join_all(vec![
            in_document(0, "bldg:Room", "r1", None, "g1"),
            in_document(1, "bldg:Room", "r1", Some("b1"), "g1"),
            in_document(2, "bldg:Building", "b1", None, "g1"),
            in_document(3, "bldg:Room", "r1", Some("b1"), "b1"),
            in_document(4, "bldg:Building", "b1", None, "b1"),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[interiorRoom:r1[]]"]);
        assert_eq!(joined.top[0].roots, [3, 4]);
        assert_eq!(joined.copies, [true, true, true, false, false]);
        assert_eq!(
            joined.reports,
            [
                (0, ErrorCode::CitygmlDuplicateObjectNotWritten),
                (1, ErrorCode::CitygmlDuplicateObjectNotWritten),
                (2, ErrorCode::CitygmlDuplicateObjectNotWritten)
            ]
        );
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn equal_whole_copies_placed_alike_keep_the_first() {
        let joined = join_all(vec![
            in_document(0, "bldg:Building", "b1", None, "b1"),
            in_document(1, "bldg:Room", "r1", Some("b1"), "b1"),
            in_document(2, "bldg:Room", "r1", Some("b1"), "b1"),
        ]);
        assert_eq!(top_shapes(&joined), ["b1[interiorRoom:r1[]]"]);
        assert_eq!(joined.copies, [false, false, true]);
    }

    /// [`in_document`] as a 3.0 feature.
    #[cfg(feature = "new-geometry")]
    fn in_document_3_0(
        source: usize,
        ty: &str,
        id: &str,
        parent: Option<&str>,
        document: &str,
    ) -> FeatureObjects {
        let prefixes = Prefixes::for_version(CityGmlVersion::V3);
        let schema = SchemaSet::core_of(CityGmlVersion::V3).unwrap();
        let mut classes = ClassResolver::new(&prefixes, schema);
        let mut objects = build_feature_objects(
            FeatureParts {
                source,
                class: classes::resolve(ty, &prefixes, schema).unwrap(),
                gml_id: Some(id.to_owned()),
                parent_key: parent.map(str::to_owned),
                document_root: None,
                geometries: vec![entry(Some(id), Some(ty), 2)],
                properties: Vec::new(),
                tree: Vec::new(),
                referenced: HashSet::new(),
                data_owners: HashMap::new(),
                emptied_holders: Vec::new(),
            },
            schema,
            &prefixes,
            &mut classes,
        );
        objects.document_root = Some(document.to_owned());
        objects
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn of_whole_copies_placed_alike_the_one_its_parent_held_directly_is_kept() {
        // `b2` held its copy of `r1` only inside an object not extracted, so
        // the emptied property for it is not on `b2` itself.
        let prefixes = Prefixes::for_version(CityGmlVersion::V3);
        let schema = SchemaSet::core_of(CityGmlVersion::V3).unwrap();
        let building_room = QName::new(prefixes.namespace("bldg").unwrap(), "buildingRoom");
        for holder_first in [false, true] {
            let mut holder = in_document_3_0(0, "bldg:Building", "b1", None, "b1");
            holder.emptied_holders = vec![EmptiedHolder {
                property: building_room.clone(),
                own: true,
            }];
            let pairs = [
                vec![
                    in_document_3_0(0, "bldg:Building", "b2", None, "b2"),
                    in_document_3_0(0, "bldg:BuildingRoom", "r1", Some("b2"), "b2"),
                ],
                vec![
                    holder,
                    in_document_3_0(0, "bldg:BuildingRoom", "r1", Some("b1"), "b1"),
                ],
            ];
            let mut features: Vec<FeatureObjects> = if holder_first {
                pairs.into_iter().rev().flatten().collect()
            } else {
                pairs.into_iter().flatten().collect()
            };
            for (source, feature) in features.iter_mut().enumerate() {
                feature.root.source = source;
            }
            let unmarked = vec![false; features.len()];

            let joined = join(features, schema, &prefixes, &unmarked, &unmarked);

            let mut shapes = top_shapes(&joined);
            shapes.sort();
            assert_eq!(shapes, ["b1[buildingRoom:r1[]]", "b2[]"], "{holder_first}");
            let copy = if holder_first { 3 } else { 1 };
            let mut copies = vec![false; 4];
            copies[copy] = true;
            assert_eq!(joined.copies, copies, "{holder_first}");
            assert!(joined.reports.is_empty(), "{holder_first}");
        }
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn of_whole_copies_placed_alike_one_parent_names_twice_counts_once() {
        // `b1` is named the parent of two copies of `r1`, as when its own
        // unit references the room it holds, but holds the room once.
        let prefixes = Prefixes::for_version(CityGmlVersion::V3);
        let schema = SchemaSet::core_of(CityGmlVersion::V3).unwrap();
        let building_room = QName::new(prefixes.namespace("bldg").unwrap(), "buildingRoom");
        for holder_first in [false, true] {
            let mut holder = in_document_3_0(0, "bldg:Building", "b1", None, "b1");
            holder.emptied_holders = vec![EmptiedHolder {
                property: building_room.clone(),
                own: true,
            }];
            let pairs = [
                vec![
                    in_document_3_0(0, "bldg:Building", "b2", None, "b2"),
                    in_document_3_0(0, "bldg:BuildingRoom", "r1", Some("b2"), "b2"),
                ],
                vec![
                    holder,
                    in_document_3_0(0, "bldg:BuildingRoom", "r1", Some("b1"), "b1"),
                    in_document_3_0(0, "bldg:BuildingRoom", "r1", Some("b1"), "b1"),
                ],
            ];
            let mut features: Vec<FeatureObjects> = if holder_first {
                pairs.into_iter().rev().flatten().collect()
            } else {
                pairs.into_iter().flatten().collect()
            };
            for (source, feature) in features.iter_mut().enumerate() {
                feature.root.source = source;
            }
            let unmarked = vec![false; features.len()];

            let joined = join(features, schema, &prefixes, &unmarked, &unmarked);

            let mut shapes = top_shapes(&joined);
            shapes.sort();
            assert_eq!(shapes, ["b1[buildingRoom:r1[]]", "b2[]"], "{holder_first}");
            // The second copy `b1` names is left out; `b2`'s is linked.
            let second = if holder_first { 2 } else { 4 };
            assert_eq!(
                joined.reports,
                [(second, ErrorCode::CitygmlDuplicateObjectNotWritten)],
                "{holder_first}"
            );
        }
    }

    /// An id-less wall of class `bldg:WallSurface`, one triangle at height
    /// `z`: its member, which names no owner `gml:id`, and its entry in the
    /// attribute tree.
    fn id_less_wall(z: f64) -> (GeometryEntry, XmlProperty) {
        let mut member = member_at("-", "bldg:WallSurface", z);
        member.owner.key = None;
        (member, wall(None, Vec::new()))
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_feature_equal_to_an_earlier_one_with_id_less_objects_is_left_out_whole() {
        let building = |source| {
            let (member, tree) = id_less_wall(0.0);
            feature_with(
                source,
                "bldg:Building",
                "b1",
                None,
                vec![member],
                vec![tree],
            )
        };
        let joined = join_all(vec![building(0), building(1)]);
        assert_eq!(joined.copies, [false, true]);
        assert_eq!(joined.top.len(), 1);
        assert_eq!(
            joined.reports,
            [(1, ErrorCode::CitygmlDuplicateObjectNotWritten)]
        );
    }

    #[test]
    fn buildings_sharing_a_key_with_different_id_less_walls_are_both_kept() {
        let building = |source, z| {
            let (member, tree) = id_less_wall(z);
            feature_with(
                source,
                "bldg:Building",
                "b1",
                None,
                vec![member],
                vec![tree],
            )
        };
        let joined = join_all(vec![building(0, 0.0), building(1, 3.0)]);
        assert_eq!(
            top_shapes(&joined),
            ["b1[boundedBy:-[]]", "b1[boundedBy:-[]]"]
        );
        assert_eq!(joined.copies, [false, false]);
        assert!(joined.reports.is_empty(), "{:?}", joined.reports);
    }

    #[test]
    fn a_nested_copy_holding_an_id_less_object_is_left_out() {
        // p1 with an id-less wall, in b1 and again in b2, as the reader
        // inlines a `consistsOfBuildingPart` xlink.
        let building = |source, id| {
            let (wall_member, wall_tree) = id_less_wall(0.0);
            feature_with(
                source,
                "bldg:Building",
                id,
                None,
                vec![member("p1", "bldg:BuildingPart", 2), wall_member],
                vec![part(Some("p1"), vec![wall_tree])],
            )
        };
        let joined = join_all(vec![building(0, "b1"), building(1, "b2")]);
        assert_eq!(
            top_shapes(&joined),
            ["b1[consistsOfBuildingPart:p1[boundedBy:-[]]]", "b2[]"]
        );
        assert_eq!(
            joined.reports,
            [(1, ErrorCode::CitygmlDuplicateObjectNotWritten)]
        );
    }

    #[test]
    fn an_object_inlined_twice_in_one_feature_is_written_once() {
        // w1 inline once and again through `bldg:boundedBy xlink:href`: the
        // reader repeats it in the tree and emits its geometry per occurrence.
        let wall_member = || member_at("w1", "bldg:WallSurface", 0.0);
        let built = build(building(
            vec![own(), wall_member(), wall_member()],
            vec![
                wall(Some("w1"), vec![name("N")]),
                wall(Some("w1"), vec![name("N")]),
            ],
        ));
        assert_eq!(shape(&built.root), "b1[boundedBy:w1[]]");
        assert_eq!(built.root.children[0].object.geometries.len(), 1);
        assert!(built.orphans.is_empty());
        assert_eq!(
            built.reports,
            codes(&[ErrorCode::CitygmlDuplicateObjectNotWritten])
        );
    }

    #[test]
    fn an_object_repeated_through_another_wrapper_is_written_once() {
        let wall_member = || member_at("w1", "bldg:WallSurface", 0.0);
        let built = build(building(
            vec![own(), wall_member(), wall_member()],
            vec![
                wall(Some("w1"), vec![name("N")]),
                wrap(
                    "bldg",
                    "consistsOfBuildingPart",
                    object("bldg", "WallSurface", Some("w1"), vec![name("N")]),
                ),
            ],
        ));
        assert_eq!(shape(&built.root), "b1[boundedBy:w1[]]");
        assert_eq!(built.root.children[0].object.geometries.len(), 1);
        assert!(built.orphans.is_empty());
        assert_eq!(
            built.reports,
            codes(&[ErrorCode::CitygmlDuplicateObjectNotWritten])
        );
    }

    #[test]
    fn objects_sharing_a_key_but_not_their_data_both_stay() {
        let built = build(building(
            vec![own(), member_at("w1", "bldg:WallSurface", 0.0)],
            vec![
                wall(Some("w1"), vec![name("A")]),
                wall(Some("w1"), vec![name("B")]),
            ],
        ));
        assert_eq!(shape(&built.root), "b1[boundedBy:w1[],boundedBy:w1[]]");
        assert!(built.reports.is_empty());
    }

    #[test]
    fn a_feature_that_only_loses_a_nested_copy_is_not_a_whole_copy() {
        let members = || vec![member("p1", "bldg:BuildingPart", 2)];
        let tree = || vec![part(Some("p1"), Vec::new())];
        let joined = join_all(vec![
            feature_with(0, "bldg:Building", "b1", None, members(), tree()),
            feature_with(1, "bldg:Building", "b2", None, members(), tree()),
        ]);
        assert_eq!(joined.copies, [false, false]);
    }

    const URF: &str = "https://www.geospatial.jp/iur/urf/3.1";

    /// i-UR's Urban Function ADE 3.1, read from a PLATEAU dataset's own copy.
    fn urf() -> (SchemaSet, Prefixes) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../testing/data/fixtures/plateau-citymodel/43206_tamana-shi_city_2024_citygml_2_op/schemas/iur/urf/3.1/urbanFunction.xsd",
        );
        let schema = SchemaSet::with_ade(&[path]).unwrap();
        let prefixes = Prefixes::with_ade(&[("urf".to_owned(), URF.to_owned())]);
        (schema, prefixes)
    }

    /// `urf:DistrictPlan` can nest a `urf:DistrictDevelopmentPlan` through
    /// `urf:target`, declared on every urban function and typed for any city
    /// object, or through its own `urf:districtDevelopmentPlan`, declared
    /// after it. The first used to win whatever the source wrote.
    #[test]
    fn a_nested_ade_object_keeps_the_wrapper_the_source_used() {
        let (schema, prefixes) = urf();
        let plan = QName::new(URF, "DistrictPlan");
        let development = QName::new(URF, "DistrictDevelopmentPlan");
        let own = QName::new(URF, "districtDevelopmentPlan");

        let first = containment_slot(&schema, &prefixes, &plan, &development).unwrap();
        assert_eq!(first.1, QName::new(URF, "target"));
        let kept =
            containment_slot_via(&schema, &prefixes, &plan, &development, Some(&own)).unwrap();
        assert_eq!(kept.1, own);
        assert!(kept.0 > first.0);
        // A wrapper that cannot hold the child falls back to the first slot.
        let unrelated = QName::new(URF, "function");
        assert_eq!(
            containment_slot_via(&schema, &prefixes, &plan, &development, Some(&unrelated)),
            Some(first)
        );

        let tree = vec![wrap(
            "urf",
            "districtDevelopmentPlan",
            object(
                "urf",
                "DistrictDevelopmentPlan",
                Some("ddp1"),
                vec![name("N")],
            ),
        )];
        let (remaining, tree) = split_nested_objects(&schema, &prefixes, tree);
        assert!(remaining.is_empty(), "{remaining:?}");
        assert_eq!(tree[0].wrapper, own);
        let parts = FeatureParts {
            source: 0,
            class: classes::resolve("urf:DistrictPlan", &prefixes, &schema).unwrap(),
            gml_id: Some("dp1".to_owned()),
            parent_key: None,
            document_root: None,
            geometries: Vec::new(),
            properties: Vec::new(),
            tree,
            referenced: HashSet::new(),
            data_owners: HashMap::new(),
            emptied_holders: Vec::new(),
        };
        let mut classes = ClassResolver::new(&prefixes, &schema);
        let objects = build_feature_objects(parts, &schema, &prefixes, &mut classes);
        assert!(objects.reports.is_empty(), "{:?}", objects.reports);
        assert_eq!(child_ids(&objects.root), [Some("ddp1")]);
        assert_eq!(objects.root.children[0].property, own);
        assert_eq!(objects.root.children[0].slot, kept.0);
    }
}
