//! The embedded CityGML 3.0 set: its city object classes, geometry
//! properties and containment.

use reearth_flow_citygml::schema::{CityGmlVersion, QName, SchemaSet};

fn core3() -> &'static SchemaSet {
    SchemaSet::core_of(CityGmlVersion::V3).unwrap()
}

fn q(module: &str, local: &str) -> QName {
    let namespace = if module == "core" {
        "http://www.opengis.net/citygml/3.0".to_owned()
    } else {
        format!("http://www.opengis.net/citygml/{module}/3.0")
    };
    QName::new(namespace, local)
}

/// The class's declared `lod*` slots in slot order, leaving out implicit and
/// terrain-intersection properties.
fn lod_geometry_slots(class: &QName) -> Vec<String> {
    core3()
        .class_for_element(class)
        .unwrap_or_else(|| panic!("{class} is not in the set"))
        .slots()
        .iter()
        .filter_map(|slot| slot.declared.as_ref())
        .map(|declared| declared.local.clone())
        .filter(|local| {
            local.starts_with("lod")
                && !local.contains("Implicit")
                && !local.contains("TerrainIntersection")
        })
        .collect()
}

#[test]
fn every_concrete_3_0_city_object_class_loads() {
    let head = q("core", "AbstractCityObject");
    for (module, local) in [
        ("building", "Building"),
        ("building", "BuildingPart"),
        ("construction", "WallSurface"),
        ("construction", "DoorSurface"),
        ("transportation", "Road"),
        ("transportation", "Section"),
        ("transportation", "TrafficSpace"),
        ("transportation", "TrafficArea"),
        ("bridge", "Bridge"),
        ("tunnel", "Tunnel"),
        ("waterbody", "WaterBody"),
        ("landuse", "LandUse"),
        ("vegetation", "SolitaryVegetationObject"),
        ("vegetation", "PlantCover"),
        ("cityfurniture", "CityFurniture"),
        ("relief", "ReliefFeature"),
        ("relief", "TINRelief"),
        ("generics", "GenericOccupiedSpace"),
        ("cityobjectgroup", "CityObjectGroup"),
    ] {
        let class = q(module, local);
        assert!(core3().class_for_element(&class).is_some(), "{class}");
        assert!(core3().substitutes_for(&class, &head), "{class}");
        assert!(!core3().is_abstract(&class), "{class}");
    }
}

#[test]
fn a_space_declares_exactly_the_ten_3_0_geometry_properties() {
    // Building, through core:AbstractSpaceType. Implicit and terrain-intersection
    // properties are declared further down the hierarchy and are left out here.
    assert_eq!(
        lod_geometry_slots(&q("building", "Building")),
        [
            "lod0Point",
            "lod0MultiSurface",
            "lod0MultiCurve",
            "lod1Solid",
            "lod2Solid",
            "lod2MultiSurface",
            "lod2MultiCurve",
            "lod3Solid",
            "lod3MultiSurface",
            "lod3MultiCurve",
        ]
    );
}

#[test]
fn a_thematic_surface_declares_exactly_the_five_3_0_geometry_properties() {
    assert_eq!(
        lod_geometry_slots(&q("construction", "WallSurface")),
        [
            "lod0MultiCurve",
            "lod0MultiSurface",
            "lod1MultiSurface",
            "lod2MultiSurface",
            "lod3MultiSurface",
        ]
    );
}

#[test]
fn a_geometry_slot_keeps_its_named_gml_type() {
    let building = core3()
        .class_for_element(&q("building", "Building"))
        .unwrap();
    let slot = building
        .slots()
        .iter()
        .find(|slot| slot.declared.as_ref() == Some(&q("core", "lod2Solid")))
        .unwrap();
    assert_eq!(
        slot.property_type,
        Some(QName::new(
            "http://www.opengis.net/gml/3.2",
            "SolidPropertyType"
        ))
    );
}

#[test]
fn containment_is_found_from_the_3_0_schema() {
    for (parent, child, property) in [
        (
            q("building", "Building"),
            q("construction", "WallSurface"),
            q("core", "boundary"),
        ),
        (
            q("building", "Building"),
            q("building", "BuildingPart"),
            q("building", "buildingPart"),
        ),
        (
            q("construction", "WallSurface"),
            q("construction", "DoorSurface"),
            q("construction", "fillingSurface"),
        ),
        (
            q("transportation", "Road"),
            q("transportation", "Section"),
            q("transportation", "section"),
        ),
        (
            q("transportation", "Section"),
            q("transportation", "TrafficSpace"),
            q("transportation", "trafficSpace"),
        ),
        (
            q("transportation", "TrafficSpace"),
            q("transportation", "TrafficArea"),
            q("core", "boundary"),
        ),
    ] {
        let slots = core3().slots_holding(&parent, &child);
        let model = core3().class_for_element(&parent).unwrap();
        assert!(
            slots
                .iter()
                .any(|&i| model.slots()[i].declared.as_ref() == Some(&property)),
            "{parent} holds {child} through {property}"
        );
    }
}

#[test]
fn the_2_0_core_is_unchanged() {
    assert!(std::ptr::eq(
        SchemaSet::core().unwrap(),
        SchemaSet::core_of(CityGmlVersion::V2).unwrap()
    ));
    let core2 = SchemaSet::core().unwrap();
    for element in core2.global_elements() {
        let Some(class) = core2.class_for_element(element) else {
            continue;
        };
        for slot in class.slots() {
            let Some(declared) = &slot.declared else {
                continue;
            };
            if !(declared.local.starts_with("lod") || declared.local == "tin") {
                continue;
            }
            if let Some(ty) = &slot.property_type {
                assert!(
                    !ty.local.contains('/'),
                    "{element} slot {declared} has a synthetic type {ty}"
                );
            }
        }
    }
}

#[test]
fn the_version_serializes_as_its_number() {
    assert_eq!(serde_json::to_value(CityGmlVersion::V3).unwrap(), "3.0");
    assert_eq!(
        serde_json::from_value::<CityGmlVersion>("2.0".into()).unwrap(),
        CityGmlVersion::V2
    );
}
