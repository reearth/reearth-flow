use crate::profile_config::{CameraConfig, Raster3dKind};
use crate::render3d::camera::Camera3d;
use crate::render3d::input::recenter_and_cast;
use crate::render3d::rasterizer;
use crate::render3d::shade::{self, TexturedMesh};
use crate::tileset_mesh::{load_textured_mesh, load_triangles};
use glam::DVec3;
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

/// Renders every named camera, writing one PNG per camera into `out_dir`.
/// Depth is stored as lossless-f32 inverse depth (`1/distance`, background `0.0`), so
/// error matters less the farther away it is; texture as unlit sRGB RGBA8.
pub fn render_cameras_to_pngs(
    kind: Raster3dKind,
    tileset_dir: &Path,
    out_dir: &Path,
    cameras: &HashMap<String, CameraConfig>,
    width: usize,
    height: usize,
) -> Result<(), String> {
    if !tileset_dir.exists() {
        return Err(format!("tileset_dir does not exist: {:?}", tileset_dir));
    }
    let start = Instant::now();
    let mesh = match kind {
        Raster3dKind::Depth => TexturedMesh {
            triangles: load_triangles(tileset_dir)?,
            ..Default::default()
        },
        Raster3dKind::Texture => load_textured_mesh(tileset_dir)?,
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
