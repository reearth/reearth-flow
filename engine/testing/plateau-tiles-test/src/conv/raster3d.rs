use crate::profile_config::{CameraConfig, ConvRaster3dEntry, Raster3dKind};
use crate::render3d::camera::Camera3d;
use crate::render3d::input::recenter_and_cast;
use crate::render3d::shade::{self, TexturedMesh};
use crate::render3d::{palette, rasterizer};
use crate::tileset_mesh::{load_feature_mesh, load_textured_mesh, load_triangles};
use glam::DVec3;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

fn to_camera3d(cfg: &CameraConfig) -> Camera3d {
    let position = DVec3::from_array(cfg.position);
    let up = match cfg.up {
        Some(u) => DVec3::from_array(u),
        None => position.normalize(),
    };
    Camera3d {
        position,
        look_at: DVec3::from_array(cfg.look_at),
        up,
        fov_y_deg: cfg.fov_y_deg,
        near: cfg.near,
        far: cfg.far,
    }
}

/// Renders every named camera of `entry`, writing one PNG per camera into `out_dir`.
/// Depth is stored as lossless-f32 inverse depth (`1/distance`, background `0.0`), so
/// error matters less the farther away it is; texture as unlit sRGB RGBA8; attribute as
/// RGB8 with the palette color of each value in `colors`.
pub fn render_cameras_to_pngs(
    kind: Raster3dKind,
    tileset_dir: &Path,
    out_dir: &Path,
    entry: &ConvRaster3dEntry,
) -> Result<(), String> {
    if !tileset_dir.exists() {
        return Err(format!("tileset_dir does not exist: {:?}", tileset_dir));
    }
    let (width, height) = entry.size.dimensions();
    let cameras = &entry.cameras;
    if let Raster3dKind::Attribute = kind {
        let value = entry
            .value
            .as_deref()
            .ok_or("raster3d_attribute needs a value path")?;
        return render_attribute(
            tileset_dir,
            out_dir,
            cameras,
            value,
            &entry.colors,
            width,
            height,
        );
    }
    let start = Instant::now();
    let mesh = match kind {
        Raster3dKind::Depth => TexturedMesh {
            triangles: load_triangles(tileset_dir)?,
            ..Default::default()
        },
        Raster3dKind::Texture => load_textured_mesh(tileset_dir)?,
        Raster3dKind::Attribute => unreachable!("handled above"),
    };
    tracing::debug!(
        "{}: loaded {} triangles, {} materials in {:.2?}",
        kind.name(),
        mesh.triangles.len(),
        mesh.materials.len(),
        start.elapsed()
    );

    for (name, cfg) in cameras {
        let start = Instant::now();
        let camera = to_camera3d(cfg);
        let reference = camera.position;
        let local_triangles = recenter_and_cast(&mesh.triangles, reference);
        let view_proj = camera.view_proj_f32(width, height, reference);
        let path = out_dir.join(format!("{}.png", name));
        match kind {
            Raster3dKind::Depth => {
                let mut canvas =
                    rasterizer::render_depth(&local_triangles, view_proj, width, height);
                for v in canvas.data.iter_mut() {
                    *v = if v.is_finite() { 1.0 / *v } else { 0.0 };
                }
                canvas.write_png_f32(&path)?;
            }
            Raster3dKind::Texture => {
                let fragments =
                    rasterizer::render_fragments(&local_triangles, view_proj, width, height);
                shade::shade(&fragments, &mesh, width, height)
                    .save(&path)
                    .map_err(|e| format!("Failed to write PNG {:?}: {}", path, e))?;
            }
            Raster3dKind::Attribute => unreachable!("handled above"),
        }
        tracing::debug!(
            "{}: rendered {} in {:.2?}",
            kind.name(),
            name,
            start.elapsed()
        );
    }

    Ok(())
}

/// A resolved value as text for matching against `colors`: a string as is, anything
/// else as JSON, and a missing value as `null`.
fn value_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
        None => "null".to_string(),
    }
}

/// Draws each feature whose value is `colors[i]` in palette color `i`; features with
/// any other value are left out.
fn render_attribute(
    tileset_dir: &Path,
    out_dir: &Path,
    cameras: &HashMap<String, CameraConfig>,
    value_path: &str,
    colors: &[String],
    width: usize,
    height: usize,
) -> Result<(), String> {
    let palette: Vec<[u8; 3]> = (0..colors.len())
        .map(|i| {
            palette::color(i).ok_or_else(|| format!("more than {} colors", palette::MAX_COLORS))
        })
        .collect::<Result<_, _>>()?;
    let mesh = load_feature_mesh(tileset_dir)?;
    let feature_colors: Vec<Option<[u8; 3]>> = mesh
        .features
        .iter()
        .map(|f| {
            let value = value_text(crate::path::get(&Value::Object(f.clone()), value_path));
            colors.iter().position(|c| *c == value).map(|i| palette[i])
        })
        .collect();
    let (triangles, triangle_colors): (Vec<_>, Vec<_>) = mesh
        .triangles
        .into_iter()
        .zip(mesh.triangle_features)
        .filter_map(|(t, f)| feature_colors[f].map(|c| (t, c)))
        .unzip();
    for (name, cfg) in cameras {
        let camera = to_camera3d(cfg);
        let reference = camera.position;
        let local = recenter_and_cast(&triangles, reference);
        let view_proj = camera.view_proj_f32(width, height, reference);
        let path = out_dir.join(format!("{name}.png"));
        rasterizer::render_colors(
            &local,
            &triangle_colors,
            palette::BACKGROUND,
            view_proj,
            width,
            height,
        )
        .save(&path)
        .map_err(|e| format!("Failed to write PNG {:?}: {}", path, e))?;
    }
    Ok(())
}
