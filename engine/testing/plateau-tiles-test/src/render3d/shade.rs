use crate::render3d::rasterizer::Fragment;
use glam::{DVec3, Vec2};
use image::RgbaImage;
use std::sync::Arc;

/// A glTF base color: a linear factor times an optional sRGB texture.
pub struct Material {
    pub base_color: [f32; 4],
    pub texture: Option<Arc<RgbaImage>>,
}

/// Triangles with per-corner UVs and a material each, all indexed alike.
#[derive(Default)]
pub struct TexturedMesh {
    pub triangles: Vec<[DVec3; 3]>,
    pub uvs: Vec<[Vec2; 3]>,
    pub triangle_materials: Vec<usize>,
    pub materials: Vec<Material>,
}

/// Unlit color of each fragment as sRGB RGBA8; background pixels are transparent.
/// Textures are sampled nearest-neighbour with repeat wrapping.
pub fn shade(
    fragments: &[Option<Fragment>],
    mesh: &TexturedMesh,
    width: usize,
    height: usize,
) -> RgbaImage {
    let mut image = RgbaImage::new(width as u32, height as u32);
    for (pixel, fragment) in image.pixels_mut().zip(fragments) {
        let Some(f) = fragment else {
            continue;
        };
        let [a, b, c] = mesh.uvs[f.triangle];
        let uv = a * f.bary[0] + b * f.bary[1] + c * f.bary[2];
        let material = &mesh.materials[mesh.triangle_materials[f.triangle]];
        let texel = material.texture.as_ref().map(|t| sample(t, uv));
        let mut rgba = [0u8; 4];
        for (i, out) in rgba.iter_mut().enumerate() {
            let factor = material.base_color[i];
            *out = match (texel, i) {
                (Some(t), 3) => to_u8(t[3] as f32 / 255.0 * factor),
                (Some(t), _) => linear_to_srgb(srgb_to_linear(t[i]) * factor),
                (None, 3) => to_u8(factor),
                (None, _) => linear_to_srgb(factor),
            };
        }
        pixel.0 = rgba;
    }
    image
}

fn sample(texture: &RgbaImage, uv: Vec2) -> [u8; 4] {
    let (w, h) = texture.dimensions();
    let x = ((uv.x.rem_euclid(1.0) * w as f32) as u32).min(w - 1);
    let y = ((uv.y.rem_euclid(1.0) * h as f32) as u32).min(h - 1);
    texture.get_pixel(x, y).0
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    to_u8(if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    })
}

fn to_u8(c: f32) -> u8 {
    (c * 255.0).round().clamp(0.0, 255.0) as u8
}
