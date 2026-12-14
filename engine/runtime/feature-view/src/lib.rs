//! Renders a viewable form of the features a run leaves on an edge.
//!
//! The input is one JSONL file. The output is either a glb holding one picked
//! feature, or tilesets for streaming a whole edge: 3D Tiles for its 3D
//! geometry and vector tiles for its 2D geometry, so an edge holding both gets
//! both. Rendered features carry no attributes, only [`ROW_INDEX_PROPERTY`], so
//! a click in a viewer resolves to a row in the table the file came from.

// The whole crate is new-geometry only; see Cargo.toml.
#![cfg(feature = "new-geometry")]

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader};
use std::sync::{Arc, Mutex, PoisonError};

use bytes::Bytes;
use reearth_flow_action_sink::SinkOutput;
use reearth_flow_action_sink::errors::SinkError;
use reearth_flow_action_sink::file::cesium3dtiles::next::{
    MetadataOptions, RenderOptions, build, build_glb,
};
use reearth_flow_action_sink::file::mvt::next::{TileFeature, TileOptions, build as build_tiles};
use reearth_flow_common::uri::Uri;
use reearth_flow_geometry::{Geometry, GeometryCollection};
use reearth_flow_gltf::DracoCompression;
use reearth_flow_storage::resolve::StorageResolver;
use reearth_flow_types::{
    Attribute, AttributeValue, Attributes, Code, CodeType, CompiledCode, Feature,
};
use thiserror::Error as ThisError;

pub use reearth_flow_action_sink::file::cesium3dtiles::next::TextureCodec;

/// Extensions a feature file carries, longest first so the compressed form is
/// matched before the plain one it ends with.
const FEATURE_EXTENSIONS: [&str; 2] = [".jsonl.zst", ".jsonl"];

/// The one property a rendered view carries: the row a picked feature sits at in
/// the table its file came from.
pub const ROW_INDEX_PROPERTY: &str = "rowIndex";

/// The single layer a 2D view writes, so a viewer's style does not depend on
/// which node and port the file came from.
pub const LAYER_NAME: &str = "features";

/// The base name a view takes from its input: the file name with the
/// intermediate-data extension dropped.
pub fn default_name(input: &Uri) -> Option<String> {
    let name = input.file_name()?.to_str()?;
    Some(strip_feature_extension(name).to_string())
}

fn strip_feature_extension(name: &str) -> &str {
    FEATURE_EXTENSIONS
        .iter()
        .find_map(|ext| name.strip_suffix(ext))
        .unwrap_or(name)
}

#[derive(ThisError, Debug)]
pub enum Error {
    #[error("Failed to read features from {uri}: {source}")]
    Read {
        uri: String,
        #[source]
        source: std::io::Error,
    },
    #[error("Filter expression {expr:?} failed to compile: {source}")]
    FilterCompile {
        expr: String,
        #[source]
        source: reearth_flow_expr::Error,
    },
    #[error("Filter expression {expr:?} failed on feature {feature_id}: {source}")]
    FilterEval {
        expr: String,
        feature_id: String,
        #[source]
        source: reearth_flow_types::error::Error,
    },
    #[error("Failed to render the view: {0}")]
    Render(#[from] SinkError),
    #[error("A glTF view needs 3D geometry, and this row holds 2D geometry")]
    TwoDimensional,
    #[error("Row {row} carried no geometry the view draws; nothing was written")]
    RowUndrawable { row: usize },
    #[error(
        "None of the {selected} selected features carried geometry the view draws; nothing was \
         written"
    )]
    NothingRendered { selected: usize },
    #[error("Failed to write {path}: {source}")]
    Write {
        path: String,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

/// How to render, shared by both view shapes.
#[derive(Clone, Debug)]
pub struct ViewOptions {
    /// Draco mesh compression. On by default.
    pub draco: bool,
    /// Per-polygon flat normals, so surfaces light rather than read flat.
    pub compute_flat_normal: bool,
    /// Target texel size in metres per pixel. `0.0` keeps full texture detail.
    pub texel_size: f64,
    pub atlas_size: u32,
    pub atlas_extrusion: u32,
    /// How far outside `[0, 1]` a UV is still drift rather than a tiling texture.
    pub wrap_tolerance: f64,
    /// JPEG by default: a view is built on demand, so we need fast encoding.
    pub texture_codec: TextureCodec,
    /// Target content size per 3D tile, in bytes.
    pub target_tile_size: u64,
    /// Lowest zoom a 2D tile pyramid is sliced at; must not exceed `max_zoom`.
    pub min_zoom: u8,
    /// Highest zoom a 2D tile pyramid is sliced at, inclusive.
    pub max_zoom: u8,
    /// Coordinate grid resolution within a 2D tile.
    pub extent: i32,
    /// Size cap per 2D tile, in bytes.
    pub max_tile_bytes: u64,
    /// The absolute `{z}/{x}/{y}` URL template a 2D view's `tilejson.json`
    /// points at. Only the caller knows where the tiles are served from;
    /// `None` leaves the template root-relative.
    pub tiles_url: Option<String>,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            draco: true,
            compute_flat_normal: true,
            texel_size: 0.0,
            atlas_size: 2048,
            atlas_extrusion: 0,
            wrap_tolerance: 0.0,
            texture_codec: TextureCodec::Jpeg,
            target_tile_size: 1_048_576,
            min_zoom: 0,
            max_zoom: 15,
            extent: 4096,
            max_tile_bytes: 500_000,
            tiles_url: None,
        }
    }
}

impl ViewOptions {
    fn render_options(&self) -> RenderOptions {
        RenderOptions {
            draco: if self.draco {
                DracoCompression::DEFAULT_ENABLED
            } else {
                DracoCompression::Disabled
            },
            compute_flat_normal: self.compute_flat_normal,
            texel_size: self.texel_size,
            atlas_size: self.atlas_size,
            atlas_extrusion: self.atlas_extrusion,
            wrap_tolerance: self.wrap_tolerance,
            texture_codec: self.texture_codec,
        }
    }

    /// The property table is the row index and nothing else, so there is no
    /// attribute exposure left for these to shape.
    fn metadata_options(&self) -> MetadataOptions<'static> {
        MetadataOptions {
            schema_key: None,
            skip_unexposed_attributes: false,
            array_map_separator: None,
            column_order: None,
        }
    }

    fn tile_options<'a>(&'a self, name: &'a str) -> TileOptions<'a> {
        TileOptions {
            min_zoom: self.min_zoom,
            max_zoom: self.max_zoom,
            extent: self.extent,
            extent_at_max_zoom: self.extent,
            max_tile_bytes: self.max_tile_bytes,
            keep_all_at_max_zoom: false,
            name: Some(name),
            tiles_url: self.tiles_url.as_deref(),
        }
    }
}

/// A selected feature, as it was read, and the line it came from.
#[derive(Clone, Debug)]
pub struct Selected {
    /// 0-based line in the file, which is the row a table shows it at. Survives
    /// filtering, so it still addresses the full table.
    pub row: usize,
    pub feature: Feature,
}

/// Which features a read keeps.
pub enum Selection<'a> {
    All,
    /// One row, for a glTF view. The scan stops there, and no later line is
    /// read at all.
    Row(usize),
    /// The features a Flow expression evaluates true for.
    Filter {
        expr: &'a str,
        variables: Arc<serde_json::Map<String, serde_json::Value>>,
    },
}

/// What a read produced.
pub struct Loaded {
    pub selection: Vec<Selected>,
    /// Non-empty lines examined; short of the file's total under
    /// [`Selection::Row`], which stops early.
    pub scanned: usize,
}

/// A [`Selection`] with its per-line work done up front: the filter compiled.
/// Holding it in the value the loop matches on leaves no separate state to keep
/// in step with it.
enum Scan<'a> {
    All,
    Row(usize),
    Filter {
        expr: &'a str,
        code: CompiledCode,
        variables: Arc<serde_json::Map<String, serde_json::Value>>,
    },
}

impl<'a> Scan<'a> {
    fn prepare(selection: Selection<'a>) -> Result<Self> {
        Ok(match selection {
            Selection::All => Scan::All,
            Selection::Row(row) => Scan::Row(row),
            Selection::Filter { expr, variables } => {
                let code = Code::<{ CodeType::FlowExpr as u32 }> {
                    ty: CodeType::FlowExpr,
                    value: expr.to_string(),
                };
                Scan::Filter {
                    code: code.compile().map_err(|source| Error::FilterCompile {
                        expr: expr.to_string(),
                        source,
                    })?,
                    expr,
                    variables,
                }
            }
        })
    }

    /// Whether `row` is the last one this scan has any reason to read.
    fn stops_at(&self, row: usize) -> bool {
        matches!(self, Scan::Row(wanted) if *wanted == row)
    }
}

/// Read a feature file, keeping only what `selection` asks for.
///
/// Lines are decompressed and parsed one at a time and dropped unless kept, so
/// the decompressed file is never held whole, and [`Selection::Row`] stops at
/// its row rather than decoding the rest. The compressed bytes are read whole,
/// which is what the storage backends offer. A row past the end is ignored, so
/// a stale table selection yields an empty view.
pub fn load_selected(
    input: &Uri,
    selection: Selection<'_>,
    storage_resolver: &StorageResolver,
) -> Result<Loaded> {
    let scan = Scan::prepare(selection)?;

    let (uri, raw) = read_raw(input, storage_resolver)?;
    let read_error = |source: std::io::Error| Error::Read {
        uri: uri.as_str().to_string(),
        source,
    };
    let parse = |line: &[u8], row: usize| -> Result<Feature> {
        serde_json::from_slice(line)
            .map_err(|e| read_error(std::io::Error::other(format!("row {row}: {e}"))))
    };

    let mut lines = line_reader(raw.as_ref()).map_err(read_error)?;
    let mut kept = Vec::new();
    let mut row = 0usize;
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        if lines.read_until(b'\n', &mut buffer).map_err(read_error)? == 0 {
            break;
        }
        let line = buffer.trim_ascii();
        if line.is_empty() {
            continue;
        }
        let keep = match &scan {
            Scan::All => Some(parse(line, row)?),
            Scan::Row(wanted) => match *wanted == row {
                true => Some(parse(line, row)?),
                false => None,
            },
            Scan::Filter {
                expr,
                code,
                variables,
            } => {
                let feature = parse(line, row)?;
                let matched =
                    code.eval_bool(&feature, Arc::clone(variables))
                        .map_err(|source| Error::FilterEval {
                            expr: expr.to_string(),
                            feature_id: feature.id.to_string(),
                            source,
                        })?;
                matched.then_some(feature)
            }
        };
        if let Some(feature) = keep {
            kept.push(Selected { row, feature });
        }
        let done = scan.stops_at(row);
        row += 1;
        if done {
            break;
        }
    }

    Ok(Loaded {
        selection: kept,
        scanned: row,
    })
}

/// Read the named file, or its counterpart in the other feature-file extension.
fn read_raw(input: &Uri, storage_resolver: &StorageResolver) -> Result<(Uri, Bytes)> {
    // Report the failure for the file that was actually asked for; the
    // counterpart extension is a fallback, and its error only distracts.
    let mut asked_for: Option<std::io::Error> = None;
    for candidate in read_candidates(input) {
        let read = storage_resolver
            .resolve(&candidate)
            .map_err(std::io::Error::other)
            .and_then(|storage| {
                storage
                    .get_sync(candidate.path().as_path())
                    .map_err(std::io::Error::other)
            });
        match read {
            Ok(bytes) => return Ok((candidate, bytes)),
            Err(e) => asked_for = asked_for.or(Some(e)),
        }
    }
    Err(Error::Read {
        uri: input.as_str().to_string(),
        source: asked_for.unwrap_or_else(|| std::io::Error::other("no candidate jsonl found")),
    })
}

/// `input` itself, then the same stem under every other feature-file extension.
fn read_candidates(input: &Uri) -> Vec<Uri> {
    let mut candidates = vec![input.clone()];
    let (Some(name), Some(dir)) = (
        input
            .file_name()
            .and_then(|n| n.to_str().map(str::to_string)),
        input.parent(),
    ) else {
        return candidates;
    };
    let stem = strip_feature_extension(&name);
    for ext in FEATURE_EXTENSIONS {
        if let Ok(candidate) = dir.join(format!("{stem}{ext}"))
            && candidate.as_str() != input.as_str()
        {
            candidates.push(candidate);
        }
    }
    candidates
}

/// Lines of `bytes`, decompressing as it goes if they are a zstd frame (magic
/// `28 B5 2F FD`); anything else is already plain text.
fn line_reader(bytes: &[u8]) -> std::io::Result<Box<dyn BufRead + '_>> {
    if bytes.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
        Ok(Box::new(BufReader::new(zstd::stream::read::Decoder::new(
            bytes,
        )?)))
    } else {
        Ok(Box::new(bytes))
    }
}

/// Where a view's files land: every path is `prefix` joined under `root`.
pub struct Destination<'a> {
    pub root: &'a Uri,
    /// A glTF view writes `{prefix}.glb`; a tileset writes
    /// `{prefix}/tileset.json` alongside its content and subtree files.
    pub prefix: &'a str,
    pub storage_resolver: &'a StorageResolver,
}

impl Destination<'_> {
    /// Write `{prefix}{suffix}`, for a shape whose whole output is one file.
    fn write_suffixed(&self, suffix: &str, bytes: Vec<u8>) -> Result<Uri> {
        self.write_path(&format!("{}{suffix}", self.prefix), bytes)
    }

    /// Write `{prefix}/{relative_path}`, for a shape that writes a directory.
    fn write_under(&self, relative_path: &str, bytes: Vec<u8>) -> Result<Uri> {
        self.write_path(&format!("{}/{relative_path}", self.prefix), bytes)
    }

    fn write_path(&self, path: &str, bytes: Vec<u8>) -> Result<Uri> {
        let write = || {
            let out = SinkOutput::new(self.root, path, self.storage_resolver)?;
            let uri = out.uri().clone();
            out.write(Bytes::from(bytes))?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(uri)
        };
        write().map_err(|source| Error::Write {
            path: path.to_string(),
            source,
        })
    }
}

/// What a vector tile render's size cap left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeLimited {
    /// Selected features left out of at least one tile at the highest zoom,
    /// and so missing however far a viewer zooms in.
    pub features: usize,
    /// Tiles, at any zoom, that at least one feature was left out of.
    pub tiles: usize,
}

/// What a layer of a view is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// One feature in a glb, entered at the glb itself.
    Glb,
    /// A 3D Tiles tileset, entered at `tileset.json`.
    Tiles3d,
    /// A vector tile pyramid, entered at `tilejson.json`.
    VectorTiles,
}

/// One entry point of a rendered view, and what was drawn into it.
#[derive(Debug)]
pub struct RenderedLayer {
    pub format: Format,
    /// The file a viewer opens: the glb, the tileset's `tileset.json`, or the
    /// vector tiles' `tilejson.json`.
    pub entry_point: Uri,
    /// Selected features this layer was given: the whole selection, unless the
    /// selection is mixed, when it is the features with parts of this layer's
    /// dimension.
    pub selected_features: usize,
    /// Of those, the features drawn into this layer.
    pub rendered_features: usize,
    /// What the size cap left out, for vector tiles only: no other output has
    /// a size cap, so `None` means it does not apply.
    pub size_limited: Option<SizeLimited>,
}

/// What a render produced.
#[derive(Debug)]
pub struct RenderedView {
    /// Selected features drawn into at least one layer; the rest are absent
    /// from the view. A feature drawn into two layers counts once. At least
    /// one, since a render that draws nothing is an error, except for vector
    /// tiles: there every feature can be placed in a tile and then left out of
    /// it, for collapsing at full detail or being over the size cap.
    pub rendered_features: usize,
    /// The view's entry points, one per format and never none: 3D Tiles
    /// before vector tiles.
    pub layers: Vec<RenderedLayer>,
    /// Every file written, every entry point included.
    pub written: Vec<Uri>,
}

/// A layer as rendered, before it joins its view.
struct Rendered {
    layer: RenderedLayer,
    /// The rows drawn into the layer.
    rows: Vec<usize>,
    written: Vec<Uri>,
}

impl RenderedView {
    fn of(rendered: Vec<Rendered>) -> Self {
        let rows: BTreeSet<usize> = rendered.iter().flat_map(|r| r.rows.clone()).collect();
        let mut layers = Vec::with_capacity(rendered.len());
        let mut written = Vec::new();
        for r in rendered {
            layers.push(r.layer);
            written.extend(r.written);
        }
        RenderedView {
            rendered_features: rows.len(),
            layers,
            written,
        }
    }
}

/// Render one feature into `{prefix}.glb`, untiled: the view behind clicking a
/// table row.
///
/// Fails with [`Error::RowUndrawable`] when the row carries no geometry the
/// writer draws, so that nothing is written.
pub fn render_feature(
    selected: &Selected,
    options: &ViewOptions,
    destination: &Destination<'_>,
) -> Result<RenderedView> {
    reject_two_dimensional(std::slice::from_ref(selected))?;
    let feature = lifted_feature(selected);

    let glb = build_glb(
        &feature,
        options.metadata_options(),
        options.render_options(),
    )?
    .ok_or(Error::RowUndrawable { row: selected.row })?;

    let uri = destination.write_suffixed(".glb", glb)?;
    Ok(RenderedView::of(vec![Rendered {
        layer: RenderedLayer {
            format: Format::Glb,
            entry_point: uri.clone(),
            selected_features: 1,
            rendered_features: 1,
            size_limited: None,
        },
        rows: vec![selected.row],
        written: vec![uri],
    }]))
}

/// Render a whole selection into tilesets under `{prefix}/`: the view of an
/// entire edge.
///
/// The format follows the geometry. An all-3D selection renders 3D Tiles,
/// entered at `tileset.json`, and an all-2D selection renders vector tiles,
/// entered at `tilejson.json`. A selection holding both renders both, side by
/// side under the same prefix: each feature's 3D parts into the 3D Tiles and
/// its 2D parts into the vector tiles, so a feature with parts of each is in
/// both under the same row.
///
/// Geometry the writer cannot place or draw is skipped rather than refused: a
/// leaf naming no CRS, and for 3D Tiles anything but a surface. In a mixed
/// selection, a format that places none of its geometry is left out of the
/// view; vector tiles that place geometry and then leave all of it out, for
/// collapsing at full detail or being over the size cap, stay in it, as they
/// would for an all-2D selection, so their counts say why. The render fails
/// with [`Error::NothingRendered`] only when no selected feature had geometry
/// it could place, and then writes nothing. An empty selection renders an empty
/// 3D tileset.
pub fn render_tileset(
    selection: &[Selected],
    options: &ViewOptions,
    destination: &Destination<'_>,
) -> Result<RenderedView> {
    let rendered = match embedding(selection) {
        Embedding::TwoDimensional => vec![render_vector_tiles(selection, options, destination)?],
        Embedding::ThreeDimensional => vec![render_3d_tiles(selection, options, destination)?],
        Embedding::Mixed => {
            let (flat, solid) = divide_selection(selection);
            // One at a time, so a fault in the first stops the render before
            // the second writes anything.
            let rendered: Vec<Rendered> = placed(render_3d_tiles(&solid, options, destination))?
                .into_iter()
                .chain(placed(render_vector_tiles(&flat, options, destination))?)
                .collect();
            if rendered.is_empty() {
                return Err(Error::NothingRendered {
                    selected: selection.len(),
                });
            }
            rendered
        }
    };
    Ok(RenderedView::of(rendered))
}

/// A mixed selection's layer, or `None` when it placed nothing and so is left
/// out of the view.
fn placed(layer: Result<Rendered>) -> Result<Option<Rendered>> {
    match layer {
        Ok(layer) => Ok(Some(layer)),
        Err(Error::NothingRendered { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}

/// The tiles a writer handed back to be written, and the first write that
/// failed.
///
/// A writer wraps a failed write in its own error, which would make a storage
/// fault read as a rendering one. The failed write is kept here and returned
/// in place of the writer's error.
#[derive(Default)]
struct TileWrites {
    written: Mutex<Vec<Uri>>,
    /// The path and cause of the first failed write.
    failed: Mutex<Option<(String, WriteSource)>>,
}

type WriteSource = Box<dyn std::error::Error + Send + Sync>;

impl TileWrites {
    fn write(
        &self,
        destination: &Destination<'_>,
        relative_path: &str,
        bytes: Vec<u8>,
        wrap: fn(String) -> SinkError,
    ) -> std::result::Result<(), SinkError> {
        match destination.write_under(relative_path, bytes) {
            Ok(uri) => {
                self.written
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(uri);
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                if let Error::Write { path, source } = error {
                    let mut failed = self.failed.lock().unwrap_or_else(PoisonError::into_inner);
                    if failed.is_none() {
                        *failed = Some((path, source));
                    }
                }
                Err(wrap(message))
            }
        }
    }

    /// The build's outcome and the paths written, with a build that failed
    /// after a write failed reported as that write.
    fn finish<T>(self, built: std::result::Result<T, SinkError>) -> Result<(T, Vec<Uri>)> {
        let failed = self
            .failed
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        match (built, failed) {
            (Err(_), Some((path, source))) => Err(Error::Write { path, source }),
            (built, _) => Ok((
                built?,
                self.written
                    .into_inner()
                    .unwrap_or_else(PoisonError::into_inner),
            )),
        }
    }
}

/// Render a selection's 3D geometry into a 3D Tiles tileset.
fn render_3d_tiles(
    selection: &[Selected],
    options: &ViewOptions,
    destination: &Destination<'_>,
) -> Result<Rendered> {
    let features: Vec<Feature> = selection
        .iter()
        .map(|s| s.feature.with_attributes(row_index_attributes(s.row)))
        .collect();

    // Content glbs are handed over as they are built, so peak memory stays at
    // one tile rather than the whole tileset; collect only their paths.
    let tiles = TileWrites::default();
    let built = build(
        &features,
        options.metadata_options(),
        options.target_tile_size,
        options.render_options(),
        |relative_path, bytes| {
            tiles.write(
                destination,
                &relative_path,
                bytes,
                SinkError::Cesium3DTilesWriter,
            )
        },
    );
    let (built, mut written) = tiles.finish(built)?;

    require_rendered(selection, built.rendered_features.len())?;

    for (relative_path, bytes) in built.subtrees {
        written.push(destination.write_under(&relative_path, bytes)?);
    }
    let entry_point = destination.write_under("tileset.json", built.tileset_json.into_bytes())?;
    written.push(entry_point.clone());

    Ok(Rendered {
        layer: RenderedLayer {
            format: Format::Tiles3d,
            entry_point,
            selected_features: selection.len(),
            rendered_features: built.rendered_features.len(),
            size_limited: None,
        },
        rows: rows_of(selection, &built.rendered_features),
        written,
    })
}

/// Render a selection's 2D geometry into a vector tile pyramid.
///
/// The row index is written both as the [`ROW_INDEX_PROPERTY`] tag and as the
/// tile feature's id, so a viewer can resolve a click either way.
fn render_vector_tiles(
    selection: &[Selected],
    options: &ViewOptions,
    destination: &Destination<'_>,
) -> Result<Rendered> {
    let features: Vec<Feature> = selection
        .iter()
        .map(|s| s.feature.with_attributes(row_index_attributes(s.row)))
        .collect();
    let inputs: Vec<TileFeature<'_>> = features
        .iter()
        .zip(selection)
        .map(|(feature, selected)| TileFeature {
            feature,
            layer_name: LAYER_NAME,
            id: Some(selected.row as u64),
        })
        .collect();

    // Encoded tiles are handed over as they are produced rather than collected,
    // so only their paths come back.
    let tiles = TileWrites::default();
    let built = build_tiles(
        &inputs,
        options.tile_options(destination.prefix),
        |relative_path, bytes| {
            tiles.write(destination, &relative_path, bytes, SinkError::MvtWriter)
        },
    );
    let (built, mut written) = tiles.finish(built)?;

    // Judged on what was placed in a tile, not what fit: a selection the size
    // cap emptied still renders, and its count says nothing fit.
    require_rendered(selection, built.sliced_features)?;

    let entry_point = destination.write_under("tilejson.json", built.tilejson.into_bytes())?;
    written.push(entry_point.clone());

    Ok(Rendered {
        layer: RenderedLayer {
            format: Format::VectorTiles,
            entry_point,
            selected_features: selection.len(),
            rendered_features: built.rendered_features.len(),
            size_limited: Some(SizeLimited {
                features: built.size_limited_features.len(),
                tiles: built.size_limited_tiles,
            }),
        },
        rows: rows_of(selection, &built.rendered_features),
        written,
    })
}

/// The rows of the features at `indices` into `selection`.
fn rows_of(selection: &[Selected], indices: &[usize]) -> Vec<usize> {
    indices.iter().map(|&i| selection[i].row).collect()
}

/// A non-empty selection that drew nothing is an error, so the tileset's
/// entry point is never written for it.
fn require_rendered(selection: &[Selected], rendered_features: usize) -> Result<()> {
    if rendered_features == 0 && !selection.is_empty() {
        return Err(Error::NothingRendered {
            selected: selection.len(),
        });
    }
    Ok(())
}

/// The feature as a glb renders it: the row index for its attributes, and any
/// 2D geometry lifted into 3D at the elevation it lies at.
fn lifted_feature(selected: &Selected) -> Feature {
    let mut feature = selected
        .feature
        .with_attributes(row_index_attributes(selected.row));
    if Seen::of(&feature.geometry).two_dimensional {
        feature.set_geometry((*feature.geometry).clone().into_3d());
    }
    feature
}

/// The single-entry attribute set a rendered feature carries.
fn row_index_attributes(row: usize) -> Attributes {
    let mut attributes = Attributes::new();
    attributes.insert(
        Attribute::new(ROW_INDEX_PROPERTY),
        AttributeValue::Number(row.into()),
    );
    attributes
}

/// What a selection's geometry is embedded in, which decides the formats its
/// view takes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Embedding {
    TwoDimensional,
    ThreeDimensional,
    Mixed,
}

/// The embedding of `selection`'s geometry. A selection carrying no geometry
/// at all reads as 3D, which renders an empty 3D tileset.
fn embedding(selection: &[Selected]) -> Embedding {
    let mut seen = Seen::default();
    for selected in selection {
        seen.note(&selected.feature.geometry);
    }
    match (seen.two_dimensional, seen.three_dimensional) {
        (true, false) => Embedding::TwoDimensional,
        (true, true) => Embedding::Mixed,
        (false, _) => Embedding::ThreeDimensional,
    }
}

/// Which embeddings a walk has run into so far.
#[derive(Default)]
struct Seen {
    two_dimensional: bool,
    three_dimensional: bool,
}

impl Seen {
    fn of(geometry: &Geometry) -> Self {
        let mut seen = Seen::default();
        seen.note(geometry);
        seen
    }

    fn note(&mut self, geometry: &Geometry) {
        match geometry {
            Geometry::None => {}
            Geometry::Euclidean2D(_) => self.two_dimensional = true,
            Geometry::Euclidean3D(_) => self.three_dimensional = true,
            Geometry::GeometryCollection(collection) => {
                collection.members().iter().for_each(|m| self.note(m))
            }
        }
    }
}

/// A selection divided by embedding: its features' 2D parts, then their 3D
/// parts. A feature appears on each side it has parts on, under its own row,
/// and on neither when it has no geometry.
fn divide_selection(selection: &[Selected]) -> (Vec<Selected>, Vec<Selected>) {
    let mut flat = Vec::new();
    let mut solid = Vec::new();
    for selected in selection {
        let (flat_part, solid_part) = divide(&selected.feature.geometry);
        let with = |geometry: Geometry| {
            let mut feature = selected.feature.clone();
            feature.set_geometry(geometry);
            Selected {
                row: selected.row,
                feature,
            }
        };
        flat.extend(flat_part.map(with));
        solid.extend(solid_part.map(with));
    }
    (flat, solid)
}

/// `geometry`'s 2D parts and its 3D parts, each `None` when there are none. A
/// collection is divided member by member, and each side keeps its members'
/// order and per-member attributes.
///
/// A collection whose attributes do not number one per member breaks its own
/// rule, which loading it does not check. Its attributes are dropped rather
/// than guessed at: no view draws them, and the geometry still renders.
fn divide(geometry: &Geometry) -> (Option<Geometry>, Option<Geometry>) {
    match geometry {
        Geometry::None => (None, None),
        Geometry::Euclidean2D(_) => (Some(geometry.clone()), None),
        Geometry::Euclidean3D(_) => (None, Some(geometry.clone())),
        Geometry::GeometryCollection(collection) => {
            let attributes = match collection.member_attributes() {
                attributes if attributes.len() == collection.len() => attributes,
                _ => &[],
            };
            let mut flat = Members::default();
            let mut solid = Members::default();
            for (i, member) in collection.members().iter().enumerate() {
                let member_attributes = attributes.get(i);
                let (flat_part, solid_part) = divide(member);
                flat.push(flat_part, member_attributes);
                solid.push(solid_part, member_attributes);
            }
            (flat.into_geometry(), solid.into_geometry())
        }
    }
}

/// One side of a divided collection, built up member by member.
#[derive(Default)]
struct Members {
    members: Vec<Geometry>,
    attributes: Vec<Attributes>,
}

impl Members {
    /// Keep `member`, if there is one, with its attributes, if it has any.
    fn push(&mut self, member: Option<Geometry>, attributes: Option<&Attributes>) {
        let Some(member) = member else { return };
        self.members.push(member);
        // `divide` passes attributes for every member or for none, so these
        // stay parallel to the members or stay empty.
        if let Some(attributes) = attributes {
            self.attributes.push(attributes.clone());
        }
    }

    fn into_geometry(self) -> Option<Geometry> {
        if self.members.is_empty() {
            return None;
        }
        let collection = GeometryCollection::with_attributes(self.members, self.attributes)
            .expect("`divide` keeps attributes for every member or for none");
        Some(Geometry::GeometryCollection(collection))
    }
}

/// A glb renders 3D only, so a purely 2D row has no per-row view. A row mixing
/// the two renders, with its 2D geometry lifted.
fn reject_two_dimensional(selection: &[Selected]) -> Result<()> {
    match embedding(selection) {
        Embedding::TwoDimensional => Err(Error::TwoDimensional),
        Embedding::ThreeDimensional | Embedding::Mixed => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use reearth_flow_geometry::collection::Collection3D;
    use reearth_flow_geometry::coordinate::{CoordinateFrame, EpsgCode};
    use reearth_flow_geometry::line_string::LineString2D;
    use reearth_flow_geometry::point::{Point2D, Point3D};
    use reearth_flow_geometry::polygon::Polygon2D;
    use reearth_flow_geometry::triangular_mesh::TriangularMesh3D;
    use reearth_flow_geometry::{Euclidean2DGeometry, Euclidean3DGeometry};
    use tinymvt::vector_tile;

    use super::*;

    /// Coordinates in a geographic CRS are stored latitude first.
    const TOKYO: [f64; 2] = [35.6, 139.7];

    fn crs_2d() -> CoordinateFrame {
        CoordinateFrame::Crs(EpsgCode::new(4326))
    }

    fn triangle(lat: f64) -> TriangularMesh3D {
        TriangularMesh3D::from_soup(
            CoordinateFrame::Crs(EpsgCode::new(4979)),
            [
                [lat, 139.0, 10.0],
                [lat, 139.001, 10.0],
                [lat + 0.001, 139.0, 10.0],
            ],
        )
    }

    fn feature(kind: &str, geometry: Geometry) -> Feature {
        let mut attributes = Attributes::new();
        attributes.insert(
            Attribute::new("kind"),
            AttributeValue::String(kind.to_string()),
        );
        let mut feature = Feature::from(attributes);
        feature.set_geometry(geometry);
        feature
    }

    fn mesh_feature(kind: &str, lat: f64) -> Feature {
        feature(
            kind,
            Geometry::Euclidean3D(Euclidean3DGeometry::TriangularMesh(Box::new(triangle(lat)))),
        )
    }

    fn write_features(dir: &Path, features: &[Feature]) -> Uri {
        let lines: Vec<String> = features
            .iter()
            .map(|f| serde_json::to_string(f).expect("a feature serializes"))
            .collect();
        let path = dir.join("node.default.jsonl");
        std::fs::write(&path, lines.join("\n")).expect("write features");
        Uri::for_test(&format!("file://{}", path.display()))
    }

    fn feature_to(dir: &Path, selected: &Selected, options: &ViewOptions) -> RenderedView {
        let root = Uri::for_test(&format!("file://{}", dir.display()));
        let resolver = StorageResolver::new();
        render_feature(selected, options, &destination(&root, &resolver)).expect("render")
    }

    fn tileset_to(dir: &Path, selection: &[Selected], options: &ViewOptions) -> RenderedView {
        let root = Uri::for_test(&format!("file://{}", dir.display()));
        let resolver = StorageResolver::new();
        render_tileset(selection, options, &destination(&root, &resolver)).expect("render")
    }

    /// A closed square ring as 2D geometry, optionally at an elevation.
    fn polygon_2d(elevation: Option<f64>) -> Geometry {
        let [lat, lng] = TOKYO;
        let ring = [
            TOKYO,
            [lat + 0.01, lng],
            [lat + 0.01, lng + 0.01],
            [lat, lng + 0.01],
            TOKYO,
        ];
        let no_holes = Vec::<Vec<[f64; 2]>>::new();
        let polygon = match elevation {
            None => Polygon2D::from_rings(crs_2d(), ring, no_holes),
            Some(elevation) => {
                Polygon2D::from_rings_at_elevation(crs_2d(), ring, no_holes, elevation)
            }
        };
        Geometry::Euclidean2D(Euclidean2DGeometry::Polygon(Box::new(polygon)))
    }

    fn point_feature(frame: CoordinateFrame) -> Feature {
        feature(
            "k",
            Geometry::Euclidean2D(Euclidean2DGeometry::Point(Point2D::new(frame, TOKYO))),
        )
    }

    /// A selection of one 2D leaf of each kind, one per row.
    fn two_dimensional_selection() -> Vec<Selected> {
        let [lat, lng] = TOKYO;
        let line = Euclidean2DGeometry::LineString(LineString2D::from_coords(
            crs_2d(),
            [TOKYO, [lat + 0.01, lng + 0.01]],
        ));
        [
            Geometry::Euclidean2D(Euclidean2DGeometry::Point(Point2D::new(crs_2d(), TOKYO))),
            Geometry::Euclidean2D(line),
            polygon_2d(None),
        ]
        .into_iter()
        .enumerate()
        .map(|(row, geometry)| Selected {
            row,
            feature: feature("k", geometry),
        })
        .collect()
    }

    fn read_tiles(view: &RenderedView) -> Vec<vector_tile::Tile> {
        view.written
            .iter()
            .filter(|uri| uri.as_str().ends_with(".mvt"))
            .map(|uri| {
                let bytes = std::fs::read(uri.path().as_path()).expect("the tile is written");
                prost::Message::decode(bytes.as_slice()).expect("a tile decodes")
            })
            .collect()
    }

    fn destination<'a>(root: &'a Uri, resolver: &'a StorageResolver) -> Destination<'a> {
        Destination {
            root,
            prefix: "out",
            storage_resolver: resolver,
        }
    }

    fn glb_json(bytes: &[u8]) -> serde_json::Value {
        let len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&bytes[20..20 + len]).unwrap()
    }

    /// The compressed form reads like the plain one, is found under either
    /// extension, and a row selection decodes no further than it must.
    #[test]
    fn a_compressed_file_reads_by_row() {
        let dir = tempfile::tempdir().expect("temp dir");
        let features: Vec<Feature> = (0..4).map(|i| mesh_feature("k", 35.0 + i as f64)).collect();
        let lines: Vec<String> = features
            .iter()
            .map(|f| serde_json::to_string(f).expect("a feature serializes"))
            .collect();
        std::fs::write(
            dir.path().join("node.default.jsonl.zst"),
            zstd::stream::encode_all(lines.join("\n").as_bytes(), 0).expect("compress"),
        )
        .expect("write features");
        let resolver = StorageResolver::new();

        let compressed = Uri::for_test(&format!(
            "file://{}/node.default.jsonl.zst",
            dir.path().display()
        ));
        let loaded = load_selected(&compressed, Selection::Row(1), &resolver).expect("rows");
        assert_eq!(
            loaded.selection.iter().map(|s| s.row).collect::<Vec<_>>(),
            vec![1]
        );
        assert_eq!(loaded.selection[0].feature.id, features[1].id);
        assert_eq!(loaded.scanned, 2, "the scan stops at the row it asked for");

        let plain = Uri::for_test(&format!(
            "file://{}/node.default.jsonl",
            dir.path().display()
        ));
        let by_plain_name = load_selected(&plain, Selection::Row(1), &resolver)
            .expect("the compressed file stands in for the plain name");
        assert_eq!(by_plain_name.selection[0].feature.id, features[1].id);
    }

    /// A feature the renderer cannot use is dropped, and the count says so
    /// rather than reporting everything selected.
    #[test]
    fn the_count_is_of_features_that_reached_the_tileset() {
        let dir = tempfile::tempdir().expect("temp dir");
        let selection = [
            Selected {
                row: 0,
                feature: Feature::from(Attributes::new()),
            },
            Selected {
                row: 1,
                feature: mesh_feature("k", 35.0),
            },
        ];
        let view = tileset_to(dir.path(), &selection, &ViewOptions::default());

        assert_eq!(view.rendered_features, 1);
    }

    /// The per-row glb view is 3D only, and saying so is an error rather than a
    /// panic.
    #[test]
    fn a_two_dimensional_row_has_no_glb_view() {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = Uri::for_test(&format!("file://{}", dir.path().display()));
        let resolver = StorageResolver::new();
        let selected = Selected {
            row: 0,
            feature: point_feature(crs_2d()),
        };

        let error = render_feature(
            &selected,
            &ViewOptions::default(),
            &destination(&root, &resolver),
        )
        .expect_err("2D has no per-row view");

        assert!(matches!(error, Error::TwoDimensional));
    }

    /// A 2D selection takes the vector tile shape, and every leaf kind reaches
    /// the pyramid.
    #[test]
    fn a_two_dimensional_selection_renders_vector_tiles() {
        let dir = tempfile::tempdir().expect("temp dir");
        let selection = two_dimensional_selection();
        let view = tileset_to(dir.path(), &selection, &ViewOptions::default());

        assert_eq!(view.rendered_features, 3);
        assert_eq!(
            view.layers[0].size_limited,
            Some(SizeLimited {
                features: 0,
                tiles: 0
            })
        );
        assert!(
            view.layers[0]
                .entry_point
                .as_str()
                .ends_with("/out/tilejson.json")
        );
        assert!(dir.path().join("out/tilejson.json").exists());
        assert!(!dir.path().join("out/tileset.json").exists());

        let tiles = read_tiles(&view);
        assert!(!tiles.is_empty(), "the pyramid holds tiles");
        for layer in tiles.iter().flat_map(|tile| &tile.layers) {
            assert_eq!(layer.name, LAYER_NAME);
            assert_eq!(layer.keys, vec![ROW_INDEX_PROPERTY.to_string()]);
        }
    }

    /// The tilejson points at the tiles through the URL the caller gave, so a
    /// viewer that loads it from anywhere finds them.
    #[test]
    fn a_vector_tile_view_points_at_the_given_tiles_url() {
        let dir = tempfile::tempdir().expect("temp dir");
        let url = "https://example.com/views/out/{z}/{x}/{y}.mvt";
        let options = ViewOptions {
            tiles_url: Some(url.to_string()),
            ..ViewOptions::default()
        };
        let view = tileset_to(dir.path(), &two_dimensional_selection(), &options);

        let tilejson: serde_json::Value = serde_json::from_slice(
            &std::fs::read(view.layers[0].entry_point.path().as_path())
                .expect("tilejson is written"),
        )
        .expect("tilejson parses");
        assert_eq!(tilejson["tiles"], serde_json::json!([url]));
    }

    /// The row is carried twice: as the one property, and as the tile feature's
    /// id, so a click resolves either way.
    #[test]
    fn a_vector_tile_carries_the_row_as_its_feature_id() {
        let dir = tempfile::tempdir().expect("temp dir");
        let selection = two_dimensional_selection();
        let view = tileset_to(dir.path(), &selection, &ViewOptions::default());

        let ids: BTreeSet<u64> = read_tiles(&view)
            .iter()
            .flat_map(|tile| &tile.layers)
            .flat_map(|layer| &layer.features)
            .map(|feature| feature.id.expect("a tile feature names its row"))
            .collect();

        assert_eq!(ids, BTreeSet::from([0, 1, 2]));
    }

    /// The tile ids, which are rows, across every tile a view wrote.
    fn tile_rows(view: &RenderedView) -> BTreeSet<u64> {
        read_tiles(view)
            .iter()
            .flat_map(|tile| &tile.layers)
            .flat_map(|layer| &layer.features)
            .filter_map(|feature| feature.id)
            .collect()
    }

    /// The bounding region of the tileset under `dir`.
    fn tileset_region(dir: &Path) -> Vec<f64> {
        let tileset: serde_json::Value = serde_json::from_slice(
            &std::fs::read(dir.join("out/tileset.json")).expect("a tileset"),
        )
        .expect("the tileset parses");
        tileset["root"]["boundingVolume"]["region"]
            .as_array()
            .expect("a bounding region")
            .iter()
            .map(|value| value.as_f64().expect("a number"))
            .collect()
    }

    /// A selection holding 2D and 3D geometry renders both formats side by
    /// side: the 3D feature into 3D Tiles and the 2D one into vector tiles,
    /// each counted in its own layer.
    #[test]
    fn a_mixed_selection_renders_3d_tiles_beside_vector_tiles() {
        let dir = tempfile::tempdir().expect("temp dir");
        let selection = [
            Selected {
                row: 0,
                feature: feature("k", polygon_2d(None)),
            },
            Selected {
                row: 1,
                feature: mesh_feature("k", 35.0),
            },
        ];
        let view = tileset_to(dir.path(), &selection, &ViewOptions::default());

        let formats: Vec<Format> = view.layers.iter().map(|l| l.format).collect();
        assert_eq!(formats, vec![Format::Tiles3d, Format::VectorTiles]);
        assert!(
            view.layers[0]
                .entry_point
                .as_str()
                .ends_with("/out/tileset.json")
        );
        assert!(
            view.layers[1]
                .entry_point
                .as_str()
                .ends_with("/out/tilejson.json")
        );
        for layer in &view.layers {
            assert_eq!(
                (layer.selected_features, layer.rendered_features),
                (1, 1),
                "{:?} counts only its own feature",
                layer.format
            );
        }
        assert_eq!(view.layers[0].size_limited, None, "3D Tiles have no cap");
        assert!(view.layers[1].size_limited.is_some());
        assert_eq!(view.rendered_features, 2);
        assert_eq!(tile_rows(&view), BTreeSet::from([0]));
    }

    /// A mixed selection's 2D geometry goes to the vector tiles, not into the
    /// 3D tileset: a polygon lying at 250 m leaves the tileset's region where
    /// the mesh alone puts it.
    #[test]
    fn a_mixed_selection_keeps_its_2d_geometry_out_of_the_3d_tileset() {
        let dir = tempfile::tempdir().expect("temp dir");
        let selection = [
            Selected {
                row: 0,
                feature: feature("k", polygon_2d(Some(250.0))),
            },
            Selected {
                row: 1,
                feature: mesh_feature("k", 35.0),
            },
        ];
        tileset_to(dir.path(), &selection, &ViewOptions::default());

        // The mesh fixture sits at 10 m.
        let region = tileset_region(dir.path());
        assert!(region[5] < 200.0, "the 2D polygon reached the tileset");
    }

    /// A feature with 2D and 3D parts is in both layers, under the same row,
    /// and counts once for the view.
    #[test]
    fn a_feature_with_2d_and_3d_parts_is_in_both_layers_under_its_row() {
        let dir = tempfile::tempdir().expect("temp dir");
        let both = Geometry::GeometryCollection(GeometryCollection::new([
            Geometry::Euclidean2D(Euclidean2DGeometry::Point(Point2D::new(crs_2d(), TOKYO))),
            Geometry::Euclidean3D(Euclidean3DGeometry::TriangularMesh(Box::new(triangle(
                35.0,
            )))),
        ]));
        let selection = [Selected {
            row: 7,
            feature: feature("k", both),
        }];
        let view = tileset_to(dir.path(), &selection, &ViewOptions::default());

        assert_eq!(view.layers.len(), 2);
        assert!(view.layers.iter().all(|l| l.rendered_features == 1));
        assert_eq!(view.rendered_features, 1, "one feature, drawn twice");
        assert_eq!(tile_rows(&view), BTreeSet::from([7]));

        let content = view
            .written
            .iter()
            .find(|uri| uri.as_str().ends_with(".glb"))
            .expect("the 3D part is in a content glb");
        let glb = std::fs::read(content.path().as_path()).expect("the glb is written");
        let parsed = reearth_flow_gltf::parse_gltf(&Bytes::from(glb)).expect("a glb");
        let properties = reearth_flow_gltf::extract_feature_properties(&parsed).expect("metadata");
        assert_eq!(
            properties[0].get(ROW_INDEX_PROPERTY),
            Some(&serde_json::json!(7)),
            "the 3D part carries the same row"
        );
    }

    /// In a mixed selection, a format that draws nothing is left out of the
    /// view rather than failing it: a 3D point is not a surface, so only the
    /// vector tiles remain.
    #[test]
    fn a_mixed_selection_leaves_out_a_format_that_draws_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        let selection = [
            Selected {
                row: 0,
                feature: point_feature(crs_2d()),
            },
            Selected {
                row: 1,
                feature: point_3d_feature(),
            },
        ];
        let view = tileset_to(dir.path(), &selection, &ViewOptions::default());

        let formats: Vec<Format> = view.layers.iter().map(|l| l.format).collect();
        assert_eq!(formats, vec![Format::VectorTiles]);
        assert_eq!(view.rendered_features, 1);
        assert!(!dir.path().join("out/tileset.json").exists());
    }

    /// A mixed selection in which neither format draws anything fails like
    /// any other, and leaves nothing behind.
    #[test]
    fn a_mixed_selection_that_draws_nothing_is_an_error() {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = Uri::for_test(&format!("file://{}", dir.path().display()));
        let resolver = StorageResolver::new();
        let selection = [
            Selected {
                row: 0,
                feature: point_feature(CoordinateFrame::Euclidean),
            },
            Selected {
                row: 1,
                feature: point_3d_feature(),
            },
        ];

        let error = render_tileset(
            &selection,
            &ViewOptions::default(),
            &destination(&root, &resolver),
        )
        .expect_err("nothing to draw");

        assert!(matches!(error, Error::NothingRendered { selected: 2 }));
        assert!(!dir.path().join("out").exists());
    }

    /// An attribute set naming `name`.
    fn named(name: &str) -> Attributes {
        let mut attributes = Attributes::new();
        attributes.insert(
            Attribute::new("name"),
            AttributeValue::String(name.to_string()),
        );
        attributes
    }

    /// A 2D point, a 3D mesh and a 2D line, in that order.
    fn point_mesh_line() -> [Geometry; 3] {
        [
            Geometry::Euclidean2D(Euclidean2DGeometry::Point(Point2D::new(crs_2d(), TOKYO))),
            Geometry::Euclidean3D(Euclidean3DGeometry::TriangularMesh(Box::new(triangle(
                35.0,
            )))),
            Geometry::Euclidean2D(Euclidean2DGeometry::LineString(LineString2D::from_coords(
                crs_2d(),
                [TOKYO, [35.61, 139.71]],
            ))),
        ]
    }

    fn named_collection(members: Vec<Geometry>, names: &[&str]) -> Geometry {
        Geometry::GeometryCollection(
            GeometryCollection::with_attributes(
                members,
                names.iter().map(|name| named(name)).collect(),
            )
            .expect("one attribute set per member"),
        )
    }

    /// Dividing a collection keeps each side's members in order, with their
    /// own attributes.
    #[test]
    fn a_divided_collection_keeps_its_members_attributes() {
        let [point, mesh, line] = point_mesh_line();
        let collection = named_collection(
            vec![point.clone(), mesh.clone(), line.clone()],
            &["point", "mesh", "line"],
        );

        let (flat, solid) = divide(&collection);

        assert_eq!(
            flat,
            Some(named_collection(vec![point, line], &["point", "line"]))
        );
        assert_eq!(solid, Some(named_collection(vec![mesh], &["mesh"])));
    }

    /// Loading does not check that a collection has one attribute set per
    /// member. One that breaks the rule still divides, without its attributes,
    /// rather than stopping the render.
    #[test]
    fn a_collection_with_too_few_member_attributes_divides_without_them() {
        let [point, mesh, line] = point_mesh_line();
        let mut json = serde_json::to_value(named_collection(
            vec![point.clone(), mesh.clone(), line.clone()],
            &["point", "mesh", "line"],
        ))
        .expect("a collection serializes");
        json["GeometryCollection"]["attrs"]
            .as_array_mut()
            .expect("the collection carries attributes")
            .truncate(1);
        let malformed: Geometry =
            serde_json::from_value(json).expect("loading does not check the attributes");

        let (flat, solid) = divide(&malformed);

        let bare = |members: Vec<Geometry>| {
            Some(Geometry::GeometryCollection(GeometryCollection::new(
                members,
            )))
        };
        assert_eq!(flat, bare(vec![point, line]));
        assert_eq!(solid, bare(vec![mesh]));
    }

    fn point_3d_feature() -> Feature {
        feature(
            "k",
            Geometry::Euclidean3D(Euclidean3DGeometry::Point(Point3D::new(
                CoordinateFrame::Crs(EpsgCode::new(4979)),
                [35.6, 139.7, 10.0],
            ))),
        )
    }

    /// A leaf naming no CRS cannot be placed on the map, so it is left out
    /// while the rest of the selection renders.
    #[test]
    fn a_feature_without_a_crs_is_skipped_not_refused() {
        let dir = tempfile::tempdir().expect("temp dir");
        let selection = [
            Selected {
                row: 0,
                feature: point_feature(CoordinateFrame::Euclidean),
            },
            Selected {
                row: 1,
                feature: point_feature(crs_2d()),
            },
        ];
        let view = tileset_to(dir.path(), &selection, &ViewOptions::default());

        assert_eq!(view.rendered_features, 1);
        let ids: BTreeSet<u64> = read_tiles(&view)
            .iter()
            .flat_map(|tile| &tile.layers)
            .flat_map(|layer| &layer.features)
            .filter_map(|feature| feature.id)
            .collect();
        assert_eq!(ids, BTreeSet::from([1]), "only the placeable row is tiled");
    }

    /// When nothing in the selection can be drawn the render is an error, and
    /// no tileset is left behind for a viewer to open.
    #[test]
    fn a_selection_that_draws_nothing_is_an_error_and_writes_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = Uri::for_test(&format!("file://{}", dir.path().display()));
        let resolver = StorageResolver::new();
        let render = |selection: &[Selected]| {
            render_tileset(
                selection,
                &ViewOptions::default(),
                &destination(&root, &resolver),
            )
            .expect_err("nothing to draw")
        };

        // 2D: the one leaf names no CRS.
        let error = render(&[Selected {
            row: 0,
            feature: point_feature(CoordinateFrame::Euclidean),
        }]);
        assert!(matches!(error, Error::NothingRendered { selected: 1 }));
        assert!(!dir.path().join("out/tilejson.json").exists());

        // 3D: a point is not a surface, so the 3D Tiles writer draws nothing.
        let error = render(&[Selected {
            row: 0,
            feature: feature(
                "k",
                Geometry::Euclidean3D(Euclidean3DGeometry::Point(Point3D::new(
                    CoordinateFrame::Crs(EpsgCode::new(4979)),
                    [35.6, 139.7, 10.0],
                ))),
            ),
        }]);
        assert!(matches!(error, Error::NothingRendered { selected: 1 }));
        assert!(!dir.path().join("out/tileset.json").exists());
    }

    /// A size cap that empties every tile still renders: the features had
    /// geometry the view draws, and the counts say none of it fit, in any
    /// tile.
    #[test]
    fn a_size_cap_that_removes_every_feature_still_renders() {
        let dir = tempfile::tempdir().expect("temp dir");
        let options = ViewOptions {
            max_tile_bytes: 0,
            ..ViewOptions::default()
        };
        let view = tileset_to(dir.path(), &two_dimensional_selection(), &options);

        assert_eq!(view.rendered_features, 0);
        assert!(dir.path().join("out/tilejson.json").exists());
        let tiles = view.written.len() - 1;
        assert_eq!(
            view.layers[0].size_limited,
            Some(SizeLimited { features: 3, tiles })
        );
    }

    /// An empty selection has nothing to fail on: it renders an empty tileset.
    #[test]
    fn an_empty_selection_renders_an_empty_tileset() {
        let dir = tempfile::tempdir().expect("temp dir");
        let view = tileset_to(dir.path(), &[], &ViewOptions::default());

        assert_eq!(view.rendered_features, 0);
        assert!(dir.path().join("out/tileset.json").exists());
    }

    /// Every selection mode must agree on what row N is, and a filter must not
    /// renumber what survives it.
    #[test]
    fn selections_agree_on_row_numbers() {
        let dir = tempfile::tempdir().expect("temp dir");
        let features: Vec<Feature> = ["a", "keep", "b", "keep"]
            .iter()
            .enumerate()
            .map(|(i, k)| mesh_feature(k, 35.0 + i as f64))
            .collect();
        let input = write_features(dir.path(), &features);
        let resolver = StorageResolver::new();

        let all = load_selected(&input, Selection::All, &resolver).expect("all");
        assert_eq!(all.scanned, 4);
        assert_eq!(
            all.selection.iter().map(|s| s.row).collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );

        let row = load_selected(&input, Selection::Row(3), &resolver).expect("row");
        assert_eq!(
            row.selection.iter().map(|s| s.row).collect::<Vec<_>>(),
            vec![3]
        );

        let filtered = load_selected(
            &input,
            Selection::Filter {
                expr: r#"attributes["kind"] == "keep""#,
                variables: Arc::new(serde_json::Map::new()),
            },
            &resolver,
        )
        .expect("filter");
        assert_eq!(filtered.scanned, 4);
        assert_eq!(
            filtered.selection.iter().map(|s| s.row).collect::<Vec<_>>(),
            vec![1, 3]
        );
        for selected in &filtered.selection {
            assert_eq!(selected.feature.id, features[selected.row].id);
        }
    }

    /// A view carries the row and no attribute data, and is draco-compressed
    /// with jpeg textures by default.
    #[test]
    fn the_view_carries_only_the_row_index() {
        let dir = tempfile::tempdir().expect("temp dir");
        let selected = Selected {
            row: 4242,
            feature: mesh_feature("keep", 35.0),
        };
        let view = feature_to(dir.path(), &selected, &ViewOptions::default());
        assert_eq!(view.layers[0].size_limited, None, "a glb has no size cap");

        let glb = std::fs::read(dir.path().join("out.glb")).expect("the glb is written");
        let contains = |n: &str| glb.windows(n.len()).any(|w| w == n.as_bytes());
        assert_eq!(&glb[..4], b"glTF");
        assert!(contains(ROW_INDEX_PROPERTY), "the row index is carried");
        // The row is numeric, so it is carried as a typed column rather than
        // as text: read it back rather than grepping the bytes for it.
        let parsed = reearth_flow_gltf::parse_gltf(&Bytes::from(glb.clone())).expect("a glb");
        let properties = reearth_flow_gltf::extract_feature_properties(&parsed).expect("metadata");
        assert_eq!(
            properties[0].get(ROW_INDEX_PROPERTY),
            Some(&serde_json::json!(4242)),
            "the row is the one it came from"
        );
        assert!(!contains("kind"), "no source attribute name");
        assert!(!contains("keep"), "no source attribute value");

        let json = glb_json(&glb);
        let ext = json["extensionsUsed"].as_array().unwrap();
        assert!(ext.iter().any(|e| e == "KHR_draco_mesh_compression"));
    }

    /// A feature holding several meshes renders all of them, as one pickable
    /// feature.
    #[test]
    fn a_collection_renders_every_member_as_one_feature() {
        let dir = tempfile::tempdir().expect("temp dir");
        let collection =
            Geometry::Euclidean3D(Euclidean3DGeometry::Collection(Collection3D::new([
                Euclidean3DGeometry::TriangularMesh(Box::new(triangle(35.0))),
                Euclidean3DGeometry::TriangularMesh(Box::new(triangle(35.5))),
            ])));
        let selected = Selected {
            row: 0,
            feature: feature("k", collection),
        };
        // Draco packs positions away from the accessor, so read the count off an
        // uncompressed render.
        let options = ViewOptions {
            draco: false,
            ..ViewOptions::default()
        };
        feature_to(dir.path(), &selected, &options);

        let json = glb_json(&std::fs::read(dir.path().join("out.glb")).unwrap());
        let accessor = json["meshes"][0]["primitives"][0]["attributes"]["POSITION"]
            .as_u64()
            .unwrap() as usize;
        assert_eq!(
            json["accessors"][accessor]["count"].as_u64(),
            Some(6),
            "both members render: three vertices each"
        );
        assert_eq!(
            json["extensions"]["EXT_structural_metadata"]["propertyTables"][0]["count"].as_u64(),
            Some(1),
            "the collection is one feature, not one per member"
        );
    }

    #[test]
    fn a_tileset_writes_a_tileset_and_content() {
        let dir = tempfile::tempdir().expect("temp dir");
        let selection: Vec<Selected> = [35.0, 35.5]
            .iter()
            .enumerate()
            .map(|(row, &lat)| Selected {
                row,
                feature: mesh_feature("k", lat),
            })
            .collect();
        let view = tileset_to(dir.path(), &selection, &ViewOptions::default());

        assert!(dir.path().join("out/tileset.json").exists());
        assert_eq!(
            view.layers[0].size_limited, None,
            "3D Tiles have no size cap"
        );
        assert!(
            view.written
                .iter()
                .any(|uri| uri.as_str().contains("/out/content/"))
        );
    }

    /// A row with nothing to draw is an error naming the row, and no glb is
    /// left behind.
    #[test]
    fn a_feature_without_geometry_is_an_error_and_writes_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = Uri::for_test(&format!("file://{}", dir.path().display()));
        let resolver = StorageResolver::new();
        let selected = Selected {
            row: 3,
            feature: Feature::from(Attributes::new()),
        };

        let error = render_feature(
            &selected,
            &ViewOptions::default(),
            &destination(&root, &resolver),
        )
        .expect_err("nothing to draw");

        assert!(matches!(error, Error::RowUndrawable { row: 3 }));
        assert!(!dir.path().join("out.glb").exists());
    }
}
