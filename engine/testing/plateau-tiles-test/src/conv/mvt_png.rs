use crate::profile_config::MvtCamera;
use crate::rasterize::{Canvas, RasterMode};
use prost::Message;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use tinymvt::geometry::GeometryDecoder;
use tinymvt::vector_tile::Tile;

/// Renders a single MVT feature's geometry into `canvas`.
fn render_feature(
    canvas: &mut Canvas,
    feature: &tinymvt::vector_tile::tile::Feature,
    to_px: &dyn Fn([i32; 2]) -> (f64, f64),
    stroke: f64,
    mode: RasterMode,
) {
    let geom_type = feature.r#type.unwrap_or(0);
    let mut decoder = GeometryDecoder::new(&feature.geometry);

    match geom_type {
        1 => {
            if let Ok(points) = decoder.decode_points() {
                for p in &points {
                    let (x, y) = to_px(*p);
                    canvas.draw_aa_circle(x, y, stroke);
                }
            }
        }
        2 => {
            if let Ok(linestrings) = decoder.decode_linestrings() {
                for ls in &linestrings {
                    for w in ls.windows(2) {
                        let (ax, ay) = to_px(w[0]);
                        let (bx, by) = to_px(w[1]);
                        canvas.draw_capsule(ax, ay, bx, by, stroke);
                    }
                }
            }
        }
        3 => {
            if let Ok(polygons) = decoder.decode_polygons() {
                for rings in &polygons {
                    if rings.is_empty() {
                        continue;
                    }
                    let px: Vec<Vec<(f64, f64)>> = rings
                        .iter()
                        .map(|r| r.iter().map(|p| to_px(*p)).collect())
                        .collect();
                    match mode {
                        RasterMode::Fill => {
                            canvas.scanline_fill(&px);
                            for ring in &px {
                                for w in ring.windows(2) {
                                    canvas.draw_wu_line(w[0].0, w[0].1, w[1].0, w[1].1);
                                }
                                if ring.len() >= 2 {
                                    canvas.draw_wu_line(
                                        ring[ring.len() - 1].0,
                                        ring[ring.len() - 1].1,
                                        ring[0].0,
                                        ring[0].1,
                                    );
                                }
                            }
                        }
                        RasterMode::Wireframe => {
                            for ring in &px {
                                for w in ring.windows(2) {
                                    canvas.draw_capsule(w[0].0, w[0].1, w[1].0, w[1].1, stroke);
                                }
                                if ring.len() >= 2 {
                                    canvas.draw_capsule(
                                        ring[ring.len() - 1].0,
                                        ring[ring.len() - 1].1,
                                        ring[0].0,
                                        ring[0].1,
                                        stroke,
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// Web Mercator x of `lon` in tile units at `zoom`.
fn lon_to_tile_x(lon: f64, zoom: u8) -> f64 {
    (lon + 180.0) / 360.0 * f64::from(1u32 << zoom)
}

/// Web Mercator y of `lat` in tile units at `zoom`, growing southward as in XYZ tiles.
fn lat_to_tile_y(lat: f64, zoom: u8) -> f64 {
    let rad = lat.to_radians();
    (1.0 - (rad.tan() + 1.0 / rad.cos()).ln() / std::f64::consts::PI) / 2.0
        * f64::from(1u32 << zoom)
}

/// Renders the camera's bbox from the `zoom` tiles under `mvt_dir`, as a map viewer
/// shows it. Each tile is drawn into its own pixel span only, so geometry in a tile's
/// buffer beyond its edge never overdraws the neighbouring tile.
fn render_camera(
    mvt_dir: &Path,
    camera: &MvtCamera,
    stroke: f64,
    mode: RasterMode,
) -> Result<Canvas, String> {
    let [min_lon, min_lat, max_lon, max_lat] = camera.bbox;
    let z = camera.zoom;
    let (x0, x1) = (lon_to_tile_x(min_lon, z), lon_to_tile_x(max_lon, z));
    let (y0, y1) = (lat_to_tile_y(max_lat, z), lat_to_tile_y(min_lat, z));
    if !(x1 > x0 && y1 > y0) {
        return Err(format!("camera bbox {:?} is empty", camera.bbox));
    }
    let aspect = (y1 - y0) / (x1 - x0);
    let (width, height) = match (camera.width, camera.height) {
        (Some(w), None) => (w, (w as f64 * aspect).round() as usize),
        (None, Some(h)) => ((h as f64 / aspect).round() as usize, h),
        _ => return Err("camera needs exactly one of width and height".to_string()),
    };
    let (kx, ky) = (width as f64 / (x1 - x0), height as f64 / (y1 - y0));

    let zoom_dir = mvt_dir.join(z.to_string());
    if !zoom_dir.is_dir() {
        return Err(format!("tileset has no zoom level {z}: {zoom_dir:?}"));
    }
    let mut canvas = Canvas::new(width, height);
    for tx in x0.floor() as i64..x1.ceil() as i64 {
        for ty in y0.floor() as i64..y1.ceil() as i64 {
            let path = zoom_dir.join(tx.to_string()).join(format!("{ty}.mvt"));
            if !path.exists() {
                continue;
            }
            let data = fs::read(&path).map_err(|e| format!("Failed to read {path:?}: {e}"))?;
            let tile = Tile::decode(&data[..])
                .map_err(|e| format!("Failed to decode MVT {path:?}: {e}"))?;

            // pixels whose centre falls inside the tile, clipped to the image
            let span = |lo: f64, hi: f64, max: usize| {
                let a = ((lo - 0.5).ceil().max(0.0) as usize).min(max);
                let b = ((hi - 0.5).ceil().max(0.0) as usize).min(max);
                (a, b)
            };
            let (px0, px1) = span((tx as f64 - x0) * kx, (tx as f64 + 1.0 - x0) * kx, width);
            let (py0, py1) = span((ty as f64 - y0) * ky, (ty as f64 + 1.0 - y0) * ky, height);
            if px0 >= px1 || py0 >= py1 {
                continue;
            }
            let mut part = Canvas::new(px1 - px0, py1 - py0);
            for layer in &tile.layers {
                let scale = 1.0 / layer.extent.unwrap_or(4096) as f64;
                let to_px = |p: [i32; 2]| {
                    (
                        (tx as f64 - x0 + p[0] as f64 * scale) * kx - px0 as f64,
                        (ty as f64 - y0 + p[1] as f64 * scale) * ky - py0 as f64,
                    )
                };
                for feature in &layer.features {
                    render_feature(&mut part, feature, &to_px, stroke, mode);
                }
            }
            for y in 0..part.height {
                for x in 0..part.width {
                    let dst = &mut canvas.data[(py0 + y) * width + px0 + x];
                    *dst = dst.max(part.data[y * part.width + x]);
                }
            }
        }
    }
    Ok(canvas)
}

/// Renders each camera to `out_dir/<camera>.png`.
pub fn write_png_truth(
    mvt_dir: &Path,
    out_dir: &Path,
    cameras: &HashMap<String, MvtCamera>,
    stroke: f64,
    mode: RasterMode,
) -> Result<(), String> {
    if !mvt_dir.exists() {
        return Err(format!("MVT directory does not exist: {:?}", mvt_dir));
    }
    for (name, camera) in cameras {
        let canvas = render_camera(mvt_dir, camera, stroke, mode)
            .map_err(|e| format!("camera {name}: {e}"))?;
        canvas.write_png(&out_dir.join(format!("{name}.png")))?;
    }
    Ok(())
}
