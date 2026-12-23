//! The legacy world's half of the converter seam: `CityGmlGeometry` in, the
//! shared [`super::model`] out.
//!
//! Interior shells were discarded at read time and never reach it, points are
//! dropped, triangles fold into `MultiSurface`, and the material/texture
//! palettes are the feature's whole global arrays.

use reearth_flow_diagnostics::ErrorCode;
use reearth_flow_geometry::types::coordinate::Coordinate3D;
use reearth_flow_geometry::types::polygon::Polygon3D;
use reearth_flow_runtime::diagnostics::NodeDiagnosticsHandle;
use reearth_flow_types::Feature;
use reearth_flow_types::conversion::CrsCoverage;
use reearth_flow_types::geometry::{CityGmlGeometry, GeometryType, GeometryValue, GmlGeometry};
use reearth_flow_types::lod::LodMask;

use super::attribute_keys::ResolvedKeys;
use super::model::{
    AppearanceBundle, BoundingEnvelope, ConvertedCityObject, EntryOwner, GeometryEntry, GmlElement,
    GmlSolid, GmlSurface, GmlTexture, TextureRef, TextureSource,
};
use crate::errors::SinkError;

/// Whether a texture this world referenced but could not stage aborts the write.
///
/// It does not: the legacy path warns and continues, leaving that texture's
/// original absolute `app:imageURI` in the document. Legacy features carry
/// textures only as source URIs, and one that cannot be read at write time is
/// still a usable reference for anything that can resolve it.
pub const STRICT_TEXTURE_STAGING: bool = false;

/// Convert one feature's geometry into the shared CityGML model.
///
/// The legacy world's CRS is a whole-feature EPSG rather than a per-leaf frame,
/// so no coverage is folded here: [`srs_name`] reads the feature field directly.
pub fn convert_city_object(
    feature: &Feature,
    lod_mask: &LodMask,
    // The legacy reader stores LOD and property name in typed geometry, not
    // attributes, so `lod` and `gmlPropertyName` are not read in the legacy
    // world and there is nothing to read through these keys.
    _keys: &ResolvedKeys,
    diagnostics: Option<&NodeDiagnosticsHandle>,
) -> Result<ConvertedCityObject, SinkError> {
    let GeometryValue::CityGmlGeometry(ref geometry) = feature.geometry.value else {
        // Wrong geometry kind, which is distinct from converting to nothing.
        if let Some(diagnostics) = diagnostics {
            diagnostics.report_drop(
                ErrorCode::CitygmlNonCitygmlGeometry,
                Some(feature.id),
                Some(feature.has_geometry()),
            );
        }
        return Ok(ConvertedCityObject {
            geometries: Vec::new(),
            appearance: AppearanceBundle::default(),
            envelope: None,
            crs: CrsCoverage::NoCoordinates,
            textures: Vec::new(),
            omissions: Vec::new(),
        });
    };

    let (geometries, appearance) = convert_citygml_geometry(geometry, lod_mask);
    // CityGML geometry that converted to nothing, distinct from the wrong kind above.
    if geometries.is_empty() {
        if let Some(diagnostics) = diagnostics {
            diagnostics.report_drop(
                ErrorCode::CitygmlEmptyGeometry,
                Some(feature.id),
                Some(feature.has_geometry()),
            );
        }
    }
    // Deliberately not filtered by LOD: the envelope bounds the feature, not the
    // subset of it this run writes, so it folds over every vertex of the
    // feature's geometry.
    let envelope = compute_envelope(geometry);
    let textures = geometry
        .textures
        .iter()
        .map(|texture| TextureRef {
            key: texture.uri.to_string(),
            source: TextureSource::Uri(texture.uri.clone()),
        })
        .collect();

    // Only geometry without an EPSG is recorded; geometry with one is declared
    // through `srs_name`'s first-feature rule.
    let crs = if !geometries.is_empty() && feature.geometry.epsg.is_none() {
        CrsCoverage::outside(None)
    } else {
        CrsCoverage::NoCoordinates
    };

    Ok(ConvertedCityObject {
        geometries,
        appearance,
        envelope,
        crs,
        textures,
        omissions: Vec::new(),
    })
}

/// The OGC CRS URI to declare: the `epsgCode` parameter, else the *first*
/// feature's whole-geometry EPSG. Without either, a document that writes
/// geometry without an EPSG is an error, and any other declares EPSG:4326.
pub fn srs_name(
    features: &[Feature],
    epsg_code: Option<u32>,
    coverage: CrsCoverage,
) -> Result<String, SinkError> {
    let first_epsg = features
        .first()
        .and_then(|f| f.geometry.epsg)
        .map(u32::from);
    let code = match epsg_code.or(first_epsg) {
        Some(code) => code,
        None if matches!(coverage, CrsCoverage::OutsideAnyCrs { .. }) => {
            return Err(SinkError::CityGmlWriter(
                "a written coordinate is outside any CRS, so no `srsName` can be derived from \
                 the geometry; set the `epsgCode` parameter to declare one, or reproject \
                 upstream"
                    .to_string(),
            ));
        }
        None => 4326,
    };
    Ok(format!("http://www.opengis.net/def/crs/EPSG/0/{code}"))
}

/// The shared model's coordinates are bare ordinate triples, so every legacy
/// ring crosses the seam through here.
fn ring_coords(coords: &[Coordinate3D<f64>]) -> Vec<[f64; 3]> {
    coords.iter().map(|c| [c.x, c.y, c.z]).collect()
}

impl From<&Polygon3D<f64>> for GmlSurface {
    fn from(polygon: &Polygon3D<f64>) -> Self {
        Self {
            id: None,
            exterior: ring_coords(&polygon.exterior().0),
            interiors: polygon
                .interiors()
                .iter()
                .map(|ring| ring_coords(&ring.0))
                .collect(),
            material_idx: None,
            texture_idx: None,
            uv_exterior: Vec::new(),
            uv_interiors: Vec::new(),
        }
    }
}

pub fn convert_citygml_geometry(
    geometry: &CityGmlGeometry,
    lod_filter: &LodMask,
) -> (Vec<GeometryEntry>, AppearanceBundle) {
    let need_appearance = !geometry.materials.is_empty() || !geometry.textures.is_empty();

    let entries = geometry
        .gml_geometries
        .iter()
        .filter_map(|gml_geom| {
            let lod = gml_geom.lod.unwrap_or(0);
            if !lod_filter.has_lod(lod) {
                return None;
            }
            // The model carries the wrapper's local name as a plain string, so
            // `PropertyType`'s `Display` — which is what the writer formatted
            // anyway — is applied here rather than leaking the type across.
            let property = gml_geom.gml_trait.as_ref().map(|t| t.property.to_string());
            convert_gml_geometry(gml_geom, geometry, need_appearance).map(|elem| GeometryEntry {
                crs: Default::default(),
                lod,
                property,
                element: elem,
                owner: EntryOwner::default(),
            })
        })
        .collect();

    let appearance = AppearanceBundle {
        local_targets: Vec::new(),
        // The legacy geometry model records no theme name, so the writer uses
        // its fallback theme.
        theme: None,
        materials: geometry.materials.clone(),
        // Both key and fallback URI are the source URI string.
        textures: geometry
            .textures
            .iter()
            .map(|texture| GmlTexture {
                key: texture.uri.to_string(),
                uri: texture.uri.to_string(),
                wrap_mode: None,
            })
            .collect(),
    };

    (entries, appearance)
}

fn convert_gml_geometry(
    gml_geom: &GmlGeometry,
    parent: &CityGmlGeometry,
    need_appearance: bool,
) -> Option<GmlElement> {
    match gml_geom.ty {
        GeometryType::Solid => {
            if gml_geom.polygons.is_empty() {
                return None;
            }
            let surfaces = gml_geom
                .polygons
                .iter()
                .enumerate()
                .map(|(i, poly)| {
                    make_gml_surface(poly, gml_geom.pos as usize + i, parent, need_appearance)
                })
                .collect();
            Some(GmlElement::Solid(GmlSolid {
                id: gml_geom.id.clone(),
                exterior: surfaces,
                // The legacy reader logs "interior of Solid is not supported,
                // skipped", so a void never reaches this converter.
                interiors: Vec::new(),
            }))
        }
        GeometryType::Surface | GeometryType::Triangle => {
            if gml_geom.polygons.is_empty() {
                return None;
            }
            let surfaces = gml_geom
                .polygons
                .iter()
                .enumerate()
                .map(|(i, poly)| {
                    make_gml_surface(poly, gml_geom.pos as usize + i, parent, need_appearance)
                })
                .collect();
            Some(GmlElement::MultiSurface {
                id: gml_geom.id.clone(),
                surfaces,
            })
        }
        GeometryType::Curve => {
            if gml_geom.line_strings.is_empty() {
                return None;
            }
            Some(GmlElement::MultiCurve {
                id: gml_geom.id.clone(),
                curves: gml_geom
                    .line_strings
                    .iter()
                    .map(|ls| ring_coords(&ls.0))
                    .collect(),
            })
        }
        GeometryType::Point => None,
    }
}

fn make_gml_surface(
    poly: &Polygon3D<f64>,
    poly_global_idx: usize,
    parent: &CityGmlGeometry,
    need_appearance: bool,
) -> GmlSurface {
    if !need_appearance {
        return GmlSurface::from(poly);
    }

    let material_idx = parent
        .polygon_materials
        .get(poly_global_idx)
        .copied()
        .flatten();
    let texture_idx = parent
        .polygon_textures
        .get(poly_global_idx)
        .copied()
        .flatten();

    let (uv_exterior, uv_interiors) = if texture_idx.is_some() {
        if let Some(uv_poly) = parent.polygon_uvs.0.get(poly_global_idx) {
            let uv_ext = uv_poly.exterior().0.iter().map(|c| [c.x, c.y]).collect();
            let uv_int = uv_poly
                .interiors()
                .iter()
                .map(|ring| ring.0.iter().map(|c| [c.x, c.y]).collect())
                .collect();
            (uv_ext, uv_int)
        } else {
            (Vec::new(), Vec::new())
        }
    } else {
        (Vec::new(), Vec::new())
    };

    GmlSurface {
        id: None, // assigned by the writer using its id_counter
        exterior: ring_coords(&poly.exterior().0),
        interiors: poly
            .interiors()
            .iter()
            .map(|ring| ring_coords(&ring.0))
            .collect(),
        material_idx,
        texture_idx,
        uv_exterior,
        uv_interiors,
    }
}

/// Serialize `coords` as the body of a `gml:posList` — or of a `gml:lowerCorner`
/// / `gml:upperCorner`, which the writer formats the same way so a document's
/// envelope always reads in the same axis order as its geometry.
///
/// Legacy leaves store `x` as longitude/easting, while the CRSs this writer
/// declares put latitude/northing first, so the ordinates are transposed to
/// `y x z` here. The unified world stores ordinates in the CRS's own declared
/// order and so has its own, identity, formatter.
pub fn format_pos_list(coords: &[[f64; 3]]) -> String {
    coords
        .iter()
        .map(|c| format!("{} {} {}", c[1], c[0], c[2]))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn compute_envelope(geometry: &CityGmlGeometry) -> Option<BoundingEnvelope> {
    let vertices = geometry.get_vertices();
    if vertices.is_empty() {
        return None;
    }

    let (mut min_x, mut max_x) = (f64::MAX, f64::MIN);
    let (mut min_y, mut max_y) = (f64::MAX, f64::MIN);
    let (mut min_z, mut max_z) = (f64::MAX, f64::MIN);

    for v in &vertices {
        min_x = min_x.min(v.x);
        max_x = max_x.max(v.x);
        min_y = min_y.min(v.y);
        max_y = max_y.max(v.y);
        min_z = min_z.min(v.z);
        max_z = max_z.max(v.z);
    }

    Some(BoundingEnvelope {
        lower: [min_x, min_y, min_z],
        upper: [max_x, max_y, max_z],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use reearth_flow_geometry::types::line_string::LineString3D;

    #[test]
    fn test_format_pos_list() {
        let coords = vec![[135.0, 35.0, 10.0], [135.1, 35.1, 11.0]];
        let result = format_pos_list(&coords);
        assert_eq!(result, "35 135 10 35.1 135.1 11");
    }

    #[test]
    fn test_gml_surface_from_polygon() {
        let exterior = LineString3D::new(vec![
            Coordinate3D::new__(0.0, 0.0, 0.0),
            Coordinate3D::new__(1.0, 0.0, 0.0),
            Coordinate3D::new__(1.0, 1.0, 0.0),
            Coordinate3D::new__(0.0, 0.0, 0.0),
        ]);
        let polygon = Polygon3D::new(exterior, vec![]);
        let surface = GmlSurface::from(&polygon);
        assert_eq!(surface.exterior.len(), 4);
        assert!(surface.interiors.is_empty());
    }

    fn citygml_feature(epsg: Option<u16>) -> Feature {
        let ring = LineString3D::new(vec![
            Coordinate3D::new__(0.0, 0.0, 0.0),
            Coordinate3D::new__(1.0, 0.0, 0.0),
            Coordinate3D::new__(1.0, 1.0, 0.0),
            Coordinate3D::new__(0.0, 0.0, 0.0),
        ]);
        let mut surface = GmlGeometry::new(GeometryType::Surface, Some(1));
        surface.polygons.push(Polygon3D::new(ring, vec![]));
        let mut geometry = CityGmlGeometry::default();
        geometry.gml_geometries.push(surface);
        Feature::from(reearth_flow_types::Geometry {
            epsg,
            value: GeometryValue::CityGmlGeometry(geometry),
        })
    }

    fn no_geometry_feature() -> Feature {
        Feature::from(reearth_flow_types::Geometry::new())
    }

    /// The `srsName` the writer declares for `features` written to one document.
    fn document_srs_name(
        features: &[Feature],
        epsg_code: Option<u32>,
    ) -> Result<String, SinkError> {
        let coverage = features
            .iter()
            .map(|feature| {
                convert_city_object(feature, &LodMask::all(), &ResolvedKeys::default(), None)
                    .unwrap()
                    .crs
            })
            .fold(CrsCoverage::NoCoordinates, CrsCoverage::and);
        srs_name(&features[..1], epsg_code, coverage)
    }

    #[test]
    fn citygml_geometry_without_an_epsg_code_is_an_error() {
        assert!(document_srs_name(&[citygml_feature(None)], None).is_err());
    }

    #[test]
    fn a_later_feature_without_an_epsg_code_is_an_error() {
        let features = [no_geometry_feature(), citygml_feature(None)];
        assert!(document_srs_name(&features, None).is_err());
    }

    #[test]
    fn the_epsg_code_parameter_declares_the_srs_for_citygml_geometry_without_one() {
        assert_eq!(
            document_srs_name(&[citygml_feature(None)], Some(6697)).unwrap(),
            "http://www.opengis.net/def/crs/EPSG/0/6697"
        );
    }

    #[test]
    fn the_feature_epsg_code_declares_the_srs() {
        assert_eq!(
            document_srs_name(&[citygml_feature(Some(6697))], None).unwrap(),
            "http://www.opengis.net/def/crs/EPSG/0/6697"
        );
    }

    #[test]
    fn a_document_without_citygml_geometry_falls_back_to_4326() {
        assert_eq!(
            document_srs_name(&[no_geometry_feature()], None).unwrap(),
            "http://www.opengis.net/def/crs/EPSG/0/4326"
        );
    }
}
