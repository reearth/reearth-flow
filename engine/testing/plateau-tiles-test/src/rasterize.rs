use image::ImageEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use serde::Deserialize;

pub const RASTER_SIZE: usize = 1024;
pub const RASTER3D_SIZE: usize = 256;
pub const DEFAULT_STROKE: f64 = 4.0;

/// Polygon rendering mode: `Fill` fills the interior (default), `Wireframe` only
/// strokes ring edges. Wireframe is useful when the classical filled-silhouette
/// comparison can't tell overlapping/dissolved polygons apart from their edges.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RasterMode {
    #[default]
    Fill,
    Wireframe,
}

/// Canvas size config: either a single integer (square) or a `[width, height]` pair.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged)]
pub enum RasterSize {
    Square(usize),
    Rect([usize; 2]),
}

impl RasterSize {
    pub fn dimensions(self) -> (usize, usize) {
        match self {
            RasterSize::Square(s) => (s, s),
            RasterSize::Rect([w, h]) => (w, h),
        }
    }
}

impl Default for RasterSize {
    fn default() -> Self {
        RasterSize::Square(RASTER_SIZE)
    }
}

/// A 2D grayscale canvas backed by a f32 pixel buffer.
pub struct Canvas {
    pub data: Vec<f32>,
    pub width: usize,
    pub height: usize,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            data: vec![0.0f32; width * height],
            width,
            height,
        }
    }

    fn set(&mut self, x: i32, y: i32, alpha: f32) {
        if x >= 0 && x < self.width as i32 && y >= 0 && y < self.height as i32 {
            let idx = y as usize * self.width + x as usize;
            self.data[idx] = f32::max(self.data[idx], alpha);
        }
    }

    /// Fills every pixel whose centre lies within `r` of the segment from (ax,ay) to
    /// (bx,by). Pixel `(x, y)` has its centre at `(x + 0.5, y + 0.5)`.
    pub fn fill_capsule(&mut self, ax: f64, ay: f64, bx: f64, by: f64, r: f64) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = dx * dx + dy * dy;
        let x0 = (ax.min(bx) - r).floor().max(0.0) as i32;
        let y0 = (ay.min(by) - r).floor().max(0.0) as i32;
        let x1 = ((ax.max(bx) + r).ceil() as i32).min(self.width as i32 - 1);
        let y1 = ((ay.max(by) + r).ceil() as i32).min(self.height as i32 - 1);
        for py in y0..=y1 {
            for px in x0..=x1 {
                let (cx, cy) = (px as f64 + 0.5, py as f64 + 0.5);
                let t = if len2 < 1e-20 {
                    0.0
                } else {
                    (((cx - ax) * dx + (cy - ay) * dy) / len2).clamp(0.0, 1.0)
                };
                if (cx - (ax + t * dx)).hypot(cy - (ay + t * dy)) <= r {
                    self.set(px, py, 1.0);
                }
            }
        }
    }

    /// Fills every pixel whose centre lies within `r` of (cx, cy).
    pub fn fill_disc(&mut self, cx: f64, cy: f64, r: f64) {
        self.fill_capsule(cx, cy, cx, cy, r);
    }

    /// Fills every pixel whose centre is inside the rings by the even-odd rule.
    pub fn scanline_fill(&mut self, rings: &[Vec<(f64, f64)>]) {
        for y in 0..self.height {
            let yc = y as f64 + 0.5;
            let mut xs: Vec<f64> = Vec::new();
            for ring in rings {
                let n = ring.len();
                for i in 0..n {
                    let ((x0, y0), (x1, y1)) = (ring[i], ring[(i + 1) % n]);
                    if (y0 <= yc) != (y1 <= yc) {
                        xs.push(x0 + (yc - y0) / (y1 - y0) * (x1 - x0));
                    }
                }
            }
            xs.sort_by(f64::total_cmp);
            for pair in xs.chunks_exact(2) {
                // pixels whose centre x + 0.5 lies in [pair[0], pair[1])
                let a = (pair[0] - 0.5).ceil().max(0.0) as usize;
                let b = ((pair[1] - 0.5).ceil().max(0.0) as usize).min(self.width);
                for x in a..b {
                    self.data[y * self.width + x] = 1.0;
                }
            }
        }
    }

    /// Writes the canvas to an 8-bit grayscale PNG file.
    pub fn write_png(&self, path: &std::path::Path) -> Result<(), String> {
        let pixels: Vec<u8> = self
            .data
            .iter()
            .map(|&v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create dirs {:?}: {}", parent, e))?;
        }
        let file = std::fs::File::create(path)
            .map_err(|e| format!("Failed to create {:?}: {}", path, e))?;
        PngEncoder::new_with_quality(file, CompressionType::Best, FilterType::Up)
            .write_image(
                &pixels,
                self.width as u32,
                self.height as u32,
                image::ExtendedColorType::L8,
            )
            .map_err(|e| format!("Failed to write PNG {:?}: {}", path, e))
    }

    /// Writes each pixel's exact `f32` bits into an RGBA8 PNG (4 bytes per
    /// pixel). Lossless, unlike `write_png`'s 8-bit quantization; used where
    /// pixel values aren't normalized to `[0, 1]` (e.g. raw distances).
    pub fn write_png_f32(&self, path: &std::path::Path) -> Result<(), String> {
        let pixels: Vec<u8> = self.data.iter().flat_map(|v| v.to_le_bytes()).collect();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create dirs {:?}: {}", parent, e))?;
        }
        let file = std::fs::File::create(path)
            .map_err(|e| format!("Failed to create {:?}: {}", path, e))?;
        PngEncoder::new_with_quality(file, CompressionType::Best, FilterType::Up)
            .write_image(
                &pixels,
                self.width as u32,
                self.height as u32,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| format!("Failed to write PNG {:?}: {}", path, e))
    }

    /// Reads a PNG written by `write_png_f32` back into exact `f32` values.
    pub fn read_png_f32(path: &std::path::Path) -> Result<Self, String> {
        let img = image::open(path)
            .map_err(|e| format!("Failed to read PNG {:?}: {}", path, e))?
            .into_rgba8();
        let width = img.width() as usize;
        let height = img.height() as usize;
        let data = img.pixels().map(|p| f32::from_le_bytes(p.0)).collect();
        Ok(Self {
            data,
            width,
            height,
        })
    }

    /// Pixelwise comparison for inverse-depth values (`1/distance`, background `0.0`).
    /// Compares each pixel's 3x3 neighborhood range, not exact values, to tolerate subpixel edge shifts.
    pub fn compare_depth(&self, other: &Canvas) -> Result<f64, String> {
        if (self.width, self.height) != (other.width, other.height) {
            return Err(format!(
                "Canvas size mismatch: {}×{} vs {}×{}",
                self.width, self.height, other.width, other.height
            ));
        }

        let w = self.width as i32;
        let h = self.height as i32;

        let patch_range = |canvas: &Canvas, x: i32, y: i32| -> (f32, f32) {
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    let v = if nx >= 0 && nx < w && ny >= 0 && ny < h {
                        canvas.data[(ny * w + nx) as usize]
                    } else {
                        0.0
                    };
                    min = min.min(v);
                    max = max.max(v);
                }
            }
            (min, max)
        };

        let mut sum = 0.0f64;
        for y in 0..h {
            for x in 0..w {
                let (a_min, a_max) = patch_range(self, x, y);
                let (b_min, b_max) = patch_range(other, x, y);
                let diff = (a_min - b_max).max(b_min - a_max).max(0.0);
                sum += (diff as f64).powi(2);
            }
        }
        Ok((sum / self.data.len() as f64).sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const EPSILON: f64 = 1e-6;

    #[test]
    fn test_write_read_png_f32_roundtrip() {
        let td = tempfile::TempDir::new().unwrap();
        let path = td.path().join("depth.png");
        let mut canvas = Canvas::new(4, 4);
        canvas.data = vec![
            0.0,
            1.5,
            f32::INFINITY,
            -3.25,
            123456.0,
            f32::MIN_POSITIVE,
            1e10,
            -1e10,
            0.1,
            0.2,
            0.3,
            0.4,
            0.5,
            0.6,
            0.7,
            0.8,
        ];

        canvas.write_png_f32(&path).unwrap();
        let read_back = Canvas::read_png_f32(&path).unwrap();

        assert_eq!(read_back.width, 4);
        assert_eq!(read_back.height, 4);
        assert_eq!(read_back.data, canvas.data);
    }

    #[test]
    fn test_compare_depth_identical_is_zero() {
        let mut c1 = Canvas::new(8, 8);
        c1.data
            .iter_mut()
            .enumerate()
            .for_each(|(i, v)| *v = i as f32);
        let c2 = Canvas {
            data: c1.data.clone(),
            width: 8,
            height: 8,
        };
        let score = c1.compare_depth(&c2).unwrap();
        assert!(
            score < EPSILON,
            "identical canvases should score 0, got {}",
            score
        );
    }

    // An isolated foreground pixel shifted by 1px: both patches span [0, 0.2], so this scores 0.
    #[test]
    fn test_compare_depth_one_pixel_shift_is_tolerated() {
        let mut a = Canvas::new(8, 8);
        let mut b = Canvas::new(8, 8);
        a.data[3 * 8 + 3] = 0.2;
        b.data[3 * 8 + 4] = 0.2;
        let score = a.compare_depth(&b).unwrap();
        assert!(
            score < EPSILON,
            "1px shift should be tolerated, got {}",
            score
        );
    }

    // A solid region in `a` (no background touching it) vs solid background in `b`: a real mismatch.
    // The block must be wide enough that some pixels' 3x3 neighborhoods sit entirely inside it,
    // since only those pixels avoid touching background and thus can't score 0 via range overlap.
    #[test]
    fn test_compare_depth_solid_region_mismatch_is_real_error() {
        let mut a = Canvas::new(8, 8);
        let b = Canvas::new(8, 8);
        for y in 1..=6 {
            for x in 1..=6 {
                a.data[y * 8 + x] = 0.3;
            }
        }
        let score = a.compare_depth(&b).unwrap();
        assert!(
            score > 0.1,
            "unambiguous solid-region mismatch should score high, got {}",
            score
        );
    }

    #[test]
    fn test_compare_depth_size_mismatch_returns_err() {
        let c1 = Canvas::new(64, 64);
        let c2 = Canvas::new(32, 32);
        let err = c1.compare_depth(&c2).unwrap_err();
        assert!(
            err.contains("64×64") && err.contains("32×32"),
            "error should report both dimensions, got: {}",
            err
        );
    }

    // A disc fills exactly the pixels whose centre is within the radius.
    #[test]
    fn test_fill_disc_covers_pixel_centres_within_radius() {
        let mut canvas = Canvas::new(16, 16);
        canvas.fill_disc(8.0, 8.0, 2.0);
        for y in 0..16 {
            for x in 0..16 {
                let inside = (x as f64 + 0.5 - 8.0).hypot(y as f64 + 0.5 - 8.0) <= 2.0;
                assert_eq!(canvas.data[y * 16 + x] == 1.0, inside, "pixel ({x},{y})");
            }
        }
    }

    // The square (100,100)-(200,200) contains the centres of pixels 100..=199 on each axis.
    #[test]
    fn test_scanline_fill_polygon_geometry() {
        let mut canvas = Canvas::new(RASTER_SIZE, RASTER_SIZE);
        let ring = vec![
            (100.0, 100.0),
            (200.0, 100.0),
            (200.0, 200.0),
            (100.0, 200.0),
        ];
        canvas.scanline_fill(&[ring]);
        let area: f32 = canvas.data.iter().sum();
        assert!(
            (area - 10000.0).abs() < EPSILON as f32,
            "filled area should be 10000 pixels, got {}",
            area
        );
    }
}
