use std::collections::HashMap;

use indexmap::IndexMap;
use serde_json::{json, Value};

use super::quadtree::{ground_diagonal_m, GeoBox};
use reearth_flow_gltf::tiles::metadata::ColumnStats;

const CONTENT_URI_TEMPLATE: &str = "content/{level}/{x}/{y}.glb";
const SUBTREES_URI_TEMPLATE: &str = "subtrees/{level}.{x}.{y}.subtree";

/// One explicit root tile declaring 3D Tiles 1.1 implicit tiling;
/// descendants' bounding volume/geometric error are subtree tile metadata.
/// Which cells hold content lives in the paired `.subtree`
/// file(s) (`subtree.rs`), not here.
///
/// `max_contents` is the dataset-wide maximum same-tile content count (see
/// `mod.rs`'s same-tile splitting): 1 keeps the plain single-`content` form,
/// more than 1 switches every cell to a `contents` array so the array's
/// positions line up with each `.subtree` file's `contentAvailability` entries.
///
/// The top-level `properties` has one entry per column: the value range of a
/// numeric column with a known range and, where `property_names` has one, the
/// column's display name under `name`. With `numeric_properties_only`, columns
/// without a range are left out.
pub(super) fn build(
    root: &GeoBox,
    available_levels: u32,
    max_contents: usize,
    property_stats: &IndexMap<String, ColumnStats>,
    property_names: &HashMap<String, String>,
    numeric_properties_only: bool,
) -> Value {
    let region = [
        root.west.to_radians(),
        root.south.to_radians(),
        root.east.to_radians(),
        root.north.to_radians(),
        root.min_height,
        root.max_height,
    ];
    let root_error = ground_diagonal_m(root);

    let mut root_tile = serde_json::Map::new();
    root_tile.insert("boundingVolume".into(), json!({"region": region}));
    root_tile.insert("geometricError".into(), json!(root_error));
    root_tile.insert("refine".into(), json!("ADD"));
    if max_contents <= 1 {
        root_tile.insert("content".into(), json!({"uri": CONTENT_URI_TEMPLATE}));
    } else {
        let contents: Vec<Value> = (0..max_contents)
            .map(|n| {
                let uri = if n == 0 {
                    CONTENT_URI_TEMPLATE.to_string()
                } else {
                    format!("content/{{level}}/{{x}}/{{y}}_{n}.glb")
                };
                json!({"uri": uri})
            })
            .collect();
        root_tile.insert("contents".into(), Value::Array(contents));
    }
    root_tile.insert(
        "implicitTiling".into(),
        json!({
            "subdivisionScheme": "QUADTREE",
            "subtreeLevels": super::subtree::SUBTREE_LEVELS,
            "availableLevels": available_levels,
            "subtrees": {"uri": SUBTREES_URI_TEMPLATE},
        }),
    );

    let properties: serde_json::Map<String, Value> = property_stats
        .iter()
        .filter_map(|(key, stats)| {
            let mut entry = match *stats {
                ColumnStats::Int(Some((min, max))) => json!({"minimum": min, "maximum": max}),
                ColumnStats::Float64(Some((min, max))) => json!({"minimum": min, "maximum": max}),
                _ if numeric_properties_only => return None,
                _ => json!({}),
            };
            if let Some(name) = property_names.get(key) {
                entry["name"] = json!(name);
            }
            Some((key.clone(), entry))
        })
        .collect();

    json!({
        "asset": {"version": "1.1"},
        "schema": super::subtree::tile_schema(),
        "geometricError": root_error,
        "root": Value::Object(root_tile),
        "properties": properties,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_keep_only_numeric_columns_with_a_range() {
        let root = GeoBox {
            west: 139.0,
            south: 35.0,
            east: 139.1,
            north: 35.1,
            min_height: 0.0,
            max_height: 10.0,
        };
        let stats = IndexMap::from([
            ("height".to_string(), ColumnStats::Float64(Some((1.5, 9.0)))),
            ("name".to_string(), ColumnStats::String),
            (
                "_bldg__usage_code".to_string(),
                ColumnStats::Int(Some((401, 461))),
            ),
            ("empty".to_string(), ColumnStats::Int(None)),
            ("gen_1".to_string(), ColumnStats::Int(Some((1, 4)))),
            ("gen_2".to_string(), ColumnStats::String),
        ]);
        let names = HashMap::from([
            ("gen_1".to_string(), "階数".to_string()),
            ("gen_2".to_string(), "用途".to_string()),
        ]);

        let tileset = build(&root, 1, 1, &stats, &names, true);

        assert_eq!(
            tileset["properties"],
            json!({
                "height": {"minimum": 1.5, "maximum": 9.0},
                "_bldg__usage_code": {"minimum": 401, "maximum": 461},
                "gen_1": {"minimum": 1, "maximum": 4, "name": "階数"},
            })
        );
    }
}
