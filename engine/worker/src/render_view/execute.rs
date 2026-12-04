//! Running a render and recording what happened.
//!
//! The report is written for every terminal outcome, including the ones that
//! drew nothing and the faults. That is what lets "this row holds 2D geometry"
//! reach the user as an explanation, and a fault as a plain sentence, rather
//! than as a failed job. A fault also returns `Err`, so its full detail reaches
//! the log.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use std::time::Instant;

use futures::{StreamExt, TryStreamExt};
use reearth_flow_common::uri::{Protocol, Uri};
use reearth_flow_feature_view::{
    Destination, RenderedLayer, RenderedView, Selection, ViewOptions, load_selected,
    render_feature, render_tileset,
};
use reearth_flow_storage::resolve::StorageResolver;

use super::args::RenderViewArgs;
use super::report::{
    READ_FAILED, Report, ReportLayer, SAVE_FAILED, Shape, Status, classify, relativise,
};

/// A render that could not finish: what its report tells the user, and the full
/// error for the log.
struct Fault {
    shown: String,
    detail: String,
}

impl Fault {
    fn read(detail: String) -> Self {
        Fault {
            shown: READ_FAILED.to_string(),
            detail,
        }
    }

    fn save(detail: String) -> Self {
        Fault {
            shown: SAVE_FAILED.to_string(),
            detail,
        }
    }

    fn of(error: &reearth_flow_feature_view::Error, shown: Option<String>) -> Self {
        let detail = error.to_string();
        Fault {
            shown: shown.unwrap_or_else(|| detail.clone()),
            detail,
        }
    }
}

/// Render, then write the report. Returns `Err` for a fault the caller should
/// see as a failed job, after writing a failed report for it where it can.
pub fn execute(args: RenderViewArgs) -> Result<(), String> {
    let storage_resolver = Arc::new(StorageResolver::new());

    let input = Uri::from_str(&args.input).map_err(|e| format!("bad --input: {e}"))?;
    let output = Uri::from_str(&args.output).map_err(|e| format!("bad --output: {e}"))?;

    // One runtime drives every async storage call this run needs: staging a
    // remote input in, uploading a rendered output back out, and writing the
    // report. All three exist for the same reason `write_report`'s runtime
    // originally did: opendal's object-store backends (GCS included) declare
    // `BlockingReader = ()` / `BlockingWriter = ()`, so the synchronous
    // `get_sync` / `put_sync` calls `load_selected` and `Destination` use fail
    // immediately against `gs://`, before any network call. `main()` is plain
    // sync with no ambient tokio runtime, so the async calls need one built
    // and driven explicitly. See `probe_schema.rs`'s `run_probe` for the same
    // pattern with the same comment.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot create tokio runtime: {e}"))?;

    match render(&args, &input, &output, &storage_resolver, &runtime) {
        Ok(report) => write_report(&args, &storage_resolver, &runtime, report),
        Err(fault) => {
            let report = Report::failed(args.shape, args.row, args.filter.clone(), fault.shown);
            match write_report(&args, &storage_resolver, &runtime, report) {
                Ok(()) => Err(fault.detail),
                Err(e) => Err(format!("{}; {e}", fault.detail)),
            }
        }
    }
}

/// Load the selection and render it, returning the report to write.
fn render(
    args: &RenderViewArgs,
    input: &Uri,
    output: &Uri,
    storage_resolver: &Arc<StorageResolver>,
    runtime: &tokio::runtime::Runtime,
) -> Result<Report, Fault> {
    // RAII: dropping `stage` removes the temp directory on every exit path
    // below, including an early `?`/`return Err`, without needing a cleanup
    // call at each one.
    let stage = Staging::new()
        .map_err(|e| Fault::save(format!("cannot create a staging directory: {e}")))?;

    // Fast path: a local `file://` input needs no copy, since `load_selected`'s
    // `get_sync` works fine against the `fs` backend.
    let local_input = if input.protocol() == Protocol::File {
        input.clone()
    } else {
        stage_input(input, storage_resolver, runtime, &stage.input_dir).map_err(Fault::read)?
    };

    let options = view_options(args);
    let variables = Arc::new(serde_json::Map::new());
    let selection = match (args.shape, args.row, &args.filter) {
        (Shape::Gltf, Some(row), _) => Selection::Row(row),
        (Shape::Tiles, _, Some(expr)) => Selection::Filter {
            expr,
            variables: variables.clone(),
        },
        _ => Selection::All,
    };

    let loaded = match load_selected(&local_input, selection, storage_resolver) {
        Ok(loaded) => loaded,
        Err(error) => {
            let outcome = classify(&error);
            if outcome.fatal {
                return Err(Fault::of(&error, outcome.error));
            }
            // A filter the user wrote lands here, and is theirs to fix.
            //
            // `scanned` is 0 rather than a partial count. For `FilterCompile`
            // that is exact: compilation happens before the first line is read.
            // For `FilterEval` it undercounts, because the loader returns an
            // error rather than a `Loaded`, so the lines it examined before the
            // expression failed are not surfaced to us. Reporting 0 is honest
            // about what we know; carrying the real count would mean adding it
            // to `feature_view::Error::FilterEval`.
            return Ok(Report {
                status: outcome.status,
                shape: args.shape,
                row: args.row,
                filter: args.filter.clone(),
                selected_features: 0,
                rendered_features: 0,
                scanned: 0,
                layers: vec![],
                written: vec![],
                error: outcome.error,
            });
        }
    };

    let selected_features = loaded.selection.len();
    let scanned = loaded.scanned;

    // Nothing selected renders nothing. Say so rather than asking the renderer.
    if loaded.selection.is_empty() {
        return Ok(Report {
            status: Status::Empty,
            shape: args.shape,
            row: args.row,
            filter: args.filter.clone(),
            selected_features,
            rendered_features: 0,
            scanned,
            layers: vec![],
            written: vec![],
            error: Some("the selection kept no features".to_string()),
        });
    }

    // Fast path: a local `file://` output needs no staging, since
    // `Destination`'s `put_sync` works fine against the `fs` backend. A
    // remote output is rendered into a local temp directory instead, then
    // uploaded below, because `Destination` -> `SinkOutput::write` also goes
    // through `put_sync`.
    let stage_output = output.protocol() != Protocol::File;
    let render_root = if stage_output {
        file_uri(&stage.output_dir).map_err(Fault::save)?
    } else {
        output.clone()
    };
    let destination = Destination {
        root: &render_root,
        prefix: &args.name,
        storage_resolver,
    };
    let rendered: Result<RenderedView, _> = match args.shape {
        Shape::Gltf => render_feature(&loaded.selection[0], &options, &destination),
        Shape::Tiles => render_tileset(&loaded.selection, &options, &destination),
    };

    let report = match rendered {
        Ok(view) => {
            let view = if stage_output {
                upload_rendered(
                    &view,
                    &render_root,
                    output,
                    &args.name,
                    storage_resolver,
                    runtime,
                )
                .map_err(Fault::save)?
            } else {
                view
            };
            let root = output.as_str();
            Report {
                status: Status::Ready,
                shape: args.shape,
                row: args.row,
                filter: args.filter.clone(),
                selected_features,
                rendered_features: view.rendered_features,
                scanned,
                layers: view
                    .layers
                    .iter()
                    .map(|layer| ReportLayer {
                        format: layer.format.into(),
                        entry_point: relativise(root, layer.entry_point.as_str()),
                        selected_features: layer.selected_features,
                        rendered_features: layer.rendered_features,
                        size_limited: layer.size_limited,
                    })
                    .collect(),
                written: view
                    .written
                    .iter()
                    .map(|uri| relativise(root, uri.as_str()))
                    .collect(),
                error: None,
            }
        }
        Err(error) => {
            let outcome = classify(&error);
            if outcome.fatal {
                return Err(Fault::of(&error, outcome.error));
            }
            Report {
                status: outcome.status,
                shape: args.shape,
                row: args.row,
                filter: args.filter.clone(),
                selected_features,
                rendered_features: 0,
                scanned,
                layers: vec![],
                written: vec![],
                error: outcome.error,
            }
        }
    };

    Ok(report)
}

/// Everything the request does not carry keeps the library default, so a request
/// and an equivalent CLI run render identically. `compute_flat_normal`,
/// `atlas_size`, `atlas_extrusion` and `wrap_tolerance` are deliberately not in
/// the request: adding knobs the consumer never sets would be surface with no
/// caller.
fn view_options(args: &RenderViewArgs) -> ViewOptions {
    ViewOptions {
        draco: args.draco,
        texel_size: args.texel_size,
        texture_codec: args.texture_codec,
        target_tile_size: args.target_tile_size,
        min_zoom: args.min_zoom,
        max_zoom: args.max_zoom,
        extent: args.extent,
        max_tile_bytes: args.max_tile_bytes,
        tiles_url: args.tiles_url.clone(),
        ..ViewOptions::default()
    }
}

/// A scratch directory this run owns, holding a staged copy of the input (if
/// remote) and the local render output (if the real output is remote). Held
/// for the lifetime of `execute`; dropping it removes both subdirectories.
struct Staging {
    // Kept only to hold the RAII guard alive; never read directly.
    _dir: tempfile::TempDir,
    input_dir: PathBuf,
    output_dir: PathBuf,
}

impl Staging {
    fn new() -> std::io::Result<Self> {
        let dir = tempfile::tempdir()?;
        let input_dir = dir.path().join("in");
        let output_dir = dir.path().join("out");
        std::fs::create_dir_all(&input_dir)?;
        std::fs::create_dir_all(&output_dir)?;
        Ok(Self {
            _dir: dir,
            input_dir,
            output_dir,
        })
    }
}

/// A `file://` URI addressing `path`.
fn file_uri(path: &Path) -> Result<Uri, String> {
    Uri::from_str(&format!("file://{}", path.display()))
        .map_err(|e| format!("cannot address local path {}: {e}", path.display()))
}

/// Copy `input` into `dir`, driving the storage resolver's ASYNC `get` from
/// `runtime`, and return the local `file://` URI `load_selected` should read
/// instead. Only called for a non-`file://` input: opendal's GCS backend
/// declares `BlockingReader = ()`, so `load_selected`'s own `get_sync` fails
/// with `Unsupported (persistent) at blocking_stat` before any network call.
fn stage_input(
    input: &Uri,
    storage_resolver: &StorageResolver,
    runtime: &tokio::runtime::Runtime,
    dir: &Path,
) -> Result<Uri, String> {
    let storage = storage_resolver
        .resolve(input)
        .map_err(|e| format!("cannot resolve --input: {e}"))?;
    let bytes = runtime
        .block_on(async { storage.get(input.path().as_path()).await?.bytes().await })
        .map_err(|e| format!("cannot read {}: {e}", input.as_str()))?;

    let file_name = input
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("--input {} has no file name", input.as_str()))?;
    let local_path = dir.join(file_name);
    std::fs::write(&local_path, &bytes)
        .map_err(|e| format!("cannot stage --input to {}: {e}", local_path.display()))?;

    file_uri(&local_path)
}

/// Upload every file a render wrote from the local staging root to the real
/// output root, driving the storage resolver's ASYNC `put` from `runtime`, and
/// return a [`RenderedView`] whose entry points and `written` name the
/// uploaded (real) locations rather than the local ones. Only called when the
/// real output is not `file://`: `Destination` writes through
/// `SinkOutput::write`, which is opendal's synchronous `put_sync` and fails
/// against GCS the same way `load_selected`'s read does (`BlockingWriter =
/// ()`).
///
/// Up to [`UPLOAD_CONCURRENCY`] files upload at once, each read from disk only
/// when its upload starts. The first upload that fails stops the rest: none
/// start after it, those in flight are cancelled, and files already uploaded
/// stay where they are.
fn upload_rendered(
    view: &RenderedView,
    local_root: &Uri,
    real_root: &Uri,
    name: &str,
    storage_resolver: &StorageResolver,
    runtime: &tokio::runtime::Runtime,
) -> Result<RenderedView, String> {
    let uploads = view
        .written
        .iter()
        .map(|staged| {
            // The relative path is identical under either root: both are the
            // same `Destination { root, prefix }` shape, just staged vs. real.
            let relative = relativise(local_root.as_str(), staged.as_str());
            let target = real_root
                .join(&relative)
                .map_err(|e| format!("cannot address upload target for {relative}: {e}"))?;
            Ok(Upload {
                staged,
                relative,
                target,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let storage = storage_resolver
        .resolve(real_root)
        .map_err(|e| format!("cannot resolve upload target {}: {e}", real_root.as_str()))?;
    let storage = &storage;

    let started = Instant::now();
    let total_bytes = runtime.block_on(upload_all(
        &uploads,
        UPLOAD_CONCURRENCY,
        move |upload| async move {
            let data = tokio::fs::read(upload.staged.path().as_path())
                .await
                .map_err(|e| {
                    format!(
                        "cannot read staged render output {}: {e}",
                        upload.staged.as_str()
                    )
                })?;
            let size = data.len() as u64;
            storage
                .put(upload.target.path().as_path(), bytes::Bytes::from(data))
                .await
                .map_err(|e| {
                    format!(
                        "cannot upload {} to {}: {e}",
                        upload.relative,
                        upload.target.as_str()
                    )
                })?;
            Ok(size)
        },
    ))?;
    tracing::info!(
        view = name,
        output = real_root.as_str(),
        files = uploads.len(),
        bytes = total_bytes,
        ms = started.elapsed().as_millis() as u64,
        "render-view upload finished"
    );

    let uploaded: HashMap<&str, &Uri> = uploads
        .iter()
        .map(|upload| (upload.staged.as_str(), &upload.target))
        .collect();
    let layers = view
        .layers
        .iter()
        .map(|layer| {
            let entry_point = uploaded
                .get(layer.entry_point.as_str())
                .map(|target| (*target).clone())
                .ok_or_else(|| {
                    "the render's entry point was not among its written files".to_string()
                })?;
            Ok(RenderedLayer {
                format: layer.format,
                entry_point,
                selected_features: layer.selected_features,
                rendered_features: layer.rendered_features,
                size_limited: layer.size_limited,
            })
        })
        .collect::<Result<_, String>>()?;
    // Listed in the order the render wrote them, not the order uploads finished.
    let written = uploads.into_iter().map(|upload| upload.target).collect();
    Ok(RenderedView {
        rendered_features: view.rendered_features,
        layers,
        written,
    })
}

/// How many staged files upload at once. A view's tiles are small, so each
/// upload is mostly waiting on one round trip to storage.
const UPLOAD_CONCURRENCY: usize = 16;

/// One staged file and where it is uploaded to.
struct Upload<'a> {
    staged: &'a Uri,
    relative: String,
    target: Uri,
}

/// Run `put` on every item, at most `limit` at once, and return the sum of
/// what they return. The first error is returned at once: no further `put`
/// starts, and those in flight are dropped.
async fn upload_all<T, F, Fut>(
    items: impl IntoIterator<Item = T>,
    limit: usize,
    put: F,
) -> Result<u64, String>
where
    F: FnMut(T) -> Fut,
    Fut: Future<Output = Result<u64, String>>,
{
    futures::stream::iter(items)
        .map(put)
        .buffer_unordered(limit)
        .try_fold(0, |total, size| async move { Ok(total + size) })
        .await
}

/// Write the report. A failure here is fatal: the report is the only structured
/// channel back to the caller, so if it cannot be written there is nothing left
/// to say. Uses the same storage call `probe_schema.rs` uses (see its
/// `run_probe`): the write goes through the async `put`, because object-store
/// backends like GCS do not implement OpenDAL's blocking layer, and `put_sync`
/// fails there with `Unsupported (persistent) at blocking_write`.
fn write_report(
    args: &RenderViewArgs,
    storage_resolver: &StorageResolver,
    runtime: &tokio::runtime::Runtime,
    report: Report,
) -> Result<(), String> {
    let uri = Uri::from_str(&args.report_url).map_err(|e| format!("bad --report-url: {e}"))?;
    let body = serde_json::to_vec(&report.to_json())
        .map_err(|e| format!("cannot serialise the report: {e}"))?;
    let storage = storage_resolver
        .resolve(&uri)
        .map_err(|e| format!("cannot resolve --report-url: {e}"))?;
    runtime
        .block_on(storage.put(uri.path().as_path(), bytes::Bytes::from(body)))
        .map_err(|e| format!("cannot write the report to {}: {e}", args.report_url))?;
    tracing::info!("Wrote render-view report to {}", args.report_url);
    Ok(())
}

#[cfg(all(test, feature = "new-geometry"))]
mod tests {
    use super::*;
    use reearth_flow_feature_view::Format;
    use std::io::Write;

    /// One 2D point feature, as the intermediate-data writer emits it.
    ///
    /// `Feature`, `Geometry`, `CoordinateFrame` and `Point2D` all derive plain
    /// `serde` with no `#[serde(tag = ...)]`, so an enum serialises externally
    /// tagged: `Geometry::Euclidean2D(...)` is `{"Euclidean2D": ...}`, and
    /// `CoordinateFrame::Crs(4326)` is `{"Crs": 4326}`. See
    /// `engine/schema/feature-intermediate.schema.json` for the full shape.
    fn write_fixture(dir: &std::path::Path) -> String {
        let path = dir.join("in.jsonl");
        let mut file = std::fs::File::create(&path).expect("create fixture");
        writeln!(
            file,
            r#"{{"id":"00000000-0000-0000-0000-000000000001","attributes":{{}},"geometry":{{"Euclidean2D":{{"Point":{{"frame":{{"Crs":4326}},"position":[35.0,139.0]}}}}}}}}"#
        )
        .expect("write fixture");
        format!("file://{}", path.display())
    }

    fn args_for(dir: &std::path::Path, input: &str, shape: Shape) -> RenderViewArgs {
        RenderViewArgs {
            input: input.to_string(),
            output: format!("file://{}", dir.join("out").display()),
            report_url: format!("file://{}", dir.join("report.json").display()),
            name: "view".to_string(),
            shape,
            row: if matches!(shape, Shape::Gltf) {
                Some(0)
            } else {
                None
            },
            filter: None,
            draco: true,
            texel_size: 0.0,
            texture_codec: reearth_flow_feature_view::TextureCodec::Jpeg,
            target_tile_size: 1_048_576,
            min_zoom: 0,
            max_zoom: 2,
            extent: 4096,
            max_tile_bytes: 500_000,
            tiles_url: None,
        }
    }

    fn read_report(dir: &std::path::Path) -> serde_json::Value {
        let raw = std::fs::read_to_string(dir.join("report.json")).expect("report written");
        serde_json::from_str(&raw).expect("report is json")
    }

    #[test]
    fn a_tiles_render_writes_a_ready_report_with_relative_paths() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = write_fixture(dir.path());
        execute(args_for(dir.path(), &input, Shape::Tiles)).expect("a 2D point renders");

        let report = read_report(dir.path());
        assert_eq!(report["version"], 1);
        assert_eq!(report["status"], "ready");
        assert_eq!(report["shape"], "tiles");
        assert_eq!(report["format"], "vector_tiles");
        assert_eq!(
            report["layers"].as_array().map(Vec::len),
            Some(1),
            "a 2D view has one layer"
        );
        assert_eq!(report["selectedFeatures"], 1);
        assert_eq!(report["renderedFeatures"], 1);
        assert_eq!(report["sizeLimitedFeatures"], 0);
        assert_eq!(report["sizeLimitedTiles"], 0);
        assert_eq!(report["scanned"], 1);

        let entry = report["entryPoint"].as_str().expect("an entry point");
        assert!(
            !entry.starts_with("file://") && !entry.starts_with('/'),
            "paths must be relative to the view directory, got {entry}",
        );
        for written in report["written"].as_array().expect("written") {
            let path = written.as_str().unwrap();
            assert!(
                !path.starts_with("file://"),
                "written path {path} is absolute"
            );
        }
    }

    /// A feature with a 2D point and line and a 3D polygon, so a view of it
    /// takes both formats.
    fn write_two_part_fixture(dir: &std::path::Path) -> String {
        let path = dir.join("in.jsonl");
        std::fs::write(
            &path,
            concat!(
                r#"{"id":"00000000-0000-0000-0000-000000000001","attributes":{},"geometry":"#,
                r#"{"GeometryCollection":{"members":["#,
                r#"{"Euclidean2D":{"Point":{"frame":{"Crs":4326},"position":[27.0889,142.1916]}}},"#,
                r#"{"Euclidean2D":{"LineString":{"frame":{"Crs":4326},"#,
                r#""coords":[[27.0889,142.1916],[27.0889,142.1924]],"z":null}}},"#,
                r#"{"Euclidean3D":{"Polygon":{"frame":{"Crs":4979},"exterior":["#,
                r#"[27.0887,142.1918,40.0],[27.0887,142.1922,40.0],[27.0891,142.1922,40.0],"#,
                r#"[27.0891,142.1918,40.0],[27.0887,142.1918,40.0]]}}}]}}}"#,
                "\n"
            ),
        )
        .expect("write fixture");
        format!("file://{}", path.display())
    }

    /// A view of 2D and 3D geometry reports both of its entry points, 3D Tiles
    /// first, and both are written where the report says.
    #[test]
    fn a_tiles_render_of_2d_and_3d_reports_both_layers() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = write_two_part_fixture(dir.path());
        execute(args_for(dir.path(), &input, Shape::Tiles)).expect("the feature renders");

        let report = read_report(dir.path());
        assert_eq!(report["status"], "ready");
        assert_eq!(report["format"], "cesium_3d_tiles");
        assert_eq!(report["entryPoint"], "view/tileset.json");
        assert_eq!(report["selectedFeatures"], 1);
        assert_eq!(report["renderedFeatures"], 1, "one feature in two layers");

        let layers = report["layers"].as_array().expect("layers");
        let formats: Vec<&str> = layers
            .iter()
            .map(|l| l["format"].as_str().unwrap())
            .collect();
        assert_eq!(formats, ["cesium_3d_tiles", "vector_tiles"]);
        for layer in layers {
            assert_eq!(layer["renderedFeatures"], 1);
            let entry = layer["entryPoint"].as_str().expect("an entry point");
            assert!(
                dir.path().join("out").join(entry).exists(),
                "{entry} is written"
            );
        }
        assert_eq!(layers[1]["entryPoint"], "view/tilejson.json");
    }

    /// Uploading a staged view moves every layer's entry point to where its
    /// file was uploaded, not just the first layer's.
    #[test]
    fn an_upload_moves_every_layers_entry_point() {
        let dir = tempfile::tempdir().expect("tempdir");
        let staged = dir.path().join("staged");
        let real = dir.path().join("real");
        let stage = |relative: &str| {
            let path = staged.join(relative);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("mkdir");
            std::fs::write(&path, relative).expect("stage a file");
            file_uri(&path).expect("a file uri")
        };
        let tileset = stage("view/tileset.json");
        let content = stage("view/content/0/0/0.glb");
        let tilejson = stage("view/tilejson.json");
        let tile = stage("view/6/56/27.mvt");
        let layer = |format, entry_point: &Uri| RenderedLayer {
            format,
            entry_point: entry_point.clone(),
            selected_features: 1,
            rendered_features: 1,
            size_limited: None,
        };
        let view = RenderedView {
            rendered_features: 2,
            layers: vec![
                layer(Format::Tiles3d, &tileset),
                layer(Format::VectorTiles, &tilejson),
            ],
            written: vec![content, tileset, tile, tilejson],
        };
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");

        let uploaded = upload_rendered(
            &view,
            &file_uri(&staged).expect("a file uri"),
            &file_uri(&real).expect("a file uri"),
            "view",
            &StorageResolver::new(),
            &runtime,
        )
        .expect("the view uploads");

        let entry_points: Vec<String> = uploaded
            .layers
            .iter()
            .map(|layer| layer.entry_point.as_str().to_string())
            .collect();
        let expected: Vec<String> = ["view/tileset.json", "view/tilejson.json"]
            .iter()
            .map(|relative| {
                file_uri(&real.join(relative))
                    .expect("a file uri")
                    .as_str()
                    .to_string()
            })
            .collect();
        assert_eq!(entry_points, expected);
        for layer in &uploaded.layers {
            assert!(
                layer.entry_point.path().as_path().exists(),
                "{} was uploaded",
                layer.entry_point.as_str()
            );
        }
    }

    /// Many files, more than upload at once, all arrive with their contents,
    /// and the view lists them in the order the render wrote them.
    #[test]
    fn a_large_upload_keeps_every_file_and_its_order() {
        let dir = tempfile::tempdir().expect("tempdir");
        let staged = dir.path().join("staged");
        let real = dir.path().join("real");
        let mut relatives = Vec::new();
        for z in 0..4 {
            for x in 0..10 {
                for y in 0..5 {
                    relatives.push(format!("view/{z}/{x}/{y}.mvt"));
                }
            }
        }
        relatives.push("view/tilejson.json".to_string());
        let written: Vec<Uri> = relatives
            .iter()
            .map(|relative| {
                let path = staged.join(relative);
                std::fs::create_dir_all(path.parent().expect("a parent")).expect("mkdir");
                std::fs::write(&path, relative).expect("stage a file");
                file_uri(&path).expect("a file uri")
            })
            .collect();
        let view = RenderedView {
            rendered_features: 1,
            layers: vec![RenderedLayer {
                format: Format::VectorTiles,
                entry_point: written.last().expect("a tilejson").clone(),
                selected_features: 1,
                rendered_features: 1,
                size_limited: None,
            }],
            written,
        };
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");

        let uploaded = upload_rendered(
            &view,
            &file_uri(&staged).expect("a file uri"),
            &file_uri(&real).expect("a file uri"),
            "view",
            &StorageResolver::new(),
            &runtime,
        )
        .expect("the view uploads");

        let expected: Vec<String> = relatives
            .iter()
            .map(|relative| {
                file_uri(&real.join(relative))
                    .expect("a file uri")
                    .as_str()
                    .to_string()
            })
            .collect();
        let listed: Vec<String> = uploaded
            .written
            .iter()
            .map(|uri| uri.as_str().to_string())
            .collect();
        assert_eq!(listed, expected);
        for relative in &relatives {
            let content = std::fs::read_to_string(real.join(relative)).expect("uploaded");
            assert_eq!(&content, relative);
        }
        assert_eq!(
            uploaded.layers[0].entry_point.as_str(),
            expected.last().expect("a tilejson")
        );
    }

    /// A failed upload is returned, and no upload starts after it.
    #[tokio::test]
    async fn a_failed_upload_starts_no_more() {
        let started = std::sync::atomic::AtomicUsize::new(0);
        let started = &started;
        let result = upload_all(0..50, 4, move |i| {
            started.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            async move {
                if i == 0 {
                    return Err(format!("cannot upload {i}"));
                }
                tokio::task::yield_now().await;
                Ok(1)
            }
        })
        .await;

        assert_eq!(result, Err("cannot upload 0".to_string()));
        let started = started.load(std::sync::atomic::Ordering::SeqCst);
        assert!(started <= 4, "{started} uploads started");
    }

    /// Uploads overlap, but never more of them than the limit.
    #[tokio::test]
    async fn uploads_overlap_up_to_the_limit() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let in_flight = AtomicUsize::new(0);
        let most = AtomicUsize::new(0);
        let (in_flight, most) = (&in_flight, &most);
        let total = upload_all(0..20, 4, move |_| async move {
            let now = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(now, Ordering::SeqCst);
            for _ in 0..3 {
                tokio::task::yield_now().await;
            }
            in_flight.fetch_sub(1, Ordering::SeqCst);
            Ok(2)
        })
        .await;

        assert_eq!(total, Ok(40), "every upload ran");
        let most = most.load(Ordering::SeqCst);
        assert!(
            most > 1 && most <= 4,
            "{most} uploads were in flight at once"
        );
    }

    /// The request's tile URL reaches the tilejson the render writes, so a
    /// viewer can load the tiles from wherever the API serves them.
    #[test]
    fn a_tiles_render_names_its_tiles_by_the_requested_url() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = write_fixture(dir.path());
        let url = "https://example.com/views/view/{z}/{x}/{y}.mvt";
        let mut args = args_for(dir.path(), &input, Shape::Tiles);
        args.tiles_url = Some(url.to_string());
        execute(args).expect("a 2D point renders");

        let report = read_report(dir.path());
        let entry = report["entryPoint"].as_str().expect("an entry point");
        let tilejson: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.path().join("out").join(entry)).expect("tilejson is written"),
        )
        .expect("tilejson parses");
        assert_eq!(tilejson["tiles"], serde_json::json!([url]));
    }

    /// A feature the size cap left out of every tile still renders, and the
    /// report says why it was not drawn.
    #[test]
    fn a_tiles_render_reports_what_the_size_cap_left_out() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = write_fixture(dir.path());
        let mut args = args_for(dir.path(), &input, Shape::Tiles);
        args.max_tile_bytes = 0;
        execute(args).expect("a 2D point renders");

        let report = read_report(dir.path());
        assert_eq!(report["status"], "ready");
        assert_eq!(report["renderedFeatures"], 0);
        assert_eq!(report["sizeLimitedFeatures"], 1);
        assert!(report["sizeLimitedTiles"].as_u64() > Some(0));
    }

    #[test]
    fn a_gltf_view_of_a_two_dimensional_row_is_reported_not_failed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = write_fixture(dir.path());
        // Exits Ok: the reason belongs in the report, not in the exit code.
        execute(args_for(dir.path(), &input, Shape::Gltf)).expect("not a fatal error");

        let report = read_report(dir.path());
        assert_eq!(report["status"], "unsupported_geometry");
        assert!(report["error"].as_str().is_some());
        assert!(report.get("entryPoint").is_none());
    }

    #[test]
    fn a_filter_matching_nothing_is_empty_and_not_fatal() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = write_fixture(dir.path());
        let mut args = args_for(dir.path(), &input, Shape::Tiles);
        args.filter = Some("false".to_string());
        execute(args).expect("not a fatal error");

        let report = read_report(dir.path());
        assert_eq!(report["status"], "empty");
        assert_eq!(report["selectedFeatures"], 0);
        assert_eq!(report["renderedFeatures"], 0);
    }

    #[test]
    fn a_missing_input_is_fatal() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = format!("file://{}", dir.path().join("nope.jsonl").display());
        let result = execute(args_for(dir.path(), &missing, Shape::Tiles));
        let detail = result.expect_err("a storage fault must exit non-zero");

        // The user is told what failed, and the path is left to the log.
        let report = read_report(dir.path());
        assert_eq!(report["status"], "failed");
        assert_eq!(report["error"], READ_FAILED);
        assert!(detail.contains("nope.jsonl"), "{detail}");
    }

    /// Render `fixture` as `shape` into an output root that is a file, so no
    /// tile can be written, and return the error and the report.
    fn render_unwritable(
        fixture: fn(&std::path::Path) -> String,
        shape: Shape,
    ) -> (String, serde_json::Value) {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = fixture(dir.path());
        std::fs::write(dir.path().join("out"), b"").expect("block the output root");
        let detail =
            execute(args_for(dir.path(), &input, shape)).expect_err("a fault must exit non-zero");
        (detail, read_report(dir.path()))
    }

    #[test]
    fn a_vector_tile_that_cannot_be_written_is_a_save_failure() {
        let (detail, report) = render_unwritable(write_fixture, Shape::Tiles);

        // The writer wraps the failed write in its own error; the user is told
        // what failed, not which writer was running.
        assert_eq!(report["status"], "failed");
        assert_eq!(report["selectedFeatures"], 0);
        assert_eq!(report["error"], SAVE_FAILED);
        assert!(detail.contains(".mvt"), "{detail}");
    }

    #[test]
    fn a_3d_tile_that_cannot_be_written_is_a_save_failure() {
        let (detail, report) = render_unwritable(write_two_part_fixture, Shape::Tiles);

        assert_eq!(report["error"], SAVE_FAILED);
        assert!(detail.contains(".glb"), "{detail}");
    }

    #[test]
    fn a_glb_that_cannot_be_written_is_a_save_failure() {
        let (_, report) = render_unwritable(write_two_part_fixture, Shape::Gltf);

        assert_eq!(report["error"], SAVE_FAILED);
    }

    /// I3: `"false"` compiles fine and exercises the empty-selection short
    /// circuit, not the filter-*failure* path. A genuinely malformed
    /// expression is needed to reach `Error::FilterCompile` end to end.
    #[test]
    fn a_malformed_filter_expression_is_reported_failed_not_fatal() {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = write_fixture(dir.path());
        let mut args = args_for(dir.path(), &input, Shape::Tiles);
        args.filter = Some("(".to_string());
        execute(args).expect("a bad filter is reported, not fatal");

        let report = read_report(dir.path());
        assert_eq!(report["status"], "failed");
        assert_eq!(report["selectedFeatures"], 0);
        assert_eq!(report["renderedFeatures"], 0);
        let error = report["error"].as_str().expect("an error message");
        assert!(
            error.contains('('),
            "the report should name the failing expression, got {error:?}"
        );
    }

    /// C1 regression coverage: every `gs://` render used to die at the first
    /// `load_selected` read, before any report was written, because opendal's
    /// GCS backend has no blocking reader/writer. This proves the staged
    /// read/render/upload path works against a real (emulated) GCS backend.
    ///
    /// Skipped (not `#[ignore]`, so it never silently bit-rots CI's radar) when
    /// `STORAGE_EMULATOR_HOST` is unset, which is the case for every CI run:
    /// CI does not run `docker compose`. Run locally with:
    ///
    /// ```sh
    /// docker network create reearth-flow-net   # once
    /// docker compose -f engine/compose.yml up -d gcs
    /// STORAGE_EMULATOR_HOST=http://localhost:4443 cargo test -p reearth-flow-worker \
    ///     a_gs_render_survives_the_synchronous_io_gap -- --nocapture
    /// ```
    #[test]
    fn a_gs_render_survives_the_synchronous_io_gap() {
        let Ok(emulator) = std::env::var("STORAGE_EMULATOR_HOST") else {
            eprintln!(
                "skipping a_gs_render_survives_the_synchronous_io_gap: \
                 STORAGE_EMULATOR_HOST is not set (needs `docker compose -f \
                 engine/compose.yml up -d gcs`)"
            );
            return;
        };
        eprintln!("using STORAGE_EMULATOR_HOST={emulator}");

        let bucket = "reearth-flow-oss-bucket";
        // Unique per run so repeated local runs never collide with what a
        // previous run left in the emulator's persisted volume.
        let test_id = uuid::Uuid::new_v4();
        let prefix = format!("render-view-c1-test/{test_id}");

        let storage_resolver = StorageResolver::new();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");

        // Seed the input the render will read, straight into the emulator.
        let input_uri = Uri::for_test(&format!("gs://{bucket}/{prefix}/in.jsonl"));
        let fixture = concat!(
            r#"{"id":"00000000-0000-0000-0000-000000000001","attributes":{},"geometry":"#,
            r#"{"Euclidean2D":{"Point":{"frame":{"Crs":4326},"position":[35.0,139.0]}}}}"#,
            "\n"
        );
        let storage = storage_resolver
            .resolve(&input_uri)
            .expect("resolve gs:// input");
        runtime
            .block_on(storage.put(
                input_uri.path().as_path(),
                bytes::Bytes::from_static(fixture.as_bytes()),
            ))
            .expect("seed the gs:// input fixture");

        let output_uri = format!("gs://{bucket}/{prefix}/out");
        let report_uri_str = format!("gs://{bucket}/{prefix}/report.json");

        let args = RenderViewArgs {
            input: input_uri.as_str().to_string(),
            output: output_uri,
            report_url: report_uri_str.clone(),
            name: "view".to_string(),
            shape: Shape::Tiles,
            row: None,
            filter: None,
            draco: true,
            texel_size: 0.0,
            texture_codec: reearth_flow_feature_view::TextureCodec::Jpeg,
            target_tile_size: 1_048_576,
            min_zoom: 0,
            max_zoom: 2,
            extent: 4096,
            max_tile_bytes: 500_000,
            tiles_url: None,
        };

        // Before the C1 fix this died inside `load_selected`'s `get_sync`
        // with `Unsupported (persistent) at blocking_stat`, before any report
        // was written at all.
        execute(args).expect("a gs:// render must not die on the synchronous I/O gap");

        let report_uri = Uri::for_test(&report_uri_str);
        let report_storage = storage_resolver
            .resolve(&report_uri)
            .expect("resolve gs:// report");
        let report_bytes = runtime
            .block_on(async {
                report_storage
                    .get(report_uri.path().as_path())
                    .await?
                    .bytes()
                    .await
            })
            .expect("the report was written to gs://");
        let report: serde_json::Value =
            serde_json::from_slice(&report_bytes).expect("report is json");

        assert_eq!(report["status"], "ready", "report was: {report}");
        assert_eq!(report["shape"], "tiles");
        assert_eq!(
            report["sizeLimitedFeatures"], 0,
            "the counts survive the upload"
        );
        let entry = report["entryPoint"].as_str().expect("an entry point");
        assert!(
            !entry.starts_with("gs://") && !entry.starts_with('/'),
            "entryPoint must be relative to the view directory, got {entry}",
        );
        for written in report["written"].as_array().expect("written") {
            let path = written.as_str().unwrap();
            assert!(
                !path.starts_with("gs://"),
                "written path {path} is absolute"
            );
        }

        // The uploaded entry point must actually exist at the real location
        // the relative path implies, not just be named in the report.
        let real_root = Uri::for_test(&format!("gs://{bucket}/{prefix}/out"));
        let entry_uri = real_root.join(entry).expect("join entry point");
        let entry_storage = storage_resolver
            .resolve(&entry_uri)
            .expect("resolve uploaded entry point");
        runtime
            .block_on(async {
                entry_storage
                    .get(entry_uri.path().as_path())
                    .await?
                    .bytes()
                    .await
            })
            .expect("the entry point was actually uploaded to gs://");
    }
}
