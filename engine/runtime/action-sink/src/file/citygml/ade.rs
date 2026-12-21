//! ADE objects under CityGML 3.0: which `adeOf…` property of its class holds an
//! object given as its own attribute, and test support for loading i-UR from the
//! fixtures.

#[cfg(test)]
use reearth_flow_citygml::schema::AdeSource;
use reearth_flow_citygml::schema::{CityGmlVersion, QName, SchemaSet, Slot};

use super::classes::Prefixes;
use super::properties::XmlProperty;

/// What a property no slot of its class accepts by name is, as an ADE object.
#[derive(Debug)]
pub(super) enum AdeObject {
    /// Not an object of a listed ADE: report as before.
    No,
    /// The hook container holding the object, and the class slot it goes in.
    Wrapped { slot: usize, container: XmlProperty },
    /// An object of a listed ADE that cannot be written on this class.
    Refused,
}

/// Wraps `property`, under CityGML 3.0, in the one hook property of
/// `class_element` whose type holds an `ADEOf…` head it substitutes for. A
/// value given as text is no object, and an abstract object is refused.
pub(super) fn as_ade_object(
    schema: &SchemaSet,
    prefixes: &Prefixes,
    class_element: &QName,
    property: &XmlProperty,
) -> AdeObject {
    if prefixes.version() != CityGmlVersion::V3
        || property.text.is_some()
        || !prefixes.ade().any(|(prefix, _)| prefix == property.prefix)
    {
        return AdeObject::No;
    }
    let name = property.qname(prefixes);
    if !is_hook_object(schema, prefixes, &name) {
        return AdeObject::No;
    }
    if schema.is_abstract(&name) {
        return AdeObject::Refused;
    }
    let Some(class) = schema.class_for_element(class_element) else {
        return AdeObject::Refused;
    };
    let mut hooks = schema
        .slots_holding(class_element, &name)
        .into_iter()
        .filter(|&index| is_hook(schema, prefixes, &class.slots()[index]));
    let (Some(slot), None) = (hooks.next(), hooks.next()) else {
        return AdeObject::Refused;
    };
    let Some(declared) = class.slots()[slot].declared.as_ref() else {
        return AdeObject::Refused;
    };
    let Some(prefix) = prefixes.prefix_of(&declared.namespace) else {
        return AdeObject::Refused;
    };
    let mut container = XmlProperty::new(prefix, &declared.local);
    container.children.push(property.clone());
    AdeObject::Wrapped { slot, container }
}

/// Whether `element` substitutes, through its chain of substitution groups,
/// for an `ADEOf…` head outside every listed ADE.
fn is_hook_object(schema: &SchemaSet, prefixes: &Prefixes, element: &QName) -> bool {
    let mut current = element;
    // A substitution chain is short; the bound only guards a cyclic schema.
    for _ in 0..32 {
        let Some(head) = schema.substitution_group(current) else {
            return false;
        };
        if is_ade_hook_head(prefixes, head) {
            return true;
        }
        current = head;
    }
    false
}

/// Whether `head` is an `ADEOf…` element outside every listed ADE.
fn is_ade_hook_head(prefixes: &Prefixes, head: &QName) -> bool {
    head.local.starts_with("ADEOf")
        && !prefixes
            .ade()
            .any(|(_, namespace)| namespace == head.namespace)
}

/// Whether `slot` is a hook property: its type holds exactly one slot, which
/// declares an `ADEOf…` head outside every listed ADE.
fn is_hook(schema: &SchemaSet, prefixes: &Prefixes, slot: &Slot) -> bool {
    let Some(model) = slot
        .property_type
        .as_ref()
        .and_then(|ty| schema.class_for_type(ty))
    else {
        return false;
    };
    let [inner] = model.slots() else {
        return false;
    };
    inner
        .declared
        .as_ref()
        .is_some_and(|head| is_ade_hook_head(prefixes, head))
}

#[cfg(test)]
pub(super) const URO4: &str = "https://www.geospatial.jp/iur/uro/4.0";
#[cfg(test)]
pub(super) const URC4: &str = "https://www.geospatial.jp/iur/urc/4.0";
#[cfg(test)]
pub(super) const URF4: &str = "https://www.geospatial.jp/iur/urf/4.0";

/// The PLATEAU fixture's i-UR 4.0 schemas loaded under CityGML 3.0, with `uro`,
/// `urc` and `urf` bound as `adeSchemas` binds them.
#[cfg(test)]
pub(super) fn iur4() -> (SchemaSet, Prefixes) {
    let location = |relative: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/data/fixtures/plateau6-citymodel/_shared/schemas/iur")
            .join(relative)
            .canonicalize()
            .unwrap();
        url::Url::from_file_path(path).unwrap().to_string()
    };
    let sources = [
        (URO4, "uro/4.0/urbanObject.xsd"),
        (URC4, "urc/4.0/urbanCore.xsd"),
        (URF4, "urf/4.0/urbanFunction.xsd"),
    ]
    .map(|(namespace, relative)| AdeSource {
        namespace: namespace.into(),
        location: location(relative),
    });
    let read = |location: &str| -> Result<Vec<u8>, String> {
        let url = url::Url::parse(location).map_err(|e| e.to_string())?;
        let path = url
            .to_file_path()
            .map_err(|()| format!("`{location}` is not a local file path"))?;
        std::fs::read(path).map_err(|e| format!("`{location}`: {e}"))
    };
    let set = SchemaSet::with_ade_from(CityGmlVersion::V3, &sources, &read).unwrap();
    let prefixes = Prefixes::with_ade_for(
        CityGmlVersion::V3,
        &[
            ("uro".into(), URO4.into()),
            ("urc".into(), URC4.into()),
            ("urf".into(), URF4.into()),
        ],
    );
    (set, prefixes)
}

/// The PLATEAU fixture's i-UR 3.1 schema loaded under CityGML 2.0, with `uro`
/// bound as `adeSchemas` binds it.
#[cfg(test)]
pub(super) fn iur31() -> (SchemaSet, Prefixes) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testing/data/fixtures/plateau-citymodel/15202_nagaoka-shi_city_2024_citygml_1_op/schemas/iur/uro/3.1/urbanObject.xsd");
    let set = SchemaSet::with_ade(&[path]).unwrap();
    let prefixes =
        Prefixes::with_ade(&[("uro".into(), "https://www.geospatial.jp/iur/uro/3.1".into())]);
    (set, prefixes)
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    const BLDG3: &str = "http://www.opengis.net/citygml/building/3.0";

    /// The local names of the elements the given slots of `class` declare.
    fn declared(set: &SchemaSet, class: &QName, slots: &[usize]) -> Vec<String> {
        let model = set.class_for_element(class).unwrap();
        slots
            .iter()
            .map(|&index| model.slots()[index].declared.clone().unwrap().local)
            .collect()
    }

    #[test]
    fn iur_4_loads_under_citygml_3() {
        let (set, _) = iur4();
        assert_eq!(set.version(), CityGmlVersion::V3);
    }

    #[test]
    fn iur_3_1_loads_under_citygml_2() {
        let (set, _) = iur31();
        assert_eq!(set.version(), CityGmlVersion::V2);
    }

    #[test]
    fn an_iur_object_has_one_hook_slot_on_its_class() {
        let (set, _) = iur4();
        let building = QName::new(BLDG3, "Building");
        let slots = set.slots_holding(&building, &QName::new(URO4, "BuildingDetailAttribute"));
        assert_eq!(declared(&set, &building, &slots), ["adeOfAbstractBuilding"]);
        let slots = set.slots_holding(&building, &QName::new(URC4, "KeyValuePairAttribute"));
        assert_eq!(
            declared(&set, &building, &slots),
            ["adeOfAbstractCityObject"]
        );
        let slots = set.slots_holding(&building, &QName::new(URO4, "ConstructionBaseAttribute"));
        assert_eq!(
            declared(&set, &building, &slots),
            ["adeOfAbstractConstruction"]
        );
    }

    #[test]
    fn an_underground_building_has_no_hook_for_an_indoor_facility() {
        let (set, _) = iur4();
        let slots = set.slots_holding(
            &QName::new(URO4, "UndergroundBuilding"),
            &QName::new(URO4, "IndoorFacilityAttribute"),
        );
        assert!(slots.is_empty());
    }

    #[test]
    fn facility_attribute_is_abstract() {
        let (set, _) = iur4();
        assert!(set.is_abstract(&QName::new(URO4, "FacilityAttribute")));
    }
}
