//! A placed property's nested content, checked against the content model of
//! each element that holds it.
//!
//! A child the enclosing model accepts by name, its own or one it substitutes
//! for, is kept and checked against its own type's model, and siblings take
//! their model's slot order, source order within a slot. A child the model
//! does not accept is left out and reported. Content with no
//! model to check against passes through, only reordered where its own
//! element has a model: GML content, content a wildcard accepts, and any
//! element whose type the schema set does not model. An element that lost a
//! child here and is left with fewer of one than its model requires is left
//! out too.

use reearth_flow_citygml::schema::{ClassModel, MaxOccurs, QName, SchemaSet};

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
    let ty = value_type(schema, owner, &name);
    settle_value(
        schema,
        prefixes,
        ty.as_ref(),
        property,
        skipped,
        Source::Replay,
    )
}

/// Flat ADE input creates new element content. Check its declared bounds even
/// when nothing was pruned. Replayed properties keep their existing policy.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Replay,
    FlatAde,
}

pub(super) fn settle_flat_ade(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    property: &mut XmlProperty,
    skipped: &mut Vec<Skip>,
) -> bool {
    let ty = schema.element_type(&property.qname(prefixes));
    settle_value(schema, prefixes, ty, property, skipped, Source::FlatAde)
}

/// A local declaration takes precedence over a global element of the same name.
fn value_type(schema: &SchemaSet, owner: &ClassModel, element: &QName) -> Option<QName> {
    owner
        .slots()
        .iter()
        .find_map(|slot| slot.declared_type(element))
        .unwrap_or_else(|| schema.element_type(element).cloned())
}

fn attribute_name(prefixes: &Prefixes, key: &str) -> QName {
    match key.split_once(':') {
        None => QName::new("", key),
        Some(("xml", local)) => QName::new("http://www.w3.org/XML/1998/namespace", local),
        Some((prefix, local)) => QName::new(
            prefixes.namespace(prefix).expect("known attribute prefix"),
            local,
        ),
    }
}

/// Checks the XML attributes of a newly constructed value. A simple type has
/// no attributes. Complex types include measures with uom and codes with codeSpace.
fn settle_attributes(
    prefixes: &Prefixes,
    model: Option<&ClassModel>,
    element: &mut XmlProperty,
    skipped: &mut Vec<Skip>,
) -> bool {
    element.attrs.retain(|(key, _)| {
        if model.is_some_and(|m| m.accepts_attribute(&attribute_name(prefixes, key))) {
            return true;
        }
        skipped.push(Skip::NotPlaced);
        false
    });
    model.is_none_or(|m| {
        m.required_attributes().all(|name| {
            element
                .attrs
                .iter()
                .any(|(key, _)| attribute_name(prefixes, key) == *name)
        })
    })
}

fn settle_value(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    ty: Option<&QName>,
    element: &mut XmlProperty,
    skipped: &mut Vec<Skip>,
    source: Source,
) -> bool {
    let flat = source == Source::FlatAde;
    let gml = prefixes.profile().gml;
    let model = ty
        .filter(|ty| flat || ty.namespace != gml)
        .and_then(|ty| schema.class_for_type(ty));
    if flat && (model.is_some() || ty.is_some_and(|ty| schema.is_simple_type(ty))) {
        if !settle_attributes(prefixes, model, element, skipped) {
            skipped.push(Skip::NotPlaced);
            return false;
        }
        // A named simple type has no child elements. An object in place of
        // its scalar value cannot satisfy a required slot.
        if model.is_none() {
            if !element.children.is_empty() || element.text.is_none() {
                skipped.push(Skip::NotPlaced);
                return false;
            }
            return true;
        }
    }
    let Some(model) = model.filter(|m| flat || !m.slots().is_empty()) else {
        reorder(schema, prefixes, element);
        return true;
    };
    let before = element.children.len();
    let mut used = if flat {
        vec![0u32; model.slots().len()]
    } else {
        Vec::new()
    };
    element.children.retain_mut(|child| {
        let name = child.qname(prefixes);
        let slot = model
            .slots()
            .iter()
            .position(|slot| slot.accepts.elements.contains(&name));
        if (!flat && name.namespace == gml) || (slot.is_none() && model.slot_index(&name).is_some())
        {
            reorder(schema, prefixes, child);
            return true;
        }
        let Some(index) = slot else {
            skipped.push(Skip::NotPlaced);
            return false;
        };
        let slot = &model.slots()[index];
        // A grouped sequence can hold multiple children per occurrence.
        if flat
            && slot.declared.is_some()
            && matches!(slot.max, MaxOccurs::Bounded(max) if used[index] >= max)
        {
            skipped.push(Skip::OverLimit);
            return false;
        }
        let child_type = value_type(schema, model, &name);
        let kept = settle_value(
            schema,
            prefixes,
            child_type.as_ref(),
            child,
            skipped,
            source,
        );
        if flat && kept {
            used[index] += 1;
        }
        kept
    });
    element.children.sort_by_cached_key(|child| {
        model
            .slot_index(&child.qname(prefixes))
            .unwrap_or(usize::MAX)
    });
    if !flat && element.children.len() == before {
        return true;
    }
    let complete = element.has_content() && holds_required(prefixes, model, &element.children);
    if !complete {
        skipped.push(Skip::NotPlaced);
    }
    complete
}

/// Whether `children` give each slot of `model` at least as many elements as
/// its `minOccurs` requires.
pub(super) fn holds_required(
    prefixes: &Prefixes,
    model: &ClassModel,
    children: &[XmlProperty],
) -> bool {
    model.slots().iter().all(|slot| {
        slot.min == 0
            || children
                .iter()
                .filter(|child| slot.accepts(&child.qname(prefixes)))
                .take(slot.min as usize)
                .count()
                == slot.min as usize
    })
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

    /// An ADE hooking `ade:pair` into `bldg:Building`: two or more
    /// `ade:entry`, each holding a required `ade:text`.
    fn pair_ade() -> (tempfile::TempDir, SchemaSet, Prefixes) {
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
  <xs:element name="pair" type="ade:PairType"
      substitutionGroup="bldg:_GenericApplicationPropertyOfAbstractBuilding"/>
  <xs:complexType name="PairType">
    <xs:sequence>
      <xs:element name="entry" type="ade:EntryType" minOccurs="2" maxOccurs="unbounded"/>
    </xs:sequence>
  </xs:complexType>
  <xs:complexType name="EntryType">
    <xs:sequence>
      <xs:element name="text" type="xs:string"/>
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

    fn entry(children: Vec<XmlProperty>) -> XmlProperty {
        let mut entry = XmlProperty::new("ade", "entry");
        entry.children = children;
        entry
    }

    fn pair(entries: Vec<XmlProperty>) -> XmlProperty {
        let mut pair = XmlProperty::new("ade", "pair");
        pair.children = entries;
        pair
    }

    /// A slot's `minOccurs` is a count: one entry left of two required
    /// leaves the pair out, and two valid entries keep it.
    #[test]
    fn a_value_left_with_fewer_entries_than_its_model_requires_is_dropped() {
        let (_dir, schema, prefixes) = pair_ade();
        let building = QName::new(BLDG, "Building");

        let valid = pair(vec![
            entry(vec![text("ade", "text")]),
            entry(vec![text("ade", "text")]),
        ]);
        let (placed, skipped) = place(&schema, &prefixes, &building, vec![valid.clone()]);
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(placed[0].property, valid);

        let one_left = pair(vec![
            entry(vec![text("ade", "text")]),
            entry(vec![text("ade", "bogus")]),
        ]);
        let (placed, skipped) = place(&schema, &prefixes, &building, vec![one_left]);
        assert!(placed.is_empty(), "{placed:?}");
        assert_eq!(skipped, [Skip::NotPlaced, Skip::NotPlaced, Skip::NotPlaced]);
    }

    /// The same count holds where an empty value removed the entry.
    #[test]
    fn a_value_an_empty_entry_leaves_short_of_its_required_count_is_dropped() {
        let (_dir, schema, prefixes) = pair_ade();
        let building = QName::new(BLDG, "Building");
        let mut emptied = entry(Vec::new());
        emptied.emptied = true;

        let one_left = pair(vec![entry(vec![text("ade", "text")]), emptied]);
        let (placed, skipped) = place(&schema, &prefixes, &building, vec![one_left]);
        assert!(placed.is_empty(), "{placed:?}");
        assert_eq!(skipped, [Skip::EmptyValue, Skip::EmptyValue]);
    }

    /// An ADE hooking `ade:note` into `bldg:Building`: a choice of a local
    /// `ade:Detail`, whose type requires `ade:text`, or an `ade:summary`. A
    /// global `ade:Detail` of another type requires `ade:kind` instead.
    fn choice_ade() -> (tempfile::TempDir, SchemaSet, Prefixes) {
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
    <xs:choice>
      <xs:element name="Detail" type="ade:LocalDetailType"/>
      <xs:element name="summary" type="xs:string"/>
    </xs:choice>
  </xs:complexType>
  <xs:complexType name="LocalDetailType">
    <xs:sequence>
      <xs:element name="text" type="xs:string"/>
    </xs:sequence>
  </xs:complexType>
  <xs:element name="Detail" type="ade:GlobalDetailType"/>
  <xs:complexType name="GlobalDetailType">
    <xs:sequence>
      <xs:element name="kind" type="xs:string"/>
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

    /// A local element in a choice is checked against the type it is declared
    /// with there, not against the global element of the same name.
    #[test]
    fn a_local_element_in_a_choice_is_checked_against_its_own_type() {
        let (_dir, schema, prefixes) = choice_ade();
        let building = QName::new(BLDG, "Building");
        let note = |child: XmlProperty| {
            let mut detail = XmlProperty::new("ade", "Detail");
            detail.children.push(child);
            let mut note = XmlProperty::new("ade", "note");
            note.children.push(detail);
            note
        };

        let valid = note(text("ade", "text"));
        let (placed, skipped) = place(&schema, &prefixes, &building, vec![valid.clone()]);
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(placed[0].property, valid);

        let global_shape = note(text("ade", "kind"));
        let (placed, skipped) = place(&schema, &prefixes, &building, vec![global_shape]);
        assert!(placed.is_empty(), "{placed:?}");
        assert_eq!(skipped, [Skip::NotPlaced, Skip::NotPlaced, Skip::NotPlaced]);
    }

    const BLDG_3_0: &str = "http://www.opengis.net/citygml/building/3.0";

    /// A 3.0 ADE whose `ade:Detail` substitutes into `bldg:adeOfAbstractBuilding`:
    /// a required `ade:kind`, then an optional `ade:note`.
    fn detail_ade() -> (SchemaSet, Prefixes) {
        use reearth_flow_citygml::schema::{AdeSource, CityGmlVersion};

        let ade = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
    xmlns:bldg="{BLDG_3_0}" xmlns:ade="{TEST_ADE}"
    targetNamespace="{TEST_ADE}" elementFormDefault="qualified">
  <xs:import namespace="{BLDG_3_0}"
      schemaLocation="http://schemas.opengis.net/citygml/building/3.0/building.xsd"/>
  <xs:element name="Detail" type="ade:DetailType" substitutionGroup="bldg:ADEOfAbstractBuilding"/>
  <xs:complexType name="DetailType">
    <xs:complexContent>
      <xs:extension base="bldg:ADEOfAbstractBuildingType">
        <xs:sequence>
          <xs:element name="kind" type="xs:string"/>
          <xs:element name="note" type="xs:string" minOccurs="0"/>
        </xs:sequence>
      </xs:extension>
    </xs:complexContent>
  </xs:complexType>
</xs:schema>"#
        );
        let schema = SchemaSet::with_ade_from(
            CityGmlVersion::V3,
            &[AdeSource {
                namespace: TEST_ADE.into(),
                location: "gs://b/ade.xsd".into(),
            }],
            &|url: &str| {
                (url == "gs://b/ade.xsd")
                    .then(|| ade.clone().into_bytes())
                    .ok_or_else(|| format!("unexpected read of {url}"))
            },
        )
        .unwrap();
        let prefixes =
            Prefixes::with_ade_for(CityGmlVersion::V3, &[("ade".into(), TEST_ADE.into())]);
        (schema, prefixes)
    }

    /// `ade:Detail` holding `children`, inside its hook property.
    fn hooked_detail(children: Vec<XmlProperty>) -> XmlProperty {
        let mut detail = XmlProperty::new("ade", "Detail");
        detail.children = children;
        let mut hook = XmlProperty::new("bldg", "adeOfAbstractBuilding");
        hook.children.push(detail);
        hook
    }

    /// An ADE object reached through its hook's substitution group is
    /// checked against its own model.
    #[test]
    fn an_ade_object_in_its_hook_is_checked_against_its_own_model() {
        let (schema, prefixes) = detail_ade();
        let building = QName::new(BLDG_3_0, "Building");

        let valid = hooked_detail(vec![text("ade", "kind"), text("ade", "note")]);
        let (placed, skipped) = place(&schema, &prefixes, &building, vec![valid.clone()]);
        assert!(skipped.is_empty(), "{skipped:?}");
        assert_eq!(placed[0].property, valid);

        let unknown = hooked_detail(vec![
            text("ade", "note"),
            text("core", "fooBar"),
            text("ade", "kind"),
        ]);
        let (placed, skipped) = place(&schema, &prefixes, &building, vec![unknown]);
        assert_eq!(skipped, [Skip::NotPlaced]);
        assert_eq!(
            names(&placed[0].property.children[0]),
            ["ade:kind", "ade:note"]
        );
    }

    /// An ADE object that loses its required child goes, with its hook.
    #[test]
    fn an_ade_object_left_without_its_required_child_goes_with_its_hook() {
        let (schema, prefixes) = detail_ade();
        let building = QName::new(BLDG_3_0, "Building");

        let hook = hooked_detail(vec![text("core", "fooBar")]);
        let (placed, skipped) = place(&schema, &prefixes, &building, vec![hook]);

        assert!(placed.is_empty(), "{placed:?}");
        assert_eq!(skipped, [Skip::NotPlaced, Skip::NotPlaced, Skip::NotPlaced]);
    }
}
