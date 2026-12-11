//! Quality requirements checked by `referencedBy` rules.

use pretty_assertions::assert_eq;
use reearth_flow_runtime::errors::BoxedError;
use serde_json::{Value, json};

use super::utils::{building, city_model, run, violations};

/// The rule of 階と部屋の包含関係 as the quality check workflow defines it.
fn storey_room_containment_rule() -> Value {
    json!([{
        "kind": "referencedBy",
        "id": "階と部屋の包含関係",
        "context": ".//bldg:BuildingRoom",
        "referrers": [
            ".//bldg:Storey/bldg:buildingRoom",
            ".//bldg:BuildingUnit[bldg:storey]/bldg:buildingRoom",
        ],
        "via": [{"from": ".//bldg:Storey/bldg:buildingUnit", "then": "bldg:buildingRoom"}],
    }])
}

#[test]
// 階と部屋の包含関係: a room is referenced by a storey, directly or through
// a unit.
fn test_storey_room_containment() -> Result<(), BoxedError> {
    let rules = storey_room_containment_rule();
    let content = city_model(&building(
        "bldg1",
        r##"
            <b:buildingSubdivision>
              <b:Storey gml:id="st1">
                <b:buildingRoom xlink:href="#room_direct"/>
                <b:buildingUnit xlink:href="#unit1"/>
              </b:Storey>
            </b:buildingSubdivision>
            <b:buildingSubdivision>
              <b:BuildingUnit gml:id="unit1">
                <b:buildingRoom xlink:href="#room_via_unit"/>
              </b:BuildingUnit>
            </b:buildingSubdivision>
            <b:buildingSubdivision>
              <b:BuildingUnit gml:id="unit2">
                <b:buildingRoom xlink:href="#room_unit_only"/>
              </b:BuildingUnit>
            </b:buildingSubdivision>
            <b:buildingRoom>
              <b:BuildingRoom gml:id="room_direct"/>
            </b:buildingRoom>
            <b:buildingRoom>
              <b:BuildingRoom gml:id="room_via_unit"/>
            </b:buildingRoom>
            <b:buildingRoom>
              <b:BuildingRoom gml:id="room_unit_only"/>
            </b:buildingRoom>
            <b:buildingRoom>
              <b:BuildingRoom gml:id="room_none"/>
            </b:buildingRoom>
        "##,
    ));
    let outputs = run(rules, Some(&content))?;
    assert_eq!(
        violations(&outputs, &["contextGmlId"]),
        vec![vec!["room_unit_only"], vec!["room_none"]]
    );
    Ok(())
}

#[test]
// 階と部屋の包含関係: a room of a unit that references its storey by
// bldg:storey is in that storey.
fn test_storey_room_containment_unit_to_storey() -> Result<(), BoxedError> {
    let content = city_model(&building(
        "bldg1",
        r##"
            <b:buildingSubdivision>
              <b:Storey gml:id="st1"/>
            </b:buildingSubdivision>
            <b:buildingSubdivision>
              <b:BuildingUnit gml:id="unit1">
                <b:storey xlink:href="#st1"/>
                <b:buildingRoom xlink:href="#room1"/>
              </b:BuildingUnit>
            </b:buildingSubdivision>
            <b:buildingRoom>
              <b:BuildingRoom gml:id="room1"/>
            </b:buildingRoom>
        "##,
    ));
    let outputs = run(storey_room_containment_rule(), Some(&content))?;
    assert_eq!(
        violations(&outputs, &["contextGmlId"]),
        Vec::<Vec<String>>::new()
    );
    Ok(())
}
