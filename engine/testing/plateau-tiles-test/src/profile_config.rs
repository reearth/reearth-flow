use crate::cast_config::CastConfigValue;
use crate::rasterize::{DEFAULT_STROKE, RASTER3D_SIZE, RasterMode, RasterSize};
use serde::Deserialize;
use std::collections::HashMap;

fn default_stroke() -> f64 {
    DEFAULT_STROKE
}

#[derive(Debug, Deserialize)]
pub struct ConvMvtEntry {
    pub path: String,
    pub truth_path: String,
    pub generate_truth: bool,
    #[serde(default)]
    pub casts: Option<HashMap<String, CastConfigValue>>,
}

#[derive(Debug, Deserialize)]
pub struct ConvMvtPngEntry {
    pub path: String,
    pub truth_path: String,
    pub generate_truth: bool,
    #[serde(default = "default_stroke")]
    pub stroke: f64,
    #[serde(default)]
    pub mode: RasterMode,
    pub cameras: HashMap<String, MvtCamera>,
}

/// A map view: the region a viewer shows and the tile zoom it draws from.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MvtCamera {
    /// `[min_lon, min_lat, max_lon, max_lat]` in WGS84 degrees.
    pub bbox: [f64; 4],
    /// The tile zoom level drawn.
    pub zoom: u8,
    /// Image width in pixels; give this or `height`, and the other follows the bbox.
    #[serde(default)]
    pub width: Option<usize>,
    #[serde(default)]
    pub height: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct ConvJsonEntry {
    pub flow_path: String,
    pub output_path: String,
    pub generate_truth: bool,
    #[serde(default)]
    pub json_path: Option<String>,
    #[serde(default)]
    pub casts: HashMap<String, CastConfigValue>,
}

#[derive(Debug, Deserialize)]
pub struct ConvCesiumEntry {
    /// Path to 3DTiles directory, relative to flow_extracted
    pub path: String,
    /// Path to truth JSON file, relative to flow_extracted
    pub truth_path: String,
    pub generate_truth: bool,
    #[serde(default)]
    pub casts: Option<HashMap<String, CastConfigValue>>,
}

#[derive(Debug, Deserialize)]
pub struct CameraConfig {
    /// ECEF xyz, meters.
    pub position: [f64; 3],
    /// ECEF xyz, meters.
    pub look_at: [f64; 3],
    /// ECEF xyz direction. Defaults to the local zenith (`position` normalized)
    /// if omitted.
    #[serde(default)]
    pub up: Option<[f64; 3]>,
    pub fov_y_deg: f64,
    pub near: f64,
    pub far: f64,
}

fn default_raster3d_size() -> RasterSize {
    RasterSize::Square(RASTER3D_SIZE)
}

#[derive(Debug, Deserialize)]
pub struct ConvRaster3dEntry {
    /// Path to 3D Tiles directory, relative to flow_extracted/truth_extracted.
    pub path: String,
    /// Path to rendered-PNG output directory, relative to flow_extracted/truth.
    pub truth_path: String,
    pub generate_truth: bool,
    #[serde(default = "default_raster3d_size")]
    pub size: RasterSize,
    pub cameras: HashMap<String, CameraConfig>,
}

#[derive(Debug, Deserialize)]
pub struct ConvRaster3dAttributeEntry {
    #[serde(flatten)]
    pub base: ConvRaster3dEntry,
    /// The feature property each feature is colored by, such as `feature_type`.
    pub value: String,
    /// The values drawn, the `i`th in palette color `i`. Features with any other value
    /// are left out, so they hide nothing behind them.
    pub colors: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct ConvCesiumStatisticsEntry {
    /// Path to 3DTiles directory, relative to output_dir
    pub path: String,
    /// Path to truth JSON file, relative to testcase dir
    pub truth_path: String,
    pub generate_truth: bool,
}

#[derive(Debug, Deserialize, Default)]
pub struct Convs {
    #[serde(default)]
    pub mvt_attributes: HashMap<String, ConvMvtEntry>,
    #[serde(default)]
    pub mvt_png: HashMap<String, ConvMvtPngEntry>,
    #[serde(default)]
    pub json: HashMap<String, ConvJsonEntry>,
    #[serde(default)]
    pub cesium_attributes: HashMap<String, ConvCesiumEntry>,
    #[serde(default)]
    pub cesium_statistics: HashMap<String, ConvCesiumStatisticsEntry>,
    #[serde(default)]
    pub raster3d: HashMap<String, ConvRaster3dEntry>,
    #[serde(default)]
    pub raster3d_texture: HashMap<String, ConvRaster3dEntry>,
    #[serde(default)]
    pub raster3d_attribute: HashMap<String, ConvRaster3dAttributeEntry>,
}

/// What a 3D raster renders: depth, unlit textured color, or one flat color per
/// attribute value.
#[derive(Debug, Clone, Copy)]
pub enum Raster3dKind {
    Depth,
    Texture,
    Attribute,
}

impl Raster3dKind {
    pub const ALL: [Self; 3] = [Self::Depth, Self::Texture, Self::Attribute];

    /// The profile section name, under both `convs` and `tests`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Depth => "raster3d",
            Self::Texture => "raster3d_texture",
            Self::Attribute => "raster3d_attribute",
        }
    }

    /// Each entry's settings common to all kinds, by id.
    pub fn entries(self, convs: &Convs) -> HashMap<&str, &ConvRaster3dEntry> {
        let plain = match self {
            Self::Depth => &convs.raster3d,
            Self::Texture => &convs.raster3d_texture,
            Self::Attribute => {
                return convs
                    .raster3d_attribute
                    .iter()
                    .map(|(k, e)| (k.as_str(), &e.base))
                    .collect();
            }
        };
        plain.iter().map(|(k, e)| (k.as_str(), e)).collect()
    }
}
