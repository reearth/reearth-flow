//! Quality requirements checked by `allowedChildren` rules.

use pretty_assertions::assert_eq;
use reearth_flow_runtime::errors::BoxedError;
use serde_json::json;

use super::utils::{building, city_model, rule_violations, run, violations};

#[test]
// 建築物の境界面: only the surface types of a building may bound it; one
// violation per association, a reference by xlink:href is not checked.
fn test_building_boundary() -> Result<(), BoxedError> {
    let rules = json!([{
        "kind": "allowedChildren",
        "id": "建築物の境界面",
        "context": ".//bldg:Building",
        "property": "core:boundary",
        "allowed": ["con:WallSurface", "con:RoofSurface", "core:ClosureSurface"],
    }]);
    let content = city_model(
        &[
            building(
                "bldg_ok",
                r##"<core:boundary><con:WallSurface gml:id="w1"/></core:boundary>
                <core:boundary xlink:href="#w9"/>"##,
            ),
            building(
                "bldg_ng",
                r#"<core:boundary><con:RoofSurface gml:id="r2"/></core:boundary>
               <core:boundary><con:WindowSurface gml:id="win2"/></core:boundary>
               <core:boundary><con:DoorSurface gml:id="door2"/></core:boundary>"#,
            ),
        ]
        .concat(),
    );
    let outputs = run(rules, Some(&content))?;
    assert_eq!(
        violations(
            &outputs,
            &[
                "gmlId",
                "featureType",
                "ruleId",
                "contextTag",
                "contextGmlId",
                "tag",
                "xpath"
            ]
        ),
        vec![
            vec![
                "bldg_ng",
                "Building",
                "建築物の境界面",
                "bldg:Building",
                "bldg_ng",
                "con:WindowSurface",
                "bldg:Building[@gml:id='bldg_ng']/core:boundary[2]/con:WindowSurface[@gml:id='win2']"
            ],
            vec![
                "bldg_ng",
                "Building",
                "建築物の境界面",
                "bldg:Building",
                "bldg_ng",
                "con:DoorSurface",
                "bldg:Building[@gml:id='bldg_ng']/core:boundary[3]/con:DoorSurface[@gml:id='door2']"
            ],
        ]
    );
    assert_eq!(rule_violations(&outputs), json!({"建築物の境界面": 2}));
    // The violations carry the file attributes, before those of the rule.
    let (_, first) = &outputs[0];
    assert_eq!(first["index"], json!(0));
    assert_eq!(first["name"], json!("f1.gml"));
    Ok(())
}
