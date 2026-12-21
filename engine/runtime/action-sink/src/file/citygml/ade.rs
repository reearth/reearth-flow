//! i-UR 4.0 under CityGML 3.0: the schema set and prefixes the writer uses for the
//! PLATEAU ADE, and test support for loading them from the fixtures.

#[cfg(test)]
use reearth_flow_citygml::schema::{AdeSource, CityGmlVersion, SchemaSet};

#[cfg(test)]
use super::classes::Prefixes;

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
    use reearth_flow_citygml::schema::{CityGmlVersion, QName, SchemaSet};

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
