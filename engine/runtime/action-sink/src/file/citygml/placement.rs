//! Where each property goes in its class's content model.
//!
//! The top level is strict: a property no slot accepts, or one past its
//! slot's `maxOccurs`, is left out and reported, so the document stays valid.
//! Below it, `nested` checks each value against the content model that holds
//! it. An element whose required child was left out for having no value is
//! dropped and reported, rather than written invalid.

use reearth_flow_citygml::schema::{CityGmlVersion, MaxOccurs, QName, SchemaSet};

use super::ade::{self, AdeObject};
use super::classes::Prefixes;
use super::nested;
use super::properties::{Skip, XmlProperty, has_geometry_name};

/// The GML property types that hold a geometry, named alike in GML 3.1.1 and 3.2.
const GML_GEOMETRY_PROPERTY_TYPES: &[&str] = &[
    "GeometryPropertyType",
    "GeometricPrimitivePropertyType",
    "GeometricComplexPropertyType",
    "PointPropertyType",
    "CurvePropertyType",
    "LineStringPropertyType",
    "SurfacePropertyType",
    "PolygonPropertyType",
    "TriangulatedSurfacePropertyType",
    "SolidPropertyType",
    "CompositeCurvePropertyType",
    "CompositeSurfacePropertyType",
    "CompositeSolidPropertyType",
    "MultiGeometryPropertyType",
    "MultiPointPropertyType",
    "MultiCurvePropertyType",
    "MultiSurfacePropertyType",
    "MultiSolidPropertyType",
];

/// A property and the slot it occupies.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub slot: usize,
    pub property: XmlProperty,
    /// Whether the property is an `xlink:href` the join wrote in place of a
    /// copy of a city object written elsewhere.
    pub link: bool,
}

/// Assign each property the first slot that accepts it and still has room,
/// in arrival order. The result keeps arrival order; the writer sorts by slot.
///
/// A property no slot accepts by name may be an ADE object given flat, which
/// is placed inside the hook property `ade::as_ade_object` finds for it.
///
/// `schema` is the set the writer writes against, ADEs included, and
/// `prefixes` the table the properties were built with.
pub fn place(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    class_element: &QName,
    properties: Vec<XmlProperty>,
) -> (Vec<Placed>, Vec<Skip>) {
    let mut placed = Vec::new();
    let mut skipped = Vec::new();
    let Some(class) = schema.class_for_element(class_element) else {
        skipped.extend(properties.iter().map(|_| Skip::NotPlaced));
        return (placed, skipped);
    };
    let slots = class.slots();
    let mut used = vec![0u32; slots.len()];
    let has_room = |used: &[u32], index: usize| match slots[index].max {
        MaxOccurs::Unbounded => true,
        MaxOccurs::Bounded(max) => used[index] < max,
    };
    for mut property in properties {
        if !prune_emptied(schema, prefixes, &mut property, &mut skipped) {
            continue;
        }
        if holds_city_object(schema, prefixes, &property) {
            skipped.push(Skip::NestedObject);
            continue;
        }
        let name = property.qname(prefixes);
        let mut accepted = false;
        let free = slots.iter().enumerate().find(|(index, slot)| {
            let accepts = slot.accepts(&name);
            accepted |= accepts;
            accepts && has_room(&used, *index)
        });
        match free {
            Some((index, _)) => {
                if !nested::settle(schema, prefixes, class, &mut property, &mut skipped) {
                    continue;
                }
                used[index] += 1;
                placed.push(Placed {
                    slot: index,
                    property,
                    link: false,
                });
            }
            None if accepted => skipped.push(Skip::OverLimit),
            None => match ade::as_ade_object(schema, prefixes, class_element, &property) {
                AdeObject::Hook {
                    slot,
                    mut container,
                } => {
                    if !has_room(&used, slot) {
                        skipped.push(Skip::OverLimit);
                        continue;
                    }
                    if !nested::settle_flat_ade(schema, prefixes, &mut property, &mut skipped) {
                        continue;
                    }
                    container.children.push(property);
                    used[slot] += 1;
                    placed.push(Placed {
                        slot,
                        property: container,
                        link: false,
                    });
                }
                AdeObject::Refused => skipped.push(Skip::AdeObjectNotPlaced),
                AdeObject::No => skipped.push(Skip::NotPlaced),
            },
        }
    }
    (placed, skipped)
}

/// Whether `prefix:local` is one of `class_element`'s geometry properties,
/// which are written from geometry, never from text.
///
/// The reader's geometry properties are named `lod<N>…` and `tin`, but an ADE
/// may give one of its own attributes such a name. So a name counts only when
/// the schema does not type the property as something else: an ADE's
/// `lod1HeightType` declared as a `gml:CodeType` is an attribute. A property
/// the schema does not type, or types anonymously, keeps the name's verdict.
pub fn is_geometry_property(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    class_element: &QName,
    prefix: &str,
    local: &str,
) -> bool {
    if !has_geometry_name(local) {
        return false;
    }
    let Some(namespace) = prefixes.namespace(prefix) else {
        return true;
    };
    let property = QName::new(namespace, local);
    property_type(schema, class_element, &property)
        .filter(|ty| !ty.is_anonymous())
        .is_none_or(|ty| is_geometry_type(prefixes, ty))
}

/// The type `class_element` gives its property `property`, if the schema
/// names one.
///
/// A local declaration is typed on the class's slot. A global element is
/// typed on its own declaration, which covers an ADE property substituted into
/// one of the class's `_GenericApplicationPropertyOf…` hooks, whose slot
/// carries the hook's type instead.
pub fn property_type<'a>(
    schema: &'a SchemaSet,
    class_element: &QName,
    property: &QName,
) -> Option<&'a QName> {
    schema
        .class_for_element(class_element)
        .and_then(|class| {
            class
                .slots()
                .iter()
                .find(|slot| slot.declared.as_ref() == Some(property))
        })
        .and_then(|slot| slot.property_type.as_ref())
        .or_else(|| schema.element_type(property))
}

/// Whether a property type holds a geometry: a GML geometry property, an
/// implicit geometry, or a relief TIN.
/// The relief TIN arm is 2.0's alone: 3.0 types `dem:tin` anonymously.
fn is_geometry_type(prefixes: &Prefixes, property_type: &QName) -> bool {
    let profile = prefixes.profile();
    let local = property_type.local.as_str();
    let namespace = property_type.namespace.as_str();
    if namespace == profile.gml {
        GML_GEOMETRY_PROPERTY_TYPES.contains(&local)
    } else if namespace == profile.core {
        local == profile.implicit_property_type
    } else if namespace == profile.relief && profile.version == CityGmlVersion::V2 {
        local == "tinPropertyType"
    } else {
        false
    }
}

/// Whether a property wraps a city object, such as `bldg:boundedBy` around a
/// `bldg:WallSurface`. Those are nested objects, written from the ownership
/// keys rather than from attributes.
fn holds_city_object(schema: &SchemaSet, prefixes: &Prefixes, property: &XmlProperty) -> bool {
    property
        .children
        .iter()
        .any(|child| is_city_object(schema, prefixes, &child.qname(prefixes)))
}

/// Whether `element` is the city-object head of `prefixes`' version, such as
/// `core:_CityObject` in 2.0, or substitutes for it.
pub(super) fn is_city_object(schema: &SchemaSet, prefixes: &Prefixes, element: &QName) -> bool {
    let profile = prefixes.profile();
    let city_object = QName::new(profile.core, profile.city_object_head);
    let mut current = element.clone();
    // A substitution chain is short; the bound only guards a cyclic schema.
    for _ in 0..32 {
        if current == city_object {
            return true;
        }
        match schema.substitution_group(&current) {
            Some(head) => current = head.clone(),
            None => return false,
        }
    }
    false
}

/// Drops, depth first, every element that an empty value left with fewer of a
/// child than its schema requires, such as a `gen:stringAttribute` without `gen:value`
/// or a `core:Address` without `core:xalAddress`, and every element that is
/// left with nothing to write. Each drop is reported in `skipped`. Returns
/// whether `property` itself stays.
///
/// Only an element marked `emptied`, or one that lost a child here, is
/// judged: one the source wrote without a required child is kept as it was.
fn prune_emptied(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    property: &mut XmlProperty,
    skipped: &mut Vec<Skip>,
) -> bool {
    let before = property.children.len();
    property
        .children
        .retain_mut(|child| prune_emptied(schema, prefixes, child, skipped));
    property.emptied |= property.children.len() < before;
    if !property.emptied {
        return true;
    }
    let complete = property.has_content()
        && schema
            .class_for_element(&property.qname(prefixes))
            .is_none_or(|class| nested::holds_required(prefixes, class, &property.children));
    if !complete {
        skipped.push(Skip::EmptyValue);
    }
    complete
}

#[cfg(test)]
mod tests {
    use reearth_flow_citygml::schema::{QName, SchemaSet};

    use super::*;

    const BLDG: &str = "http://www.opengis.net/citygml/building/2.0";

    fn building() -> QName {
        QName::new(BLDG, "Building")
    }

    fn prop(prefix: &str, local: &str) -> XmlProperty {
        let mut p = XmlProperty::new(prefix, local);
        p.text = Some("x".to_owned());
        p
    }

    fn placed_names(placed: &[Placed]) -> Vec<String> {
        let mut sorted: Vec<&Placed> = placed.iter().collect();
        sorted.sort_by_key(|p| p.slot);
        sorted
            .iter()
            .map(|p| format!("{}:{}", p.property.prefix, p.property.local))
            .collect()
    }

    #[test]
    fn properties_take_schema_order_with_generic_attributes_before_the_class() {
        let schema = SchemaSet::core().unwrap();
        let (placed, skipped) = place(
            schema,
            &Prefixes::citygml2(),
            &building(),
            vec![
                prop("bldg", "measuredHeight"),
                prop("gen", "stringAttribute"),
                prop("bldg", "class"),
                prop("core", "creationDate"),
            ],
        );
        assert!(skipped.is_empty());
        assert_eq!(
            placed_names(&placed),
            [
                "core:creationDate",
                "gen:stringAttribute",
                "bldg:class",
                "bldg:measuredHeight"
            ]
        );
    }

    #[test]
    fn a_property_of_another_class_is_not_placed() {
        let schema = SchemaSet::core().unwrap();
        let (placed, skipped) = place(
            schema,
            &Prefixes::citygml2(),
            &building(),
            vec![prop("tran", "trafficArea"), prop("xlink", "href")],
        );
        assert!(placed.is_empty());
        assert_eq!(skipped, vec![Skip::NotPlaced, Skip::NotPlaced]);
    }

    #[test]
    fn a_second_value_for_a_single_property_is_over_the_limit_but_generics_repeat() {
        let schema = SchemaSet::core().unwrap();
        let (placed, skipped) = place(
            schema,
            &Prefixes::citygml2(),
            &building(),
            vec![
                prop("bldg", "measuredHeight"),
                prop("bldg", "measuredHeight"),
                prop("gen", "stringAttribute"),
                prop("gen", "stringAttribute"),
            ],
        );
        assert_eq!(placed.len(), 3);
        assert_eq!(skipped, vec![Skip::OverLimit]);
    }

    #[test]
    fn a_nested_city_object_is_reported_not_written() {
        let schema = SchemaSet::core().unwrap();
        let mut bounded_by = XmlProperty::new("bldg", "boundedBy");
        bounded_by
            .children
            .push(XmlProperty::new("bldg", "WallSurface"));
        let mut address = XmlProperty::new("bldg", "address");
        address.children.push(XmlProperty::new("core", "Address"));
        let (placed, skipped) = place(
            schema,
            &Prefixes::citygml2(),
            &building(),
            vec![bounded_by, address],
        );
        assert_eq!(placed_names(&placed), ["bldg:address"]);
        assert_eq!(skipped, vec![Skip::NestedObject]);
    }

    #[test]
    fn nested_children_take_schema_order_and_one_the_model_lacks_is_dropped() {
        let schema = SchemaSet::core().unwrap();
        let mut address = XmlProperty::new("core", "Address");
        address.children.push(prop("core", "multiPoint"));
        address.children.push(prop("bldg", "class"));
        address.children.push(prop("core", "xalAddress"));
        let mut wrapper = XmlProperty::new("bldg", "address");
        wrapper.children.push(address);
        let (placed, skipped) = place(schema, &Prefixes::citygml2(), &building(), vec![wrapper]);
        let children: Vec<&str> = placed[0].property.children[0]
            .children
            .iter()
            .map(|c| c.local.as_str())
            .collect();
        assert_eq!(children, ["xalAddress", "multiPoint"]);
        assert_eq!(skipped, [Skip::NotPlaced]);
    }

    /// A generic attribute whose `gen:value` was left out: the name, no
    /// value, marked emptied.
    fn emptied_generic(name: &str) -> XmlProperty {
        let mut generic = XmlProperty::new("gen", "stringAttribute");
        generic.attrs.push(("name".to_owned(), name.to_owned()));
        generic.emptied = true;
        generic
    }

    fn generic(name: &str) -> XmlProperty {
        let mut generic = XmlProperty::new("gen", "stringAttribute");
        generic.attrs.push(("name".to_owned(), name.to_owned()));
        generic.children.push(prop("gen", "value"));
        generic
    }

    /// A `core:Address` with a `gml:id` and a `core:multiPoint` reference but
    /// no `core:xalAddress`, inside its `bldg:address`.
    fn address_without_xal(emptied: bool) -> XmlProperty {
        let mut multi_point = XmlProperty::new("core", "multiPoint");
        multi_point
            .attrs
            .push(("xlink:href".to_owned(), "#p1".to_owned()));
        let mut address = XmlProperty::new("core", "Address");
        address.attrs.push(("gml:id".to_owned(), "a1".to_owned()));
        address.children.push(multi_point);
        address.emptied = emptied;
        let mut wrapper = XmlProperty::new("bldg", "address");
        wrapper.children.push(address);
        wrapper
    }

    /// Whether something was skipped, all of it for an empty value.
    fn only_empty(skipped: &[Skip]) -> bool {
        !skipped.is_empty() && skipped.iter().all(|skip| *skip == Skip::EmptyValue)
    }

    /// `gen:value` is required, so a generic attribute whose value was left
    /// out goes as a whole, and is reported, rather than being written
    /// invalid.
    #[test]
    fn a_generic_attribute_whose_value_was_left_out_is_dropped_and_reported() {
        let schema = SchemaSet::core().unwrap();
        let (placed, skipped) = place(
            schema,
            &Prefixes::citygml2(),
            &building(),
            vec![emptied_generic("note"), generic("kept")],
        );
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].property.attr("name"), Some("kept"));
        assert!(only_empty(&skipped), "{skipped:?}");
    }

    /// A set needs one member; it goes once its last one does, and stays while
    /// any is left.
    #[test]
    fn a_generic_attribute_set_goes_with_its_last_member() {
        let schema = SchemaSet::core().unwrap();
        let set = |name: &str, members: Vec<XmlProperty>| {
            let mut set = XmlProperty::new("gen", "genericAttributeSet");
            set.attrs.push(("name".to_owned(), name.to_owned()));
            set.children = members;
            set
        };
        let (placed, skipped) = place(
            schema,
            &Prefixes::citygml2(),
            &building(),
            vec![
                set("gone", vec![emptied_generic("a")]),
                set("kept", vec![emptied_generic("b"), generic("c")]),
            ],
        );
        assert_eq!(placed.len(), 1);
        let kept = &placed[0].property;
        assert_eq!(kept.attr("name"), Some("kept"));
        assert_eq!(kept.children.len(), 1);
        assert_eq!(kept.children[0].attr("name"), Some("c"));
        assert!(only_empty(&skipped), "{skipped:?}");
    }

    /// `core:Address` requires `core:xalAddress`: when that was left out the
    /// address goes despite its other content, and the property wrapping it,
    /// left with nothing, goes too. Both are reported.
    #[test]
    fn an_element_missing_a_required_child_after_an_empty_value_is_dropped_with_its_wrapper() {
        let schema = SchemaSet::core().unwrap();
        let (placed, skipped) = place(
            schema,
            &Prefixes::citygml2(),
            &building(),
            vec![address_without_xal(true), prop("bldg", "class")],
        );
        assert_eq!(placed_names(&placed), ["bldg:class"]);
        assert!(only_empty(&skipped), "{skipped:?}");
    }

    /// A `gml:id` keeps an element through conversion, but not past the
    /// required-child rule: an address an empty value left with only its id
    /// still goes, with its wrapper.
    #[test]
    fn an_address_left_with_only_its_gml_id_is_still_dropped() {
        let schema = SchemaSet::core().unwrap();
        let prefixes = Prefixes::citygml2();
        let tree = serde_json::json!({ "bldg:address": {
            "core:Address": { "core:xalAddress": "" },
            "core:Address@gml:id": "a1"
        } });
        let reearth_flow_types::AttributeValue::Map(tree) =
            reearth_flow_types::AttributeValue::from(tree)
        else {
            unreachable!()
        };
        let converted = super::super::properties::from_attributes(
            &tree,
            &std::collections::HashSet::new(),
            &prefixes,
            &|_, local| has_geometry_name(local),
        );
        assert_eq!(converted.properties.len(), 1);
        let (placed, skipped) = place(schema, &prefixes, &building(), converted.properties);
        assert!(placed.is_empty());
        assert!(only_empty(&skipped), "{skipped:?}");
    }

    /// Only an empty value drops an element: one the source already wrote
    /// without its required child is written as it was.
    #[test]
    fn an_element_the_source_wrote_without_a_required_child_is_kept() {
        let schema = SchemaSet::core().unwrap();
        let (placed, skipped) = place(
            schema,
            &Prefixes::citygml2(),
            &building(),
            vec![address_without_xal(false)],
        );
        assert_eq!(placed_names(&placed), ["bldg:address"]);
        assert!(skipped.is_empty());
    }

    const TEST_ADE: &str = "urn:reearth:test-ade";

    /// A small ADE hooking two `lod`-named properties into `bldg:Building`: an
    /// attribute typed `gml:CodeType` and a geometry.
    fn lod_named_ade() -> (tempfile::TempDir, SchemaSet, Prefixes) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ade.xsd");
        std::fs::write(
            &path,
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
    xmlns:gml="http://www.opengis.net/gml"
    xmlns:bldg="{BLDG}"
    targetNamespace="{TEST_ADE}" elementFormDefault="qualified">
  <xs:import namespace="http://www.opengis.net/gml"
      schemaLocation="http://schemas.opengis.net/gml/3.1.1/base/gml.xsd"/>
  <xs:import namespace="{BLDG}"
      schemaLocation="http://schemas.opengis.net/citygml/building/2.0/building.xsd"/>
  <xs:element name="lod1HeightType" type="gml:CodeType"
      substitutionGroup="bldg:_GenericApplicationPropertyOfAbstractBuilding"/>
  <xs:element name="lod0RoofEdge" type="gml:MultiSurfacePropertyType"
      substitutionGroup="bldg:_GenericApplicationPropertyOfAbstractBuilding"/>
</xs:schema>"#
            ),
        )
        .unwrap();
        let schema = SchemaSet::with_ade(&[path]).unwrap();
        let prefixes = Prefixes::with_ade(&[("ade".into(), TEST_ADE.into())]);
        (dir, schema, prefixes)
    }

    #[test]
    fn core_geometry_properties_are_geometry() {
        let schema = SchemaSet::core().unwrap();
        let prefixes = Prefixes::citygml2();
        let is_geometry = |class: &QName, prefix, local| {
            is_geometry_property(schema, &prefixes, class, prefix, local)
        };

        assert!(is_geometry(&building(), "bldg", "lod2Solid"));
        assert!(is_geometry(&building(), "bldg", "lod1TerrainIntersection"));
        assert!(is_geometry(&building(), "bldg", "lod0FootPrint"));
        let tin_relief = QName::new("http://www.opengis.net/citygml/relief/2.0", "TINRelief");
        assert!(is_geometry(&tin_relief, "dem", "tin"));
        let furniture = QName::new(
            "http://www.opengis.net/citygml/cityfurniture/2.0",
            "CityFurniture",
        );
        assert!(is_geometry(&furniture, "frn", "lod2ImplicitRepresentation"));
        assert!(!is_geometry(&building(), "bldg", "measuredHeight"));
    }

    /// The name alone used to decide, so an ADE attribute named `lod…` was
    /// left out as geometry.
    #[test]
    fn an_ade_attribute_named_like_geometry_is_an_attribute() {
        let (_dir, schema, prefixes) = lod_named_ade();

        assert!(!is_geometry_property(
            &schema,
            &prefixes,
            &building(),
            "ade",
            "lod1HeightType"
        ));
        assert!(is_geometry_property(
            &schema,
            &prefixes,
            &building(),
            "ade",
            "lod0RoofEdge"
        ));

        let tree = serde_json::json!({ "ade:lod1HeightType": "点群から取得_中央値" });
        let reearth_flow_types::AttributeValue::Map(tree) =
            reearth_flow_types::AttributeValue::from(tree)
        else {
            unreachable!()
        };
        let converted = super::super::properties::from_attributes(
            &tree,
            &std::collections::HashSet::new(),
            &prefixes,
            &|prefix, local| is_geometry_property(&schema, &prefixes, &building(), prefix, local),
        );
        assert!(converted.skipped.is_empty(), "{:?}", converted.skipped);
        let (placed, skipped) = place(&schema, &prefixes, &building(), converted.properties);
        assert_eq!(placed_names(&placed), ["ade:lod1HeightType"]);
        assert!(skipped.is_empty());
    }

    /// Under 2.0 a geometry name declared locally with an anonymous complex
    /// type is untyped, so it keeps the name's verdict.
    #[test]
    fn an_anonymously_typed_geometry_name_is_geometry_under_2_0() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ade.xsd");
        std::fs::write(
            &path,
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
    xmlns:gml="http://www.opengis.net/gml"
    xmlns:core="http://www.opengis.net/citygml/2.0"
    xmlns:ade="{TEST_ADE}"
    targetNamespace="{TEST_ADE}" elementFormDefault="qualified">
  <xs:import namespace="http://www.opengis.net/gml"
      schemaLocation="http://schemas.opengis.net/gml/3.1.1/base/gml.xsd"/>
  <xs:import namespace="http://www.opengis.net/citygml/2.0"
      schemaLocation="http://schemas.opengis.net/citygml/2.0/cityGMLBase.xsd"/>
  <xs:element name="Thing" type="ade:ThingType" substitutionGroup="core:_CityObject"/>
  <xs:complexType name="ThingType">
    <xs:complexContent>
      <xs:extension base="core:AbstractCityObjectType">
        <xs:sequence>
          <xs:element name="lod1Foo" minOccurs="0">
            <xs:complexType>
              <xs:sequence><xs:element ref="gml:_Solid"/></xs:sequence>
            </xs:complexType>
          </xs:element>
        </xs:sequence>
      </xs:extension>
    </xs:complexContent>
  </xs:complexType>
</xs:schema>"#
            ),
        )
        .unwrap();
        let schema = SchemaSet::with_ade(&[path]).unwrap();
        let prefixes = Prefixes::with_ade(&[("ade".into(), TEST_ADE.into())]);
        let thing = QName::new(TEST_ADE, "Thing");
        assert_eq!(
            property_type(&schema, &thing, &QName::new(TEST_ADE, "lod1Foo")),
            None
        );

        assert!(is_geometry_property(
            &schema, &prefixes, &thing, "ade", "lod1Foo"
        ));
    }

    /// Under 3.0 the same declaration carries a synthetic anonymous type,
    /// which keeps the name's verdict as under 2.0.
    #[test]
    fn an_anonymously_typed_geometry_name_is_geometry_under_3_0() {
        use reearth_flow_citygml::schema::AdeSource;

        let ade = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
    xmlns:gml="http://www.opengis.net/gml/3.2"
    xmlns:core="http://www.opengis.net/citygml/3.0"
    xmlns:ade="{TEST_ADE}"
    targetNamespace="{TEST_ADE}" elementFormDefault="qualified">
  <xs:import namespace="http://www.opengis.net/gml/3.2"
      schemaLocation="http://schemas.opengis.net/gml/3.2.1/gml.xsd"/>
  <xs:import namespace="http://www.opengis.net/citygml/3.0"
      schemaLocation="http://schemas.opengis.net/citygml/3.0/core.xsd"/>
  <xs:element name="Thing" type="ade:ThingType" substitutionGroup="core:AbstractCityObject"/>
  <xs:complexType name="ThingType">
    <xs:complexContent>
      <xs:extension base="core:AbstractCityObjectType">
        <xs:sequence>
          <xs:element name="lod1Foo" minOccurs="0">
            <xs:complexType>
              <xs:sequence><xs:element ref="gml:AbstractSolid"/></xs:sequence>
            </xs:complexType>
          </xs:element>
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
        let thing = QName::new(TEST_ADE, "Thing");
        let ty = property_type(&schema, &thing, &QName::new(TEST_ADE, "lod1Foo")).unwrap();
        assert!(ty.is_anonymous(), "{ty}");

        assert!(is_geometry_property(
            &schema, &prefixes, &thing, "ade", "lod1Foo"
        ));
    }

    /// A geometry name the schema does not type keeps the name's verdict.
    #[test]
    fn an_untyped_geometry_name_is_still_geometry() {
        let schema = SchemaSet::core().unwrap();
        assert!(is_geometry_property(
            schema,
            &Prefixes::citygml2(),
            &building(),
            "bldg",
            "lod9Unknown"
        ));
    }

    mod flat_ade_objects {
        use pretty_assertions::assert_eq;
        use reearth_flow_citygml::schema::QName;

        use super::super::super::ade::{URO4, iur4, iur31};
        use super::*;

        const BLDG3: &str = "http://www.opengis.net/citygml/building/3.0";

        fn building3() -> QName {
            QName::new(BLDG3, "Building")
        }

        fn text(prefix: &str, local: &str, value: &str) -> XmlProperty {
            let mut element = XmlProperty::new(prefix, local);
            element.text = Some(value.to_owned());
            element
        }

        fn object(prefix: &str, local: &str, children: Vec<XmlProperty>) -> XmlProperty {
            let mut element = XmlProperty::new(prefix, local);
            element.children = children;
            element
        }

        fn total_floor_area() -> XmlProperty {
            let mut area = text("uro", "totalFloorArea", "120.5");
            area.attrs.push(("uom".to_owned(), "m2".to_owned()));
            area
        }

        fn survey_year() -> XmlProperty {
            text("uro", "surveyYear", "2024-01-01")
        }

        fn building_detail() -> XmlProperty {
            object(
                "uro",
                "BuildingDetailAttribute",
                vec![total_floor_area(), survey_year()],
            )
        }

        fn building_id(id: &str) -> XmlProperty {
            object(
                "uro",
                "BuildingIDAttribute",
                vec![text("uro", "buildingID", id), text("uro", "city", "13104")],
            )
        }

        fn key_value_pair() -> XmlProperty {
            object(
                "urc",
                "KeyValuePairAttribute",
                vec![text("urc", "key", "1"), text("urc", "stringValue", "value")],
            )
        }

        fn place_on(class: &QName, properties: Vec<XmlProperty>) -> (Vec<Placed>, Vec<Skip>) {
            let (schema, prefixes) = iur4();
            place(&schema, &prefixes, class, properties)
        }

        #[test]
        fn a_flat_object_missing_a_required_child_leaves_no_empty_hook() {
            let mut id = building_id("b1");
            id.children.pop();
            let mut detail = building_detail();
            detail.children.pop();
            let mut pair = key_value_pair();
            pair.children.remove(0);
            let (placed, skipped) =
                place_on(&building3(), vec![id, detail, pair, building_id("b2")]);
            assert_eq!(placed.len(), 1);
            assert_eq!(placed[0].property.children, [building_id("b2")]);
            assert_eq!(skipped, [Skip::NotPlaced; 3]);
        }

        #[test]
        fn flat_objects_limit_singletons_but_keep_repeatable_children() {
            let mut id = building_id("b1");
            id.children.push(text("uro", "city", "13105"));
            let detail = object(
                "uro",
                "BuildingDetailAttribute",
                vec![
                    text("uro", "districtsAndZonesType", "A"),
                    text("uro", "districtsAndZonesType", "B"),
                    survey_year(),
                ],
            );
            let (placed, skipped) = place_on(&building3(), vec![id, detail.clone()]);
            assert_eq!(placed[0].property.children, [building_id("b1")]);
            assert_eq!(placed[1].property.children, [detail]);
            assert_eq!(skipped, [Skip::OverLimit]);
        }

        #[test]
        fn an_unexpected_gml_child_is_dropped_from_a_flat_object() {
            let mut id = building_id("b1");
            id.children.push(text("gml", "name", "Office"));
            let (placed, skipped) = place_on(&building3(), vec![id]);
            assert_eq!(placed[0].property.children, [building_id("b1")]);
            assert_eq!(skipped, [Skip::NotPlaced]);
        }

        #[test]
        fn a_map_cannot_supply_a_required_simple_value() {
            let mut id = building_id("b1");
            id.children[0] = object("uro", "buildingID", vec![text("uro", "city", "A")]);
            let (placed, skipped) = place_on(&building3(), vec![id]);
            assert!(placed.is_empty(), "{placed:?}");
            assert!(skipped.contains(&Skip::NotPlaced));
        }

        #[test]
        fn flat_objects_drop_undeclared_attributes_and_keep_measure_units() {
            let mut detail = building_detail();
            detail.attrs.push(("gml:id".into(), "invalid".into()));
            detail.children[0]
                .attrs
                .push(("xlink:href".into(), "#invalid".into()));
            let (placed, skipped) = place_on(&building3(), vec![detail]);
            assert_eq!(placed[0].property.children, [building_detail()]);
            assert_eq!(skipped, [Skip::NotPlaced, Skip::NotPlaced]);
        }

        #[test]
        fn flat_objects_keep_code_spaces_and_require_measure_units() {
            let mut id = building_id("b1");
            id.children[1]
                .attrs
                .push(("codeSpace".into(), "cities.xml".into()));
            let mut detail = building_detail();
            detail.children[0].attrs.clear();
            let (placed, skipped) = place_on(&building3(), vec![id.clone(), detail]);
            assert_eq!(placed[0].property.children, [id]);
            assert_eq!(placed[1].property.children[0].children, [survey_year()]);
            assert_eq!(skipped, [Skip::NotPlaced]);
        }

        #[test]
        fn a_bare_href_is_not_a_flat_building_id() {
            let mut id = XmlProperty::new("uro", "BuildingIDAttribute");
            id.attrs.push(("xlink:href".into(), "#missing".into()));
            let (placed, skipped) = place_on(&building3(), vec![id]);
            assert!(placed.is_empty(), "{placed:?}");
            assert!(skipped.contains(&Skip::NotPlaced));
        }

        #[test]
        fn a_flat_iur_object_is_wrapped_in_its_hook() {
            let (placed, skipped) = place_on(&building3(), vec![building_detail()]);
            assert_eq!(placed_names(&placed), ["bldg:adeOfAbstractBuilding"]);
            assert_eq!(placed[0].property.children, [building_detail()]);
            assert!(!placed[0].link);
            assert_eq!(skipped, []);
        }

        #[test]
        fn two_objects_get_two_containers() {
            let (placed, skipped) = place_on(
                &building3(),
                vec![building_id("13104-bldg-1"), building_id("13104-bldg-2")],
            );
            assert_eq!(
                placed_names(&placed),
                ["bldg:adeOfAbstractBuilding", "bldg:adeOfAbstractBuilding"]
            );
            assert_eq!(placed[0].property.children, [building_id("13104-bldg-1")]);
            assert_eq!(placed[1].property.children, [building_id("13104-bldg-2")]);
            assert_eq!(skipped, []);
        }

        #[test]
        fn inherited_hooks_are_found_in_other_modules() {
            let construction_base = object(
                "uro",
                "ConstructionBaseAttribute",
                vec![text("uro", "administrator", "Tokyo")],
            );
            let (placed, skipped) =
                place_on(&building3(), vec![key_value_pair(), construction_base]);
            assert_eq!(
                placed_names(&placed),
                [
                    "core:adeOfAbstractCityObject",
                    "con:adeOfAbstractConstruction"
                ]
            );
            assert_eq!(skipped, []);
        }

        #[test]
        fn containers_take_schema_order_not_arrival_order() {
            let (placed, skipped) = place_on(
                &building3(),
                vec![building_id("13104-bldg-1"), key_value_pair()],
            );
            assert_eq!(placed[0].property.local, "adeOfAbstractBuilding");
            assert_eq!(placed[1].property.local, "adeOfAbstractCityObject");
            assert!(placed[1].slot < placed[0].slot);
            assert_eq!(skipped, []);
        }

        /// Nested city objects go through `place` with their own class, so
        /// they take that class's hook.
        #[test]
        fn an_object_on_a_nested_class_uses_that_class_hook() {
            let indoor_space = object(
                "uro",
                "IndoorSpaceAttribute",
                vec![text("uro", "source", "1")],
            );
            let (placed, skipped) = place_on(
                &QName::new(BLDG3, "BuildingRoom"),
                vec![indoor_space.clone()],
            );
            assert_eq!(placed_names(&placed), ["bldg:adeOfBuildingRoom"]);
            assert_eq!(placed[0].property.children, [indoor_space]);
            assert_eq!(skipped, []);
        }

        /// `uro:IndoorFacilityAttribute` hooks into `bldg:Building`, which a
        /// `uro:UndergroundBuilding` is not.
        #[test]
        fn an_object_whose_hook_the_class_lacks_is_refused() {
            let indoor_facility = object(
                "uro",
                "IndoorFacilityAttribute",
                vec![text("uro", "source", "1")],
            );
            let (placed, skipped) = place_on(
                &QName::new(URO4, "UndergroundBuilding"),
                vec![indoor_facility],
            );
            assert!(placed.is_empty());
            assert_eq!(skipped, [Skip::AdeObjectNotPlaced]);
        }

        #[test]
        fn an_abstract_object_is_refused() {
            let facility = object(
                "uro",
                "FacilityAttribute",
                vec![text("uro", "facilityId", "f1")],
            );
            let (placed, skipped) = place_on(&building3(), vec![facility]);
            assert!(placed.is_empty());
            assert_eq!(skipped, [Skip::AdeObjectNotPlaced]);
        }

        /// A value given as text is not an object, so it is not wrapped and
        /// is reported as a property no slot accepts.
        #[test]
        fn a_scalar_object_is_not_written() {
            let scalar = text("uro", "BuildingIDAttribute", "13104-bldg-1");
            let (placed, skipped) = place_on(&building3(), vec![scalar]);
            assert!(placed.is_empty());
            assert_eq!(skipped.len(), 1);
            assert_eq!(skipped, [Skip::NotPlaced]);
        }

        #[test]
        fn an_unknown_child_is_dropped_and_the_object_kept() {
            let detail = object(
                "uro",
                "BuildingDetailAttribute",
                vec![
                    text("uro", "notAnElement", "x"),
                    total_floor_area(),
                    survey_year(),
                ],
            );
            let (placed, skipped) = place_on(&building3(), vec![detail]);
            assert_eq!(placed_names(&placed), ["bldg:adeOfAbstractBuilding"]);
            assert_eq!(placed[0].property.children, [building_detail()]);
            assert_eq!(skipped, [Skip::NotPlaced]);
        }

        /// i-UR 3's property name is no element of i-UR 4.0, so it is not
        /// converted.
        #[test]
        fn an_iur_3_name_keeps_the_old_warning() {
            let old = object("uro", "buildingDetailAttribute", vec![building_detail()]);
            let (placed, skipped) = place_on(&building3(), vec![old]);
            assert!(placed.is_empty());
            assert_eq!(skipped, [Skip::NotPlaced]);
        }

        #[test]
        fn a_non_ade_object_is_not_wrapped() {
            let height = object(
                "con",
                "Height",
                vec![
                    text("con", "highReference", "highestRoofEdge"),
                    text("con", "lowReference", "lowestGroundPoint"),
                    text("con", "status", "measured"),
                    text("con", "value", "10.0"),
                ],
            );
            let (placed, skipped) = place_on(&building3(), vec![height]);
            assert!(placed.is_empty());
            assert_eq!(skipped, [Skip::NotPlaced]);
        }

        /// An ADE city object substitutes for no `ADEOf…` head, so it is no
        /// hook object and keeps the old warning.
        #[test]
        fn an_ade_city_object_given_flat_is_not_wrapped() {
            let underground = object(
                "uro",
                "UndergroundBuilding",
                vec![text("bldg", "storeysBelowGround", "2")],
            );
            let (placed, skipped) = place_on(&building3(), vec![underground]);
            assert!(placed.is_empty());
            assert_eq!(skipped, [Skip::NotPlaced]);
        }

        #[test]
        fn a_replayed_container_is_placed_as_before() {
            let container = object(
                "bldg",
                "adeOfAbstractBuilding",
                vec![building_id("13104-bldg-1")],
            );
            let (placed, skipped) = place_on(&building3(), vec![container.clone()]);
            assert_eq!(placed.len(), 1);
            assert_eq!(placed[0].property, container);
            assert_eq!(skipped, []);
        }

        #[test]
        fn a_replayed_container_and_a_flat_object_share_the_hook_in_arrival_order() {
            let container = object(
                "bldg",
                "adeOfAbstractBuilding",
                vec![building_id("13104-bldg-1")],
            );
            let (placed, skipped) = place_on(&building3(), vec![container, building_detail()]);
            assert_eq!(placed.len(), 2);
            assert_eq!(placed[0].property.local, "adeOfAbstractBuilding");
            assert_eq!(placed[1].property.local, "adeOfAbstractBuilding");
            assert_eq!(placed[0].slot, placed[1].slot);
            assert_eq!(placed[0].property.children[0].local, "BuildingIDAttribute");
            assert_eq!(
                placed[1].property.children[0].local,
                "BuildingDetailAttribute"
            );
            assert_eq!(skipped, []);
        }

        #[test]
        fn under_2_0_an_object_key_is_not_wrapped() {
            let (schema, prefixes) = iur31();
            let detail = object(
                "uro",
                "BuildingDetailAttribute",
                vec![text("uro", "totalFloorArea", "120.5")],
            );
            let (placed, skipped) = place(&schema, &prefixes, &building(), vec![detail]);
            assert!(placed.is_empty());
            assert_eq!(skipped, [Skip::NotPlaced]);
        }
    }
}
