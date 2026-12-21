use crate::profile_config::Raster3dKind;
use crate::rasterize::Canvas;
use crate::render3d::palette;
use serde::Deserialize;
use std::path::Path;
use walkdir::WalkDir;

#[derive(Debug, Deserialize)]
pub struct Raster3dConfig {
    /// For `raster3d_attribute`, the number of mismatched pixels allowed.
    #[serde(default)]
    pub threshold: f64,
}

/// Depth: `Canvas::compare_depth`. Texture: RMS over all RGBA channels in `[0, 1]`.
/// Attribute: the number of mismatched pixels, see [`attribute_mismatches`].
fn score(kind: Raster3dKind, flow: &Path, truth: &Path) -> Result<f64, String> {
    match kind {
        Raster3dKind::Attribute => attribute_mismatches(flow, truth).map(|n| n as f64),
        Raster3dKind::Depth => {
            Canvas::read_png_f32(flow)?.compare_depth(&Canvas::read_png_f32(truth)?)
        }
        Raster3dKind::Texture => {
            let read = |path: &Path| {
                image::open(path)
                    .map(|i| i.into_rgba8())
                    .map_err(|e| format!("Failed to read PNG {:?}: {}", path, e))
            };
            let (a, b) = (read(flow)?, read(truth)?);
            if a.dimensions() != b.dimensions() {
                return Err(format!(
                    "Image size mismatch: {:?} vs {:?}",
                    a.dimensions(),
                    b.dimensions()
                ));
            }
            let sum: f64 = a
                .as_raw()
                .iter()
                .zip(b.as_raw())
                .map(|(x, y)| ((*x as f64 - *y as f64) / 255.0).powi(2))
                .sum();
            Ok((sum / a.as_raw().len() as f64).sqrt())
        }
    }
}

/// Counts pixels whose color differs between the two attribute renders, where a pixel
/// still matches if its color appears within one pixel in the other image: edges move
/// by a pixel with vertex quantization. Logs the most frequent color pairs.
fn attribute_mismatches(flow: &Path, truth: &Path) -> Result<usize, String> {
    let read = |path: &Path| {
        image::open(path)
            .map(|i| i.into_rgb8())
            .map_err(|e| format!("Failed to read PNG {:?}: {}", path, e))
    };
    let (a, b) = (read(flow)?, read(truth)?);
    if a.dimensions() != b.dimensions() {
        return Err(format!(
            "Image size mismatch: {:?} vs {:?}",
            a.dimensions(),
            b.dimensions()
        ));
    }
    let (w, h) = a.dimensions();
    let near = |img: &image::RgbImage, x: u32, y: u32, c: &image::Rgb<u8>| {
        (y.saturating_sub(1)..=(y + 1).min(h - 1)).any(|ny| {
            (x.saturating_sub(1)..=(x + 1).min(w - 1)).any(|nx| img.get_pixel(nx, ny) == c)
        })
    };
    let mut pairs: std::collections::HashMap<([u8; 3], [u8; 3]), usize> = Default::default();
    for y in 0..h {
        for x in 0..w {
            let (fa, tb) = (a.get_pixel(x, y), b.get_pixel(x, y));
            if fa != tb && !(near(&b, x, y, fa) && near(&a, x, y, tb)) {
                *pairs.entry((tb.0, fa.0)).or_default() += 1;
            }
        }
    }
    let total = pairs.values().sum();
    if total > 0 {
        // A color's index is its position in the profile's `colors`.
        let name = |c: [u8; 3]| match palette::index(c) {
            Some(i) => format!("colors[{i}]"),
            None if c == palette::BACKGROUND => "background".to_string(),
            None => format!("{c:?}"),
        };
        let mut sorted: Vec<_> = pairs.into_iter().collect();
        sorted.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
        for ((t, f), n) in sorted.iter().take(5) {
            tracing::info!(
                "  {:?}: {} px truth {} / flow {}",
                flow.file_name().unwrap_or_default(),
                n,
                name(*t),
                name(*f)
            );
        }
    }
    Ok(total)
}

pub fn test_raster3d(
    kind: Raster3dKind,
    truth_dir: &Path,
    flow_png_dir: &Path,
    config: &Raster3dConfig,
) -> Result<(), String> {
    let threshold = config.threshold;

    if !flow_png_dir.exists() {
        return Err(format!("flow_png_dir does not exist: {:?}", flow_png_dir));
    }
    if !truth_dir.exists() {
        return Err(format!("truth_dir does not exist: {:?}", truth_dir));
    }

    let mut flow_pngs: Vec<_> = WalkDir::new(flow_png_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "png"))
        .collect();
    flow_pngs.sort_by_key(|e| e.path().to_path_buf());

    let mut results: Vec<(f64, String)> = Vec::new();
    let mut total = 0;
    let mut worst_score = 0.0;
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    for entry in &flow_pngs {
        let path = entry.path();
        let rel = path
            .strip_prefix(flow_png_dir)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        seen.insert(rel.clone());

        let truth_png = truth_dir.join(&rel);
        if !truth_png.exists() {
            return Err(format!("truth PNG missing for {}: {:?}", rel, truth_png));
        }
        let score = score(kind, path, &truth_png).map_err(|e| format!("{}: {}", rel, e))?;
        worst_score = f64::max(worst_score, score);
        total += 1;
        results.push((score, rel));
    }

    // PNGs present in truth but absent from flow: a camera that flow simply
    // failed to render is a real failure, not something to score leniently.
    for entry in WalkDir::new(truth_dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "png"))
    {
        let path = entry.path();
        let rel = path
            .strip_prefix(truth_dir)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        if seen.contains(&rel) {
            continue;
        }
        results.push((f64::INFINITY, rel));
        total += 1;
        worst_score = f64::INFINITY;
    }

    if total == 0 {
        return Err(format!(
            "no PNG: truth={:?}, flow={:?}",
            truth_dir, flow_png_dir
        ));
    }

    let failures: Vec<_> = results
        .iter()
        .filter(|(score, _)| *score > threshold)
        .collect();

    tracing::info!(
        "{}: {} total, {} failures, worst={:.6}, threshold={}",
        kind.name(),
        total,
        failures.len(),
        worst_score,
        threshold
    );

    if !failures.is_empty() {
        let mut sorted = failures.clone();
        sorted.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        tracing::info!("Worst 5 failures:");
        for (score, path) in sorted.iter().take(5) {
            tracing::info!("  {} | {:.6}", path, score);
        }
        return Err(format!(
            "{} comparison failed: {}/{} exceeded threshold {}",
            kind.name(),
            failures.len(),
            total,
            threshold
        ));
    } else {
        let mut sorted = results.clone();
        sorted.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        tracing::debug!("Worst 5 scores (all below threshold):");
        for (score, path) in sorted.iter().take(5) {
            tracing::debug!("  {} | {:.6}", path, score);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(threshold: f64) -> Raster3dConfig {
        Raster3dConfig { threshold }
    }

    fn write_canvas(dir: &std::path::Path, name: &str, w: usize, h: usize, fill: f32) {
        let mut c = Canvas::new(w, h);
        c.data.iter_mut().for_each(|v| *v = fill);
        c.write_png_f32(&dir.join(name)).unwrap();
    }

    #[test]
    fn flow_dir_missing() {
        let td = tempfile::TempDir::new().unwrap();
        let truth = td.path().join("truth");
        std::fs::create_dir_all(&truth).unwrap();
        let err = test_raster3d(
            Raster3dKind::Depth,
            &truth,
            &td.path().join("nope"),
            &config(0.0),
        )
        .unwrap_err();
        assert!(err.contains("flow_png_dir does not exist"), "{err}");
    }

    #[test]
    fn truth_dir_missing() {
        let td = tempfile::TempDir::new().unwrap();
        let flow = td.path().join("flow");
        std::fs::create_dir_all(&flow).unwrap();
        let err = test_raster3d(
            Raster3dKind::Depth,
            &td.path().join("nope"),
            &flow,
            &config(0.0),
        )
        .unwrap_err();
        assert!(err.contains("truth_dir does not exist"), "{err}");
    }

    #[test]
    fn no_pngs_returns_err() {
        let td = tempfile::TempDir::new().unwrap();
        let truth = td.path().join("truth");
        let flow = td.path().join("flow");
        std::fs::create_dir_all(&truth).unwrap();
        std::fs::create_dir_all(&flow).unwrap();
        std::fs::write(flow.join("not_a_png.txt"), b"data").unwrap();
        let err = test_raster3d(Raster3dKind::Depth, &truth, &flow, &config(0.0)).unwrap_err();
        assert!(err.contains("no PNG"), "{err}");
    }

    #[test]
    fn missing_truth_counterpart_returns_err() {
        let td = tempfile::TempDir::new().unwrap();
        let truth = td.path().join("truth");
        let flow = td.path().join("flow");
        std::fs::create_dir_all(&truth).unwrap();
        std::fs::create_dir_all(&flow).unwrap();
        write_canvas(&flow, "top_down.png", 8, 8, 0.0);
        let err = test_raster3d(Raster3dKind::Depth, &truth, &flow, &config(0.0)).unwrap_err();
        assert!(err.contains("truth PNG missing"), "{err}");
    }

    #[test]
    fn identical_canvases_pass() {
        let td = tempfile::TempDir::new().unwrap();
        let truth = td.path().join("truth");
        let flow = td.path().join("flow");
        std::fs::create_dir_all(&truth).unwrap();
        std::fs::create_dir_all(&flow).unwrap();
        write_canvas(&flow, "top_down.png", 8, 8, 5.0);
        write_canvas(&truth, "top_down.png", 8, 8, 5.0);
        test_raster3d(Raster3dKind::Depth, &truth, &flow, &config(0.0)).unwrap();
    }

    fn write_rgb(dir: &std::path::Path, name: &str, pixels: &[[u8; 3]], w: u32) {
        let h = pixels.len() as u32 / w;
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb(pixels[(y * w + x) as usize]));
        img.save(dir.join(name)).unwrap();
    }

    #[test]
    fn attribute_one_pixel_edge_shift_matches() {
        let td = tempfile::TempDir::new().unwrap();
        let (r, g) = ([255, 0, 0], [0, 255, 0]);
        // A boundary between r and g that moved one column.
        write_rgb(td.path(), "a.png", &[r, r, g, g, r, r, g, g], 4);
        write_rgb(td.path(), "b.png", &[r, g, g, g, r, g, g, g], 4);
        assert_eq!(
            attribute_mismatches(&td.path().join("a.png"), &td.path().join("b.png")).unwrap(),
            0
        );
    }

    #[test]
    fn attribute_wrong_value_mismatches() {
        let td = tempfile::TempDir::new().unwrap();
        let (r, g, b) = ([255, 0, 0], [0, 255, 0], [0, 0, 255]);
        write_rgb(td.path(), "a.png", &[r, r, r, r, r, r, r, r, r], 3);
        write_rgb(td.path(), "b.png", &[r, r, r, r, g, r, r, r, b], 3);
        assert_eq!(
            attribute_mismatches(&td.path().join("a.png"), &td.path().join("b.png")).unwrap(),
            2
        );
    }

    #[test]
    fn threshold_exceeded_returns_err() {
        let td = tempfile::TempDir::new().unwrap();
        let truth = td.path().join("truth");
        let flow = td.path().join("flow");
        std::fs::create_dir_all(&truth).unwrap();
        std::fs::create_dir_all(&flow).unwrap();
        write_canvas(&flow, "top_down.png", 8, 8, 5.0);
        write_canvas(&truth, "top_down.png", 8, 8, 500.0);
        let err = test_raster3d(Raster3dKind::Depth, &truth, &flow, &config(0.0)).unwrap_err();
        assert!(err.contains("raster3d comparison failed"), "{err}");
    }
}
