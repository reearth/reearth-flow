//! Reads fastxml's compiled particle trees into slots. fastxml's own content
//! automaton is no substitute: its positions are leaves, not the top-level
//! particles a writer orders children by, and their bounds are private.

use std::collections::{HashMap, HashSet};

use fastxml::schema::types::{
    CompiledSchema, ComplexType, DerivationMethod, ElementDef, NsName, Particle, TypeDef,
};
use fastxml::schema::xsd::XSD_NAMESPACE;

use super::model::{ClassModel, Slot, SlotAccepts};
use super::{CityGmlVersion, MaxOccurs, QName, SchemaError, Wildcard};

/// What the model keeps of a global element.
#[derive(Debug, Clone)]
pub(super) struct ElementInfo {
    pub(super) type_name: Option<QName>,
    pub(super) substitution_group: Option<QName>,
    pub(super) is_abstract: bool,
}

/// How deep a derivation or substitution chain may run before it is taken
/// for a cycle.
pub(super) const MAX_DEPTH: u32 = 32;

/// The global elements, and the class model of every named complex type and,
/// under CityGML 3.0, of every anonymous complex type a local element carries.
type Built = (HashMap<QName, ElementInfo>, HashMap<QName, ClassModel>);

pub(super) fn build(
    version: CityGmlVersion,
    schema: &CompiledSchema,
) -> Result<Built, SchemaError> {
    let mut elements = HashMap::new();
    let mut substitutes: HashMap<QName, Vec<QName>> = HashMap::new();
    let mut element_types = HashMap::new();
    for (name, def) in &schema.elements_ns {
        let name = qname(name);
        if let Some(type_name) = &def.type_ns {
            element_types.insert(name.clone(), qname(type_name));
        }
        let head = def.substitution_ns.as_ref().map(qname);
        if let Some(head) = &head {
            substitutes
                .entry(head.clone())
                .or_default()
                .push(name.clone());
        }
        elements.insert(
            name,
            ElementInfo {
                type_name: def.type_ns.as_ref().map(qname),
                substitution_group: head,
                is_abstract: def.is_abstract,
            },
        );
    }
    let builder = Builder {
        substitutes,
        element_types,
        anonymous_types: version == CityGmlVersion::V3,
    };
    let mut classes = HashMap::new();
    for (name, def) in &schema.types_ns {
        // The built-in types carry no element content worth a class.
        let TypeDef::Complex(ct) = def else { continue };
        if &*name.namespace_uri == XSD_NAMESPACE {
            continue;
        }
        builder.class(schema, qname(name), ct, &mut classes)?;
    }
    Ok((elements, classes))
}

/// A type's content in document order, each particle with the type that
/// declares it: an extension's base chain first, then its own particle. A
/// restriction restates its content, so it inherits none.
fn effective(
    schema: &CompiledSchema,
    owner: &QName,
    ct: &ComplexType,
    depth: u32,
) -> Result<Vec<(QName, Particle)>, SchemaError> {
    if depth > MAX_DEPTH {
        return Err(SchemaError::Cycle {
            kind: "type",
            name: ct.name.clone(),
        });
    }
    let mut out = Vec::new();
    if ct.derivation == Some(DerivationMethod::Extension)
        && let Some(TypeDef::Complex(base)) = schema.complex_base_def(ct)
    {
        let base_name = ct.base_ns.as_ref().map_or_else(
            || QName::new(owner.namespace.clone(), base.name.as_str()),
            qname,
        );
        out.extend(effective(schema, &base_name, base, depth + 1)?);
    }
    if let Some(particle) = &ct.particle {
        out.push((owner.clone(), (**particle).clone()));
    }
    Ok(out)
}

/// The name a local element's anonymous complex type is modelled under:
/// `{owner's namespace}Owner/element`. The `/` keeps it from being an NCName,
/// so no declared type or element can have it.
fn anonymous_type_name(owner: &QName, element: &ElementDef) -> QName {
    QName::new(
        owner.namespace.clone(),
        format!("{}/{}", owner.local, element_name(element).local),
    )
}

/// The type of a local element declaration, if it is an anonymous complex type.
fn anonymous_complex_type(def: &ElementDef) -> Option<&ComplexType> {
    match &def.inline_type {
        Some(TypeDef::Complex(ct)) if def.ref_ns.is_none() && def.type_ns.is_none() => Some(ct),
        _ => None,
    }
}

/// The local element declarations in `particle` that carry an anonymous
/// complex type, not looking inside those types.
fn anonymous_complex_types<'a>(
    particle: &'a Particle,
    out: &mut Vec<(&'a ElementDef, &'a ComplexType)>,
) {
    match particle {
        Particle::Element(def) => out.extend(anonymous_complex_type(def).map(|ct| (def, ct))),
        Particle::Sequence { items, .. } | Particle::Choice { items, .. } => {
            for item in items {
                anonymous_complex_types(item, out);
            }
        }
        Particle::All { elements, .. } => {
            for def in elements {
                out.extend(anonymous_complex_type(def).map(|ct| (def, ct)));
            }
        }
        Particle::Wildcard(_) => {}
    }
}

struct Builder {
    /// Each head and the elements naming it as their substitution group.
    substitutes: HashMap<QName, Vec<QName>>,
    /// The declared type of each global element that has a named one.
    element_types: HashMap<QName, QName>,
    /// Whether anonymous complex types are modelled, which 2.0 sets leave out.
    anonymous_types: bool,
}

impl Builder {
    /// Add the class model of `ct` under `name`, and of every anonymous complex
    /// type its own content declares, named after `name`, if those are modelled.
    fn class(
        &self,
        schema: &CompiledSchema,
        name: QName,
        ct: &ComplexType,
        classes: &mut HashMap<QName, ClassModel>,
    ) -> Result<(), SchemaError> {
        let mut slots = Vec::new();
        for (owner, particle) in effective(schema, &name, ct, 0)? {
            self.flatten(&owner, &particle, &mut slots);
        }
        let mut anonymous = Vec::new();
        if let Some(particle) = &ct.particle
            && self.anonymous_types
        {
            anonymous_complex_types(particle, &mut anonymous);
        }
        for (element, inline) in anonymous {
            self.class(schema, anonymous_type_name(&name, element), inline, classes)?;
        }
        // Derived declarations override inherited uses, including a restriction
        // that prohibits an attribute. Attribute names can be unqualified.
        let mut attributes = HashMap::new();
        let mut attribute_wildcard = None;
        let mut current = ct;
        for _ in 0..=MAX_DEPTH {
            for attr in &current.attributes {
                let key = QName::new(attr.namespace.as_deref().unwrap_or_default(), &attr.name);
                attributes
                    .entry(key)
                    .or_insert((!attr.prohibited).then_some(attr.required));
            }
            if attribute_wildcard.is_none() {
                attribute_wildcard = current.attr_wildcard.as_ref().map(Wildcard::from_fastxml);
            }
            let Some(TypeDef::Complex(base)) = schema.complex_base_def(current) else {
                break;
            };
            current = base;
        }
        let attributes = attributes
            .into_iter()
            .filter_map(|(name, required)| Some((name, required?)))
            .collect();
        classes.insert(
            name,
            ClassModel {
                slots,
                attributes,
                attribute_wildcard,
            },
        );
        Ok(())
    }

    /// Append the slots of `particle`. A `(1,1)` sequence, the outermost one or
    /// an inlined group reference, is spliced into its parent, so its members
    /// are slots of their own. Any other sequence is one slot, except that a
    /// lone member without bounds of its own takes the sequence's: that is how
    /// fastxml writes a bounded reference to a one-element group.
    fn flatten(&self, owner: &QName, particle: &Particle, out: &mut Vec<Slot>) {
        match particle {
            Particle::Sequence {
                min: 1,
                max: Some(1),
                items,
            } => {
                for item in items {
                    self.flatten(owner, item, out);
                }
            }
            Particle::Sequence { min, max, items } => {
                let mut members = Vec::new();
                splice(items, &mut members);
                let slot = match members.as_slice() {
                    [only] if bounds(only) == (1, Some(1)) => self.slot(owner, only, *min, *max),
                    _ => self.slot(owner, particle, *min, *max),
                };
                out.push(slot);
            }
            other => {
                let (min, max) = bounds(other);
                out.push(self.slot(owner, other, min, max));
            }
        }
    }

    /// `owner` is the type that declares `particle`, which names the property
    /// type of a local element whose type is anonymous.
    fn slot(&self, owner: &QName, particle: &Particle, min: u32, max: Option<u32>) -> Slot {
        let declared = match particle {
            Particle::Element(def) => Some(element_name(def)),
            _ => None,
        };
        let property_type = match particle {
            Particle::Element(def) => self.element_type(owner, def),
            _ => None,
        };
        let mut accepts = SlotAccepts::default();
        self.collect(owner, particle, &mut accepts);
        Slot {
            declared,
            property_type,
            accepts,
            min,
            max: max.map_or(MaxOccurs::Unbounded, MaxOccurs::Bounded),
        }
    }

    /// The type an element particle gives its element: its own for a local
    /// declaration, the global element's for a reference, and the synthetic
    /// name of an anonymous complex type where those are modelled.
    fn element_type(&self, owner: &QName, def: &ElementDef) -> Option<QName> {
        match (&def.ref_ns, &def.type_ns) {
            (Some(reference), _) => self.element_types.get(&qname(reference)).cloned(),
            (None, Some(type_name)) => Some(qname(type_name)),
            (None, None) => anonymous_complex_type(def)
                .filter(|_| self.anonymous_types)
                .map(|_| anonymous_type_name(owner, def)),
        }
    }

    /// Everything `particle` accepts, at any depth of nesting, and the type of
    /// each local declaration in it. `owner` is the type that declares it.
    fn collect(&self, owner: &QName, particle: &Particle, accepts: &mut SlotAccepts) {
        match particle {
            Particle::Element(def) => self.element(owner, def, accepts),
            Particle::Wildcard(constraint) => {
                let wildcard = Wildcard::from_fastxml(constraint);
                if !accepts.wildcards.contains(&wildcard) {
                    accepts.wildcards.push(wildcard);
                }
            }
            Particle::Sequence { items, .. } | Particle::Choice { items, .. } => {
                for item in items {
                    self.collect(owner, item, accepts);
                }
            }
            Particle::All { elements, .. } => {
                for def in elements {
                    self.element(owner, def, accepts);
                }
            }
        }
    }

    /// Accept the element `def` stands for, and record its type if `def` is a
    /// local declaration. The first local declaration of a name wins.
    fn element(&self, owner: &QName, def: &ElementDef, accepts: &mut SlotAccepts) {
        let name = element_name(def);
        if def.ref_ns.is_none() && !accepts.local_types.contains_key(&name) {
            accepts
                .local_types
                .insert(name.clone(), self.element_type(owner, def));
        }
        self.close(&name, &mut accepts.elements);
    }

    /// `head` and every element whose substitution chain reaches it.
    fn close(&self, head: &QName, names: &mut HashSet<QName>) {
        if !names.insert(head.clone()) {
            return;
        }
        for substitute in self.substitutes.get(head).into_iter().flatten() {
            self.close(substitute, names);
        }
    }
}

/// The members of `items` with every `(1,1)` sequence among them opened up.
fn splice<'a>(items: &'a [Particle], out: &mut Vec<&'a Particle>) {
    for item in items {
        match item {
            Particle::Sequence {
                min: 1,
                max: Some(1),
                items,
            } => splice(items, out),
            other => out.push(other),
        }
    }
}

/// A particle's own occurrence bounds; `None` is unbounded.
fn bounds(particle: &Particle) -> (u32, Option<u32>) {
    match particle {
        Particle::Element(def) => (def.min_occurs, def.max_occurs),
        Particle::Wildcard(constraint) => (constraint.min_occurs, constraint.max_occurs),
        Particle::Sequence { min, max, .. } | Particle::Choice { min, max, .. } => (*min, *max),
        Particle::All { min, .. } => (*min, Some(1)),
    }
}

/// The expanded name an element particle stands for. A reference's `name`
/// holds the prefix it was written with, so only `ref_ns` is reliable there.
fn element_name(def: &ElementDef) -> QName {
    match &def.ref_ns {
        Some(name) => qname(name),
        None => QName::new(def.namespace.clone().unwrap_or_default(), def.name.as_str()),
    }
}

pub(super) fn qname(name: &NsName) -> QName {
    QName::new(&*name.namespace_uri, &*name.local_name)
}

#[cfg(test)]
mod tests {
    use fastxml::schema::types::{WildcardConstraint, WildcardNamespace};

    use super::*;

    fn element(local: &str, min: u32, max: Option<u32>) -> Particle {
        let mut def = ElementDef::new(local);
        def.namespace = Some("urn:t".to_owned());
        def.min_occurs = min;
        def.max_occurs = max;
        Particle::Element(def)
    }

    fn sequence(min: u32, max: Option<u32>, items: Vec<Particle>) -> Particle {
        Particle::Sequence { min, max, items }
    }

    fn slots(particle: &Particle) -> Vec<Slot> {
        let builder = Builder {
            substitutes: HashMap::new(),
            element_types: HashMap::new(),
            anonymous_types: true,
        };
        let mut out = Vec::new();
        builder.flatten(&t("OwnerType"), particle, &mut out);
        out
    }

    fn t(local: &str) -> QName {
        QName::new("urn:t", local)
    }

    #[test]
    fn a_one_one_sequence_nested_in_the_outermost_is_spliced() {
        let tree = sequence(
            1,
            Some(1),
            vec![
                element("a", 1, Some(1)),
                sequence(1, Some(1), vec![element("b", 0, None)]),
            ],
        );
        let slots = slots(&tree);
        let declared: Vec<_> = slots.iter().map(|s| s.declared.clone()).collect();
        assert_eq!(declared, [Some(t("a")), Some(t("b"))]);
        assert_eq!((slots[1].min, slots[1].max), (0, MaxOccurs::Unbounded));
    }

    #[test]
    fn a_lone_member_with_bounds_of_its_own_keeps_the_sequence_a_slot() {
        let slots = slots(&sequence(0, Some(1), vec![element("a", 0, None)]));
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].declared, None);
        assert_eq!((slots[0].min, slots[0].max), (0, MaxOccurs::Bounded(1)));
        assert!(slots[0].accepts(&t("a")));
    }

    #[test]
    fn a_bounded_sequence_of_one_spliced_sequence_gives_its_member_the_bounds() {
        let slots = slots(&sequence(
            0,
            None,
            vec![sequence(1, Some(1), vec![element("a", 1, Some(1))])],
        ));
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].declared, Some(t("a")));
        assert_eq!((slots[0].min, slots[0].max), (0, MaxOccurs::Unbounded));
    }

    #[test]
    fn a_wildcard_written_twice_in_one_slot_is_kept_once() {
        let any = Particle::Wildcard(WildcardConstraint {
            namespace: WildcardNamespace::Other,
            process_contents: fastxml::schema::types::ProcessContents::Lax,
            min_occurs: 0,
            max_occurs: None,
            target_namespace: Some("urn:t".to_owned()),
        });
        let choice = Particle::Choice {
            min: 1,
            max: Some(1),
            items: vec![any.clone(), any],
        };
        let slots = slots(&choice);
        assert_eq!(
            slots[0].accepts.wildcards,
            [Wildcard::Other("urn:t".into())]
        );
    }
}
