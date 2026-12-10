use std::path::PathBuf;

use reearth_flow_types::material::Material;

/// A material resolved for the writer: glTF PBR metallic-roughness factors plus
/// an optional base-colour texture drawn from a local file.
#[derive(Clone)]
pub(super) struct ResolvedMaterial {
    pub(super) base_color_factor: [f32; 4],
    pub(super) metallic_factor: f32,
    pub(super) roughness_factor: f32,
    pub(super) base_texture: Option<TextureSource>,
}

/// A base-colour texture ready to feed the atlas packer: a local file (e.g. a
/// CityGML texture on disk).
#[derive(Clone)]
pub(super) enum TextureSource {
    File(PathBuf),
}

pub(super) fn resolve(materials: &indexmap::IndexSet<Material>) -> Vec<ResolvedMaterial> {
    materials
        .iter()
        .map(|material| {
            let base_texture = material.base_texture.as_ref().and_then(|texture| {
                match texture.uri.to_file_path() {
                    Ok(path) => Some(TextureSource::File(path)),
                    Err(_) => {
                        tracing::error!(
                            uri = %texture.uri,
                            "Cesium3DTilesWriter: base_texture URI is not a local file; \
                             rendering colour-only"
                        );
                        None
                    }
                }
            });
            // CityGML 2.0 (§9) lets a surface carry both a material and a
            // texture per theme as alternative representations, leaving the
            // choice to the application; X3D (which X3DMaterial follows) uses
            // an RGB texture's colour in place of diffuseColor. glTF instead
            // multiplies baseColorFactor into the texture, so a textured
            // material keeps only its alpha, or the diffuse colour would tint it.
            let base_color_factor = if base_texture.is_some() {
                [1.0, 1.0, 1.0, material.base_color[3]]
            } else {
                material.base_color
            };
            ResolvedMaterial {
                base_color_factor,
                // The old writer's Phong->PBR path fixed these; keep parity.
                metallic_factor: 0.0,
                roughness_factor: 0.9,
                base_texture,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use reearth_flow_types::material::Texture;
    use url::Url;

    use super::*;

    fn resolve_one(base_color: [f32; 4], textured: bool) -> ResolvedMaterial {
        let base_texture = textured.then(|| Texture {
            uri: Url::parse("file:///tmp/Roof.jpg").unwrap(),
        });
        let set = indexmap::IndexSet::from([Material {
            base_color,
            base_texture,
        }]);
        resolve(&set).remove(0)
    }

    // A surface with both a material and a texture renders the texture's own
    // colours: the diffuse colour must not tint it.
    #[test]
    fn textured_material_ignores_diffuse_colour() {
        let resolved = resolve_one([0.8, 0.0, 0.0, 0.5], true);
        assert!(resolved.base_texture.is_some());
        assert_eq!(resolved.base_color_factor, [1.0, 1.0, 1.0, 0.5]);
    }

    #[test]
    fn untextured_material_keeps_diffuse_colour() {
        let resolved = resolve_one([0.8, 0.0, 0.0, 1.0], false);
        assert!(resolved.base_texture.is_none());
        assert_eq!(resolved.base_color_factor, [0.8, 0.0, 0.0, 1.0]);
    }
}
