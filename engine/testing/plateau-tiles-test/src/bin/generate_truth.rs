use plateau_tiles_test::conv::cesium as conv_cesium;
use plateau_tiles_test::conv::cesium_statistics;
use plateau_tiles_test::conv::mvt;
use plateau_tiles_test::conv::mvt_png;
use plateau_tiles_test::conv::raster3d;
use plateau_tiles_test::file::{decompress_glbs, extract_zip_to_tmp, zip_dir};
use plateau_tiles_test::profile_config::{Convs, Raster3dKind};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
struct Profile {
    #[serde(default)]
    convs: Convs,
}

fn run(profile_path: &Path) -> Result<(), String> {
    let content =
        fs::read_to_string(profile_path).map_err(|e| format!("Failed to read profile: {}", e))?;
    let profile: Profile =
        toml::from_str(&content).map_err(|e| format!("Failed to parse profile: {}", e))?;

    let testcase_dir = profile_path.parent().unwrap();
    let truth_dir = testcase_dir.join("truth");

    for (id, entry) in &profile.convs.json {
        if !entry.generate_truth {
            continue;
        }
        // `flow_path` is `<output name>/<file>`; the truth dir holds `<output name>.zip`.
        let (stem, file) = entry
            .flow_path
            .split_once('/')
            .ok_or_else(|| format!("convs.json.{id}: flow_path must be '<name>/<file>'"))?;
        let zip_path = truth_dir.join(stem).with_extension("zip");
        let tmp_dir = extract_zip_to_tmp(&zip_path)?;
        let output_path = truth_dir.join(&entry.output_path);
        let result = plateau_tiles_test::conv::json::write_json(
            &tmp_dir.join(file),
            &output_path,
            entry.json_path.as_deref(),
            &entry.casts,
        );
        fs::remove_dir_all(&tmp_dir).ok();
        result?;
        println!("wrote json/{} -> {}", id, output_path.display());
    }

    for (id, entry) in &profile.convs.mvt_attributes {
        if !entry.generate_truth {
            continue;
        }
        let stem = Path::new(&entry.path)
            .file_name()
            .expect("convs.mvt_attributes path must have a file name");
        let zip_path = truth_dir.join(stem).with_extension("zip");
        let tmp_dir = extract_zip_to_tmp(&zip_path)?;
        let output_path = truth_dir.join(&entry.truth_path);
        let result = mvt::write_mvt_json(&tmp_dir, &output_path, entry.casts.as_ref());
        fs::remove_dir_all(&tmp_dir).ok();
        result?;
        println!("wrote mvt_attributes/{} -> {}", id, output_path.display());
    }

    for (id, entry) in &profile.convs.mvt_png {
        if !entry.generate_truth {
            continue;
        }
        let stem = Path::new(&entry.path)
            .file_name()
            .expect("convs.mvt_png path must have a file name");
        let mvt_zip_path = truth_dir.join(stem).with_extension("zip");
        let tmp_mvt_dir = extract_zip_to_tmp(&mvt_zip_path)?;

        let tmp_png_dir =
            std::env::temp_dir().join(format!("generate-truth-png-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_png_dir);
        fs::create_dir_all(&tmp_png_dir)
            .map_err(|e| format!("Failed to create tmp png dir: {}", e))?;

        let (w, h) = entry.size.dimensions();
        let result = mvt_png::write_png_truth(
            &tmp_mvt_dir,
            &tmp_png_dir,
            entry.tiles.as_deref(),
            w,
            h,
            entry.stroke,
            entry.mode,
        );
        fs::remove_dir_all(&tmp_mvt_dir).ok();

        if let Err(e) = result {
            fs::remove_dir_all(&tmp_png_dir).ok();
            return Err(e);
        }

        let truth_zip_path = truth_dir.join(&entry.truth_path).with_extension("zip");
        let zip_result = zip_dir(&tmp_png_dir, &truth_zip_path);
        fs::remove_dir_all(&tmp_png_dir).ok();
        zip_result?;

        println!("wrote mvt_png/{} -> {}", id, truth_zip_path.display());
    }

    for (id, entry) in &profile.convs.cesium_attributes {
        if !entry.generate_truth {
            continue;
        }
        let stem = Path::new(&entry.path)
            .file_name()
            .expect("convs.cesium_attributes path must have a file name");
        let zip_path = truth_dir.join(stem).with_extension("zip");
        let tmp_dir = extract_zip_to_tmp(&zip_path)?;
        decompress_glbs(&tmp_dir);
        let output_path = truth_dir.join(&entry.truth_path);
        let result = conv_cesium::write_cesium_json(&tmp_dir, &output_path, entry.casts.as_ref());
        fs::remove_dir_all(&tmp_dir).ok();
        result?;
        println!(
            "wrote cesium_attributes/{} -> {}",
            id,
            output_path.display()
        );
    }

    for kind in Raster3dKind::ALL {
        let name = kind.name();
        for (id, entry) in kind.entries(&profile.convs) {
            if !entry.generate_truth {
                continue;
            }
            let stem = Path::new(&entry.path)
                .file_name()
                .unwrap_or_else(|| panic!("convs.{name} path must have a file name"));
            let zip_path = truth_dir.join(stem).with_extension("zip");
            let tmp_dir = extract_zip_to_tmp(&zip_path)?;
            decompress_glbs(&tmp_dir);

            let png_dir = truth_dir.join(&entry.truth_path);
            let _ = fs::remove_dir_all(&png_dir);
            fs::create_dir_all(&png_dir)
                .map_err(|e| format!("Failed to create {:?}: {}", png_dir, e))?;

            let (w, h) = entry.size.dimensions();
            let result =
                raster3d::render_cameras_to_pngs(kind, &tmp_dir, &png_dir, &entry.cameras, w, h);
            fs::remove_dir_all(&tmp_dir).ok();
            result?;

            println!("wrote {}/{} -> {}", name, id, png_dir.display());
        }
    }

    for (id, entry) in &profile.convs.cesium_statistics {
        if !entry.generate_truth {
            continue;
        }
        let stem = Path::new(&entry.path)
            .file_name()
            .expect("convs.cesium_statistics path must have a file name");
        let zip_path = truth_dir.join(stem).with_extension("zip");
        let tmp_dir = extract_zip_to_tmp(&zip_path)?;
        let output_path = truth_dir.join(&entry.truth_path);
        let result = cesium_statistics::write_cesium_statistics(&tmp_dir, &output_path);
        fs::remove_dir_all(&tmp_dir).ok();
        result?;
        println!(
            "wrote cesium_statistics/{} -> {}",
            id,
            output_path.display()
        );
    }

    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        eprintln!("usage: generate-truth <profile.toml>");
        std::process::exit(1);
    }

    let profile_path = PathBuf::from(&args[1]);

    if let Err(e) = run(&profile_path) {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}
