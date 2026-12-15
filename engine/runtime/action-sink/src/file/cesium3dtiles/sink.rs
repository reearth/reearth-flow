use std::{
    collections::HashMap,
    io::{BufWriter, Cursor},
    str::FromStr,
    sync::Arc,
    time, vec,
};

use indexmap::IndexMap;
use nusamai_citygml::schema::{Schema, TypeDef};
use once_cell::sync::Lazy;
use reearth_flow_common::uri::Uri;
use reearth_flow_runtime::cache::executor_cache_subdir;
use reearth_flow_runtime::event::EventHub;
use reearth_flow_runtime::executor_operation::{ExecutorContext, NodeContext};
use reearth_flow_runtime::node::{Port, Sink, SinkFactory, DEFAULT_PORT};
use reearth_flow_runtime::{errors::BoxedError, executor_operation::Context};
use reearth_flow_types::geometry as geometry_types;
use reearth_flow_types::{Attribute, AttributeValue, Expr, Feature};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;

use super::mesh::ExtractOptions;
use super::store::{FeatureStore, StoredFeature, SPILL_THRESHOLD};
use crate::errors::SinkError;

static SCHEMA_PORT: Lazy<Port> = Lazy::new(|| Port::new("schema"));

/// Serde default for flags that are on unless explicitly disabled. Also makes
/// the generated JSON schema advertise `default: true`.
fn default_true() -> bool {
    true
}

/// # Texture Codec
/// Texture image codec for the writer's atlas pages.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq, JsonSchema)]
pub enum TextureCodec {
    /// KTX2 with Basis Universal UASTC supercompression (`KHR_texture_basisu`):
    /// higher quality, larger files.
    #[serde(rename = "KTX2/UASTC")]
    Ktx2Uastc,
    /// KTX2 with Basis Universal ETC1S supercompression (`KHR_texture_basisu`):
    /// smaller files, lower quality.
    #[default]
    #[serde(rename = "KTX2/ETC1S")]
    Ktx2Etc1s,
    /// PNG, lossless with alpha.
    #[serde(rename = "PNG")]
    Png,
    /// JPEG, lossy and opaque (alpha is dropped).
    #[serde(rename = "JPEG")]
    Jpeg,
    /// Attach no textures; textured geometry falls back to its neutral colour.
    Untextured,
}

/// # Skip
/// Which output tilesets the writer leaves unwritten, by whether any of their
/// features draws a texture.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, Default, PartialEq, Eq, JsonSchema)]
pub enum Skip {
    /// Write every tileset.
    #[default]
    None,
    /// Write nothing for a tileset with a textured feature.
    IfTextured,
    /// Write nothing for a tileset with no textured feature.
    IfNoTexture,
}

#[derive(Debug, Clone, Default)]
pub struct Cesium3DTilesSinkFactory;

impl SinkFactory for Cesium3DTilesSinkFactory {
    fn name(&self) -> &str {
        "Cesium3DTilesWriter"
    }

    fn description(&self) -> &str {
        "Export Features as Cesium 3D Tiles for Web Visualization"
    }

    fn parameter_schema(&self) -> Option<schemars::schema::RootSchema> {
        Some(schemars::schema_for!(Cesium3DTilesWriterParam))
    }

    fn categories(&self) -> &[&'static str] {
        &["File"]
    }

    fn get_input_ports(&self) -> Vec<Port> {
        vec![DEFAULT_PORT.clone(), SCHEMA_PORT.clone()]
    }

    fn prepare(&self) -> Result<(), BoxedError> {
        Ok(())
    }

    fn build(
        &self,
        ctx: NodeContext,
        _event_hub: EventHub,
        _action: String,
        with: Option<HashMap<String, JsonValue>>,
    ) -> Result<Box<dyn Sink>, BoxedError> {
        let params: Cesium3DTilesWriterParam = if let Some(with) = with.clone() {
            let value: serde_json::Value = serde_json::to_value(with).map_err(|e| {
                SinkError::Cesium3DTilesWriterFactory(format!(
                    "Failed to serialize `with` parameter: {e}"
                ))
            })?;
            serde_json::from_value(value).map_err(|e| {
                SinkError::Cesium3DTilesWriterFactory(format!(
                    "Failed to deserialize `with` parameter: {e}"
                ))
            })?
        } else {
            return Err(SinkError::Cesium3DTilesWriterFactory(
                "Missing required parameter `with`".to_string(),
            )
            .into());
        };

        let expr_engine = Arc::clone(&ctx.expr_engine);
        let expr_output = &params.output;
        let output = expr_engine
            .compile(expr_output.as_ref())
            .map_err(|e| SinkError::Cesium3DTilesWriterFactory(format!("{e:?}")))?;
        let compress_output = if let Some(compress_output) = &params.compress_output {
            let compress_output = expr_engine
                .compile(compress_output.as_ref())
                .map_err(|e| SinkError::Cesium3DTilesWriterFactory(format!("{e:?}")))?;
            Some(compress_output)
        } else {
            None
        };

        let sink = Cesium3DTilesWriter {
            global_params: with,
            buffer: HashMap::new(),
            schema: Default::default(),
            current_chunk: None,
            chunk_keys: HashMap::new(),
            chunk_types: HashMap::new(),
            pending_flush: Vec::new(),
            buffered_bytes: 0,
            executor_id: uuid::Uuid::nil(),
            params: Cesium3DTilesWriterCompiledParam {
                output,
                compress_output,
                draco_compression: params.draco_compression,
                skip_unexposed_attributes: params.skip_unexposed_attributes.unwrap_or(false),
                numeric_properties_only: params.numeric_properties_only.unwrap_or(false),
                chunk_by_attribute: params.chunk_by_attribute,
                target_tile_size: params.target_tile_size,
                compute_flat_normal: params.compute_flat_normal,
                texel_size: params.texel_size,
                atlas_size: params.atlas_size,
                atlas_extrusion: params.atlas_extrusion,
                wrap_tolerance: params.wrap_tolerance,
                texture_codec: params.texture_codec,
                skip: params.skip,
            },
        };
        Ok(Box::new(sink))
    }
}

type BufferKey = (Uri, Option<Uri>); // (output, compress_output)

/// The features buffered for one output tileset.
#[derive(Debug)]
pub(super) struct TilesetBuffer {
    /// Render input of every feature with renderable geometry.
    store: FeatureStore,
    /// The type definition derived from the first feature of each type, used
    /// for types the schema port never declares.
    types: IndexMap<String, TypeDef>,
    /// Every feature received, renderable or not.
    feature_count: usize,
    /// Whether any buffered feature draws a texture.
    has_texture: bool,
}

impl TilesetBuffer {
    fn new(store_dir: &std::path::Path) -> Self {
        Self {
            store: FeatureStore::new(store_dir),
            types: IndexMap::new(),
            feature_count: 0,
            has_texture: false,
        }
    }
}

#[derive(Debug)]
pub struct Cesium3DTilesWriter {
    pub(super) global_params: Option<HashMap<String, serde_json::Value>>,
    pub(super) buffer: HashMap<BufferKey, TilesetBuffer>,
    pub(super) schema: Schema,
    // last seen chunk_by_attribute value; a change means the previous chunk is complete and can be flushed
    pub(super) current_chunk: Option<AttributeValue>,
    pub(super) chunk_keys: HashMap<AttributeValue, std::collections::HashSet<BufferKey>>,
    pub(super) chunk_types: HashMap<AttributeValue, std::collections::HashSet<String>>,
    // chunks whose data closed before every feature_type they need has a schema entry
    pub(super) pending_flush: Vec<AttributeValue>,
    pub(super) params: Cesium3DTilesWriterCompiledParam,
    /// Unflushed bytes across every buffer's store; all are flushed together
    /// once this reaches [`SPILL_THRESHOLD`], however many outputs are open.
    pub(super) buffered_bytes: usize,
    /// Execution this writer runs in; its cache directory holds the spilled
    /// feature records. Nil until the runtime sets it.
    pub(super) executor_id: uuid::Uuid,
}

/// # Cesium3DTilesWriter Parameters
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Cesium3DTilesWriterParam {
    /// # Output Path
    /// Directory path where the 3D tiles will be written
    pub(super) output: Expr,
    /// # Compressed Output Path
    /// Optional path for compressed archive output
    pub(super) compress_output: Option<Expr>,
    /// # Draco Compression
    /// Whether to compress mesh geometry with Draco, and how precisely. Defaults to
    /// enabled at the encoder's default resolution.
    #[serde(default = "default_draco_compression")]
    pub(super) draco_compression: reearth_flow_gltf::DracoCompression,
    /// # Skip unexposed Attributes
    /// Skip attributes with double underscore prefix
    pub(super) skip_unexposed_attributes: Option<bool>,
    /// # Numeric Properties Only
    /// List only numeric columns with a value range in the `properties` of tileset.json, as the
    /// 3D Tiles specification requires. When false (default), every column is listed.
    pub(super) numeric_properties_only: Option<bool>,
    /// # Chunk By Attribute
    /// An attribute name to split processing into chunks by. Features sharing a
    /// value must already be adjacent, and every feature must have it set. Each
    /// chunk's value must map to a different output path.
    pub(super) chunk_by_attribute: Option<String>,
    /// # Target Tile Size
    /// Target content size per tile, in gzipped bytes as served. Tiles are
    /// split when they'd exceed it and merged with neighbours when they'd
    /// otherwise be smaller; a single feature that alone exceeds it is kept
    /// whole (features are never clipped). A tile carries at most 15 contents,
    /// so a cell needing more than that keeps contents over the target. A
    /// value of 0 splits as far as that limit allows. Defaults to 1,048,576
    /// (1 MiB).
    pub(super) target_tile_size: Option<u64>,
    /// # Compute Flat Normals
    /// Compute per-polygon flat normals for lighting. Defaults to true.
    /// When disabled, no normals are written and the mesh is smaller, but the
    /// tile carries no lighting data (a viewer must derive flat normals itself).
    #[serde(default = "default_true")]
    pub(super) compute_flat_normal: bool,
    /// # Texel Size
    /// Target texel size in metres per pixel. Textures finer than this are
    /// downsampled to it. Defaults to 0, which keeps full texture detail.
    pub(super) texel_size: Option<f64>,
    /// # Atlas Size
    /// Maximum texture atlas dimension in pixels. Textures exceeding this spill
    /// onto additional atlas pages; a single texture larger than it is
    /// downsampled to fit. Defaults to 2048.
    #[schemars(range(min = 1, max = 65536))]
    pub(super) atlas_size: Option<u32>,
    /// # Atlas Extrusion
    /// Ring of pixels blitted around each texture region in the atlas to stop
    /// bilinear bleed between neighbouring regions. Defaults to 0 (disabled).
    /// Atlas texels farther than this many pixels (at least 1) from every
    /// polygon are cleared to black.
    #[schemars(range(max = 65536))]
    pub(super) atlas_extrusion: Option<u32>,
    /// # Wrap Tolerance
    /// How far outside 0-1 a texture coordinate may stray and still be clamped as
    /// dataset drift. Past it the texture is taken to tile and is given an atlas
    /// page of its own so the sampler can repeat it. Defaults to 0.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub(super) wrap_tolerance: Option<f64>,
    /// # Texture Codec
    /// Image codec for atlas pages. Defaults to `KTX2/ETC1S`; select
    /// `Untextured` to attach no textures.
    #[serde(default)]
    pub(super) texture_codec: TextureCodec,
    /// # Skip
    /// Leave an output tileset unwritten by whether any of its features draws a
    /// texture, whatever the texture codec. Use `IfNoTexture` on an untextured
    /// twin of a textured tileset, so the twin exists only where it differs,
    /// and `IfTextured` on a writer that covers only the tilesets with no
    /// such twin. Defaults to `None`, which writes every tileset.
    #[serde(default)]
    pub(super) skip: Skip,
}

/// Serde default for the draco parameter: compression at the encoder's default
/// resolution.
fn default_draco_compression() -> reearth_flow_gltf::DracoCompression {
    reearth_flow_gltf::DracoCompression::DEFAULT_ENABLED
}

#[derive(Debug, Clone)]
pub struct Cesium3DTilesWriterCompiledParam {
    pub(super) output: rhai::AST,
    pub(super) compress_output: Option<rhai::AST>,
    pub(super) draco_compression: reearth_flow_gltf::DracoCompression,
    pub(super) skip_unexposed_attributes: bool,
    pub(super) numeric_properties_only: bool,
    pub(super) chunk_by_attribute: Option<String>,
    pub(super) target_tile_size: Option<u64>,
    pub(super) compute_flat_normal: bool,
    pub(super) texel_size: Option<f64>,
    pub(super) atlas_size: Option<u32>,
    pub(super) atlas_extrusion: Option<u32>,
    pub(super) wrap_tolerance: Option<f64>,
    pub(super) texture_codec: TextureCodec,
    pub(super) skip: Skip,
}

impl Clone for Cesium3DTilesWriter {
    /// Buffered features are per instance; a clone starts empty.
    fn clone(&self) -> Self {
        Self {
            global_params: self.global_params.clone(),
            buffer: HashMap::new(),
            schema: self.schema.clone(),
            current_chunk: None,
            chunk_keys: HashMap::new(),
            chunk_types: HashMap::new(),
            pending_flush: Vec::new(),
            params: self.params.clone(),
            buffered_bytes: 0,
            executor_id: self.executor_id,
        }
    }
}

impl Sink for Cesium3DTilesWriter {
    fn name(&self) -> &str {
        "Cesium3DTilesWriter"
    }

    fn set_executor_id(&mut self, executor_id: uuid::Uuid) {
        self.executor_id = executor_id;
    }

    fn process(&mut self, ctx: ExecutorContext) -> Result<(), BoxedError> {
        match &ctx.port {
            port if *port == *DEFAULT_PORT => self.process_default(&ctx)?,
            port if *port == SCHEMA_PORT.clone() => self.process_schema(&ctx)?,
            port => {
                return Err(
                    SinkError::Cesium3DTilesWriter(format!("Unknown port with: {port:?}")).into(),
                )
            }
        }
        Ok(())
    }

    fn finish(&self, ctx: NodeContext) -> Result<(), BoxedError> {
        self.flush_buffer(ctx.as_context())?;
        Ok(())
    }
}

impl Cesium3DTilesWriter {
    fn process_default(&mut self, ctx: &ExecutorContext) -> crate::errors::Result<()> {
        let Some(feature_type) = &crate::schema::schema_key(&ctx.feature) else {
            return Err(SinkError::Cesium3DTilesWriter(
                "Failed to get feature type".to_string(),
            ));
        };
        let geometry = &ctx.feature.geometry;
        if geometry.is_empty() {
            return Err(SinkError::Cesium3DTilesWriter(
                "Unsupported input".to_string(),
            ));
        };
        let geometry_value = &geometry.value;
        if !matches!(
            geometry_value,
            geometry_types::GeometryValue::CityGmlGeometry(_)
        ) {
            return Err(SinkError::Cesium3DTilesWriter(
                "Unsupported input".to_string(),
            ));
        }

        let chunk = match &self.params.chunk_by_attribute {
            Some(attr) => {
                let Some(v) = ctx.feature.attributes.get(&Attribute::new(attr.clone())) else {
                    return Err(SinkError::Cesium3DTilesWriter(format!(
                        "chunkByAttribute {attr:?} is set but feature is missing that attribute"
                    )));
                };
                Some(v.clone())
            }
            None => None,
        };
        if let Some(chunk) = &chunk {
            if self.current_chunk.as_ref() != Some(chunk) {
                if let Some(prev) = self.current_chunk.take() {
                    self.maybe_flush_chunk(ctx.as_context(), &prev)?;
                }
                self.current_chunk = Some(chunk.clone());
            }
        }

        let output = self.params.output.clone();
        let scope = ctx
            .feature
            .new_scope(ctx.expr_engine.clone(), &self.global_params);
        let path = scope
            .eval_ast::<String>(&output)
            .map_err(|e| SinkError::Cesium3DTilesWriter(format!("{e:?}")))?;
        let output = Uri::from_str(path.as_str()).map_err(SinkError::cesium3dtiles_writer)?;
        let compress_output = if let Some(compress_output) = &self.params.compress_output {
            let compress_output = compress_output.clone();
            let path = scope
                .eval_ast::<String>(&compress_output)
                .map_err(|e| SinkError::Cesium3DTilesWriter(format!("{e:?}")))?;
            Some(Uri::from_str(path.as_str()).map_err(SinkError::cesium3dtiles_writer)?)
        } else {
            None
        };

        let feature = {
            let mut attrs = crate::schema::filter_and_cast_attributes(&ctx.feature, &self.schema);
            if self.params.skip_unexposed_attributes {
                attrs.retain(|k, _| !k.as_ref().starts_with("__"));
            }
            let mut feature = ctx.feature.clone();
            feature.attributes = Arc::new(attrs);
            feature.update_feature_type(feature_type.clone());
            feature
        };

        let key = (output, compress_output);
        if let Some(chunk) = &chunk {
            self.chunk_keys
                .entry(chunk.clone())
                .or_default()
                .insert(key.clone());
            self.chunk_types
                .entry(chunk.clone())
                .or_default()
                .insert(feature_type.clone());
        }
        self.buffer_feature(key, feature_type, &feature)
    }

    /// Ingest `feature` into the buffer for `key`, spilling every buffer to
    /// disk once the writer's unflushed bytes reach [`SPILL_THRESHOLD`].
    fn buffer_feature(
        &mut self,
        key: BufferKey,
        feature_type: &str,
        feature: &Feature,
    ) -> crate::errors::Result<()> {
        let executor_id = self.executor_id;
        let buffer = self.buffer.entry(key).or_insert_with(|| {
            TilesetBuffer::new(&executor_cache_subdir(executor_id, "cesium3dtiles-writer"))
        });
        buffer.feature_count += 1;
        if !buffer.types.contains_key(feature_type) {
            buffer
                .types
                .insert(feature_type.to_string(), feature.into());
        }
        let metadata = super::builder::MetadataOptions {
            skip_unexposed_attributes: self.params.skip_unexposed_attributes,
        };
        let extract = ExtractOptions {
            normals: self.params.compute_flat_normal,
            uvs: self.params.texture_codec != TextureCodec::Untextured,
            wrap_tolerance: self.params.wrap_tolerance.unwrap_or(0.0),
        };
        if let Some((bounds, stored)) = StoredFeature::ingest(feature, metadata, extract) {
            let mesh = &stored.mesh;
            buffer.has_texture |= mesh
                .polygon_material
                .iter()
                .any(|&m| mesh.materials[m as usize].base_texture.is_some());
            let before = buffer.store.buffered();
            buffer.store.push(bounds, &stored);
            self.buffered_bytes += buffer.store.buffered() - before;
            if self.buffered_bytes >= SPILL_THRESHOLD {
                self.spill()?;
            }
        }
        Ok(())
    }

    /// Flush every buffer's records to disk.
    fn spill(&mut self) -> crate::errors::Result<()> {
        for buffer in self.buffer.values_mut() {
            buffer
                .store
                .flush()
                .map_err(SinkError::cesium3dtiles_writer)?;
        }
        self.buffered_bytes = 0;
        Ok(())
    }

    fn chunk_ready(&self, chunk: &AttributeValue) -> bool {
        if self.schema.types.is_empty() {
            // schema port never wired for this workflow (or hasn't sent anything yet) —
            // don't block flushing on it, otherwise nothing would ever flush incrementally
            return true;
        }
        self.chunk_types
            .get(chunk)
            .map(|types| {
                types
                    .iter()
                    .all(|feature_type| self.schema.types.contains_key(feature_type))
            })
            .unwrap_or(true)
    }

    fn maybe_flush_chunk(
        &mut self,
        ctx: Context,
        chunk: &AttributeValue,
    ) -> crate::errors::Result<()> {
        if self.chunk_ready(chunk) {
            self.flush_chunk(ctx, chunk)
        } else {
            self.pending_flush.push(chunk.clone());
            Ok(())
        }
    }

    fn retry_pending_flush(&mut self, ctx: Context) -> crate::errors::Result<()> {
        let ready: Vec<AttributeValue> = self
            .pending_flush
            .iter()
            .filter(|c| self.chunk_ready(c))
            .cloned()
            .collect();
        for c in ready {
            self.pending_flush.retain(|x| x != &c);
            self.flush_chunk(ctx.clone(), &c)?;
        }
        Ok(())
    }

    fn flush_chunk(&mut self, ctx: Context, chunk: &AttributeValue) -> crate::errors::Result<()> {
        self.chunk_types.remove(chunk);
        let Some(keys) = self.chunk_keys.remove(chunk) else {
            return Ok(());
        };
        for key in keys {
            let Some(buffer) = self.buffer.remove(&key) else {
                continue;
            };
            self.buffered_bytes -= buffer.store.buffered();
            let (output, compress_output) = key;
            self.write(ctx.clone(), &buffer, &output, &compress_output)?;
        }
        Ok(())
    }

    fn process_schema(&mut self, ctx: &ExecutorContext) -> crate::errors::Result<()> {
        let feature = &ctx.feature;
        let Some(feature_type) = &feature.feature_type() else {
            return Err(SinkError::Cesium3DTilesWriter(
                "Failed to get feature type".to_string(),
            ));
        };

        let mut sanitized_feature = feature.clone();
        sanitized_feature.attributes = Arc::new(
            sanitized_feature
                .attributes
                .iter()
                .filter(|(k, _)| {
                    !self.params.skip_unexposed_attributes || !k.as_ref().starts_with("__")
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );

        let typedef: TypeDef = (&sanitized_feature).into();
        self.schema.types.insert(feature_type.clone(), typedef);
        if !self.pending_flush.is_empty() {
            self.retry_pending_flush(ctx.as_context())?;
        }
        Ok(())
    }

    fn flush_buffer(&self, ctx: Context) -> crate::errors::Result<()> {
        for ((output, compress_output), buffer) in &self.buffer {
            self.write(ctx.clone(), buffer, output, compress_output)?;
        }
        Ok(())
    }

    fn write(
        &self,
        ctx: Context,
        buffer: &TilesetBuffer,
        output: &Uri,
        compress_output: &Option<Uri>,
    ) -> crate::errors::Result<()> {
        let skip_reason = match (self.params.skip, buffer.has_texture) {
            (Skip::IfTextured, true) => Some("textured features"),
            (Skip::IfNoTexture, false) => Some("no textured features"),
            _ => None,
        };
        if let Some(reason) = skip_reason {
            ctx.event_hub.info_log(
                None,
                format!(
                    "Skip Cesium3DTilesWriter: {}. feature length = {}, output = {}",
                    reason, buffer.feature_count, output
                ),
            );
            return Ok(());
        }
        ctx.event_hub.info_log(
            None,
            format!(
                "Start Cesium3DTilesWriter. feature length = {}, spilled bytes = {}, output = {}",
                buffer.feature_count,
                buffer.store.bytes(),
                output
            ),
        );
        let mut schema: Schema = self.schema.clone();
        for (feature_type, typedef) in &buffer.types {
            if !schema.types.contains_key(feature_type) {
                schema.types.insert(feature_type.clone(), typedef.clone());
            }
        }

        let render = super::builder::RenderOptions {
            draco: self.params.draco_compression,
            compute_flat_normal: self.params.compute_flat_normal,
            texel_size: self.params.texel_size.unwrap_or(0.0),
            atlas_size: self.params.atlas_size.unwrap_or(2048),
            atlas_extrusion: self.params.atlas_extrusion.unwrap_or(0),
            texture_codec: self.params.texture_codec,
            numeric_properties_only: self.params.numeric_properties_only,
        };
        let target_tile_size = self.params.target_tile_size.unwrap_or(1_048_576);

        let storage = ctx
            .storage_resolver
            .resolve(output)
            .map_err(crate::errors::SinkError::cesium3dtiles_writer)?;
        let write_tile = |relative_path: String, bytes: Vec<u8>| -> crate::errors::Result<()> {
            let path = output.path().join(std::path::Path::new(&relative_path));
            storage
                .put_sync(std::path::Path::new(&path), bytes::Bytes::from(bytes))
                .map_err(crate::errors::SinkError::cesium3dtiles_writer)
        };

        let now = time::Instant::now();
        let built =
            super::builder::build(&buffer.store, &schema, target_tile_size, render, write_tile)?;
        for (relative_path, bytes) in built.subtrees {
            write_tile(relative_path, bytes)?;
        }
        write_tile("tileset.json".to_string(), built.tileset_json.into_bytes())?;
        ctx.event_hub.info_log(
            None,
            format!(
                "Finish Cesium3DTilesWriter. feature length = {}, tile count = {}, spilled bytes = {}, elapsed = {:?}, output = {}",
                buffer.feature_count,
                built.tile_count,
                buffer.store.bytes(),
                now.elapsed(),
                output
            ),
        );

        if let Some(compress_output) = compress_output {
            if let Ok(storage) = ctx.storage_resolver.resolve(compress_output) {
                let now = time::Instant::now();
                let buffer = Vec::new();
                let mut cursor = Cursor::new(buffer);
                let writer = BufWriter::new(&mut cursor);
                let zip_result = reearth_flow_common::zip::write(writer, output.path().as_path())
                    .map_err(|e| crate::errors::SinkError::cesium3dtiles_writer(e.to_string()));
                match zip_result {
                    Ok(_) => {
                        match storage
                            .put_sync(
                                compress_output.path().as_path(),
                                bytes::Bytes::from(cursor.into_inner()),
                            )
                            .map_err(crate::errors::SinkError::cesium3dtiles_writer)
                        {
                            Ok(_) => {
                                if let Err(e) = std::fs::remove_dir_all(output.path().as_path()) {
                                    ctx.event_hub.error_log(
                                        None,
                                        format!("Failed to remove directory with error = {e:?}"),
                                    );
                                }
                            }
                            Err(e) => {
                                ctx.event_hub.error_log(
                                    None,
                                    format!("Failed to write zip file with error = {e:?}"),
                                );
                            }
                        }
                    }
                    Err(e) => {
                        ctx.event_hub.error_log(
                            None,
                            format!("Failed to write zip file with error = {e:?}"),
                        );
                    }
                }
                ctx.event_hub.info_log(
                    None,
                    format!(
                        "Finish write zip file. elapsed = {:?}, output = {}",
                        now.elapsed(),
                        output
                    ),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::cesium3dtiles::builder::tests::attributed_feature;
    use reearth_flow_runtime::cache::executor_cache_dir;

    fn writer(executor_id: uuid::Uuid) -> Cesium3DTilesWriter {
        Cesium3DTilesWriter {
            global_params: None,
            buffer: HashMap::new(),
            schema: Schema::default(),
            current_chunk: None,
            chunk_keys: HashMap::new(),
            chunk_types: HashMap::new(),
            pending_flush: Vec::new(),
            params: Cesium3DTilesWriterCompiledParam {
                output: rhai::Engine::new().compile("\"out\"").unwrap(),
                compress_output: None,
                draco_compression: reearth_flow_gltf::DracoCompression::Disabled,
                skip_unexposed_attributes: false,
                numeric_properties_only: false,
                chunk_by_attribute: None,
                target_tile_size: None,
                compute_flat_normal: false,
                texel_size: None,
                atlas_size: None,
                atlas_extrusion: None,
                wrap_tolerance: None,
                texture_codec: TextureCodec::Untextured,
                skip: Skip::None,
            },
            buffered_bytes: 0,
            executor_id,
        }
    }

    fn key(i: usize) -> BufferKey {
        (Uri::from_str(&format!("file:///out/{i}")).unwrap(), None)
    }

    // Outputs that each stay under the threshold still spill once they
    // buffer it together.
    #[test]
    fn buffers_spill_together_at_the_writer_wide_threshold() {
        let executor_id = uuid::Uuid::new_v4();
        let mut writer = writer(executor_id);
        let payload = "x".repeat(SPILL_THRESHOLD / 3 + 1);
        let feature = attributed_feature(35.68, 139.76, &[("payload", &payload)]);

        for i in 0..2 {
            writer.buffer_feature(key(i), "Feature", &feature).unwrap();
        }
        let buffered: usize = writer.buffer.values().map(|b| b.store.buffered()).sum();
        assert!(buffered < SPILL_THRESHOLD);
        assert_eq!(writer.buffered_bytes, buffered);

        writer.buffer_feature(key(2), "Feature", &feature).unwrap();
        assert_eq!(writer.buffered_bytes, 0);
        for buffer in writer.buffer.values() {
            assert_eq!(buffer.store.buffered(), 0);
            assert!(buffer.store.bytes() > 0);
        }

        drop(writer);
        let _ = std::fs::remove_dir_all(executor_cache_dir(executor_id));
    }

    /// [`attributed_feature`] whose one polygon draws a texture. The image
    /// need not exist: whether a feature is textured is decided at ingest.
    fn textured_feature(lat: f64, lon: f64) -> Feature {
        let mut feature = attributed_feature(lat, lon, &[]);
        let geometry_types::GeometryValue::CityGmlGeometry(city_gml) =
            &mut feature.geometry_mut().value
        else {
            unreachable!("attributed_feature is CityGML");
        };
        city_gml.textures = vec![reearth_flow_types::material::Texture {
            uri: url::Url::parse("file:///nonexistent/texture.png").unwrap(),
        }];
        city_gml.polygon_textures = vec![Some(0)];
        feature
    }

    /// Buffer each `(dir, features)` group as its own output tileset under
    /// `root`, flush them all, and report which tilesets were written.
    fn written_tilesets(skip: Skip, groups: &[(&str, Vec<Feature>)]) -> Vec<(String, bool)> {
        let executor_id = uuid::Uuid::new_v4();
        let mut writer = writer(executor_id);
        writer.params.skip = skip;
        let root = tempfile::TempDir::new().unwrap();
        for (dir, features) in groups {
            let output = Uri::for_test(&format!("file://{}", root.path().join(dir).display()));
            for feature in features {
                writer
                    .buffer_feature((output.clone(), None), "Feature", feature)
                    .unwrap();
            }
        }
        writer
            .flush_buffer(NodeContext::default().as_context())
            .unwrap();
        let written = groups
            .iter()
            .map(|(dir, _)| {
                let exists = root.path().join(dir).join("tileset.json").exists();
                (dir.to_string(), exists)
            })
            .collect();
        drop(writer);
        let _ = std::fs::remove_dir_all(executor_cache_dir(executor_id));
        written
    }

    /// A tileset with no textured feature and one with a single textured
    /// feature among plain ones.
    fn plain_and_mixed() -> Vec<(&'static str, Vec<Feature>)> {
        vec![
            ("plain", vec![attributed_feature(35.68, 139.76, &[])]),
            (
                "mixed",
                vec![
                    attributed_feature(35.68, 139.76, &[]),
                    textured_feature(35.69, 139.77),
                ],
            ),
        ]
    }

    fn written(plain: bool, mixed: bool) -> Vec<(String, bool)> {
        vec![("plain".to_string(), plain), ("mixed".to_string(), mixed)]
    }

    #[test]
    fn skip_none_writes_every_tileset() {
        assert_eq!(
            written_tilesets(Skip::None, &plain_and_mixed()),
            written(true, true)
        );
    }

    // One textured feature is enough to make a tileset textured.
    #[test]
    fn skip_if_no_texture_drops_only_untextured_tilesets() {
        assert_eq!(
            written_tilesets(Skip::IfNoTexture, &plain_and_mixed()),
            written(false, true)
        );
    }

    // The test writer is `Untextured`: the skip goes by the features, not by
    // what the writer attaches.
    #[test]
    fn skip_if_textured_drops_only_textured_tilesets() {
        assert_eq!(
            written_tilesets(Skip::IfTextured, &plain_and_mixed()),
            written(true, false)
        );
    }
}
