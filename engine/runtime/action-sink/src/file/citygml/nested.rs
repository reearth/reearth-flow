//! A placed property's nested content, checked against the content model of
//! each element that holds it.
//!
//! A child the enclosing model accepts by name is kept and checked in turn,
//! and siblings take their model's slot order, source order within a slot. A
//! child the model does not accept is left out and reported. Content with no
//! model to check against passes through, only reordered where its own
//! element has a model: GML content, content a wildcard accepts, and any
//! element whose type the schema set does not model. An element that lost a
//! child here and is left without one its model requires is left out too.

use reearth_flow_citygml::schema::{ClassModel, QName, SchemaSet};

use super::classes::Prefixes;
use super::properties::{Skip, XmlProperty};

/// Checks the content of `property`, a property `owner` accepts, and returns
/// whether it stays. Each element left out is added to `skipped`.
pub(super) fn settle(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    owner: &ClassModel,
    property: &mut XmlProperty,
    skipped: &mut Vec<Skip>,
) -> bool {
    let name = property.qname(prefixes);
    let model = value_model(schema, prefixes, owner, &name);
    settle_value(schema, prefixes, model, property, skipped)
}

/// The content model of `element`'s value inside `owner`: the type a slot of
/// `owner` declares it with, else the type of its global declaration. `None`
/// where there is nothing to check against: an untyped declaration, a GML
/// type, a type with no element content, or one the set does not model.
fn value_model<'s>(
    schema: &'s SchemaSet,
    prefixes: &Prefixes,
    owner: &ClassModel,
    element: &QName,
) -> Option<&'s ClassModel> {
    let type_name = match owner
        .slots()
        .iter()
        .find(|slot| slot.declared.as_ref() == Some(element))
    {
        Some(slot) => slot.property_type.clone(),
        None => schema.element_type(element).cloned(),
    }?;
    if type_name.namespace == prefixes.profile().gml {
        return None;
    }
    schema
        .class_for_type(&type_name)
        .filter(|model| !model.slots().is_empty())
}

/// Checks `element`'s children against `model`, its value's content model,
/// and returns whether `element` stays.
fn settle_value(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    model: Option<&ClassModel>,
    element: &mut XmlProperty,
    skipped: &mut Vec<Skip>,
) -> bool {
    let Some(model) = model else {
        reorder(schema, prefixes, element);
        return true;
    };
    let gml = prefixes.profile().gml;
    let before = element.children.len();
    element.children.retain_mut(|child| {
        let name = child.qname(prefixes);
        let named = model
            .slots()
            .iter()
            .any(|slot| slot.accepts.elements.contains(&name));
        if name.namespace == gml || (!named && model.slot_index(&name).is_some()) {
            reorder(schema, prefixes, child);
            return true;
        }
        if !named {
            skipped.push(Skip::NotPlaced);
            return false;
        }
        let child_model = value_model(schema, prefixes, model, &name);
        settle_value(schema, prefixes, child_model, child, skipped)
    });
    element.children.sort_by_cached_key(|child| {
        model
            .slot_index(&child.qname(prefixes))
            .unwrap_or(usize::MAX)
    });
    if element.children.len() == before {
        return true;
    }
    let complete = element.has_content()
        && model.slots().iter().all(|slot| {
            slot.min == 0
                || element
                    .children
                    .iter()
                    .any(|child| slot.accepts(&child.qname(prefixes)))
        });
    if !complete {
        skipped.push(Skip::NotPlaced);
    }
    complete
}

/// Sorts each element's children by its own global element's content model
/// where it has one, depth first. Children no slot accepts keep their order
/// after the rest.
fn reorder(schema: &SchemaSet, prefixes: &Prefixes, property: &mut XmlProperty) {
    for child in &mut property.children {
        reorder(schema, prefixes, child);
    }
    if let Some(class) = schema.class_for_element(&property.qname(prefixes)) {
        property.children.sort_by_cached_key(|child| {
            class
                .slot_index(&child.qname(prefixes))
                .unwrap_or(usize::MAX)
        });
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use reearth_flow_citygml::schema::{QName, SchemaSet};

    use super::super::placement::place;
    use super::*;

    const BLDG: &str = "http://www.opengis.net/citygml/building/2.0";
    const TEST_ADE: &str = "urn:reearth:test-ade";

    /// An ADE hooking `ade:note` into `bldg:Building`: an `ade:text`, then
    /// anything from another namespace.
    fn note_ade() -> (tempfile::TempDir, SchemaSet, Prefixes) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ade.xsd");
        std::fs::write(
            &path,
            format!(
                r###"<?xml version="1.0" encoding="UTF-8"?>
<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
    xmlns:bldg="{BLDG}" xmlns:ade="{TEST_ADE}"
    targetNamespace="{TEST_ADE}" elementFormDefault="qualified">
  <xs:import namespace="{BLDG}"
      schemaLocation="http://schemas.opengis.net/citygml/building/2.0/building.xsd"/>
  <xs:element name="note" type="ade:NoteType"
      substitutionGroup="bldg:_GenericApplicationPropertyOfAbstractBuilding"/>
  <xs:complexType name="NoteType">
    <xs:sequence>
      <xs:element name="text" type="xs:string"/>
      <xs:any namespace="##other" processContents="lax" minOccurs="0" maxOccurs="unbounded"/>
    </xs:sequence>
  </xs:complexType>
</xs:schema>"###
            ),
        )
        .unwrap();
        let schema = SchemaSet::with_ade(&[path]).unwrap();
        let prefixes = Prefixes::with_ade(&[("ade".into(), TEST_ADE.into())]);
        (dir, schema, prefixes)
    }

    fn text(prefix: &str, local: &str) -> XmlProperty {
        let mut element = XmlProperty::new(prefix, local);
        element.text = Some("x".to_owned());
        element
    }

    fn names(element: &XmlProperty) -> Vec<String> {
        element
            .children
            .iter()
            .map(|child| format!("{}:{}", child.prefix, child.local))
            .collect()
    }

    /// The ADE's own model is checked, and what its wildcard accepts is
    /// written as given, insides included.
    #[test]
    fn an_ade_value_is_checked_and_its_wildcard_content_passes_through() {
        let (_dir, schema, prefixes) = note_ade();
        let mut foreign = XmlProperty::new("core", "fooBar");
        foreign.children.push(text("core", "bazQux"));
        let mut note = XmlProperty::new("ade", "note");
        note.children = vec![foreign.clone(), text("ade", "bogus"), text("ade", "text")];

        let (placed, skipped) = place(
            &schema,
            &prefixes,
            &QName::new(BLDG, "Building"),
            vec![note],
        );

        assert_eq!(skipped, [Skip::NotPlaced]);
        let note = &placed[0].property;
        assert_eq!(names(note), ["ade:text", "core:fooBar"]);
        assert_eq!(note.children[1], foreign);
    }

    /// An element that loses its required child here goes, and so does the
    /// property left holding nothing.
    #[test]
    fn an_ade_value_left_without_its_required_child_is_dropped() {
        let (_dir, schema, prefixes) = note_ade();
        let mut note = XmlProperty::new("ade", "note");
        note.children = vec![text("ade", "bogus")];

        let (placed, skipped) = place(
            &schema,
            &prefixes,
            &QName::new(BLDG, "Building"),
            vec![note],
        );

        assert!(placed.is_empty(), "{placed:?}");
        assert_eq!(skipped, [Skip::NotPlaced, Skip::NotPlaced]);
    }
}
