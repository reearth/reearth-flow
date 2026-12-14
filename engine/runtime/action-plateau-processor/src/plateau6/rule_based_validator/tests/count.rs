//! Quality requirements checked by `count` rules.

use pretty_assertions::assert_eq;
use reearth_flow_runtime::errors::BoxedError;
use serde_json::json;

use super::utils::{building, city_model, rule_violations, run, violations};

#[test]
// 建築物のLOD1モデル必須: a building without parts must have an LOD1 solid.
fn test_building_lod1_required() -> Result<(), BoxedError> {
    let rules = json!([{
        "kind": "count",
        "id": "建築物のLOD1モデル必須",
        "context": ".//bldg:Building",
        "when": "not(bldg:buildingPart)",
        "select": "core:lod1Solid",
        "min": 1,
    }]);
    let content = city_model(
        &[
            building("bldg_lod1", "<core:lod1Solid/>"),
            building(
                "bldg_parts",
                "<b:buildingPart><b:BuildingPart gml:id=\"p1\"/></b:buildingPart>",
            ),
            building("bldg_none", "<core:lod2Solid/>"),
        ]
        .concat(),
    );
    let outputs = run(rules, Some(&content))?;
    assert_eq!(
        violations(&outputs, &["gmlId", "contextTag", "tag", "xpath"]),
        vec![vec![
            "bldg_none",
            "bldg:Building",
            "",
            "bldg:Building[@gml:id='bldg_none']"
        ]]
    );
    assert_eq!(
        rule_violations(&outputs),
        json!({"建築物のLOD1モデル必須": 1})
    );
    Ok(())
}

#[test]
// 同一空間（AbstractSpace）におけるLOD0空間属性の多重度: at most one LOD0
// spatial attribute.
fn test_lod0_multiplicity() -> Result<(), BoxedError> {
    let rules = json!([{
        "kind": "count",
        "id": "同一空間（AbstractSpace）におけるLOD0空間属性の多重度",
        "context": ".//bldg:Building",
        "select": "core:lod0Point | core:lod0MultiCurve | core:lod0MultiSurface",
        "max": 1,
    }]);
    let content = city_model(
        &[
            building("bldg_one", "<core:lod0MultiSurface/>"),
            building("bldg_two", "<core:lod0MultiCurve/><core:lod0MultiSurface/>"),
        ]
        .concat(),
    );
    let outputs = run(rules, Some(&content))?;
    assert_eq!(violations(&outputs, &["gmlId"]), vec![vec!["bldg_two"]]);
    Ok(())
}

#[test]
// 立体の内空禁止: a solid has no interior; each interior is one violation.
fn test_solid_interior_forbidden() -> Result<(), BoxedError> {
    let rules = json!([{
        "kind": "count",
        "id": "立体の内空禁止",
        "context": ".//gml:Solid",
        "select": "gml:interior",
        "max": 0,
        "reportPer": "match",
    }]);
    let content = city_model(&building(
        "bldg1",
        r#"<core:lod1Solid><gml:Solid gml:id="s1"><gml:exterior/><gml:interior/><gml:interior/></gml:Solid></core:lod1Solid>
           <core:lod2Solid><gml:Solid gml:id="s2"><gml:exterior/></gml:Solid></core:lod2Solid>"#,
    ));
    let outputs = run(rules, Some(&content))?;
    let solid = "bldg:Building[@gml:id='bldg1']/core:lod1Solid/gml:Solid[@gml:id='s1']";
    assert_eq!(
        violations(&outputs, &["contextTag", "contextGmlId", "tag", "xpath"]),
        vec![
            vec![
                "gml:Solid",
                "s1",
                "gml:interior",
                &format!("{solid}/gml:interior[1]")
            ],
            vec![
                "gml:Solid",
                "s1",
                "gml:interior",
                &format!("{solid}/gml:interior[2]")
            ],
        ]
    );
    Ok(())
}
