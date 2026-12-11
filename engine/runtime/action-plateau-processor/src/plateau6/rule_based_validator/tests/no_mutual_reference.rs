//! Quality requirements checked by `noMutualReference` rules.

use pretty_assertions::assert_eq;
use reearth_flow_runtime::errors::BoxedError;
use serde_json::json;

use super::utils::{building, city_model, rule_violations, run, violations};

#[test]
// 階と区画の相互再帰参照の禁止: a storey and a unit do not reference each
// other; one violation per pair, with the paths of both.
fn test_storey_unit_no_mutual_reference() -> Result<(), BoxedError> {
    let rules = json!([{
        "kind": "noMutualReference",
        "id": "階と区画の相互再帰参照の禁止",
        "context": ".//bldg:Storey",
        "forward": "bldg:buildingUnit",
        "backward": "bldg:storey",
    }]);
    let content = city_model(&building(
        "bldg1",
        r##"
            <b:buildingSubdivision>
              <b:Storey gml:id="st1">
                <b:buildingUnit xlink:href="#unit1"/>
                <b:buildingUnit xlink:href="#unit1"/>
                <b:buildingUnit xlink:href="#unit2"/>
              </b:Storey>
            </b:buildingSubdivision>
            <b:buildingSubdivision>
              <b:Storey gml:id="st2"/>
            </b:buildingSubdivision>
            <b:buildingSubdivision>
              <b:BuildingUnit gml:id="unit1">
                <b:storey xlink:href="#st1"/>
              </b:BuildingUnit>
            </b:buildingSubdivision>
            <b:buildingSubdivision>
              <b:BuildingUnit gml:id="unit2">
                <b:storey xlink:href="#st2"/>
              </b:BuildingUnit>
            </b:buildingSubdivision>
        "##,
    ));
    let outputs = run(rules, Some(&content))?;
    assert_eq!(
        violations(&outputs, &["contextGmlId", "contextXpath", "tag", "xpath"]),
        vec![vec![
            "st1",
            "bldg:Building[@gml:id='bldg1']/bldg:buildingSubdivision[1]/bldg:Storey[@gml:id='st1']",
            "bldg:BuildingUnit",
            "bldg:Building[@gml:id='bldg1']/bldg:buildingSubdivision[3]/bldg:BuildingUnit[@gml:id='unit1']"
        ]]
    );
    assert_eq!(
        rule_violations(&outputs),
        json!({"階と区画の相互再帰参照の禁止": 1})
    );
    Ok(())
}
