use crate::align_cesium::load_tileset;
use crate::render3d::shade::{Material, TexturedMesh};
use crate::tileset::collect_tile_contents;
use glam::{DVec3, Vec2};
use image::RgbaImage;
use reearth_flow_gltf::{
    extract_feature_properties, parse_gltf, read_indices, read_mesh_features,
    read_positions_with_transform, resolve_texture_source, traverse_scene,
};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::Path;
use std::sync::Arc;

/// Loads every triangle referenced by a tileset's `tileset.json`, in ECEF world
/// space and `f64`, with Cesium's glTF axis unflip already applied.
pub fn load_triangles(tileset_dir: &Path) -> Result<Vec<[DVec3; 3]>, String> {
    let mut triangles = Vec::new();
    for_each_glb(tileset_dir, |glb| {
        glb.for_each_primitive(|_, positions, indices| {
            triangles.extend(indices.chunks(3).map(|c| corners(positions, c)));
            Ok(())
        })
    })?;
    Ok(triangles)
}

/// Like [`load_triangles`], plus each triangle's `TEXCOORD_0` and base-color material
/// with its texture decoded.
pub fn load_textured_mesh(tileset_dir: &Path) -> Result<TexturedMesh, String> {
    let mut mesh = TexturedMesh::default();
    for_each_glb(tileset_dir, |glb| {
        // Material and image indices are local to one GLB.
        let mut material_ids: HashMap<Option<usize>, usize> = HashMap::new();
        let mut images: HashMap<usize, Arc<RgbaImage>> = HashMap::new();
        glb.for_each_primitive(|primitive, positions, indices| {
            let material = primitive.material();
            let material_id = match material_ids.entry(material.index()) {
                Entry::Occupied(e) => *e.get(),
                Entry::Vacant(e) => {
                    mesh.materials.push(glb.material(&material, &mut images)?);
                    *e.insert(mesh.materials.len() - 1)
                }
            };
            let uvs: Vec<Vec2> = primitive
                .reader(|b| glb.buffers.get(b.index()).map(Vec::as_slice))
                .read_tex_coords(0)
                .map(|t| t.into_f32().map(Vec2::from).collect())
                .unwrap_or_else(|| vec![Vec2::ZERO; positions.len()]);
            for c in indices.chunks(3) {
                mesh.triangles.push(corners(positions, c));
                mesh.uvs.push([uvs[c[0]], uvs[c[1]], uvs[c[2]]]);
                mesh.triangle_materials.push(material_id);
            }
            Ok(())
        })
    })?;
    Ok(mesh)
}

/// Triangles with the properties of the feature each belongs to.
#[derive(Default)]
pub struct FeatureMesh {
    pub triangles: Vec<[DVec3; 3]>,
    /// Index into `features`, one per triangle.
    pub triangle_features: Vec<usize>,
    /// Each feature's property table row, across all GLBs.
    pub features: Vec<serde_json::Map<String, serde_json::Value>>,
}

/// Like [`load_triangles`], plus each triangle's feature from `EXT_mesh_features` and
/// `EXT_structural_metadata`.
pub fn load_feature_mesh(tileset_dir: &Path) -> Result<FeatureMesh, String> {
    let mut mesh = FeatureMesh::default();
    for_each_glb(tileset_dir, |glb| {
        // Feature ids are local to one GLB.
        let offset = mesh.features.len();
        mesh.features.extend(
            extract_feature_properties(&glb.gltf)
                .map_err(|e| format!("{:?}: failed to read features: {}", glb.path, e))?,
        );
        let count = mesh.features.len() - offset;
        glb.for_each_primitive(|primitive, positions, indices| {
            let ids = read_mesh_features(primitive, &glb.buffers)
                .map_err(|e| format!("{:?}: failed to read feature ids: {}", glb.path, e))?
                .ok_or_else(|| format!("{:?}: primitive has no feature ids", glb.path))?;
            for c in indices.chunks(3) {
                let id = ids[c[0]] as usize;
                if id >= count || ids[c[1]] as usize != id || ids[c[2]] as usize != id {
                    return Err(format!(
                        "{:?}: triangle has feature ids {:?} with {} features",
                        glb.path,
                        [ids[c[0]], ids[c[1]], ids[c[2]]],
                        count
                    ));
                }
                mesh.triangles.push(corners(positions, c));
                mesh.triangle_features.push(offset + id);
            }
            Ok(())
        })
    })?;
    Ok(mesh)
}

fn corners(positions: &[DVec3], c: &[usize]) -> [DVec3; 3] {
    [positions[c[0]], positions[c[1]], positions[c[2]]]
}

/// One parsed GLB with its binary chunk as the only buffer.
struct Glb {
    path: std::path::PathBuf,
    gltf: gltf::Gltf,
    buffers: Vec<Vec<u8>>,
}

/// Calls `visit` with each GLB the tileset references. This is the only place that
/// knows about 3D Tiles.
fn for_each_glb(
    tileset_dir: &Path,
    mut visit: impl FnMut(&Glb) -> Result<(), String>,
) -> Result<(), String> {
    let tileset_info = load_tileset(tileset_dir)?;
    let Some(root) = tileset_info.content.get("root") else {
        return Ok(());
    };
    for content in collect_tile_contents(tileset_dir, root)? {
        let path = content.path;
        let bytes =
            std::fs::read(&path).map_err(|e| format!("Failed to read GLB {:?}: {}", path, e))?;
        let gltf = parse_gltf(&bytes::Bytes::from(bytes))
            .map_err(|e| format!("Failed to parse GLB {:?}: {}", path, e))?;
        let blob = gltf
            .blob
            .clone()
            .ok_or_else(|| format!("GLB {:?} has no binary blob", path))?;
        visit(&Glb {
            path,
            gltf,
            buffers: vec![blob],
        })?;
    }
    Ok(())
}

impl Glb {
    /// Calls `visit` with each indexed primitive, its world-space ECEF positions and its
    /// triangle-list indices.
    fn for_each_primitive(
        &self,
        mut visit: impl FnMut(&gltf::Primitive, &[DVec3], &[usize]) -> Result<(), String>,
    ) -> Result<(), String> {
        for scene in self.gltf.scenes() {
            traverse_scene(&scene, |node, world_transform| -> Result<(), String> {
                let Some(mesh) = node.mesh() else {
                    return Ok(());
                };
                for primitive in mesh.primitives() {
                    let Some(pos_accessor) = primitive.get(&gltf::Semantic::Positions) else {
                        continue;
                    };
                    let Some(idx_accessor) = primitive.indices() else {
                        continue;
                    };
                    // Cesium stores an ECEF (x, y, z) vertex as (x, z, -y); flip it back to true ECEF.
                    let positions: Vec<DVec3> = read_positions_with_transform(
                        &pos_accessor,
                        &self.buffers,
                        Some(world_transform),
                    )
                    .map_err(|e| format!("Failed to read positions: {}", e))?
                    .iter()
                    .map(|c| DVec3::new(c.x, -c.z, c.y))
                    .collect();
                    let indices = read_indices(&idx_accessor, &self.buffers)
                        .map_err(|e| format!("Failed to read indices: {}", e))?;
                    if !indices.len().is_multiple_of(3) {
                        return Err(format!(
                            "Invalid index count {} (not divisible by 3) in {:?}",
                            indices.len(),
                            self.path
                        ));
                    }
                    visit(&primitive, &positions, &indices)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// The material's base color, with its texture decoded once per GLB image.
    /// Only opaque materials are supported.
    fn material(
        &self,
        material: &gltf::Material,
        images: &mut HashMap<usize, Arc<RgbaImage>>,
    ) -> Result<Material, String> {
        if material.alpha_mode() != gltf::material::AlphaMode::Opaque {
            return Err(format!(
                "{:?}: material {:?} has alpha mode {:?}; only OPAQUE is supported",
                self.path,
                material.index(),
                material.alpha_mode()
            ));
        }
        let pbr = material.pbr_metallic_roughness();
        let texture = match pbr.base_color_texture() {
            None => None,
            Some(info) => {
                let image = resolve_texture_source(&self.gltf.document, &info.texture())
                    .map_err(|e| format!("{:?}: {}", self.path, e))?;
                Some(match images.entry(image.index()) {
                    Entry::Occupied(e) => e.get().clone(),
                    Entry::Vacant(e) => e.insert(Arc::new(self.decode_image(&image)?)).clone(),
                })
            }
        };
        Ok(Material {
            base_color: pbr.base_color_factor(),
            texture,
        })
    }

    fn decode_image(&self, image: &gltf::Image) -> Result<RgbaImage, String> {
        let gltf::image::Source::View { view, mime_type } = image.source() else {
            return Err(format!(
                "{:?}: only embedded images are supported",
                self.path
            ));
        };
        let bytes = &self.buffers[view.buffer().index()][view.offset()..][..view.length()];
        let decoded = match mime_type {
            "image/ktx2" => decode_ktx2(bytes),
            _ => image::load_from_memory(bytes)
                .map(|i| i.into_rgba8())
                .map_err(|e| e.to_string()),
        };
        decoded.map_err(|e| format!("{:?}: failed to decode {}: {}", self.path, mime_type, e))
    }
}

/// Transcodes a Basis-supercompressed KTX2 to its base level as sRGB RGBA8.
#[cfg(feature = "new-geometry")]
fn decode_ktx2(bytes: &[u8]) -> Result<RgbaImage, String> {
    use ktx2_rw::{Ktx2Texture, TranscodeFormat};
    let mut texture = Ktx2Texture::from_memory(bytes).map_err(|e| e.to_string())?;
    if texture.needs_transcoding() {
        texture
            .transcode_basis(TranscodeFormat::Rgba32)
            .map_err(|e| e.to_string())?;
    }
    let pixels = texture.get_image_data(0, 0, 0).map_err(|e| e.to_string())?;
    RgbaImage::from_raw(texture.width(), texture.height(), pixels.to_vec())
        .ok_or_else(|| "KTX2 base level is not RGBA8".to_string())
}

#[cfg(not(feature = "new-geometry"))]
fn decode_ktx2(_: &[u8]) -> Result<RgbaImage, String> {
    Err("KTX2 decoding needs the new-geometry feature".to_string())
}
