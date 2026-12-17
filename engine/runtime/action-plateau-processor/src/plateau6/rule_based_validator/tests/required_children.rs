//! Quality requirements checked by `requiredChildren` rules.

use pretty_assertions::assert_eq;
use reearth_flow_runtime::errors::BoxedError;
use serde_json::{Value, json};

use super::utils::{build, building, city_model, rule_violations, run, violations};

const ID: &str = "BuildingRoomの空間属性の必須性";

/// The rule of BuildingRoomの空間属性の必須性, with `require`.
///
/// Quality attribute: lodType of the class InteriorDataQualityAttribute.
/// Condition: the quality attribute given to the Building marks interior LODs
/// as the LODs to create.
/// The key is the LOD of each interior lodType, and a room must have the
/// spatial attribute of at least one of those LODs.
///
/// Whether this matches the intent of the quality requirement is still to be
/// confirmed.
fn room_rule(require: &str) -> Value {
    json!([{
        "kind": "requiredChildren",
        "id": ID,
        "context": ".//bldg:BuildingRoom",
        "values": "ancestor::*[self::bldg:Building or self::bldg:BuildingPart]/core:adeOfAbstractCityObject/urc:InteriorDataQualityAttribute/urc:lodType",
        "pattern": r"^([0-3])\.\d_interior$",
        "children": {
            "0": ["core:lod0MultiCurve", "core:lod0MultiSurface"],
            "1": ["core:lod1Solid"],
            "2": ["core:lod2Solid"],
            "3": ["core:lod3Solid"],
        },
        "require": require,
    }])
}

/// The interior quality attribute with a `lodType` for each code.
fn interior_lods(codes: &[&str]) -> String {
    let lod_types: String = codes
        .iter()
        .map(|code| format!("<urc:lodType>{code}</urc:lodType>"))
        .collect();
    format!(
        "<core:adeOfAbstractCityObject><urc:InteriorDataQualityAttribute>{lod_types}</urc:InteriorDataQualityAttribute></core:adeOfAbstractCityObject>"
    )
}

fn room(gml_id: &str, geometries: &str) -> String {
    format!(
        r#"<b:buildingRoom><b:BuildingRoom gml:id="{gml_id}">{geometries}</b:BuildingRoom></b:buildingRoom>"#
    )
}

/// The rooms violating BuildingRoomの空間属性の必須性 with `require: any`,
/// in a building with `body`.
fn violating_rooms(body: &str) -> Result<Vec<Vec<Value>>, BoxedError> {
    let outputs = run(
        room_rule("any"),
        Some(&city_model(&building("bldg1", body))),
    )?;
    Ok(violations(&outputs, &["contextGmlId"]))
}

#[test]
// A room passes with the spatial attribute of any one of the interior LODs.
fn test_room_with_spatial_attribute_of_interior_lod() -> Result<(), BoxedError> {
    let body = [
        interior_lods(&["1.0_interior", "2.1_interior", "3.1_interior"]),
        room("room_lod1", "<core:lod1Solid/>"),
        room("room_lod2", "<core:lod2Solid/>"),
        room("room_lod3", "<core:lod3Solid/>"),
    ]
    .concat();
    assert_eq!(violating_rooms(&body)?, Vec::<Vec<String>>::new());
    Ok(())
}

#[test]
// A room without spatial attributes is one violation.
fn test_room_without_spatial_attribute() -> Result<(), BoxedError> {
    let content = city_model(&building(
        "bldg1",
        &[interior_lods(&["1.0_interior"]), room("room_none", "")].concat(),
    ));
    let outputs = run(room_rule("any"), Some(&content))?;
    assert_eq!(
        violations(&outputs, &["gmlId", "contextGmlId", "tag"]),
        vec![vec!["bldg1", "room_none", ""]]
    );
    assert_eq!(rule_violations(&outputs), json!({ID: 1}));
    Ok(())
}

#[test]
// A spatial attribute of an LOD that is not an interior LOD does not count.
fn test_room_with_spatial_attribute_of_other_lod() -> Result<(), BoxedError> {
    let body = [
        interior_lods(&["3.1_interior"]),
        room("room_lod1", "<core:lod1Solid/>"),
    ]
    .concat();
    assert_eq!(violating_rooms(&body)?, vec![vec!["room_lod1"]]);
    Ok(())
}

#[test]
// Interior LOD0 is met by either lod0MultiCurve or lod0MultiSurface.
fn test_lod0_multi_curve_or_multi_surface() -> Result<(), BoxedError> {
    let body = [
        interior_lods(&["0.0_interior"]),
        room("room_curve", "<core:lod0MultiCurve/>"),
        room("room_surface", "<core:lod0MultiSurface/>"),
    ]
    .concat();
    assert_eq!(violating_rooms(&body)?, Vec::<Vec<String>>::new());
    Ok(())
}

#[test]
// The interior LODs of a BuildingPart apply to its rooms.
fn test_interior_lod_of_building_part() -> Result<(), BoxedError> {
    let part = format!(
        r#"<b:buildingPart><b:BuildingPart gml:id="part1">{}{}</b:BuildingPart></b:buildingPart>"#,
        interior_lods(&["1.0_interior"]),
        room("room_none", ""),
    );
    assert_eq!(violating_rooms(&part)?, vec![vec!["room_none"]]);
    Ok(())
}

#[test]
// A lodType is matched without its leading and trailing whitespace.
fn test_lod_type_with_whitespace() -> Result<(), BoxedError> {
    let body = [interior_lods(&[" 2.1_interior "]), room("room_none", "")].concat();
    assert_eq!(violating_rooms(&body)?, vec![vec!["room_none"]]);
    Ok(())
}

#[test]
// A room is not checked when the exterior lodType and the code 8 (unknown)
// are the only lodTypes: they give no interior LOD to create.
fn test_no_interior_lod_to_create() -> Result<(), BoxedError> {
    let body = [
        "<core:adeOfAbstractCityObject><urc:ExteriorDataQualityAttribute><urc:lodType>2.2_exterior</urc:lodType></urc:ExteriorDataQualityAttribute></core:adeOfAbstractCityObject>",
        &interior_lods(&["8"]),
        &room("room_none", ""),
    ]
    .concat();
    assert_eq!(violating_rooms(&body)?, Vec::<Vec<String>>::new());
    Ok(())
}

#[test]
// A room is not checked when its building has no quality attribute.
fn test_without_quality_attribute() -> Result<(), BoxedError> {
    assert_eq!(
        violating_rooms(&room("room_none", ""))?,
        Vec::<Vec<String>>::new()
    );
    Ok(())
}

#[test]
// A context element with a key that `children` does not list is not checked,
// even when it does not meet the keys that `children` lists.
fn test_unlisted_key() -> Result<(), BoxedError> {
    let rules = json!([{
        "kind": "requiredChildren",
        "id": ID,
        "context": ".//bldg:BuildingRoom",
        "values": "ancestor::bldg:Building/core:adeOfAbstractCityObject/urc:InteriorDataQualityAttribute/urc:lodType",
        "pattern": r"^(\d)\.\d_interior$",
        "children": {"1": ["core:lod1Solid"]},
        "require": "any",
    }]);
    let content = city_model(
        &[
            // Key 4 is not in `children`, so room_unlisted is not checked.
            building(
                "bldg_unlisted",
                &[
                    interior_lods(&["1.0_interior", "4.0_interior"]),
                    room("room_unlisted", ""),
                ]
                .concat(),
            ),
            building(
                "bldg_listed",
                &[interior_lods(&["1.0_interior"]), room("room_listed", "")].concat(),
            ),
        ]
        .concat(),
    );
    let outputs = run(rules, Some(&content))?;
    assert_eq!(
        violations(&outputs, &["contextGmlId"]),
        vec![vec!["room_listed"]]
    );
    Ok(())
}

#[test]
// `require: all` reports each key not met, at the first node whose value gives
// it; two values of one key report it once.
fn test_require_all() -> Result<(), BoxedError> {
    let content = city_model(&building(
        "bldg1",
        &[
            interior_lods(&["1.0_interior", "1.1_interior", "3.1_interior"]),
            room("room_lod1", "<core:lod1Solid/>"),
            room("room_both", "<core:lod1Solid/><core:lod3Solid/>"),
            // Key 1, given twice, is reported once at the first lodType.
            room("room_none", ""),
        ]
        .concat(),
    ));
    let outputs = run(room_rule("all"), Some(&content))?;
    let quality = "bldg:Building[@gml:id='bldg1']/core:adeOfAbstractCityObject/urc:InteriorDataQualityAttribute";
    assert_eq!(
        violations(&outputs, &["contextGmlId", "tag", "xpath"]),
        vec![
            vec![
                "room_lod1".to_string(),
                "urc:lodType".to_string(),
                format!("{quality}/urc:lodType[3]")
            ],
            vec![
                "room_none".to_string(),
                "urc:lodType".to_string(),
                format!("{quality}/urc:lodType[1]")
            ],
            vec![
                "room_none".to_string(),
                "urc:lodType".to_string(),
                format!("{quality}/urc:lodType[3]")
            ],
        ]
    );
    Ok(())
}

#[test]
// An attribute outside the context element is reported at its own element, not
// at another element with an equal attribute.
fn test_attribute_outside_context() -> Result<(), BoxedError> {
    let rules = json!([{
        "kind": "requiredChildren",
        "id": "R",
        "context": ".//bldg:BuildingRoom",
        "values": "ancestor::bldg:Building/core:boundary/@lod",
        "pattern": "^(1)$",
        "children": {"1": ["core:lod1Solid"]},
        "require": "all",
    }]);
    // The building starts on line 7.
    let content = city_model(&building(
        "bldg1",
        &[
            r#"<core:creationDate lod="1"/>"#,
            "\n",
            r#"<core:boundary lod="1"/>"#,
            "\n",
            &room("room1", r#"<core:boundary lod="1"/>"#),
        ]
        .concat(),
    ));
    let outputs = run(rules, Some(&content))?;
    assert_eq!(
        violations(&outputs, &["contextGmlId", "tag", "xpath", "line"]),
        vec![vec![
            json!("room1"),
            json!("@lod"),
            json!("bldg:Building[@gml:id='bldg1']/core:boundary/@lod"),
            json!(8),
        ]]
    );
    Ok(())
}

#[test]
// A rule is rejected when its pattern is invalid or captures nothing, a key
// has no child elements, or a child element name is not of a known namespace.
fn test_invalid_rules() {
    let rule = |pattern: &str, children: Value| {
        json!([{
            "kind": "requiredChildren",
            "id": "R",
            "context": ".",
            "values": "x",
            "pattern": pattern,
            "children": children,
            "require": "any",
        }])
    };
    assert!(build(rule("(", json!({"1": ["core:lod1Solid"]}))).is_err());
    assert!(build(rule("^1$", json!({"1": ["core:lod1Solid"]}))).is_err());
    assert!(build(rule("^(1)$", json!({"1": []}))).is_err());
    assert!(build(rule("^(1)$", json!({"1": ["unknown:lod1Solid"]}))).is_err());
    assert!(build(rule("^(1)$", json!({"1": ["core:lod1Solid"]}))).is_ok());
}
