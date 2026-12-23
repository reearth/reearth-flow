pub mod attribute_keys;
pub mod classes;
/// Loose files or a zip archive.
pub mod destination;
pub mod hierarchy;
/// The converter→writer seam. Shared and unconditional.
pub mod model;
/// Nested property values checked against their content models.
mod nested;
pub mod placement;
pub mod properties;
/// Writing one `gml:Polygon` once and referencing it everywhere else.
pub mod shared;
/// The tables that differ between CityGML versions.
mod version;
pub mod writer;

// One module name, two files, so no call site needs a `cfg`.
#[cfg(not(feature = "new-geometry"))]
pub mod converter;
#[cfg(feature = "new-geometry")]
#[path = "citygml/converter_next.rs"]
pub mod converter;

// No legacy counterpart: the legacy reader flattens palettes itself.
#[cfg(feature = "new-geometry")]
mod appearance_next;

/// Terrain rules: which geometry a `dem:TINRelief` can hold, and which classes are relief.
#[cfg(feature = "new-geometry")]
mod relief;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::BufWriter;
use std::str::FromStr;
use std::sync::Arc;

use bytes::Bytes;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
pub use reearth_flow_citygml::schema::CityGmlVersion;
use reearth_flow_citygml::schema::{AdeSource, QName, SchemaSet};
use reearth_flow_common::uri::Uri;
use reearth_flow_diagnostics::{Diagnostic, DiagnosticDraft, ErrorCode};
use reearth_flow_runtime::diagnostics::NodeDiagnosticsHandle;
use reearth_flow_runtime::errors::BoxedError;
use reearth_flow_runtime::event::EventHub;
use reearth_flow_runtime::executor_operation::{ExecutorContext, NodeContext};
use reearth_flow_runtime::node::{FEATURES_PORT, Port, Sink, SinkFactory};
use reearth_flow_storage::resolve::StorageResolver;
use reearth_flow_types::conversion::CrsCoverage;
use reearth_flow_types::lod::LodMask;
use reearth_flow_types::{
    AttributeValue, Attributes, CITYGML_ROOT_GML_ID_KEY, CITYGML_VERSION_KEY, Code, CompiledCode,
    Feature,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::errors::SinkError;
use attribute_keys::{AttributeKeys, ResolvedKeys};
use classes::{CityClass, ClassResolver, Prefixes};
use destination::{ArchiveWriter, Destination, FinishedArchive};
use hierarchy::{
    ContainmentProperties, FeatureObjects, FeatureParts, TopLevel, TreeObject,
    build_feature_objects,
};
use model::{
    AppearanceBundle, BoundingEnvelope, ConvertedCityObject, ObjectNode, POINT_CLOUD_OMISSION,
    TextureRef, TextureSource,
};
use placement::Placed;
use properties::{Skip, XmlProperty};
use writer::{CityGmlXmlWriter, SettledNode, settle_tree};

/// Whether `code` says why a feature was not written, so it is reported even
/// then, alongside `CitygmlEmptyGeometry` for a feature whose only terrain was
/// rejected.
fn explains_not_written(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::CitygmlDuplicateObjectNotWritten
            | ErrorCode::CitygmlTinNotTriangles
            | ErrorCode::CitygmlTinNotSurface
            | ErrorCode::CitygmlReliefFeatureGeometry
    )
}

/// Write `features` as CityGML to `output`, with their CityGML properties,
/// staging the texture images and codelists the document references alongside.
///
/// Shared by the `CityGmlWriter` sink and the `Feature Writer` processor.
///
/// Every feature is converted before the header is written: `srsName` and
/// `gml:boundedBy` are folded over the coordinates that actually reach the file,
/// at the cost of holding converted geometry alongside the buffered features.
///
/// Classes resolve against `schema` through `prefixes`, and properties are
/// built and placed through the same two; `ade_locations` pairs
/// each ADE namespace with the location the output declares for it. The version
/// written is `prefixes`', and a writer with no ADEs passes [`core_schema`] of it,
/// [`Prefixes::for_version`] and none.
#[allow(clippy::too_many_arguments)]
pub fn write_citygml_to_storage(
    output: &Uri,
    sandbox_root: &Uri,
    features: &[Feature],
    lod_mask: &LodMask,
    keys: &ResolvedKeys,
    epsg_code: Option<u32>,
    pretty_print: bool,
    storage_resolver: &Arc<StorageResolver>,
    diagnostics: Option<&NodeDiagnosticsHandle>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    ade_locations: &[(String, String)],
) -> Result<(), SinkError> {
    write_citygml(
        &Destination::Storage {
            output,
            sandbox_root,
        },
        features,
        lod_mask,
        keys,
        epsg_code,
        pretty_print,
        storage_resolver,
        diagnostics,
        schema,
        prefixes,
        ade_locations,
    )
}

/// [`write_citygml_to_storage`] to any [`Destination`]: loose in storage, or
/// as one document of a zip archive, its staged files beside it there.
///
/// Nothing is written when no document is, so an archive that receives no
/// document stays empty.
#[allow(clippy::too_many_arguments)]
pub fn write_citygml(
    destination: &Destination,
    features: &[Feature],
    lod_mask: &LodMask,
    keys: &ResolvedKeys,
    epsg_code: Option<u32>,
    pretty_print: bool,
    storage_resolver: &Arc<StorageResolver>,
    diagnostics: Option<&NodeDiagnosticsHandle>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    ade_locations: &[(String, String)],
) -> Result<(), SinkError> {
    write_citygml_documents(
        std::slice::from_ref(destination),
        &vec![Some(0); features.len()],
        &mut NoEvents,
        features,
        lod_mask,
        keys,
        epsg_code,
        pretty_print,
        storage_resolver,
        diagnostics,
        schema,
        prefixes,
        ade_locations,
    )
}

/// What [`write_citygml_documents`] tells its caller as it goes.
pub trait DocumentEvents {
    /// A top-level feature given no document, once per feature and before any
    /// document is written: its tree is left out unless this fails the write.
    fn unplaced(&mut self, _feature: usize) -> Result<(), SinkError> {
        Ok(())
    }

    /// Per document, whether any tree is written to it, once every tree is
    /// assigned and before any document is written. A document only nested
    /// objects were given receives none, as they go with their parents.
    fn assigned(&mut self, _receives: &[bool]) -> Result<(), SinkError> {
        Ok(())
    }

    /// A document was written, or found to receive nothing, so an archive can
    /// be finished as soon as its last document is.
    fn done(&mut self, _document: usize) -> Result<(), SinkError> {
        Ok(())
    }
}

/// [`DocumentEvents`] that need nothing done.
pub struct NoEvents;

impl DocumentEvents for NoEvents {}

/// [`write_citygml`] to several documents: `document_of[i]` is the index in
/// `destinations` of the document feature `i` was given.
///
/// The features are converted and joined as one, so a feature nested into
/// another object goes with that object's tree, whichever document the tree's
/// top-level feature was given: a wall surface stays with its building, and
/// an object of a feature that cannot be nested goes with that feature. Each
/// document then gets its own `gml:boundedBy`, `srsName`, `gml:id`s and staged
/// folders, folded over its own trees only. A document no tree reaches is not
/// written.
///
/// A feature given no document, `None` in `document_of`, follows the
/// object it is nested into like any other, and is told to `events` when it
/// is top-level. Documents are written in index order; see
/// [`DocumentEvents`] for what is told when.
#[allow(clippy::too_many_arguments)]
pub fn write_citygml_documents(
    destinations: &[Destination],
    document_of: &[Option<usize>],
    events: &mut dyn DocumentEvents,
    features: &[Feature],
    lod_mask: &LodMask,
    keys: &ResolvedKeys,
    epsg_code: Option<u32>,
    pretty_print: bool,
    storage_resolver: &Arc<StorageResolver>,
    diagnostics: Option<&NodeDiagnosticsHandle>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    ade_locations: &[(String, String)],
) -> Result<(), SinkError> {
    debug_assert_eq!(document_of.len(), features.len());
    debug_assert_eq!(schema.version(), prefixes.version());
    if features.is_empty() {
        return Ok(());
    }

    // The writer's own inputs are top-level pipeline data, not properties. A map
    // named by `cityGmlAttributes` holds only the source's properties, so none of
    // those top-level names may remove anything from it.
    let excluded: HashSet<&str> = match keys.city_gml_attributes {
        Some(_) => HashSet::new(),
        None => [
            keys.feature_type.as_str(),
            keys.gml_id.as_str(),
            keys.lod.as_str(),
            keys.gml_property_name.as_str(),
            keys.parent_gml_id.as_str(),
        ]
        .into_iter()
        .collect(),
    };

    let mut converted: Vec<ConvertedCityObject> = Vec::with_capacity(features.len());
    let mut objects: Vec<FeatureObjects> = Vec::with_capacity(features.len());
    // The run summary counts each report as one affected feature, so each
    // feature is reported once per code, wherever in its tree the code came
    // from.
    let mut feature_codes: Vec<HashSet<ErrorCode>> = Vec::with_capacity(features.len());
    // Per feature, the codelist URLs its properties may reference that can be
    // staged.
    let mut stageable: Vec<Vec<String>> = Vec::with_capacity(features.len());
    let mut classes = ClassResolver::new(prefixes, schema);
    let mut containment = ContainmentProperties::default();
    // The features that lost content a CityGML 3.0 document does not hold yet,
    // reported once each after every document is written.
    let mut not_yet_written_in_3_0: BTreeSet<usize> = BTreeSet::new();
    let mut appearance_not_written = BTreeSet::new();
    // A 3.0 write leaves out every tree holding a feature the CityGML 2 Reader
    // produced. Features no CityGML reader stamped are never left out this way.
    let leaves_out_2_0 = prefixes.version() == CityGmlVersion::V3;
    let marked: Vec<bool> = features
        .iter()
        .map(|feature| leaves_out_2_0 && read_as_2_0(feature))
        .collect();

    for (source, feature) in features.iter().enumerate() {
        let mut object = converter::convert_city_object(feature, lod_mask, keys, diagnostics)?;
        if prefixes.version() == CityGmlVersion::V3
            && object
                .omissions
                .iter()
                .any(|omission| omission.geometry == POINT_CLOUD_OMISSION)
        {
            not_yet_written_in_3_0.insert(source);
        }

        if !object.omissions.is_empty() {
            let omitted = object
                .omissions
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            tracing::warn!(
                feature_id = %feature.id,
                "{}: {omitted}",
                CityGmlWriterFactory::of(prefixes.version()).action_name()
            );
        }

        // Every feature is built, as one without geometry of its own may
        // still be written as the parent of features joined into it.
        let mut codes: HashSet<ErrorCode> = HashSet::new();
        // Only a source `gml:id` is offered as a candidate. The engine's own
        // feature id is a per-run UUID, so it would make the output
        // nondeterministic, and a minted id would be indistinguishable from
        // a real one like `bldg_<uuid>`, which is precisely the shape PLATEAU
        // uses. `claim_gml_id` mints a stable `<prefix>_<n>` instead.
        let (class, gml_id) = city_object_identity(feature, keys, &mut classes, &mut codes);
        let properties = place_properties(
            feature,
            &class,
            keys,
            &excluded,
            schema,
            prefixes,
            &mut containment,
            &mut codes,
        );
        let parts = FeatureParts {
            source,
            class,
            // The root's id is written as given, so it is only ever the
            // feature's own resolved `gml:id`.
            gml_id,
            parent_key: parent_key(feature, keys),
            document_root: feature
                .get(CITYGML_ROOT_GML_ID_KEY)
                .and_then(|value| value.as_string()),
            geometries: std::mem::take(&mut object.geometries),
            properties: properties.placed,
            tree: properties.tree,
            referenced: properties.referenced,
            data_owners: properties.data_owners,
            extracted: properties.extracted,
        };
        let mut built = build_feature_objects(parts, schema, prefixes, &mut classes);
        codes.extend(std::mem::take(&mut built.reports));

        converted.push(object);
        objects.push(built);
        feature_codes.push(codes);
        stageable.push(properties.code_spaces);
    }

    let unplaced: Vec<bool> = document_of.iter().map(Option::is_none).collect();
    let mut only_2_0 = vec![false; features.len()];
    // The trees a 3.0 write leaves out as 2.0 content, and the copies stamped
    // 2.0 that a first join left out, each reported as 2.0 content.
    let mut left_out_2_0: Vec<TopLevel> = Vec::new();
    let mut copies_2_0: Vec<usize> = Vec::new();
    if marked.contains(&true) {
        let first = hierarchy::join(objects.clone(), schema, prefixes, &unplaced, &only_2_0);
        (left_out_2_0, copies_2_0) = leave_out_2_0(first, &objects, &marked, &mut only_2_0);
    }
    // The features of 2.0 content are not given to this join, so its copy
    // choice only weighs features that can be written.
    let joined = hierarchy::join(objects, schema, prefixes, &unplaced, &only_2_0);
    // Terrain that cannot be written is rejected here, before the gate below
    // decides which trees have geometry and whether there is a document.
    #[cfg(feature = "new-geometry")]
    let joined = {
        let mut joined = joined;
        let rejected = relief::settle_terrain(&mut joined.top, schema, prefixes);
        joined.reports.extend(rejected);
        joined
    };

    // A feature's own object is written when the tree it ends up in has
    // geometry; its orphans are always written.
    let mut root_written = vec![false; features.len()];
    let mut written = vec![false; features.len()];
    let mut trees: Vec<TopLevel> = Vec::new();
    for tree in joined.top {
        // A group is its membership: it is written with or without geometry.
        #[cfg(feature = "new-geometry")]
        let group = hierarchy::is_group(schema, prefixes, &tree.object.class.element);
        #[cfg(not(feature = "new-geometry"))]
        let group = false;
        if !tree.orphan && !group && !tree.object.has_geometry() {
            continue;
        }
        for &source in &tree.roots {
            root_written[source] = true;
            written[source] = true;
        }
        written[tree.object.source] = true;
        trees.push(tree);
    }
    not_yet_written_in_3_0.retain(|&source| !only_2_0[source]);

    if let Some(diagnostics) = diagnostics {
        for (source, code) in joined.reports {
            feature_codes[source].insert(code);
        }
        let roots_2_0: BTreeSet<usize> = left_out_2_0
            .iter()
            .map(|tree| tree.object.source)
            .chain(copies_2_0)
            .collect();
        for source in roots_2_0 {
            diagnostics.report_warn(ErrorCode::CitygmlV2ContentInV3, Some(features[source].id));
        }
        for (source, (feature, codes)) in features.iter().zip(feature_codes).enumerate() {
            if only_2_0[source] {
                continue;
            }
            // A feature left out whole as a copy is reported as that, and
            // nothing else: what it holds is written with the first copy. One
            // that only lost a nested copy is still reported when it is not
            // written.
            #[cfg(feature = "new-geometry")]
            let copy = joined.copies[source];
            for code in codes {
                // A feature that is not written reports only that, as before
                // the join; a copy left out, or terrain rejected, is reported
                // either way, as it can be why.
                if written[source] || explains_not_written(code) {
                    diagnostics.report_warn(code, Some(feature.id));
                }
            }
            // The legacy converter reports this itself, as only it can tell
            // geometry that is not CityGML from none at all.
            #[cfg(feature = "new-geometry")]
            if !root_written[source] && !copy {
                diagnostics.report_drop(
                    ErrorCode::CitygmlEmptyGeometry,
                    Some(feature.id),
                    Some(feature.has_geometry()),
                );
            }
        }
    }

    // A tree left out as 2.0 content still reaches its document, so a document
    // only such trees reach is still written, without them.
    let left_out_2_0: Vec<TopLevel> = left_out_2_0
        .into_iter()
        .filter(|tree| tree.orphan || tree.object.has_geometry())
        .collect();
    // Each tree goes to the document its owner was given: a top-level
    // feature's tree with the features joined into it, and an orphan with the
    // tree its feature was joined into, however deep.
    let owner = hierarchy::owners(
        trees
            .iter()
            .chain(&left_out_2_0)
            .map(|tree| (tree.object.source, tree.roots.as_slice())),
        features.len(),
    );
    let mut documents: Vec<Vec<TopLevel>> = destinations.iter().map(|_| Vec::new()).collect();
    let mut receives = vec![false; destinations.len()];
    let mut reported = vec![false; features.len()];
    let mut place = |source: usize| -> Result<Option<usize>, SinkError> {
        let root = owner[source];
        match document_of[root] {
            Some(document) => {
                receives[document] = true;
                Ok(Some(document))
            }
            None => {
                if !reported[root] {
                    reported[root] = true;
                    events.unplaced(root)?;
                }
                Ok(None)
            }
        }
    };
    for tree in trees {
        if let Some(document) = place(tree.object.source)? {
            documents[document].push(tree);
        }
    }
    for tree in &left_out_2_0 {
        place(tree.object.source)?;
    }
    events.assigned(&receives)?;

    // Indexed by feature, which is each object's source.
    let appearances: Vec<Option<&AppearanceBundle>> = converted
        .iter()
        .map(|object| {
            object
                .appearance
                .has_content()
                .then_some(&object.appearance)
        })
        .collect();

    // The first feature given each document, which the legacy `srsName`
    // falls back to, as it fell back to the first feature of the only one.
    let mut first_given: Vec<Option<usize>> = vec![None; destinations.len()];
    for (feature, document) in document_of.iter().enumerate() {
        if let Some(document) = document {
            first_given[*document].get_or_insert(feature);
        }
    }

    for (document, (destination, trees)) in destinations.iter().zip(documents).enumerate() {
        // Every feature given this document was filtered out, held nothing
        // writable or was joined into another document's tree: no document.
        if !receives[document] {
            events.done(document)?;
            continue;
        }
        let first = &features[first_given[document].unwrap_or(0)];
        // The features that reach this document, in feature order, so textures
        // are de-duplicated in the order a single document would see them.
        let mut written: Vec<usize> = Vec::new();
        let mut top: Vec<ObjectNode> = Vec::with_capacity(trees.len());
        for tree in trees {
            written.extend(tree.roots);
            written.push(tree.object.source);
            top.push(tree.object);
        }
        written.sort_unstable();
        written.dedup();

        // Settling drops entries on its own, so the envelope, `srsName` and
        // staged images are folded over the settled trees. The writer needs the
        // `srsName` those folds decide when it is built, so settling comes first.
        let mut settled: Vec<SettledNode> = Vec::with_capacity(top.len());
        let mut outcomes: Vec<writer::WriteOutcome> = Vec::with_capacity(top.len());
        for object in top {
            let (tree, outcome) = settle_tree(object, schema, prefixes)?;
            match tree {
                Some(tree) => {
                    settled.push(tree);
                    outcomes.push(outcome);
                }
                // A tree the version leaves out whole is counted and not written.
                None => not_yet_written_in_3_0.extend(outcome.not_yet_written_in_3_0.into_keys()),
            }
        }

        // Folded over the features that reach the file only: a copy the join
        // left out may hold another CRS, a wider extent or a texture the
        // document never references.
        let mut envelope: Option<BoundingEnvelope> = None;
        #[cfg_attr(feature = "new-geometry", allow(unused_mut))]
        let mut crs = CrsCoverage::default();
        #[cfg(not(feature = "new-geometry"))]
        for object in written.iter().map(|&source| &converted[source]) {
            if let Some(object_envelope) = &object.envelope {
                match &mut envelope {
                    Some(existing) => existing.merge(object_envelope),
                    None => envelope = Some(object_envelope.clone()),
                }
            }
            crs = crs.and(object.crs);
        }

        // The source keys of the objects this document writes, and every id
        // its links name. Both come out of one pass: the envelope below and
        // the link reservation further down must agree on what the document
        // writes, so they read the same two sets rather than each building
        // their own.
        #[cfg(feature = "new-geometry")]
        let (written_keys, link_targets): (HashSet<String>, Vec<String>) = {
            let mut keys = HashSet::new();
            let mut targets = Vec::new();
            for object in &settled {
                collect_links(object, prefixes, &mut keys, &mut targets);
            }
            (keys, targets)
        };

        // Over the geometry the trees write, not each feature's own: a group's
        // feature also carries its members' geometry, which is written where
        // the members live, or nowhere when they are not in the document.
        #[cfg(feature = "new-geometry")]
        let mut referenced_textures: HashSet<String> = HashSet::new();
        #[cfg(feature = "new-geometry")]
        for object in &settled {
            let writes =
                |entry: &model::GeometryEntry| writes_entry(entry, &written_keys, schema, prefixes);
            fold_tree_envelope(object, &writes, &mut envelope);
            // The `srsName` answers for the coordinates the file carries, so a
            // member's CRS counts only where the member's geometry is written.
            fold_tree_crs(object, &writes, &mut crs);
            // Likewise an image: staging is strict, so an unreadable one must
            // not fail a document that never names it.
            fold_tree_textures(object, &converted, &writes, &mut referenced_textures);
        }

        // In feature order, so one image shared by several features is staged
        // once and under the first key a single document would see.
        let mut textures: Vec<TextureRef> = Vec::new();
        let mut texture_keys: HashSet<String> = HashSet::new();
        for object in written.iter().map(|&source| &converted[source]) {
            for texture in &object.textures {
                #[cfg(feature = "new-geometry")]
                if !referenced_textures.contains(&texture.key) {
                    continue;
                }
                if texture_keys.insert(texture.key.clone()) {
                    textures.push(texture.clone());
                }
            }
        }

        // An object the version leaves out references no codelist, so none of
        // its code spaces is staged.
        let mut code_spaces: Vec<String> = Vec::new();
        for object in &settled {
            for_each_property(object, &mut |source, property| {
                collect_code_spaces(property, &stageable[source], &mut code_spaces)
            });
        }

        let srs_name = converter::srs_name(std::slice::from_ref(first), epsg_code, crs)?;
        let uri_remap = stage_textures_to(
            &textures,
            destination,
            storage_resolver,
            converter::STRICT_TEXTURE_STAGING,
        )?;
        let code_space_remap =
            stage_codelists(&code_spaces, destination, storage_resolver, diagnostics)?;
        for object in &mut settled {
            for_each_property_mut(object, &mut |property| {
                remap_code_spaces(property, &code_space_remap)
            });
        }
        let mut lod1_surfaces_dropped: BTreeMap<usize, usize> = BTreeMap::new();
        let mut geometry_not_written: BTreeMap<usize, usize> = BTreeMap::new();
        let mut tin_appearance_dropped: BTreeMap<usize, usize> = BTreeMap::new();

        let buffer_size = (written.len() * 4096).clamp(32 * 1024, 512 * 1024);
        let mut xml_buffer = Vec::with_capacity(buffer_size);
        {
            let buf_writer = BufWriter::with_capacity(buffer_size, &mut xml_buffer);
            let mut xml_writer = CityGmlXmlWriter::new(buf_writer, pretty_print, srs_name);
            xml_writer.set_uri_remap(uri_remap);
            xml_writer.set_schema(schema, prefixes.clone());

            if settled
                .iter()
                .any(|object| writes_group(object, schema, prefixes))
            {
                xml_writer.declare_groups();
            }

            // Every object's id is settled before anything is written, so a
            // link can name an object written after it, as a group's members
            // are. The ids links name that no written object has are kept off
            // first, so the writer never mints one for an object the link does
            // not mean.
            #[cfg(feature = "new-geometry")]
            {
                for target in link_targets
                    .iter()
                    .filter(|target| !written_keys.contains(*target))
                {
                    xml_writer.reserve_link_target(target);
                }
                let claimed = xml_writer.claim_object_ids(&mut settled, &link_targets);
                let mut unresolved = std::collections::BTreeSet::new();
                let mut ambiguous = std::collections::BTreeSet::new();
                for object in &mut settled {
                    resolve_links(object, &claimed, prefixes, &mut |source, kept| {
                        match kept {
                            LinkKept::NotWritten => unresolved.insert(source),
                            LinkKept::Ambiguous => ambiguous.insert(source),
                        };
                    });
                }
                if let Some(diagnostics) = diagnostics {
                    for source in unresolved {
                        diagnostics.report_warn(
                            ErrorCode::CitygmlLinkTargetNotWritten,
                            Some(features[source].id),
                        );
                    }
                    for source in ambiguous {
                        diagnostics.report_warn(
                            ErrorCode::CitygmlLinkTargetAmbiguous,
                            Some(features[source].id),
                        );
                    }
                }
            }

            xml_writer.write_header(envelope.as_ref(), ade_locations)?;

            for (object, settled_outcome) in settled.into_iter().zip(outcomes) {
                let outcome =
                    xml_writer.write_settled_tree(object, settled_outcome, &appearances)?;
                for (source, dropped) in outcome.lod1_surfaces_dropped {
                    *lod1_surfaces_dropped.entry(source).or_default() += dropped;
                }
                for (source, left_out) in outcome.geometry_not_written {
                    *geometry_not_written.entry(source).or_default() += left_out;
                }
                for (source, dropped) in outcome.tin_appearance_dropped {
                    *tin_appearance_dropped.entry(source).or_default() += dropped;
                }
                appearance_not_written.extend(outcome.appearance_not_written.into_keys());
                not_yet_written_in_3_0.extend(outcome.not_yet_written_in_3_0.into_keys());
            }

            xml_writer.write_footer()?;
        }

        if let Some(diagnostics) = diagnostics {
            // Once per feature, however many of its geometries, its nested
            // objects' included, had no property: the row names the feature, which
            // is what a user acts on.
            for source in geometry_not_written.into_keys() {
                diagnostics.report_warn(
                    ErrorCode::CitygmlGeometryNotWritten,
                    Some(features[source].id),
                );
            }
            // Once per feature too: the terrain is written, only its paint is not.
            for source in tin_appearance_dropped.into_keys() {
                diagnostics.report_warn(
                    ErrorCode::CitygmlTinAppearanceDropped,
                    Some(features[source].id),
                );
            }
            // The XSD permits both `lod1Solid` and `lod1MultiSurface`, so the
            // schema gate cannot see this one and it is reported here instead of
            // dropped in silence, against the feature each dropped surface came
            // from.
            for source in lod1_surfaces_dropped.into_keys() {
                diagnostics.report_drop(
                    ErrorCode::CitygmlLod1ShellConflict,
                    Some(features[source].id),
                    Some(true),
                );
            }
        }

        destination.write_document(Bytes::from(xml_buffer), storage_resolver)?;
        events.done(document)?;
    }

    if let Some(diagnostics) = diagnostics {
        for source in appearance_not_written {
            diagnostics.report_warn(
                ErrorCode::CitygmlAppearanceNotWritten,
                Some(features[source].id),
            );
        }
        for source in not_yet_written_in_3_0 {
            diagnostics.report_warn(ErrorCode::CitygmlV3NotYetWritten, Some(features[source].id));
        }
    }

    Ok(())
}

/// One feature's own properties, and the nested city objects taken out of them.
struct FeatureProperties {
    /// Placed in the feature's class.
    placed: Vec<Placed>,
    /// Placed in their own classes once the object tree is built.
    tree: Vec<TreeObject>,
    /// The keys of the objects held through a reference property.
    referenced: HashSet<String>,
    /// The city object holding each keyed object that is not one.
    data_owners: HashMap<String, Option<String>>,
    /// See [`hierarchy::FeatureParts::extracted`].
    extracted: Vec<hierarchy::ExtractedFrom>,
    /// The codelist URLs any of them may reference that can be staged.
    code_spaces: Vec<String>,
}

/// One feature's properties placed in `class`'s content model, with the code
/// of every skip added to `codes`.
///
/// Under `new-geometry` the nested city objects are taken out first, to be
/// written as objects of their own. The legacy world writes their geometry
/// onto the feature, so it leaves them in, and placement reports them.
///
/// Properties are built and placed through the writer's own `schema` and
/// `prefixes`, so an ADE listed in `adeSchemas` makes its properties placeable
/// wherever its schema allows them.
#[allow(clippy::too_many_arguments)]
fn place_properties(
    feature: &Feature,
    class: &CityClass,
    keys: &ResolvedKeys,
    excluded: &HashSet<&str>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    containment: &mut ContainmentProperties,
    codes: &mut HashSet<ErrorCode>,
) -> FeatureProperties {
    let no_attributes = Attributes::new();
    let source = own_properties(feature, keys).unwrap_or(&no_attributes);
    let converted = properties::from_attributes(source, excluded, prefixes, &|prefix, local| {
        placement::is_geometry_property(schema, prefixes, &class.element, prefix, local)
    });
    #[cfg(feature = "new-geometry")]
    let (properties, tree) =
        hierarchy::split_nested_objects(schema, prefixes, converted.properties);
    #[cfg(feature = "new-geometry")]
    let referenced = hierarchy::referenced_keys(source, prefixes);
    #[cfg(feature = "new-geometry")]
    let data_owners = hierarchy::data_owners(source, schema, prefixes);
    #[cfg(not(feature = "new-geometry"))]
    let (properties, tree, referenced, data_owners) = (
        converted.properties,
        Vec::new(),
        HashSet::new(),
        HashMap::new(),
    );
    let (placed, placement_skips) = placement::place(schema, prefixes, &class.element, properties);
    // An unprefixed key cannot be bound, so it is never written. A configured
    // map holds only what the reader read, so each of its unprefixed keys is a
    // source element in a default namespace, and is reported. A feature's own
    // unprefixed attributes, even `name` or `class`, are Flow data, and are
    // never written.
    let unprefixed_property =
        keys.city_gml_attributes.is_some() && !converted.unprefixed.is_empty();
    // A reader that extracts a nested city object leaves the property that
    // held it behind as an empty string, and the object is joined back into
    // that property. Such an empty property is absent, not a lost value.
    #[cfg(feature = "new-geometry")]
    let extracted: Vec<hierarchy::ExtractedFrom> = converted
        .blank_elements
        .iter()
        .filter_map(|blank| {
            let parent = match &blank.parent {
                None => Some(class.element.clone()),
                Some((prefix, local)) => prefixes
                    .namespace(prefix)
                    .map(|namespace| QName::new(namespace, local.as_str())),
            };
            let property = prefixes
                .namespace(&blank.prefix)
                .map(|namespace| QName::new(namespace, blank.local.as_str()));
            let (parent, property) = (parent?, property?);
            if hierarchy::is_relation_target(prefixes, &parent, &property) {
                let target = blank.href.as_deref().and_then(hierarchy::local_link_target);
                return Some(hierarchy::ExtractedFrom::Relation(
                    target.map(str::to_owned),
                ));
            }
            if blank.href.is_some()
                || !containment.holds_objects(schema, prefixes, &parent, &property)
            {
                return None;
            }
            Some(match blank.parent {
                None => hierarchy::ExtractedFrom::Own(property),
                Some(_) => hierarchy::ExtractedFrom::Nested,
            })
        })
        .collect();
    // The legacy writer joins nothing, so every empty property is reported.
    #[cfg(not(feature = "new-geometry"))]
    let extracted: Vec<hierarchy::ExtractedFrom> = {
        let _ = containment;
        Vec::new()
    };
    let mut wrappers = extracted
        .iter()
        .filter(|from| !matches!(from, hierarchy::ExtractedFrom::Relation(_)))
        .count();
    // Each wrapper was counted once as an empty value.
    let reported_skips = converted.skipped.iter().filter(|skip| {
        let wrapper = **skip == Skip::EmptyValue && wrappers > 0;
        if wrapper {
            wrappers -= 1;
        }
        !wrapper
    });

    codes.extend(
        reported_skips
            .chain(&placement_skips)
            .map(|skip| skip.code()),
    );
    if unprefixed_property {
        codes.insert(ErrorCode::CitygmlAttributeNotPlaced);
    }
    FeatureProperties {
        placed,
        tree,
        referenced,
        data_owners,
        extracted,
        code_spaces: converted.code_spaces,
    }
}

/// The map `feature` keeps its CityGML properties in. A configured map that is
/// missing, or is not a map, holds none.
fn own_properties<'a>(feature: &'a Feature, keys: &ResolvedKeys) -> Option<&'a Attributes> {
    match &keys.city_gml_attributes {
        None => Some(feature.attributes.as_ref()),
        Some(key) => match feature.get(key) {
            Some(AttributeValue::Map(map)) => Some(map),
            _ => None,
        },
    }
}

/// Whether the CityGML 2 Reader produced `feature`.
fn read_as_2_0(feature: &Feature) -> bool {
    matches!(
        feature.get(CITYGML_VERSION_KEY),
        Some(AttributeValue::String(version)) if version == CityGmlVersion::V2.as_str()
    )
}

/// Splits the 2.0 content off a first join of `objects`: every tree holding
/// a feature `marked` 2.0, every tree holding anything of a feature those
/// hold, and the copies that join left out which are stamped 2.0 or name a
/// parent only those trees hold. Marks each such feature in `only_2_0`, and
/// returns the trees and the stamped copies.
fn leave_out_2_0(
    first: hierarchy::Joined,
    objects: &[FeatureObjects],
    marked: &[bool],
    only_2_0: &mut [bool],
) -> (Vec<TopLevel>, Vec<usize>) {
    let (mut left_out, mut kept): (Vec<TopLevel>, Vec<TopLevel>) =
        first.top.into_iter().partition(|tree| {
            let mut holds = tree.roots.iter().any(|&source| marked[source]);
            for_each_object(&tree.object, &mut |object| holds |= marked[object.source]);
            holds
        });
    // A tree that holds anything of a feature a left-out tree holds, such as
    // its orphan or its joined object, is left out with it.
    loop {
        for tree in &left_out {
            for &source in &tree.roots {
                only_2_0[source] = true;
            }
            for_each_object(&tree.object, &mut |object| only_2_0[object.source] = true);
        }
        let (more, rest): (Vec<TopLevel>, Vec<TopLevel>) = kept.into_iter().partition(|tree| {
            only_2_0[tree.object.source] || tree.roots.iter().any(|&source| only_2_0[source])
        });
        kept = rest;
        if more.is_empty() {
            break;
        }
        left_out.extend(more);
    }
    let keys = |trees: &[TopLevel]| {
        let mut keys: HashSet<String> = HashSet::new();
        for tree in trees {
            for_each_object(&tree.object, &mut |object| {
                keys.extend(object.key.clone());
            });
        }
        keys
    };
    let (keys_left_out, keys_kept) = (keys(&left_out), keys(&kept));
    let mut copies = Vec::new();
    for (source, kept) in first.copy_of.iter().enumerate() {
        if kept.is_none() {
            continue;
        }
        let parent_left_out = objects[source]
            .parent_key
            .as_ref()
            .is_some_and(|key| keys_left_out.contains(key) && !keys_kept.contains(key));
        if marked[source] {
            copies.push(source);
        }
        only_2_0[source] |= marked[source] || parent_left_out;
    }
    (left_out, copies)
}

/// Call `f` on `object` and every object nested in it, parents first.
fn for_each_object(object: &ObjectNode, f: &mut impl FnMut(&ObjectNode)) {
    f(object);
    for nested in &object.children {
        for_each_object(&nested.object, f);
    }
}

/// Call `f` on every placed property of `object` and of the objects nested
/// in it, parents first, with the source of the object holding it.
fn for_each_property(object: &SettledNode, f: &mut impl FnMut(usize, &XmlProperty)) {
    for placed in &object.properties {
        f(object.source, &placed.property);
    }
    for nested in &object.children {
        for_each_property(&nested.object, f);
    }
}

/// Whether the document writes `entry`'s owner.
///
/// A member names the city object its geometry belongs to. When that object is
/// not one this document writes, as a group's member filtered out upstream is,
/// the geometry reaches no element, so it is left out of the envelope too.
/// Geometry owned by something that is not a city object, such as an ADE data
/// object, is written on the city object holding it, so it counts.
///
/// A key that reaches here named an object the tree holds: geometry placed
/// anywhere but on the object its owner names is the target's own by then,
/// with no key left to answer for ([`hierarchy::build_feature_objects`]).
/// Unmatched geometry a feature takes over, as a wall's is when the reader
/// hoists no `gml:id`, therefore counts, which is what the document writes.
///
/// The entry is one a settled tree still carries, and every one of those is
/// written, so this answers for the entry as well as for its owner. Entries
/// settling drops on their own, a `lod1MultiSurface` losing to a `lod1Solid`
/// under the exclusive-shell rule or one whose class declares no property for
/// its LOD and type, are gone before the folds see them.
#[cfg(feature = "new-geometry")]
fn writes_entry(
    entry: &model::GeometryEntry,
    written_keys: &HashSet<String>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
) -> bool {
    let Some(key) = entry.owner.key.as_deref() else {
        return true;
    };
    if written_keys.contains(key) {
        return true;
    }
    let Some(element) = entry
        .owner
        .feature_type
        .as_deref()
        .and_then(|name| name.split_once(':'))
        .and_then(|(prefix, local)| {
            prefixes
                .namespace(prefix)
                .map(|namespace| QName::new(namespace, local))
        })
    else {
        return true;
    };
    !placement::is_city_object(schema, prefixes, &element)
}

/// Fold the CRS of every written entry in `object`'s tree into `crs`.
///
/// Per entry, not per feature: a group's feature carries its members'
/// geometry, and a member written in another document, or in none, must not
/// put its CRS on this document's `srsName`. A document that writes no
/// coordinates is left at [`CrsCoverage::NoCoordinates`], which is the
/// no-coordinates path rather than an error, so a group-only document still
/// writes its links. Two CRSs that *are* written still make `Mixed`, which
/// the shell rejects.
#[cfg(feature = "new-geometry")]
fn fold_tree_crs(
    object: &SettledNode,
    writes: &impl Fn(&model::GeometryEntry) -> bool,
    crs: &mut CrsCoverage,
) {
    for entry in &object.entries {
        if writes(entry) {
            *crs = crs.and(entry.crs);
        }
    }
    for nested in &object.children {
        fold_tree_crs(&nested.object, writes, crs);
    }
}

/// Collect the staging keys of the images the written surfaces of `object`'s
/// tree reference.
///
/// Staging is strict: an image that cannot be read fails the document. A
/// retained group feature carries its members' appearance, so without this an
/// unreadable image belonging to a member whose geometry is not written would
/// fail a document that never references it. Surface indices are resolved
/// against `converted[object.source]`, the palette the writer itself uses for
/// that object's surfaces.
#[cfg(feature = "new-geometry")]
fn fold_tree_textures(
    object: &SettledNode,
    converted: &[model::ConvertedCityObject],
    writes: &impl Fn(&model::GeometryEntry) -> bool,
    used: &mut HashSet<String>,
) {
    let palette = converted.get(object.source);
    let mut note = |surfaces: &[model::GmlSurface], used: &mut HashSet<String>| {
        for surface in surfaces {
            let Some(index) = surface.texture_idx else {
                continue;
            };
            if let Some(texture) = palette.and_then(|one| one.textures.get(index as usize)) {
                used.insert(texture.key.clone());
            }
        }
    };
    fn solid(
        solid: &model::GmlSolid,
        note: &mut impl FnMut(&[model::GmlSurface], &mut HashSet<String>),
        used: &mut HashSet<String>,
    ) {
        note(&solid.exterior, used);
        for shell in &solid.interiors {
            note(shell, used);
        }
    }
    for entry in &object.entries {
        if !writes(entry) {
            continue;
        }
        match &entry.element {
            model::GmlElement::Solid(one) => solid(one, &mut note, used),
            model::GmlElement::MultiSolid { solids, .. } => {
                for one in solids {
                    solid(one, &mut note, used);
                }
            }
            model::GmlElement::MultiSurface { surfaces, .. } => note(surfaces, used),
            // A `dem:tin` writes no appearance, and a curve carries none.
            model::GmlElement::TriangulatedSurface { .. }
            | model::GmlElement::MultiCurve { .. } => {}
        }
    }
    for nested in &object.children {
        fold_tree_textures(&nested.object, converted, writes, used);
    }
}

/// Grow `envelope` to cover every coordinate of `object`'s tree.
#[cfg(feature = "new-geometry")]
fn fold_tree_envelope(
    object: &SettledNode,
    writes: &impl Fn(&model::GeometryEntry) -> bool,
    envelope: &mut Option<BoundingEnvelope>,
) {
    fn fold(coords: &[[f64; 3]], envelope: &mut Option<BoundingEnvelope>) {
        for &point in coords {
            let point = BoundingEnvelope {
                lower: point,
                upper: point,
            };
            match envelope {
                Some(existing) => existing.merge(&point),
                None => *envelope = Some(point),
            }
        }
    }
    fn surfaces(surfaces: &[model::GmlSurface], envelope: &mut Option<BoundingEnvelope>) {
        for surface in surfaces {
            fold(&surface.exterior, envelope);
            for interior in &surface.interiors {
                fold(interior, envelope);
            }
        }
    }
    fn solid(solid: &model::GmlSolid, envelope: &mut Option<BoundingEnvelope>) {
        surfaces(&solid.exterior, envelope);
        for shell in &solid.interiors {
            surfaces(shell, envelope);
        }
    }
    for entry in &object.entries {
        if !writes(entry) {
            continue;
        }
        match &entry.element {
            model::GmlElement::Solid(one) => solid(one, envelope),
            model::GmlElement::MultiSolid { solids, .. } => {
                for one in solids {
                    solid(one, envelope);
                }
            }
            model::GmlElement::MultiSurface { surfaces: all, .. } => surfaces(all, envelope),
            model::GmlElement::MultiCurve { curves, .. } => {
                for curve in curves {
                    fold(curve, envelope);
                }
            }
            // The corners the triangles use, not the whole pool, which may
            // hold positions the mesh shared with no written triangle.
            model::GmlElement::TriangulatedSurface { triangles } => {
                for corners in triangles.corners() {
                    fold(&corners, envelope);
                }
            }
        }
    }
    for nested in &object.children {
        fold_tree_envelope(&nested.object, writes, envelope);
    }
}

/// A group's feature carries its members' geometry and appearance, so the
/// document's `srsName` and its staged images are folded over the entries the
/// trees actually write. Both are pinned here.
#[cfg(all(test, feature = "new-geometry"))]
mod written_geometry_tests {
    use super::*;
    use crate::file::citygml::classes::CityClass;
    use crate::file::citygml::model::{
        AppearanceBundle, ConvertedCityObject, EntryOwner, GeometryEntry, GmlElement, GmlSurface,
        ObjectNode, TextureRef, TextureSource,
    };
    use pretty_assertions::assert_eq;
    use reearth_flow_geometry::coordinate::EpsgCode;

    fn epsg(code: u16) -> EpsgCode {
        EpsgCode::new(code)
    }

    fn surface(texture: Option<u32>) -> GmlSurface {
        GmlSurface {
            id: None,
            exterior: vec![[0.0, 0.0, 0.0]],
            interiors: Vec::new(),
            material_idx: None,
            texture_idx: texture,
            uv_exterior: Vec::new(),
            uv_interiors: Vec::new(),
        }
    }

    fn entry(owner_key: &str, crs: CrsCoverage, texture: Option<u32>) -> GeometryEntry {
        GeometryEntry {
            crs,
            lod: 2,
            property: None,
            element: GmlElement::MultiSurface {
                id: None,
                surfaces: vec![surface(texture)],
            },
            owner: EntryOwner {
                key: Some(owner_key.to_string()),
                feature_type: None,
            },
        }
    }

    /// A settled tree holding `entries`, which is what the folds take: the
    /// document settles every tree before it folds anything over one.
    fn object(entries: Vec<GeometryEntry>) -> SettledNode {
        SettledNode {
            class: CityClass::generic(CityGmlVersion::V2),
            key: None,
            gml_id: None,
            entries,
            properties: Vec::new(),
            children: Vec::new(),
            source: 0,
        }
    }

    /// Only the entry whose owner is written counts.
    fn writes(entry: &model::GeometryEntry) -> bool {
        entry.owner.key.as_deref() != Some("absent-member")
    }

    fn feature(textures: Vec<&str>) -> ConvertedCityObject {
        ConvertedCityObject {
            geometries: Vec::new(),
            appearance: AppearanceBundle::default(),
            crs: CrsCoverage::default(),
            textures: textures
                .into_iter()
                .map(|key| TextureRef {
                    key: key.to_string(),
                    source: TextureSource::Uri(
                        url::Url::parse("file:///textures/image.png").expect("a valid url"),
                    ),
                })
                .collect(),
            omissions: Vec::new(),
        }
    }

    /// A whole CityGML 2.0 schema, so settling can place entries on the
    /// properties a real class declares and apply the LOD1 shell rule.
    fn citygml2() -> (&'static SchemaSet, Prefixes) {
        let schema = SchemaSet::core().expect("the bundled CityGML 2.0 schemas");
        (schema, Prefixes::citygml2())
    }

    /// An entry already naming the property it belongs on, as the LOD1
    /// exclusive-shell rule meets them: a `lod1Solid` keeps a `lod1MultiSurface`
    /// out of the document.
    fn shell_entry(property: &str, crs: CrsCoverage, texture: Option<u32>) -> GeometryEntry {
        let element = if property.ends_with("Solid") {
            GmlElement::Solid(model::GmlSolid {
                id: None,
                exterior: vec![surface(texture)],
                interiors: Vec::new(),
            })
        } else {
            GmlElement::MultiSurface {
                id: None,
                surfaces: vec![surface(texture)],
            }
        };
        GeometryEntry {
            crs,
            lod: 1,
            property: Some(property.to_string()),
            element,
            owner: EntryOwner::default(),
        }
    }

    /// One building carrying both shell entries, settled as the document
    /// settles it.
    fn settled_building(entries: Vec<GeometryEntry>) -> writer::SettledNode {
        let (schema, prefixes) = citygml2();
        let class = crate::file::citygml::classes::resolve("bldg:Building", &prefixes, schema)
            .expect("the building class");
        let node = ObjectNode {
            class,
            key: None,
            gml_id: None,
            geometries: entries,
            properties: Vec::new(),
            children: Vec::new(),
            source: 0,
        };
        let (settled, outcome) = settle_tree(node, schema, &prefixes).expect("the tree settles");
        let settled = settled.expect("a 2.0 tree is written");
        assert_eq!(
            outcome.lod1_surfaces_dropped.get(&0).copied(),
            Some(1),
            "the fixture is only a regression test while settling drops the surface"
        );
        settled
    }

    fn folded_crs(object: &SettledNode) -> CrsCoverage {
        let mut crs = CrsCoverage::default();
        fold_tree_crs(object, &writes, &mut crs);
        crs
    }

    fn staged(object: &SettledNode, converted: &[ConvertedCityObject]) -> Vec<String> {
        let mut used = HashSet::new();
        fold_tree_textures(object, converted, &writes, &mut used);
        let mut keys: Vec<String> = used.into_iter().collect();
        keys.sort();
        keys
    }

    /// The CRS of a member the document does not write stays out of `srsName`.
    /// Folding it in made a group carrying members in two CRSs `Mixed`, which
    /// the shell rejects, failing a document whose written coordinates are all
    /// in one CRS.
    #[test]
    fn an_unwritten_members_crs_does_not_reach_the_document() {
        let node = object(vec![
            entry("written-member", CrsCoverage::Single(epsg(6697)), None),
            entry("absent-member", CrsCoverage::Single(epsg(6677)), None),
        ]);

        assert_eq!(folded_crs(&node), CrsCoverage::Single(epsg(6697)));
    }

    /// Settling is the last place an entry can be dropped on its own, and the
    /// `srsName` answers for what it leaves. A `lod1MultiSurface` that loses to
    /// a `lod1Solid` under the exclusive-shell rule reaches no element, so its
    /// CRS folded in made a document `Mixed` over coordinates it never wrote,
    /// which the shell rejects.
    #[test]
    fn a_crs_settling_drops_does_not_reach_the_document() {
        let settled = settled_building(vec![
            shell_entry("lod1Solid", CrsCoverage::Single(epsg(6697)), None),
            shell_entry("lod1MultiSurface", CrsCoverage::Single(epsg(6677)), None),
        ]);

        let mut crs = CrsCoverage::default();
        fold_tree_crs(&settled, &|_| true, &mut crs);

        assert_eq!(crs, CrsCoverage::Single(epsg(6697)));
    }

    /// The same for an image: staging is strict, so a texture on a surface
    /// settling drops would fail a document that never references it.
    #[test]
    fn an_image_on_a_surface_settling_drops_is_not_staged() {
        let settled = settled_building(vec![
            shell_entry("lod1Solid", CrsCoverage::default(), None),
            shell_entry("lod1MultiSurface", CrsCoverage::default(), Some(0)),
        ]);
        let converted = vec![feature(vec!["dropped.png"])];

        let mut used = HashSet::new();
        fold_tree_textures(&settled, &converted, &|_| true, &mut used);

        assert!(used.is_empty(), "staged {used:?}");
    }

    /// A group-only document writes its links rather than failing: with no
    /// written coordinates the coverage is the no-coordinates path, not an
    /// error about a CRS no written coordinate is in.
    #[test]
    fn a_document_writing_no_coordinates_has_no_coverage() {
        let node = object(vec![entry(
            "absent-member",
            CrsCoverage::Single(epsg(6677)),
            None,
        )]);

        assert_eq!(folded_crs(&node), CrsCoverage::NoCoordinates);
    }

    /// The check that matters still bites: two CRSs that are both written are
    /// `Mixed`, which the shell turns into an error.
    #[test]
    fn two_written_crss_are_still_mixed() {
        let node = object(vec![
            entry("written-member", CrsCoverage::Single(epsg(6697)), None),
            entry("other-member", CrsCoverage::Single(epsg(6677)), None),
        ]);

        assert!(matches!(folded_crs(&node), CrsCoverage::Mixed { .. }));
    }

    /// Staging is strict, so an image belonging to a member whose geometry is
    /// not written must not be staged: an unreadable one would fail a document
    /// that never references it.
    #[test]
    fn an_image_only_an_unwritten_member_references_is_not_staged() {
        let node = object(vec![
            entry("written-member", CrsCoverage::default(), Some(0)),
            entry("absent-member", CrsCoverage::default(), Some(1)),
        ]);
        let converted = vec![feature(vec!["written.png", "absent.png"])];

        assert_eq!(staged(&node, &converted), ["written.png"]);
    }

    /// An image a written surface references is still staged, so the strict
    /// failure it carries is kept.
    #[test]
    fn an_image_a_written_surface_references_is_staged() {
        let node = object(vec![entry(
            "written-member",
            CrsCoverage::default(),
            Some(1),
        )]);
        let converted = vec![feature(vec!["other.png", "wall.png"])];

        assert_eq!(staged(&node, &converted), ["wall.png"]);
    }
}

/// The document envelope is folded here rather than per feature, so the
/// extents it covers are pinned here too.
#[cfg(all(test, feature = "new-geometry"))]
mod envelope_tests {
    use super::*;
    use crate::file::citygml::classes::CityClass;
    use crate::file::citygml::model::{
        EntryOwner, GeometryEntry, GmlElement, GmlSolid, GmlSurface, NestedObject, ObjectNode,
    };
    use pretty_assertions::assert_eq;

    fn ring(points: &[[f64; 3]]) -> GmlSurface {
        GmlSurface {
            id: None,
            exterior: points.to_vec(),
            interiors: Vec::new(),
            material_idx: None,
            texture_idx: None,
            uv_exterior: Vec::new(),
            uv_interiors: Vec::new(),
        }
    }

    fn entry(owner_key: Option<&str>, element: GmlElement) -> GeometryEntry {
        GeometryEntry {
            crs: Default::default(),
            lod: 2,
            property: None,
            element,
            owner: EntryOwner {
                key: owner_key.map(str::to_string),
                feature_type: None,
            },
        }
    }

    fn object(entries: Vec<GeometryEntry>) -> SettledNode {
        SettledNode {
            class: CityClass::generic(CityGmlVersion::V2),
            key: None,
            gml_id: None,
            entries,
            properties: Vec::new(),
            children: Vec::new(),
            source: 0,
        }
    }

    fn folded(object: &SettledNode) -> Option<BoundingEnvelope> {
        let mut envelope = None;
        fold_tree_envelope(object, &|_| true, &mut envelope);
        envelope
    }

    /// Every emitted ordinate of a surface counts, interior rings included.
    #[test]
    fn the_envelope_covers_every_coordinate_of_a_multi_surface() {
        let node = object(vec![entry(
            None,
            GmlElement::MultiSurface {
                id: None,
                surfaces: vec![
                    ring(&[[35.0, 139.0, 0.0], [35.1, 139.1, 0.0]]),
                    ring(&[[36.1, 140.1, 2.0]]),
                ],
            },
        )]);

        let envelope = folded(&node).unwrap();
        assert_eq!(envelope.lower, [35.0, 139.0, 0.0]);
        assert_eq!(envelope.upper, [36.1, 140.1, 2.0]);
    }

    /// A solid's void is written to the file, so its corners bound it too.
    #[test]
    fn a_solids_interior_shell_widens_the_envelope() {
        let node = object(vec![entry(
            None,
            GmlElement::Solid(GmlSolid {
                id: None,
                exterior: vec![ring(&[[35.0, 139.0, 0.0]])],
                interiors: vec![vec![ring(&[[35.1 + 0.01, 139.1 + 0.01, 0.0]])]],
            }),
        )]);

        let envelope = folded(&node).unwrap();
        assert_eq!(envelope.lower, [35.0, 139.0, 0.0]);
        assert_eq!(envelope.upper, [35.1 + 0.01, 139.1 + 0.01, 0.0]);
    }

    /// Geometry nested objects carry is written under its parent, so it is
    /// part of the same envelope.
    #[test]
    fn a_nested_objects_geometry_reaches_the_envelope() {
        let mut node = object(Vec::new());
        node.children.push(writer::SettledChild {
            slot: 0,
            property: QName::new("ns", "boundedBy"),
            object: object(vec![entry(
                None,
                GmlElement::MultiCurve {
                    id: None,
                    curves: vec![vec![[1.0, 2.0, 3.0]]],
                },
            )]),
        });

        assert_eq!(folded(&node).unwrap().upper, [1.0, 2.0, 3.0]);
    }

    /// The filter is the whole point of folding here: a group carries its
    /// members' geometry, and a member the document leaves out must not widen
    /// the envelope over a building that is not in the file.
    #[test]
    fn geometry_the_filter_rejects_is_left_out() {
        let node = object(vec![
            entry(
                Some("kept"),
                GmlElement::MultiCurve {
                    id: None,
                    curves: vec![vec![[1.0, 1.0, 1.0]]],
                },
            ),
            entry(
                Some("filtered"),
                GmlElement::MultiCurve {
                    id: None,
                    curves: vec![vec![[99.0, 99.0, 99.0]]],
                },
            ),
        ]);

        let mut envelope = None;
        fold_tree_envelope(
            &node,
            &|entry| entry.owner.key.as_deref() != Some("filtered"),
            &mut envelope,
        );

        let envelope = envelope.unwrap();
        assert_eq!(envelope.lower, [1.0, 1.0, 1.0]);
        assert_eq!(
            envelope.upper,
            [1.0, 1.0, 1.0],
            "the filtered member must not reach the envelope"
        );
    }

    /// An object with nothing written leaves no `gml:boundedBy` at all.
    #[test]
    fn an_object_with_no_written_geometry_folds_to_nothing() {
        let node = object(vec![entry(
            Some("filtered"),
            GmlElement::MultiCurve {
                id: None,
                curves: vec![vec![[1.0, 1.0, 1.0]]],
            },
        )]);

        let mut envelope = None;
        fold_tree_envelope(&node, &|_| false, &mut envelope);
        assert!(envelope.is_none());
    }
}

/// Whether `object`'s tree writes anything in the CityObjectGroup namespace: a
/// group, or a kept data property holding group markup, as an ADE's can.
fn writes_group(object: &SettledNode, schema: &SchemaSet, prefixes: &Prefixes) -> bool {
    hierarchy::is_group(schema, prefixes, &object.class.element)
        || object
            .properties
            .iter()
            .any(|placed| uses_group_namespace(&placed.property, prefixes))
        || object
            .children
            .iter()
            .any(|nested| writes_group(&nested.object, schema, prefixes))
}

/// Whether `property`, an attribute or a descendant names the CityObjectGroup
/// namespace.
fn uses_group_namespace(property: &XmlProperty, prefixes: &Prefixes) -> bool {
    let group = prefixes.profile().group;
    let is_group = |prefix: &str| prefixes.namespace(prefix) == Some(group);
    is_group(&property.prefix)
        || property.attrs.iter().any(|(name, _)| {
            name.split_once(':')
                .is_some_and(|(prefix, _)| is_group(prefix))
        })
        || property
            .children
            .iter()
            .any(|child| uses_group_namespace(child, prefixes))
}

/// The `gml:id` an object link in `property` names, if it is one: a
/// reference property, such as `grp:groupMember`, whose `xlink:href` names a
/// `gml:id` in the same document.
#[cfg(feature = "new-geometry")]
fn link_target<'p>(property: &'p XmlProperty, prefixes: &Prefixes) -> Option<&'p str> {
    if !hierarchy::is_reference(prefixes, &property.qname(prefixes)) {
        return None;
    }
    property
        .attr("xlink:href")
        .and_then(hierarchy::local_link_target)
}

/// The `gml:id` the object link `placed` is, if it is one: one the join
/// wrote in place of a copy ([`Placed::link`]), or a [`link_target`].
#[cfg(feature = "new-geometry")]
fn placed_link_target<'p>(placed: &'p Placed, prefixes: &Prefixes) -> Option<&'p str> {
    if placed.link {
        return placed
            .property
            .attr("xlink:href")
            .and_then(hierarchy::local_link_target);
    }
    link_target(&placed.property, prefixes)
}

/// Adds the source key of every object in `object`'s tree to `keys`, and the
/// target of every object link in it to `targets`. Under 3.0 links at any
/// depth of a property's data count; under 2.0 only the property's own.
#[cfg(feature = "new-geometry")]
fn collect_links(
    object: &SettledNode,
    prefixes: &Prefixes,
    keys: &mut HashSet<String>,
    targets: &mut Vec<String>,
) {
    if let Some(key) = &object.key {
        keys.insert(key.clone());
    }
    for placed in &object.properties {
        if let Some(target) = placed_link_target(placed, prefixes) {
            targets.push(target.to_owned());
        }
        if prefixes.version() != CityGmlVersion::V3 {
            continue;
        }
        for child in &placed.property.children {
            collect_property_links(child, prefixes, targets);
        }
    }
    for nested in &object.children {
        collect_links(&nested.object, prefixes, keys, targets);
    }
}

/// Adds the target of every object link in `property`'s tree to `targets`.
#[cfg(feature = "new-geometry")]
fn collect_property_links(property: &XmlProperty, prefixes: &Prefixes, targets: &mut Vec<String>) {
    if let Some(target) = link_target(property, prefixes) {
        targets.push(target.to_owned());
    }
    for child in &property.children {
        collect_property_links(child, prefixes, targets);
    }
}

/// Why a link was left as the source wrote it.
#[cfg(feature = "new-geometry")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinkKept {
    /// No object the document writes has that `gml:id`.
    NotWritten,
    /// Several do, so which one the link means cannot be told.
    Ambiguous,
}

/// Point each object link in `object`'s tree at the `gml:id` its target is
/// written with, at the depths [`collect_links`] reads.
///
/// `claimed` says what each `gml:id` names among the objects the document
/// writes. A link to a key no written object has is kept as given, as
/// citygml4j and the 3D City Database exporter write group members they
/// cannot check, so the member's identity is not lost. A key several written
/// objects hold is kept the same way: rewriting it would point the link at
/// whichever object was claimed first, which is a link to the wrong element
/// rather than one a reader can see is unresolved. Either way `kept` is told
/// the feature the link belongs to and which of the two it was.
#[cfg(feature = "new-geometry")]
fn resolve_links(
    object: &mut SettledNode,
    claimed: &writer::ClaimedIds,
    prefixes: &Prefixes,
    kept: &mut impl FnMut(usize, LinkKept),
) {
    let source = object.source;
    for placed in &mut object.properties {
        let mut kept = |link| kept(source, link);
        if let Some(target) = placed_link_target(placed, prefixes).map(str::to_owned) {
            resolve_link(&mut placed.property, &target, claimed, &mut kept);
        }
        if prefixes.version() != CityGmlVersion::V3 {
            continue;
        }
        for child in &mut placed.property.children {
            resolve_property_links(child, claimed, prefixes, &mut kept);
        }
    }
    for nested in &mut object.children {
        resolve_links(&mut nested.object, claimed, prefixes, kept);
    }
}

/// [`resolve_links`] over `property`'s tree.
#[cfg(feature = "new-geometry")]
fn resolve_property_links(
    property: &mut XmlProperty,
    claimed: &writer::ClaimedIds,
    prefixes: &Prefixes,
    kept: &mut impl FnMut(LinkKept),
) {
    if let Some(target) = link_target(property, prefixes).map(str::to_owned) {
        resolve_link(property, &target, claimed, kept);
    }
    for child in &mut property.children {
        resolve_property_links(child, claimed, prefixes, kept);
    }
}

/// Points the `xlink:href` of `property`, a link to `target`, at the
/// `gml:id` `target` is written with.
#[cfg(feature = "new-geometry")]
fn resolve_link(
    property: &mut XmlProperty,
    target: &str,
    claimed: &writer::ClaimedIds,
    kept: &mut impl FnMut(LinkKept),
) {
    match claimed.target(target) {
        writer::LinkTarget::Written(id) => {
            let href = format!("#{id}");
            for (name, value) in &mut property.attrs {
                if name == "xlink:href" {
                    *value = href.clone();
                }
            }
        }
        writer::LinkTarget::NotWritten => kept(LinkKept::NotWritten),
        writer::LinkTarget::Ambiguous => kept(LinkKept::Ambiguous),
    }
}

/// [`for_each_property`], changing each property.
fn for_each_property_mut(object: &mut SettledNode, f: &mut impl FnMut(&mut XmlProperty)) {
    for placed in &mut object.properties {
        f(&mut placed.property);
    }
    for nested in &mut object.children {
        for_each_property_mut(&mut nested.object, f);
    }
}

/// Add each `codeSpace` in `property`'s tree that is one of `stageable` to
/// `out`, once. A property left out by placement never gets here, so its list
/// is not copied for nothing.
fn collect_code_spaces(property: &XmlProperty, stageable: &[String], out: &mut Vec<String>) {
    if let Some(url) = property.attr("codeSpace")
        && stageable.iter().any(|candidate| candidate == url)
        && !out.iter().any(|seen| seen == url)
    {
        out.push(url.to_owned());
    }
    for child in &property.children {
        collect_code_spaces(child, stageable, out);
    }
}

/// Point every staged `codeSpace` in `property`'s tree at its copy.
fn remap_code_spaces(property: &mut XmlProperty, remap: &HashMap<String, String>) {
    for (name, value) in &mut property.attrs {
        if name == "codeSpace"
            && let Some(staged) = remap.get(value.as_str())
        {
            value.clone_from(staged);
        }
    }
    for child in &mut property.children {
        remap_code_spaces(child, remap);
    }
}

/// Copy every codelist in `code_spaces` into `{gml_stem}_codelists/` beside the
/// GML file and return the URL → relative-path remap for `codeSpace`.
///
/// A per-output directory keeps two outputs in one folder from overwriting each
/// other's same-named lists, and clashing basenames get a numbered suffix as
/// textures do. Unlike a texture, a codelist that cannot be copied never fails
/// the write in either world: its absolute URL is kept, which still names the
/// list for anything that can reach it, and the miss is reported.
fn stage_codelists(
    code_spaces: &[String],
    destination: &Destination,
    storage_resolver: &Arc<StorageResolver>,
    diagnostics: Option<&NodeDiagnosticsHandle>,
) -> Result<HashMap<String, String>, SinkError> {
    let dir = destination.staging_dir("codelists")?;
    let mut remap: HashMap<String, String> = HashMap::new();
    let mut staged_names: HashSet<String> = HashSet::new();
    for url in code_spaces {
        let staged = load_codelist(url, storage_resolver).and_then(|(filename, bytes)| {
            let staged_name = unique_staged_name(&filename, &staged_names);
            destination.write_staged(&dir, &staged_name, bytes, "codelist", storage_resolver)?;
            Ok(staged_name)
        });
        match staged {
            Ok(staged_name) => {
                remap.insert(url.clone(), format!("{}/{}", dir.name, staged_name));
                staged_names.insert(staged_name);
            }
            Err(reason) => {
                warn_not_staged(&reason);
                if let Some(diagnostics) = diagnostics {
                    diagnostics.report_warn(ErrorCode::CitygmlCodelistNotStaged, None);
                }
            }
        }
    }
    Ok(remap)
}

/// A codelist's file name, its URL's last path segment, and its bytes.
///
/// The URL comes from the input document, so a remote one is read through the
/// client that refuses internal addresses, and only a GML dictionary is returned.
fn load_codelist(
    url: &str,
    storage_resolver: &Arc<StorageResolver>,
) -> Result<(String, Bytes), String> {
    let uri =
        Uri::from_str(url).map_err(|e| format!("failed to parse codelist URL '{url}': {e}"))?;
    let filename = uri
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("codelist URL has no file name, skipping copy: {url}"))?;
    let bytes = if is_remote_scheme(uri.protocol().as_str()) {
        reearth_flow_http::fetch_remote_schema(url)
            .map(Bytes::from)
            .map_err(|e| format!("failed to fetch codelist '{url}': {e}"))?
    } else {
        let storage = storage_resolver
            .resolve(&uri)
            .map_err(|e| format!("failed to resolve storage for codelist '{url}': {e}"))?;
        storage
            .get_sync(uri.path().as_path())
            .map_err(|e| format!("failed to read codelist file '{url}': {e}"))?
    };
    if !is_gml_dictionary(&bytes) {
        return Err(format!("'{url}' is not a GML dictionary, skipping copy"));
    }
    Ok((filename, bytes))
}

/// Whether the root element of the XML in `bytes` is a `gml:Dictionary`, under
/// any prefix.
fn is_gml_dictionary(bytes: &[u8]) -> bool {
    use quick_xml::events::Event;
    use reearth_flow_common::xml_text;

    let mut reader = quick_xml::Reader::from_reader(bytes);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(root) | Event::Empty(root)) => {
                return root.local_name().as_ref() == "Dictionary";
            }
            Ok(Event::Text(text)) if xml_text::trim(text.borrow()).is_none() => {}
            Ok(Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_)) => {}
            _ => return false,
        }
        buf.clear();
    }
}

/// The embedded schemas of `version`, which a write with no ADEs resolves against.
pub fn core_schema(version: CityGmlVersion) -> Result<&'static SchemaSet, SinkError> {
    SchemaSet::core_of(version).map_err(|e| {
        SinkError::CityGmlWriter(format!(
            "the CityGML {} schemas failed to load: {e}",
            version.as_str()
        ))
    })
}

/// [`stage_textures_to`] beside a document loose in storage.
#[cfg(test)]
fn stage_textures(
    textures: &[TextureRef],
    output: &Uri,
    sandbox_root: &Uri,
    storage_resolver: &Arc<StorageResolver>,
    strict: bool,
) -> Result<HashMap<String, String>, SinkError> {
    stage_textures_to(
        textures,
        &Destination::Storage {
            output,
            sandbox_root,
        },
        storage_resolver,
        strict,
    )
}

/// Encode each path segment independently so the URI resolves to the stored name.
const ENCODE_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// Stage every referenced image into `{gml_stem}_appearance/` beside the GML file
/// and return the key → relative-path remap the writer rewrites `app:imageURI` with.
///
/// Loose destinations go through [`crate::SinkOutput`], so a hostile source URI
/// cannot escape the sandbox, and archive entries through
/// [`destination::validate_entry_path`], so none can escape the archive.
/// Returned paths are relative to the GML file, which is what `app:imageURI`
/// means, so they resolve the same either way.
///
/// `textures` arrives deduplicated by [`TextureRef::key`]. What still needs
/// disambiguating is the destination *basename*: only a URI's last segment becomes
/// the file name, so `a/tex.png` and `b/tex.png` would both stage as `tex.png` and
/// the second would overwrite the first. The later one gets a numbered suffix.
///
/// `strict` is the compiled world's policy for an unstageable texture (see
/// `converter::STRICT_TEXTURE_STAGING`): the legacy path warns and leaves the
/// original URI in place, the unified path fails the write. A destination that
/// cannot be derived at all is fatal in both.
fn stage_textures_to(
    textures: &[TextureRef],
    destination: &Destination,
    storage_resolver: &Arc<StorageResolver>,
    strict: bool,
) -> Result<HashMap<String, String>, SinkError> {
    let dir = destination.staging_dir("appearance")?;

    let mut uri_remap: HashMap<String, String> = HashMap::new();
    let mut staged_names: HashSet<String> = HashSet::new();
    for texture in textures {
        if uri_remap.contains_key(&texture.key) {
            continue;
        }
        let (filename, bytes) = match load_texture(texture, storage_resolver) {
            Ok(loaded) => loaded,
            Err(reason) => {
                report_texture_failure(strict, reason)?;
                continue;
            }
        };
        // Only a texture about to be written claims a name, so a skipped one
        // leaves the un-suffixed name free.
        let staged_name = unique_staged_name(&filename, &staged_names);
        if let Err(reason) =
            destination.write_staged(&dir, &staged_name, bytes, "texture", storage_resolver)
        {
            report_texture_failure(strict, reason)?;
            continue;
        }
        let relative_uri = format!(
            "{}/{}",
            utf8_percent_encode(&dir.name, ENCODE_SEGMENT),
            utf8_percent_encode(&staged_name, ENCODE_SEGMENT),
        );
        uri_remap.insert(texture.key.clone(), relative_uri);
        staged_names.insert(staged_name);
    }

    Ok(uri_remap)
}

/// The destination file name and bytes for one image, or why it could not be got.
///
/// A URI-backed raster keeps its source's last path segment; an in-memory one is
/// named after its content-hash key, filtered to file-name-safe characters so no
/// producer-invented key can steer a write out of the appearance directory.
fn load_texture(
    texture: &TextureRef,
    storage_resolver: &Arc<StorageResolver>,
) -> Result<(String, Bytes), String> {
    match &texture.source {
        TextureSource::Uri(source) => {
            let src_str = source.to_string();
            let filename = source
                .path_segments()
                .and_then(|mut segments| segments.next_back())
                .filter(|name| !name.is_empty())
                .ok_or_else(|| {
                    format!("texture URI has no path segments, skipping copy: {src_str}")
                })?;
            let filename = percent_decode_str(filename)
                .decode_utf8()
                .map_err(|e| format!("invalid texture filename in '{src_str}': {e}"))?;
            if filename.contains(['/', '\\', '\0']) || matches!(&*filename, "." | "..") {
                return Err(format!("invalid texture filename in '{src_str}'"));
            }
            // HTTP requests keep the original URL, including query and port.
            let src_uri = match source.scheme() {
                "file" | "ram" | "gs" => storage_uri(&src_str)?,
                _ => Uri::from_str(&src_str)
                    .map_err(|e| format!("failed to parse texture source URI '{src_str}': {e}"))?,
            };
            let src_storage = storage_resolver.resolve(&src_uri).map_err(|e| {
                format!("failed to resolve storage for texture source '{src_str}': {e}")
            })?;
            let bytes = src_storage
                .get_sync(src_uri.path().as_path())
                .map_err(|e| format!("failed to read texture file '{src_str}': {e}"))?;
            Ok((filename.into_owned(), bytes))
        }
        TextureSource::InMemory { mime, bytes } => {
            let stem: String = texture
                .key
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if stem.is_empty() {
                return Err(format!(
                    "in-memory texture key '{}' yields no usable file name",
                    texture.key
                ));
            }
            Ok((
                format!("{stem}.{}", TextureSource::extension(*mime)),
                bytes.clone(),
            ))
        }
    }
}

/// Apply the compiled world's policy to one texture that could not be staged.
fn report_texture_failure(strict: bool, reason: String) -> Result<(), SinkError> {
    if strict {
        return Err(SinkError::CityGmlWriter(format!(
            "{reason}; the document would reference an image that was never written"
        )));
    }
    warn_not_staged(&reason);
    Ok(())
}

/// Log why a file the document references was not staged. Diagnostic messages
/// are discarded in production, so this is the only place the reason survives.
fn warn_not_staged(reason: &str) {
    tracing::warn!("{reason}");
}

/// `desired`, or the first free `{stem}_{n}{.ext}` variant. The suffix goes before
/// the extension so the writer can infer `app:mimeType`.
fn unique_staged_name(desired: &str, taken: &HashSet<String>) -> String {
    if !taken.contains(desired) {
        return desired.to_string();
    }
    let (stem, ext) = match desired.rsplit_once('.') {
        // A leading dot is part of the name (".gitignore"), not an extension.
        Some((stem, ext)) if !stem.is_empty() => (stem, Some(ext)),
        _ => (desired, None),
    };
    (1u32..)
        .map(|n| match ext {
            Some(ext) => format!("{stem}_{n}.{ext}"),
            None => format!("{stem}_{n}"),
        })
        .find(|candidate| !taken.contains(candidate))
        .expect("an unbounded counter always yields a free name")
}

/// The CityGML writer actions, one sink over the version each one writes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CityGmlWriterFactory {
    /// "CityGML Writer", which writes CityGML 2.0.
    #[default]
    V2,
    /// "CityGML 3 Writer", which needs the new-geometry engine.
    V3,
}

impl CityGmlWriterFactory {
    /// The CityGML version this writer writes.
    pub fn version(self) -> CityGmlVersion {
        match self {
            Self::V2 => CityGmlVersion::V2,
            Self::V3 => CityGmlVersion::V3,
        }
    }

    fn action_name(self) -> &'static str {
        match self {
            Self::V2 => "CityGML Writer",
            Self::V3 => "CityGML 3 Writer",
        }
    }

    /// The writer of `version`.
    fn of(version: CityGmlVersion) -> Self {
        match version {
            CityGmlVersion::V2 => Self::V2,
            CityGmlVersion::V3 => Self::V3,
        }
    }
}

/// The action descriptions of the CityGML Writer and the CityGML 3 Writer.
const CITYGML_WRITER_DESCRIPTION: &str = "Writes features to one or more CityGML 2.0 files, or to a zip archive of them, with attributes named as CityGML properties such as bldg:measuredHeight in schema order, nested city objects such as boundary surfaces under their parents, and dem:TINRelief terrain as a gml:TriangulatedSurface when every face is a triangle. Attributes without a prefix are not written, properties of an ADE such as uro: only when ADE Schemas lists it, and a codelist that cannot be copied beside the file keeps its original URL.";

const CITYGML_3_WRITER_DESCRIPTION: &str = "Writes features to CityGML 3.0 files, or a zip archive of them, with prefixed attributes as CityGML properties and nested objects under their parents. This preview leaves out point clouds and terrain, and any top-level object read by the CityGML 2 Reader, each with a warning; convert 2.0 data first, for example with citygml-tools upgrade.";

/// The parameter docs that differ under CityGML 3.0, by JSON pointer into the
/// parameter schema, whose own docs describe CityGML 2.0.
const CITYGML_3_PARAMETER_DOCS: [(&str, &str); 8] = [
    (
        "/description",
        "Configuration for writing features to CityGML 3.0 files.",
    ),
    (
        "/properties/output/description",
        "Path of the CityGML file to create, as text or an expression over workflow variables and feature attributes, such as `\"bldg/\" + attributes[\"_meshcode\"] + \"_bldg_6697_op.gml\"` for one file per mesh, where each nested object goes with the top-level object it belongs to. A path ending in `.zip` is one zip archive holding the CityGML files with their textures and codelists, written whole by this writer, so every feature for that archive must reach this writer.",
    ),
    (
        "/properties/lodFilter/description",
        "Levels of detail to write, each from 0 to 3, such as [0, 1, 2]. Every level is written when this is empty or left out, and LOD 4 geometry, which CityGML 3.0 does not have, is left out with a warning.",
    ),
    (
        "/properties/adeSchemas/description",
        "Application Domain Extensions (ADEs) built on CityGML 3.0 whose classes and properties may be written, each naming its prefix, namespace and XSD location. List every ADE the features use: a class from an ADE left out is written as `gen:GenericOccupiedSpace`, and the objects nested in it as top-level objects.",
    ),
    (
        "/definitions/AttributeKeys/properties/featureType/description",
        "Feature attribute holding the class to write, as a qualified name such as `bldg:Building` or `tran:Road`, or a CityGML 3.0 class name alone, such as `Building`, matched ignoring case. An ADE class needs its ADE listed in `adeSchemas`. A value that names no class is written as `gen:GenericOccupiedSpace` and reported. Defaults to `__citygml_feature_type`.",
    ),
    (
        "/definitions/AttributeKeys/properties/gmlPropertyName/description",
        "Attribute holding the geometry property's own name, such as `lod0MultiSurface`. Must be a valid element name; a value that is not one is an error. Read from each geometry member, and from the feature as well when this key is set. Defaults to `gmlPropertyName`.",
    ),
    (
        "/definitions/AdeSchema/properties/prefix/description",
        "Prefix for the ADE. It cannot reuse a CityGML 3.0 prefix.",
    ),
    (
        "/definitions/AdeSchema/properties/schemaLocation/description",
        "Path or expression for where to read the ADE's XSD, as an `https://` URL or a `file://` or `gs://` path. Schemas it imports by relative path are read from beside it. Imports of the OGC schemas come from the copy built into Flow.",
    ),
];

/// The parameter schema of a writer of `version`: the docs of
/// [`CityGmlWriterParam`] for 2.0, or those of [`CITYGML_3_PARAMETER_DOCS`]
/// and the 3.0 LOD range for 3.0.
fn writer_parameter_schema(version: CityGmlVersion) -> schemars::schema::RootSchema {
    let schema = schemars::schema_for!(CityGmlWriterParam);
    if version == CityGmlVersion::V2 {
        return schema;
    }
    let mut value = serde_json::to_value(&schema).expect("a parameter schema serializes");
    let mut set = |pointer: &str, to: Value| {
        *value
            .pointer_mut(pointer)
            .unwrap_or_else(|| panic!("the parameter schema has no `{pointer}`")) = to;
    };
    for (pointer, text) in CITYGML_3_PARAMETER_DOCS {
        set(pointer, Value::from(text));
    }
    set(
        "/properties/lodFilter/items/maximum",
        Value::from(f64::from(version::profile(version).max_lod)),
    );
    serde_json::from_value(value).expect("a patched parameter schema still deserializes")
}

impl SinkFactory for CityGmlWriterFactory {
    fn name(&self) -> &str {
        self.action_name()
    }

    fn description(&self) -> &str {
        match self {
            Self::V2 => CITYGML_WRITER_DESCRIPTION,
            Self::V3 => CITYGML_3_WRITER_DESCRIPTION,
        }
    }

    fn parameter_schema(&self) -> Option<schemars::schema::RootSchema> {
        Some(writer_parameter_schema(self.version()))
    }

    fn categories(&self) -> &[&'static str] {
        &["Output"]
    }

    fn tags(&self) -> &[&'static str] {
        &["citygml", "3d"]
    }

    fn get_input_ports(&self) -> Vec<Port> {
        vec![FEATURES_PORT.clone()]
    }

    fn prepare(&self) -> Result<(), BoxedError> {
        Ok(())
    }

    fn build(
        &self,
        ctx: NodeContext,
        _event_hub: EventHub,
        _action: String,
        with: Option<HashMap<String, Value>>,
    ) -> Result<Box<dyn Sink>, BoxedError> {
        let params: CityGmlWriterParam = if let Some(with) = with {
            let value: Value = serde_json::to_value(with).map_err(|e| {
                SinkError::CityGmlWriterFactory(format!(
                    "Failed to serialize `with` parameter: {e}"
                ))
            })?;
            serde_json::from_value(value).map_err(|e| {
                SinkError::CityGmlWriterFactory(format!(
                    "Failed to deserialize `with` parameter: {e}"
                ))
            })?
        } else {
            return Err(SinkError::CityGmlWriterFactory(
                "Missing required parameter `with`".to_string(),
            )
            .into());
        };

        let version = self.version();
        #[cfg(not(feature = "new-geometry"))]
        if version == CityGmlVersion::V3 {
            return Err(SinkError::CityGmlWriterFactory(
                "the CityGML 3 Writer needs the new-geometry engine; use the CityGML Writer to write CityGML 2.0"
                    .to_string(),
            )
            .into());
        }
        let lod_mask =
            build_lod_mask(&params.lod_filter, version).map_err(SinkError::CityGmlWriterFactory)?;
        let keys = params
            .attribute_keys
            .clone()
            .unwrap_or_default()
            .resolve()
            .map_err(SinkError::CityGmlWriterFactory)?;
        let ade_schemas = params.ade_schemas.clone().unwrap_or_default();
        let ade = bind_ade_schemas(&ade_schemas, &ctx, version)
            .map_err(SinkError::CityGmlWriterFactory)?;
        let output = params.output.compile().map_err(|e| {
            SinkError::CityGmlWriterFactory(format!("Failed to compile Output File: {e}"))
        })?;
        let path_in_archive = params
            .path_in_archive
            .as_ref()
            .map(|code| code.compile())
            .transpose()
            .map_err(|e| {
                SinkError::CityGmlWriterFactory(format!("Failed to compile Path in Archive: {e}"))
            })?;
        check_fixed_paths(&output, path_in_archive.as_ref(), &ctx)
            .map_err(SinkError::CityGmlWriterFactory)?;
        // Read here, not when the writer finishes, so a schema that cannot be
        // read fails the job before it processes anything.
        let schema = if ade.is_empty() {
            None
        } else {
            Some(Arc::new(
                load_ade_schemas_off_runtime(&ade, &ctx.storage_resolver, version)
                    .map_err(SinkError::CityGmlWriterFactory)?,
            ))
        };
        Ok(Box::new(CityGmlWriterSink {
            params: CityGmlWriterCompiledParam {
                output,
                path_in_archive,
                epsg_code: params.epsg_code,
                pretty_print: params.pretty_print,
                ade,
            },
            name: self.action_name(),
            version,
            schema,
            lod_mask,
            keys,
            buffer: Vec::new(),
            document_of: Vec::new(),
            documents: Vec::new(),
            document_index: HashMap::new(),
            path_errors: HashMap::new(),
        }))
    }
}

/// The file one feature is written to, from its evaluated Output File and
/// Path in Archive: Output File resolved in the job's output folder, so
/// `x.zip` and `./x.zip` name one file, and the entry in the archive when
/// that file is a zip archive.
///
/// A blank Path in Archive counts as left out: the editor sends an empty value
/// for a field that was typed in and cleared, which must not stop a plain
/// `.gml` write nor refuse the default.
///
/// Checked when the writer is built when both paths are fixed, and for each
/// feature's own paths otherwise, before any document is written.
fn document_key(
    sandbox_root: &Uri,
    output: &str,
    path_in_archive: Option<&str>,
) -> Result<DocumentKey, String> {
    let resolved = crate::output::validate_and_join(sandbox_root, output)
        .map_err(|e| format!("Output File `{output}` cannot be written: {e}"))?;
    let output = sandbox_relative(sandbox_root, &resolved).unwrap_or_else(|| output.to_owned());
    // `out.zip/udx/a.gml` would write a folder named `out.zip`, which is
    // almost always a path meant for inside the archive.
    if let Some((folder, _)) = output
        .rsplit_once('/')
        .filter(|(folder, _)| folder.split('/').any(destination::is_archive_path))
    {
        return Err(format!(
            "Output File `{output}` is inside a folder named like a zip archive, `{folder}`; \
             to write inside a zip archive, end Output File in `.zip` and give the path inside it as Path in Archive"
        ));
    }
    let path_in_archive = path_in_archive.filter(|path| !path.trim().is_empty());
    if !destination::is_archive_path(&output) {
        return match path_in_archive {
            None => Ok(DocumentKey {
                output,
                entry: None,
            }),
            Some(_) => Err(format!(
                "Path in Archive is set, but Output File `{output}` does not end in `.zip`; \
                 end Output File in `.zip` to write a zip archive, or leave Path in Archive empty"
            )),
        };
    }
    let entry = match path_in_archive {
        None => {
            let path = destination::default_entry_path(&output);
            destination::validate_entry_path(&path).map_err(|e| {
                format!(
                    "Path in Archive is empty, and the default taken from Output File `{output}` {e}; \
                     set Path in Archive"
                )
            })?;
            path
        }
        Some(path) => {
            destination::validate_entry_path(path).map_err(|e| format!("Path in Archive {e}"))?;
            path.to_string()
        }
    };
    Ok(DocumentKey {
        output,
        entry: Some(entry),
    })
}

/// Check Output File and Path in Archive when the writer is built, if neither
/// reads the feature, so a path that could not be written fails the run
/// before any feature is read.
///
/// One that reads the feature does not evaluate over workflow variables alone,
/// so it is left to [`CityGmlWriterSink::document`] for each feature.
fn check_fixed_paths(
    output: &CompiledCode,
    path_in_archive: Option<&CompiledCode>,
    ctx: &NodeContext,
) -> Result<(), String> {
    let fixed = |code: &CompiledCode| code.eval_string_variables_only(ctx.variables.clone()).ok();
    let Some(output) = fixed(output) else {
        return Ok(());
    };
    let path_in_archive = match path_in_archive {
        None => None,
        Some(code) => match fixed(code) {
            Some(path) => Some(path),
            None => return Ok(()),
        },
    };
    document_key(&ctx.sandbox_root, &output, path_in_archive.as_deref()).map(|_| ())
}

/// The files several documents would be written as, checked before any is:
/// two documents whose files share a folder and a name stem would share
/// their staged folders, a document inside another's staged folder would
/// be mixed into its textures or codelists, and a document whose path runs
/// through another's file or names its staged folder could not be written
/// once the other is.
fn check_documents(documents: &[DocumentKey]) -> Result<(), String> {
    // Loose files share the sandbox; each archive is a namespace of its own.
    let mut namespaces: BTreeMap<Option<&str>, Vec<&str>> = BTreeMap::new();
    for document in documents {
        match &document.entry {
            None => namespaces.entry(None).or_default().push(&document.output),
            Some(entry) => {
                namespaces
                    .entry(Some(&document.output))
                    .or_default()
                    .push(entry);
                namespaces.entry(None).or_default().push(&document.output);
            }
        }
    }
    for (archive, mut paths) in namespaces {
        paths.sort_unstable();
        paths.dedup();
        let place = |path: &str| match archive {
            None => format!("`{path}`"),
            Some(archive) => format!("`{path}` in `{archive}`"),
        };
        let staged = |path: &str| -> Option<(String, [String; 2])> {
            // An archive's own path stages nothing beside it.
            if archive.is_none() && destination::is_archive_path(path) {
                return None;
            }
            let (parent, file_name) = match path.rsplit_once('/') {
                Some((parent, file_name)) => (format!("{parent}/"), file_name),
                None => (String::new(), path),
            };
            let stem = format!("{parent}{}", destination::file_stem(file_name));
            Some((
                stem.clone(),
                [format!("{stem}_appearance/"), format!("{stem}_codelists/")],
            ))
        };
        for &path in &paths {
            let as_folder = format!("{path}/");
            if let Some(inside) = paths.iter().find(|inside| inside.starts_with(&as_folder)) {
                return Err(format!(
                    "{} is inside {}, which is a file; give one of them another path",
                    place(inside),
                    place(path)
                ));
            }
        }
        let mut stems: HashMap<String, &str> = HashMap::new();
        for &path in &paths {
            let Some((stem, folders)) = staged(path) else {
                continue;
            };
            if let Some(other) = stems.insert(stem, path) {
                return Err(format!(
                    "{} and {} would share their texture and codelist folders; give the files different names",
                    place(other),
                    place(path)
                ));
            }
            for &inside in &paths {
                if folders
                    .iter()
                    .any(|folder| inside == folder.trim_end_matches('/'))
                {
                    return Err(format!(
                        "{} is the folder staged beside {}; give it another path",
                        place(inside),
                        place(path)
                    ));
                }
                if folders
                    .iter()
                    .any(|folder| inside.starts_with(folder.as_str()))
                {
                    return Err(format!(
                        "{} is inside the folder staged beside {}; move it out",
                        place(inside),
                        place(path)
                    ));
                }
            }
        }
    }
    Ok(())
}

/// `uri`'s path below `sandbox_root`, with `/` between folders, or `None`
/// when it is not below it.
fn sandbox_relative(sandbox_root: &Uri, uri: &Uri) -> Option<String> {
    let root = sandbox_root.as_str().trim_end_matches('/');
    let path = uri.as_str().strip_prefix(root)?.strip_prefix('/')?;
    (!path.is_empty()).then(|| path.to_owned())
}

/// Evaluate each entry's `schemaLocation`, check the entries and normalize them.
fn bind_ade_schemas(
    entries: &[AdeSchema],
    ctx: &NodeContext,
    version: CityGmlVersion,
) -> Result<Vec<AdeBinding>, String> {
    let locations = entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            entry
                .schema_location
                .compile()
                .map_err(|e| format!("Failed to compile `adeSchemas[{i}].schemaLocation`: {e}"))?
                .eval_string_variables_only(ctx.variables.clone())
                .map_err(|e| format!("Failed to evaluate `adeSchemas[{i}].schemaLocation`: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    validate_ade_schemas(entries, &locations, version)?;
    Ok(entries
        .iter()
        .zip(&locations)
        .map(|(entry, location)| AdeBinding::new(entry, location))
        .collect())
}

/// The schemes an ADE schema may be read from: Flow storage, or the network
/// through the egress-guarded schema fetcher.
const ADE_SCHEMA_SCHEMES: [&str; 5] = ["file", "gs", "ram", "http", "https"];

/// Schemes read over the network rather than through Flow storage.
fn is_remote_scheme(scheme: &str) -> bool {
    matches!(scheme, "http" | "https")
}

/// Check `adeSchemas`, given each entry's evaluated `schemaLocation`, before
/// anything is read, naming the offending field.
///
/// `schemaLocation` must be an absolute URL, so a relative path never resolves
/// against whatever directory the worker happens to run in, and its scheme must
/// be one of [`ADE_SCHEMA_SCHEMES`]. Its prefix must not be one `version` binds.
fn validate_ade_schemas(
    entries: &[AdeSchema],
    locations: &[String],
    version: CityGmlVersion,
) -> Result<(), String> {
    let built_in = Prefixes::for_version(version);
    let mut prefixes: HashSet<&str> = HashSet::new();
    let mut namespaces: HashSet<&str> = HashSet::new();
    for (i, (entry, schema_location)) in entries.iter().zip(locations).enumerate() {
        let field = |name: &str| format!("`adeSchemas[{i}].{name}`");
        for (name, value) in [
            ("prefix", &entry.prefix),
            ("namespace", &entry.namespace),
            ("schemaLocation", schema_location),
        ] {
            if value.trim().is_empty() {
                return Err(format!("{} is blank", field(name)));
            }
        }
        // Both are written into `xsi:schemaLocation`, a whitespace-separated list
        // of pairs, so whitespace inside either would shift every pair after it.
        for (name, value) in [
            ("namespace", Some(&entry.namespace)),
            ("declaredLocation", entry.declared_location.as_ref()),
        ] {
            if value.is_some_and(|value| {
                !value.trim().is_empty() && value.chars().any(char::is_whitespace)
            }) {
                return Err(format!(
                    "{} must not contain whitespace; encode a space as `%20`",
                    field(name)
                ));
            }
        }
        if !writer::is_ncname(&entry.prefix) {
            return Err(format!(
                "{} `{}` is not a valid XML prefix; use letters, digits, `_`, `-` and `.`, starting with a letter or `_`",
                field("prefix"),
                entry.prefix
            ));
        }
        if built_in.namespace(&entry.prefix).is_some() {
            return Err(format!(
                "{} `{}` is reserved by the writer; choose another",
                field("prefix"),
                entry.prefix
            ));
        }
        // Reserved by XML Namespaces, so binding one would make the output malformed.
        if matches!(entry.prefix.as_str(), "xml" | "xmlns") {
            return Err(format!(
                "{} `{}` is reserved by XML; choose another",
                field("prefix"),
                entry.prefix
            ));
        }
        if !prefixes.insert(entry.prefix.as_str()) {
            return Err(format!(
                "{} `{}` is used by an earlier entry",
                field("prefix"),
                entry.prefix
            ));
        }
        if !namespaces.insert(entry.namespace.as_str()) {
            return Err(format!(
                "{} `{}` is used by an earlier entry",
                field("namespace"),
                entry.namespace
            ));
        }
        let location = url::Url::parse(schema_location).map_err(|e| {
            format!(
                "{} `{schema_location}` is not an absolute URL ({e}); give an `https://` URL or a `file://` or `gs://` path",
                field("schemaLocation"),
            )
        })?;
        if !ADE_SCHEMA_SCHEMES.contains(&location.scheme()) {
            return Err(format!(
                "{} `{schema_location}` uses the `{}` scheme; the writer reads schemas only from {}",
                field("schemaLocation"),
                location.scheme(),
                ADE_SCHEMA_SCHEMES
                    .map(|scheme| format!("`{scheme}://`"))
                    .join(", "),
            ));
        }
        if entry
            .declared_location
            .as_ref()
            .is_some_and(|declared| declared.trim().is_empty())
        {
            return Err(format!(
                "{} is blank; give a location or leave it out to use `schemaLocation`",
                field("declaredLocation")
            ));
        }
    }
    Ok(())
}

/// The CityGML class and the source `gml:id` a feature records under the
/// configured keys. An unresolved or missing class becomes the generic class,
/// `gen:GenericCityObject` in 2.0 or `gen:GenericOccupiedSpace` in 3.0; a
/// missing id is minted by the writer.
///
/// Only an unresolved value is reported, by adding its code to `codes`. A
/// missing or non-text one claims no class, so the fallback is what was asked
/// for.
fn city_object_identity(
    feature: &Feature,
    keys: &ResolvedKeys,
    classes: &mut ClassResolver,
    codes: &mut HashSet<ErrorCode>,
) -> (CityClass, Option<String>) {
    let class = match feature
        .get(keys.feature_type.as_str())
        .and_then(|value| value.as_string())
    {
        None => classes.generic(),
        Some(value) => classes.class_of(&value).unwrap_or_else(|| {
            codes.insert(ErrorCode::CitygmlUnknownFeatureType);
            classes.generic()
        }),
    };
    let gml_id = feature
        .get(keys.gml_id.as_str())
        .and_then(|value| value.as_string());
    (class, gml_id)
}

/// The `gml:id` of the object `feature` nests under.
#[cfg(feature = "new-geometry")]
fn parent_key(feature: &Feature, keys: &ResolvedKeys) -> Option<String> {
    feature
        .get(keys.parent_gml_id.as_str())
        .and_then(|value| value.as_string())
}

/// The legacy writer flattens nested objects onto their feature, so it nests
/// no feature in another either.
#[cfg(not(feature = "new-geometry"))]
fn parent_key(_feature: &Feature, _keys: &ResolvedKeys) -> Option<String> {
    None
}

/// The mask a `lodFilter` selects. A level above `version`'s maximum is refused,
/// which also keeps a shift of 8 or more from wrapping the `u8` mask onto another level.
fn build_lod_mask(
    lod_filter: &Option<Vec<u8>>,
    version: CityGmlVersion,
) -> Result<LodMask, String> {
    let profile = version::profile(version);
    match lod_filter {
        Some(lods) if !lods.is_empty() => {
            let mut mask = LodMask::default();
            for &lod in lods {
                if lod > profile.max_lod {
                    return Err(format!(
                        "`lodFilter` holds {lod}; CityGML {} levels of detail run from 0 to {}",
                        profile.version.as_str(),
                        profile.max_lod
                    ));
                }
                mask.add_lod(lod);
            }
            Ok(mask)
        }
        _ => Ok(LodMask::all()),
    }
}

// Its CityGML 3.0 text is in `CITYGML_3_PARAMETER_DOCS`.
/// # CityGmlWriter Parameters
///
/// Configuration for writing features to CityGML 2.0 files.
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CityGmlWriterParam {
    // Its CityGML 3.0 text is in `CITYGML_3_PARAMETER_DOCS`.
    /// # Output File
    /// Path of the CityGML file to create, as text or an expression over workflow variables and feature attributes, such as `"bldg/" + attributes["_meshcode"] + "_bldg_6697_op.gml"` for one file per mesh, where each nested object goes with the top-level object it belongs to. A path ending in `.zip` is one zip archive holding the CityGML files with their textures and codelists, written whole by this writer, so every feature for that archive must reach this writer.
    pub output: Code,
    /// # Path in Archive
    /// Only used when Output File ends in `.zip`: where the CityGML file goes inside the archive, as a path from its top with `/` between folders, given as text or an expression over workflow variables and feature attributes, such as `"udx/bldg/" + attributes["_meshcode"] + "_bldg_6697_op.gml"` for one file per mesh. Defaults to the archive's own name with `.gml`, at the top of the archive.
    #[serde(default)]
    pub path_in_archive: Option<Code>,
    /// # Pretty Print
    /// Whether to indent the output for readability. Defaults to true.
    #[serde(default = "default_pretty_print")]
    pub pretty_print: Option<bool>,
    // Its CityGML 3.0 text is in `CITYGML_3_PARAMETER_DOCS`.
    /// # LOD Filter
    /// Levels of detail to write, each from 0 to 4, such as [0, 1, 2]. Every level is written when this is empty or left out.
    #[serde(default)]
    #[schemars(inner(range(max = 4)))]
    pub lod_filter: Option<Vec<u8>>,
    /// # EPSG Code
    /// EPSG code to declare when the geometry carries no CRS of its own. Otherwise the CRS is taken from the geometry, and a different code here is an error, as the writer does not reproject.
    #[serde(default)]
    pub epsg_code: Option<u32>,
    /// # Attribute Keys
    /// Names of the attributes the writer reads its CityGML inputs from, for data that did not come from a CityGML reader. Any key left out uses the reader's name.
    #[serde(default)]
    pub attribute_keys: Option<AttributeKeys>,
    // Its CityGML 3.0 text is in `CITYGML_3_PARAMETER_DOCS`.
    /// # ADE Schemas
    /// Application Domain Extensions (ADEs) such as PLATEAU i-UR whose classes and properties may be written, each naming its prefix (such as `uro`), namespace and XSD location. List every ADE the features use: a class from an ADE left out is written as `gen:GenericCityObject`, and the objects nested in it as top-level objects.
    #[serde(default)]
    pub ade_schemas: Option<Vec<AdeSchema>>,
}

/// # ADE Schema
/// An Application Domain Extension the writer can write classes from.
#[derive(Serialize, Deserialize, Debug, Clone, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdeSchema {
    // Its CityGML 3.0 text is in `CITYGML_3_PARAMETER_DOCS`.
    /// # Prefix
    /// Prefix for the ADE, such as `uro`. It cannot reuse a CityGML 2.0 prefix.
    pub prefix: String,
    /// # Namespace
    /// The ADE's namespace, as declared by its XSD's `targetNamespace`.
    pub namespace: String,
    // Its CityGML 3.0 text is in `CITYGML_3_PARAMETER_DOCS`.
    /// # Schema Location
    /// Path or expression for where to read the ADE's XSD, as an `https://` URL such as the official i-UR schema, or a `file://` or `gs://` path. Schemas it imports by relative path are read from beside it. Imports of the OGC schemas come from the copy built into Flow.
    pub schema_location: Code,
    /// # Declared Location
    /// Schema location written into the output's `xsi:schemaLocation` for this namespace, such as the official URL or a path relative to the output. Defaults to `schemaLocation`.
    #[serde(default)]
    pub declared_location: Option<String>,
}

fn default_pretty_print() -> Option<bool> {
    Some(true)
}

/// An `adeSchemas` entry once validated, with its location normalized.
#[derive(Debug, Clone)]
struct AdeBinding {
    prefix: String,
    namespace: String,
    location: String,
    declared_location: String,
}

impl AdeBinding {
    /// Only for an entry `validate_ade_schemas` accepted, with its evaluated
    /// `schema_location`, which therefore parses.
    fn new(entry: &AdeSchema, schema_location: &str) -> Self {
        let location = url::Url::parse(schema_location)
            .map(|url| url.to_string())
            .unwrap_or_else(|_| schema_location.to_string());
        Self {
            prefix: entry.prefix.clone(),
            namespace: entry.namespace.clone(),
            declared_location: entry
                .declared_location
                .clone()
                .unwrap_or_else(|| location.clone()),
            location,
        }
    }
}

/// The Flow storage URI for a schema or texture location.
///
/// The loader keys documents by `Url`'s normalized form, which percent-encodes
/// the path, while Flow storage takes the path as it is. Left encoded, a
/// directory such as `a b` or `スキーマ` would be looked up as `a%20b`.
fn storage_uri(location: &str) -> Result<Uri, String> {
    let url = url::Url::parse(location).map_err(|e| format!("`{location}`: {e}"))?;
    if url.scheme() == "file" {
        let path = url
            .to_file_path()
            .map_err(|()| format!("`{location}` is not a local file path"))?;
        return Uri::try_from(path).map_err(|e| e.to_string());
    }
    let path = percent_decode_str(url.path())
        .decode_utf8()
        .map_err(|e| format!("`{location}`: {e}"))?;
    Uri::from_str(&format!(
        "{}://{}{path}",
        url.scheme(),
        url.host_str().unwrap_or_default()
    ))
    .map_err(|e| e.to_string())
}

/// [`load_ade_schemas`] on a thread of its own: the writer is built inside the
/// async runtime, and the blocking reads must not run on one of its workers.
fn load_ade_schemas_off_runtime(
    ade: &[AdeBinding],
    storage_resolver: &Arc<StorageResolver>,
    version: CityGmlVersion,
) -> Result<SchemaSet, String> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| load_ade_schemas(ade, storage_resolver, version))
            .join()
            .unwrap_or_else(|_| Err("adeSchemas: reading the schemas panicked".to_string()))
    })
}

/// The core schemas of `version` plus each ADE's, read through Flow storage,
/// or over the network for an http or https location.
fn load_ade_schemas(
    ade: &[AdeBinding],
    storage_resolver: &Arc<StorageResolver>,
    version: CityGmlVersion,
) -> Result<SchemaSet, String> {
    let sources: Vec<AdeSource> = ade
        .iter()
        .map(|binding| AdeSource {
            namespace: binding.namespace.clone(),
            location: binding.location.clone(),
        })
        .collect();
    let read = |location: &str| -> Result<Vec<u8>, String> {
        // Relative joins stay on the entry's scheme, and the storage resolver
        // would read any other, so refuse anything unlisted.
        let scheme = url::Url::parse(location)
            .map(|url| url.scheme().to_owned())
            .map_err(|e| format!("`{location}`: {e}"))?;
        if !ADE_SCHEMA_SCHEMES.contains(&scheme.as_str()) {
            return Err(format!(
                "`{location}` uses the `{scheme}` scheme; ADE schemas are read only from {}",
                ADE_SCHEMA_SCHEMES.join(", ")
            ));
        }
        // Not through Flow storage, whose http reads reach any address: the
        // schema fetcher refuses internal ones and caches what it fetches.
        if is_remote_scheme(&scheme) {
            return reearth_flow_http::fetch_remote_schema(location).map_err(|e| e.to_string());
        }
        let uri = storage_uri(location)?;
        let storage = storage_resolver.resolve(&uri).map_err(|e| e.to_string())?;
        storage
            .get_sync(uri.path().as_path())
            .map(|bytes| bytes.to_vec())
            .map_err(|e| e.to_string())
    };
    SchemaSet::with_ade_from(version, &sources, &read).map_err(|e| format!("adeSchemas: {e}"))
}

#[derive(Debug, Clone)]
struct CityGmlWriterCompiledParam {
    output: CompiledCode,
    path_in_archive: Option<CompiledCode>,
    epsg_code: Option<u32>,
    pretty_print: Option<bool>,
    ade: Vec<AdeBinding>,
}

/// The file one document is written as: a loose file at `output`, or the
/// entry at `entry` in the archive at `output`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct DocumentKey {
    output: String,
    entry: Option<String>,
}

#[derive(Debug, Clone)]
struct CityGmlWriterSink {
    params: CityGmlWriterCompiledParam,
    /// The action that built this sink.
    name: &'static str,
    /// The CityGML version written, fixed by the action.
    version: CityGmlVersion,
    /// The core set plus the ADEs, or `None` for the core set alone.
    schema: Option<Arc<SchemaSet>>,
    lod_mask: LodMask,
    keys: ResolvedKeys,
    buffer: Vec<Feature>,
    /// Per buffered feature, its index in `documents`, or `None` when its
    /// paths failed, held in `path_errors`.
    document_of: Vec<Option<usize>>,
    /// Each document the features were given, in arrival order.
    documents: Vec<DocumentKey>,
    document_index: HashMap<DocumentKey, usize>,
    /// Why a buffered feature's paths failed, by its index. Reported only if
    /// the feature turns out to be top-level: a nested object goes with the
    /// object it belongs to, so its own paths are never used.
    path_errors: HashMap<usize, (ErrorCode, String)>,
}

impl CityGmlWriterSink {
    /// The document `ctx`'s feature is given by its evaluated paths, or the
    /// code and message to report should the feature turn out to be
    /// top-level.
    fn document(&self, ctx: &ExecutorContext) -> Result<DocumentKey, (ErrorCode, String)> {
        let evaluate = |code: &CompiledCode, title: &str| {
            code.eval_string(&ctx.feature, ctx.variables.clone())
                .map_err(|e| {
                    (
                        ErrorCode::ExprEvaluationFailed,
                        format!("failed to evaluate {title}: {e}"),
                    )
                })
        };
        let output = evaluate(&self.params.output, "Output File")?;
        let path_in_archive = self
            .params
            .path_in_archive
            .as_ref()
            .map(|code| evaluate(code, "Path in Archive"))
            .transpose()?;
        document_key(&ctx.sandbox_root, &output, path_in_archive.as_deref())
            .map_err(|message| (ErrorCode::CitygmlInvalidOutputPath, message))
    }
}

impl Sink for CityGmlWriterSink {
    fn name(&self) -> &str {
        self.name
    }

    /// Buffering only, with the document the feature's paths give it; the
    /// envelope and CRS are folded during conversion in `finish`.
    fn process(&mut self, ctx: ExecutorContext) -> Result<(), BoxedError> {
        let document = match self.document(&ctx) {
            Ok(document) => Some(match self.document_index.get(&document) {
                Some(&index) => index,
                None => {
                    let index = self.documents.len();
                    self.document_index.insert(document.clone(), index);
                    self.documents.push(document);
                    index
                }
            }),
            Err(error) => {
                self.path_errors.insert(self.buffer.len(), error);
                None
            }
        };
        self.document_of.push(document);
        self.buffer.push(ctx.feature);
        Ok(())
    }

    fn finish(&self, ctx: NodeContext) -> Result<(), BoxedError> {
        if self.buffer.is_empty() {
            return Ok(());
        }

        // Documents in path order, so an archive's entries and the order files
        // are written in do not depend on the order features arrived in.
        let mut order: Vec<usize> = (0..self.documents.len()).collect();
        order.sort_by(|&a, &b| self.documents[a].cmp(&self.documents[b]));
        let mut rank = vec![0; order.len()];
        for (position, &document) in order.iter().enumerate() {
            rank[document] = position;
        }
        let documents: Vec<&DocumentKey> = order.iter().map(|&i| &self.documents[i]).collect();
        let document_of: Vec<Option<usize>> = self
            .document_of
            .iter()
            .map(|document| document.map(|i| rank[i]))
            .collect();

        // Every output is opened before anything is written; each was resolved
        // in the output folder when its first feature was buffered.
        let mut outputs: BTreeMap<&str, crate::SinkOutput> = BTreeMap::new();
        for document in &documents {
            if !outputs.contains_key(document.output.as_str()) {
                let out = crate::SinkOutput::new(
                    &ctx.sandbox_root,
                    &document.output,
                    &ctx.storage_resolver,
                )
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
                outputs.insert(&document.output, out);
            }
        }

        // Each archive's last document, after which it is finished and
        // written. Documents are in path order, so an archive's documents are
        // written one after another and only one archive is open at a time.
        // A local archive is built beside its file and moved onto it.
        let mut archives: BTreeMap<&str, ArchiveWriter> = BTreeMap::new();
        let mut last_of_archive: HashMap<&str, usize> = HashMap::new();
        for (index, document) in documents.iter().enumerate() {
            if document.entry.is_some() {
                let output = document.output.as_str();
                archives
                    .entry(output)
                    .or_insert_with(|| ArchiveWriter::for_output(outputs[output].uri()));
                last_of_archive.insert(output, index);
            }
        }

        // The core set is loaded once per process; a set with ADEs, when the
        // writer was built.
        let version = self.version;
        let schema: &SchemaSet = match &self.schema {
            Some(schema) => schema,
            None => core_schema(version)?,
        };
        let bindings: Vec<(String, String)> = self
            .params
            .ade
            .iter()
            .map(|binding| (binding.prefix.clone(), binding.namespace.clone()))
            .collect();
        let prefixes = Prefixes::with_ade_for(version, &bindings);
        let ade_locations: Vec<(String, String)> = self
            .params
            .ade
            .iter()
            .map(|binding| (binding.namespace.clone(), binding.declared_location.clone()))
            .collect();

        let destinations: Vec<Destination> = documents
            .iter()
            .map(|document| match &document.entry {
                None => Destination::Storage {
                    output: outputs[document.output.as_str()].uri(),
                    sandbox_root: &ctx.sandbox_root,
                },
                Some(path) => Destination::Archive {
                    archive: &archives[document.output.as_str()],
                    path,
                },
            })
            .collect();

        let mut events = FinishEvents {
            sink: self,
            ctx: &ctx,
            documents: &documents,
            outputs: &outputs,
            archives: &archives,
            last_of_archive,
            fatal: None,
        };
        let written = write_citygml_documents(
            &destinations,
            &document_of,
            &mut events,
            &self.buffer,
            &self.lod_mask,
            &self.keys,
            self.params.epsg_code,
            self.params.pretty_print.unwrap_or(true),
            &ctx.storage_resolver,
            ctx.diagnostics.as_deref(),
            schema,
            &prefixes,
            &ade_locations,
        );
        // The diagnostic itself, so its code is not lost in a message.
        if let Some(diagnostic) = events.fatal {
            return Err(Box::new(diagnostic));
        }
        written?;

        Ok(())
    }
}

/// What [`CityGmlWriterSink::finish`] does as the documents are written.
struct FinishEvents<'a> {
    sink: &'a CityGmlWriterSink,
    ctx: &'a NodeContext,
    /// In path order, as indexed by the writer.
    documents: &'a [&'a DocumentKey],
    outputs: &'a BTreeMap<&'a str, crate::SinkOutput>,
    archives: &'a BTreeMap<&'a str, ArchiveWriter>,
    /// Each archive's last document, after which it is finished and written.
    last_of_archive: HashMap<&'a str, usize>,
    /// The diagnostic a fatal path error raised, returned as it is.
    fatal: Option<Diagnostic>,
}

impl DocumentEvents for FinishEvents<'_> {
    /// A top-level feature whose paths failed: reported now, as only the join
    /// tells a top-level feature from a nested one. A fatal report stops the
    /// write before any document is written.
    fn unplaced(&mut self, feature: usize) -> Result<(), SinkError> {
        let Some((code, message)) = self.sink.path_errors.get(&feature) else {
            return Ok(());
        };
        let feature_ctx = ExecutorContext::new_with_node_context_feature_and_port(
            self.ctx,
            self.sink.buffer[feature].clone(),
            FEATURES_PORT.clone(),
        );
        match feature_ctx.report(DiagnosticDraft::new(*code).with_message(message.clone())) {
            Ok(_) => Ok(()),
            Err(diagnostic) => {
                let error = SinkError::CityGmlWriter(diagnostic.to_string());
                self.fatal = Some(diagnostic);
                Err(error)
            }
        }
    }

    /// The files are checked against each other only once the join shows
    /// which are written: a path only nested objects were given is unused.
    fn assigned(&mut self, receives: &[bool]) -> Result<(), SinkError> {
        let written: Vec<DocumentKey> = self
            .documents
            .iter()
            .zip(receives)
            .filter(|(_, receives)| **receives)
            .map(|(document, _)| (*document).clone())
            .collect();
        check_documents(&written).map_err(SinkError::CityGmlWriter)
    }

    fn done(&mut self, index: usize) -> Result<(), SinkError> {
        let document = self.documents[index];
        let output = document.output.as_str();
        if document.entry.is_none() || self.last_of_archive[output] != index {
            return Ok(());
        }
        // No document means no archive, as no document means no loose file.
        match self.archives[output].finish()? {
            Some(FinishedArchive::Bytes(bytes)) => self.outputs[output]
                .write(bytes)
                .map_err(|e| SinkError::CityGmlWriter(e.to_string())),
            Some(FinishedArchive::InPlace) | None => Ok(()),
        }
    }
}

#[cfg(all(test, not(feature = "new-geometry")))]
mod diagnostics_tests {
    use std::str::FromStr;
    use std::sync::Arc;

    use indexmap::IndexMap;
    use reearth_flow_common::uri::Uri;
    use reearth_flow_diagnostics::{
        Disposition, DispositionPolicy, ErrorCode, OverrideInput, PolicyInput,
    };
    use reearth_flow_runtime::diagnostics::NodeDiagnosticsHandle;
    use reearth_flow_runtime::node::NodeHandle;
    use reearth_flow_storage::resolve::StorageResolver;
    use reearth_flow_types::{AttributeValue, GeometryValue};
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn non_citygml_geometry_feature_is_reported_not_silently_dropped() {
        let tmp = tempdir().unwrap();
        let sandbox_root = Uri::from_str(&format!("file://{}", tmp.path().display())).unwrap();
        let output = Uri::from_str(&format!("file://{}/out.gml", tmp.path().display())).unwrap();
        let storage_resolver = Arc::new(StorageResolver::new());

        let handle = Arc::new(NodeDiagnosticsHandle::new(
            "n1".to_string(),
            NodeHandle::for_test("n1"),
            "writer".into(),
            "CityGML Writer".into(),
            Arc::default(),
            Arc::new(reearth_flow_diagnostics::DispositionPolicy::default()),
            true,
        ));

        // `Feature::from` on an empty attribute map carries `GeometryValue::None`,
        // which does not match `GeometryValue::CityGmlGeometry` — this exercises
        // the non-CityGML drop lane without fabricating CityGML geometry.
        let features = vec![Feature::from(IndexMap::<String, AttributeValue>::new())];

        write_citygml_to_storage(
            &output,
            &sandbox_root,
            &features,
            &LodMask::all(),
            &ResolvedKeys::default(),
            None,
            false,
            &storage_resolver,
            Some(&handle),
            core_schema(CityGmlVersion::V2).unwrap(),
            &Prefixes::citygml2(),
            &[],
        )
        .unwrap();

        let summaries = handle.inner.drain_summaries();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].aggregated.as_ref().unwrap().count, 1);
        assert!(
            summaries[0]
                .message
                .contains("citygml.non_citygml_geometry")
        );
    }

    /// A `citygml.empty_geometry` drop promoted to `reject` by an
    /// `errorPolicy` override must also write a side-file shard row, not
    /// just the aggregation bucket — exercised end to end via
    /// `write_citygml_to_storage`, not just the isolated
    /// `NodeDiagnosticsHandle` API.
    #[test]
    fn empty_geometry_feature_reject_override_captures_a_side_file_row_matching_the_bucket() {
        let tmp = tempdir().unwrap();
        let sandbox_root = Uri::from_str(&format!("file://{}", tmp.path().display())).unwrap();
        let output = Uri::from_str(&format!("file://{}/out.gml", tmp.path().display())).unwrap();
        let storage_resolver = Arc::new(StorageResolver::new());

        let policy = DispositionPolicy::compile(PolicyInput {
            side_file: true,
            overrides: vec![OverrideInput {
                node: Some("n1".to_string()),
                code: Some("citygml.empty_geometry".to_string()),
                category: None,
                disposition: Disposition::Reject,
            }],
            ..Default::default()
        })
        .expect("policy should compile");

        let handle = Arc::new(NodeDiagnosticsHandle::new(
            "n1".to_string(),
            NodeHandle::for_test("n1"),
            "writer".into(),
            "CityGML Writer".into(),
            Arc::default(),
            Arc::new(policy),
            true,
        ));

        // A feature whose geometry IS a `CityGmlGeometry` (so it clears the
        // non-CityGML-geometry lane above) but has zero `gml_geometries`, so
        // `convert_citygml_geometry` yields zero entries -- this hits the
        // *second* report_drop call site (empty-converted), not the first.
        let geometry = reearth_flow_types::Geometry::new_with(
            4326,
            GeometryValue::CityGmlGeometry(reearth_flow_types::CityGmlGeometry::default()),
        );
        let features = vec![Feature::new_with_attributes_and_geometry(
            reearth_flow_types::Attributes::new(),
            geometry,
        )];
        let feature_id = features[0].id;

        write_citygml_to_storage(
            &output,
            &sandbox_root,
            &features,
            &LodMask::all(),
            &ResolvedKeys::default(),
            None,
            false,
            &storage_resolver,
            Some(&handle),
            core_schema(CityGmlVersion::V2).unwrap(),
            &Prefixes::citygml2(),
            &[],
        )
        .unwrap();

        let summaries = handle.inner.drain_summaries();
        assert_eq!(summaries.len(), 1);
        assert_eq!(
            summaries[0].effective_disposition,
            Some(Disposition::Reject)
        );
        let bucket_count = summaries[0].aggregated.as_ref().unwrap().count;
        assert_eq!(bucket_count, 1);

        let (rows, overflow) = handle
            .drain_reject_rows()
            .expect("a reject row should have been captured");
        assert_eq!(overflow, 0);
        assert_eq!(
            rows.len() as u64,
            bucket_count,
            "side-file row count must match the aggregation bucket count"
        );
        assert_eq!(rows[0].feature_id, Some(feature_id));
        // The source geometry IS present (a CityGmlGeometry, just one that
        // converts to zero entries), so has_geometry is honestly `true`.
        assert_eq!(rows[0].has_geometry, Some(true));
        assert_eq!(rows[0].code, ErrorCode::CitygmlEmptyGeometry);
    }
}

#[cfg(test)]
mod sandbox_tests {
    use reearth_flow_common::uri::Uri;
    use reearth_flow_storage::resolve::StorageResolver;
    use std::str::FromStr;
    use tempfile::tempdir;

    /// Texture dst paths outside the configured sandbox_root must be rejected
    /// by SinkOutput::new — this catches any regression that would
    /// reintroduce the direct dst_storage.put_sync bypass.
    #[test]
    fn texture_dst_write_outside_sandbox_root_is_rejected() {
        let tmp = tempdir().unwrap();
        let inside = tmp.path().join("inside");
        std::fs::create_dir(&inside).unwrap();

        let sandbox_root = Uri::from_str(&format!("file://{}", inside.display())).unwrap();
        let resolver = StorageResolver::new();

        // A traversal path that would escape sandbox_root must be rejected by SinkOutput::new.
        let result = crate::SinkOutput::new(&sandbox_root, "../../outside/texture.png", &resolver);
        assert!(
            result.is_err(),
            "Texture dst outside sandbox root must be rejected; got: {:?}",
            result.ok().map(|s| s.uri().clone())
        );
    }

    /// `stage_textures` is shared, so this covers both worlds. Everything runs
    /// over `ram://`; a per-test resolver keeps the memory backends isolated.
    mod staging {
        use std::str::FromStr;
        use std::sync::Arc;

        use bytes::Bytes;
        use reearth_flow_common::image::MimeType;
        use reearth_flow_common::uri::Uri;
        use reearth_flow_storage::resolve::StorageResolver;
        use url::Url;

        use super::super::model::{TextureRef, TextureSource};
        use super::super::stage_textures;

        /// The legacy world's policy: a texture that cannot be staged warns and
        /// the write carries on.
        const LENIENT: bool = false;
        /// The unified world's policy: it aborts the write instead.
        const STRICT: bool = true;

        fn resolver() -> Arc<StorageResolver> {
            Arc::new(StorageResolver::new())
        }

        fn put(resolver: &StorageResolver, uri: &str, bytes: &'static [u8]) {
            let uri = Uri::from_str(uri).unwrap();
            resolver
                .resolve(&uri)
                .unwrap()
                .put_sync(uri.path().as_path(), Bytes::from_static(bytes))
                .unwrap();
        }

        fn read(resolver: &StorageResolver, uri: &str) -> Bytes {
            let uri = Uri::from_str(uri).unwrap();
            resolver
                .resolve(&uri)
                .unwrap()
                .get_sync(uri.path().as_path())
                .unwrap_or_else(|e| panic!("expected a staged file at {uri}: {e}"))
        }

        fn exists(resolver: &StorageResolver, uri: &str) -> bool {
            let uri = Uri::from_str(uri).unwrap();
            resolver
                .resolve(&uri)
                .unwrap()
                .get_sync(uri.path().as_path())
                .is_ok()
        }

        /// The manifest a conversion hands back for `uris`, in order — keyed on
        /// the source URI, which is what a URI-backed raster's key always is.
        fn manifest(uris: &[&str]) -> Vec<TextureRef> {
            uris.iter()
                .map(|uri| TextureRef {
                    key: uri.to_string(),
                    source: TextureSource::Uri(Url::parse(uri).unwrap()),
                })
                .collect()
        }

        /// The collision regression: dedup is by source URI, so two distinct
        /// sources sharing a basename used to stage to one destination and the
        /// second silently overwrote the first.
        #[test]
        fn two_sources_sharing_a_basename_stage_to_distinct_files() {
            let resolver = resolver();
            put(&resolver, "ram:///src/a/wall.png", b"first");
            put(&resolver, "ram:///src/b/wall.png", b"second");

            let sandbox_root = Uri::from_str("ram:///jobs/collision").unwrap();
            let output = Uri::from_str("ram:///jobs/collision/city.gml").unwrap();
            let textures = manifest(&["ram:///src/a/wall.png", "ram:///src/b/wall.png"]);

            let remap =
                stage_textures(&textures, &output, &sandbox_root, &resolver, LENIENT).unwrap();

            assert_eq!(
                remap.get("ram:///src/a/wall.png").map(String::as_str),
                Some("city_appearance/wall.png")
            );
            assert_eq!(
                remap.get("ram:///src/b/wall.png").map(String::as_str),
                Some("city_appearance/wall_1.png")
            );
            assert_eq!(
                read(&resolver, "ram:///jobs/collision/city_appearance/wall.png"),
                Bytes::from_static(b"first")
            );
            assert_eq!(
                read(
                    &resolver,
                    "ram:///jobs/collision/city_appearance/wall_1.png"
                ),
                Bytes::from_static(b"second")
            );
        }

        /// Dedup stays keyed on the source URI: one image referenced twice is
        /// staged once and claims one destination name.
        #[test]
        fn the_same_source_twice_stages_once() {
            let resolver = resolver();
            put(&resolver, "ram:///src/wall.png", b"only");

            let sandbox_root = Uri::from_str("ram:///jobs/dedup").unwrap();
            let output = Uri::from_str("ram:///jobs/dedup/city.gml").unwrap();
            let textures = manifest(&["ram:///src/wall.png", "ram:///src/wall.png"]);

            let remap =
                stage_textures(&textures, &output, &sandbox_root, &resolver, LENIENT).unwrap();

            assert_eq!(remap.len(), 1, "one source URI, one remap entry");
            assert_eq!(
                remap.get("ram:///src/wall.png").map(String::as_str),
                Some("city_appearance/wall.png")
            );
            assert!(
                !exists(&resolver, "ram:///jobs/dedup/city_appearance/wall_1.png"),
                "a repeated source must not claim a second destination name"
            );
        }

        /// A URI with no path segments yields no file name to stage under, so it
        /// is warned about and skipped rather than aborting the whole write.
        #[test]
        fn segment_less_uri_is_skipped() {
            let resolver = resolver();
            let sandbox_root = Uri::from_str("ram:///jobs/segmentless").unwrap();
            let output = Uri::from_str("ram:///jobs/segmentless/city.gml").unwrap();
            let textures = manifest(&["data:image/png;base64,AAAA"]);

            let remap =
                stage_textures(&textures, &output, &sandbox_root, &resolver, LENIENT).unwrap();

            assert!(
                remap.is_empty(),
                "a skipped texture keeps its original app:imageURI; got {remap:?}"
            );
        }

        /// A raster that arrived as bytes has no URI to name it, so it is named
        /// after its key with the extension its MIME type fixes — one per value
        /// of the closed three-value enum.
        #[test]
        fn an_in_memory_raster_stages_under_its_mime_types_extension() {
            let resolver = resolver();
            let sandbox_root = Uri::from_str("ram:///jobs/inline").unwrap();
            let output = Uri::from_str("ram:///jobs/inline/city.gml").unwrap();
            let textures: Vec<TextureRef> = [
                (MimeType::ImageJpeg, "jpg", &b"jpeg-bytes"[..]),
                (MimeType::ImagePng, "png", &b"png-bytes"[..]),
                (MimeType::ImageWebp, "webp", &b"webp-bytes"[..]),
            ]
            .iter()
            .map(|(mime, ext, bytes)| TextureRef {
                key: format!("hash_{ext}"),
                source: TextureSource::InMemory {
                    mime: *mime,
                    bytes: Bytes::from_static(bytes),
                },
            })
            .collect();

            let remap = stage_textures(&textures, &output, &sandbox_root, &resolver, STRICT)
                .expect("in-memory rasters need no source to read");

            for (ext, bytes) in [
                ("jpg", &b"jpeg-bytes"[..]),
                ("png", &b"png-bytes"[..]),
                ("webp", &b"webp-bytes"[..]),
            ] {
                assert_eq!(
                    remap.get(&format!("hash_{ext}")).map(String::as_str),
                    Some(format!("city_appearance/hash_{ext}.{ext}").as_str())
                );
                assert_eq!(
                    read(
                        &resolver,
                        &format!("ram:///jobs/inline/city_appearance/hash_{ext}.{ext}")
                    ),
                    Bytes::copy_from_slice(bytes)
                );
            }
        }

        /// The two worlds' policies, on one input: a texture whose source does
        /// not exist. The legacy path leaves the original `app:imageURI` in the
        /// document and carries on.
        #[test]
        fn an_unreadable_texture_warns_in_the_legacy_path() {
            let resolver = resolver();
            let sandbox_root = Uri::from_str("ram:///jobs/missing").unwrap();
            let output = Uri::from_str("ram:///jobs/missing/city.gml").unwrap();
            let textures = manifest(&["ram:///src/absent.png"]);

            let remap = stage_textures(&textures, &output, &sandbox_root, &resolver, LENIENT)
                .expect("the legacy path tolerates an unreadable texture");

            assert!(remap.is_empty(), "nothing was staged; got {remap:?}");
        }

        /// The unified path fails the write instead, because it resolved the
        /// appearance itself and the document would name an image nobody wrote.
        #[test]
        fn an_unreadable_texture_fails_the_write_in_the_unified_path() {
            let resolver = resolver();
            let sandbox_root = Uri::from_str("ram:///jobs/missing-strict").unwrap();
            let output = Uri::from_str("ram:///jobs/missing-strict/city.gml").unwrap();
            let textures = manifest(&["ram:///src/absent.png"]);

            let message = stage_textures(&textures, &output, &sandbox_root, &resolver, STRICT)
                .unwrap_err()
                .to_string();

            assert!(message.contains("ram:///src/absent.png"), "{message}");
            assert!(message.contains("never written"), "{message}");
        }

        /// The staged path sits under the GML's directory while the remap stays
        /// GML-relative — what keeps `app:imageURI` resolvable across groups.
        #[test]
        fn staged_path_is_beside_the_gml_and_remap_stays_gml_relative() {
            let resolver = resolver();
            put(&resolver, "ram:///src/wall.png", b"bytes");

            let sandbox_root = Uri::from_str("ram:///jobs/nested").unwrap();
            let output = Uri::from_str("ram:///jobs/nested/group/city.gml").unwrap();
            let textures = manifest(&["ram:///src/wall.png"]);

            let remap =
                stage_textures(&textures, &output, &sandbox_root, &resolver, LENIENT).unwrap();

            assert_eq!(
                remap.get("ram:///src/wall.png").map(String::as_str),
                Some("city_appearance/wall.png")
            );
            assert_eq!(
                read(
                    &resolver,
                    "ram:///jobs/nested/group/city_appearance/wall.png"
                ),
                Bytes::from_static(b"bytes")
            );
        }
    }
}

#[cfg(test)]
mod attribute_keys_tests {
    use std::collections::HashMap;

    use reearth_flow_runtime::errors::BoxedError;
    use reearth_flow_runtime::event::EventHub;
    use reearth_flow_runtime::executor_operation::NodeContext;
    use reearth_flow_runtime::node::{Sink, SinkFactory};
    use reearth_flow_types::{AttributeValue, Feature};
    use serde_json::{Value, json};

    use super::attribute_keys::{AttributeKeys, ResolvedKeys};
    use super::classes::{CityClass, Prefixes};
    use super::{
        CityGmlVersion, CityGmlWriterFactory, ClassResolver, SchemaSet, build_lod_mask,
        city_object_identity,
    };

    fn resolved(json: Value) -> ResolvedKeys {
        serde_json::from_value::<AttributeKeys>(json)
            .unwrap()
            .resolve()
            .unwrap()
    }

    fn feature_with(pairs: &[(&str, &str)]) -> Feature {
        let mut feature = Feature::new_with_attributes(Default::default());
        for (key, value) in pairs {
            feature.insert(*key, AttributeValue::String((*value).to_string()));
        }
        feature
    }

    fn identity(feature: &Feature, keys: &ResolvedKeys) -> (CityClass, Option<String>) {
        let prefixes = Prefixes::citygml2();
        let mut classes = ClassResolver::new(&prefixes, SchemaSet::core().unwrap());
        city_object_identity(
            feature,
            keys,
            &mut classes,
            &mut std::collections::HashSet::new(),
        )
    }

    fn class(value: &str) -> CityClass {
        super::classes::resolve(value, &Prefixes::citygml2(), SchemaSet::core().unwrap()).unwrap()
    }

    #[test]
    fn default_keys_read_the_readers_feature_attributes() {
        let feature = feature_with(&[
            ("__citygml_feature_type", "bldg:Building"),
            ("__citygml_gml_id", "bldg_1"),
        ]);

        let (city_type, gml_id) = identity(&feature, &ResolvedKeys::default());

        assert_eq!(city_type, class("bldg:Building"));
        assert_eq!(gml_id.as_deref(), Some("bldg_1"));
    }

    #[test]
    fn custom_keys_read_the_named_attributes() {
        let feature = feature_with(&[
            ("kind", "Road"),
            ("id", "r1"),
            ("__citygml_feature_type", "bldg:Building"),
        ]);

        let (city_type, gml_id) = identity(
            &feature,
            &resolved(json!({ "featureType": "kind", "gmlId": "id" })),
        );

        assert_eq!(city_type, class("tran:Road"));
        assert_eq!(gml_id.as_deref(), Some("r1"));
    }

    #[test]
    fn a_missing_feature_type_falls_back_to_a_generic_city_object() {
        let (city_type, gml_id) = identity(&feature_with(&[]), &ResolvedKeys::default());

        assert_eq!(city_type, CityClass::generic(CityGmlVersion::V2));
        assert_eq!(gml_id, None);
    }

    fn build(attribute_keys: Option<Value>) -> Result<(), String> {
        build_with(
            attribute_keys
                .map(|keys| ("attributeKeys", keys))
                .into_iter()
                .collect(),
        )
    }

    fn build_with(parameters: Vec<(&str, Value)>) -> Result<(), String> {
        build_with_as(CityGmlWriterFactory::V2, parameters)
    }

    fn build_with_as(
        factory: CityGmlWriterFactory,
        parameters: Vec<(&str, Value)>,
    ) -> Result<(), String> {
        let mut with = json!({"output": {"type": "string", "value": "out.gml"}});
        for (name, value) in parameters {
            with[name] = value;
        }
        build_sink(factory, with)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn build_sink(factory: CityGmlWriterFactory, with: Value) -> Result<Box<dyn Sink>, BoxedError> {
        let with: HashMap<String, Value> = serde_json::from_value(with).unwrap();
        factory.build(
            NodeContext::default(),
            EventHub::new(10),
            factory.name().to_string(),
            Some(with),
        )
    }

    #[test]
    fn a_lod_filter_above_four_is_refused() {
        // The mask is a u8, so 8 would wrap onto LOD 0 rather than select nothing.
        for lod in [5, 8] {
            let err = build_with(vec![("lodFilter", json!([1, lod]))]).unwrap_err();
            assert!(err.contains(&format!("`lodFilter` holds {lod}")), "{err}");
        }
        assert!(build_with(vec![("lodFilter", json!([0, 4]))]).is_ok());
        assert_eq!(
            build_lod_mask(&Some(vec![5]), CityGmlVersion::V2).unwrap_err(),
            "`lodFilter` holds 5; CityGML 2.0 levels of detail run from 0 to 4"
        );
    }

    #[test]
    fn each_writer_is_named_for_its_action_and_writes_its_version() {
        let writers = [
            (
                CityGmlWriterFactory::V2,
                "CityGML Writer",
                CityGmlVersion::V2,
            ),
            (
                CityGmlWriterFactory::V3,
                "CityGML 3 Writer",
                CityGmlVersion::V3,
            ),
        ];
        for (factory, name, version) in writers {
            assert_eq!(factory.name(), name);
            assert_eq!(factory.version(), version);
        }
        assert_eq!(CityGmlWriterFactory::default(), CityGmlWriterFactory::V2);
    }

    #[test]
    fn the_registry_holds_both_writers() {
        let mappings = &crate::mapping::ACTION_FACTORY_MAPPINGS;
        assert!(mappings.contains_key("CityGML Writer"));
        assert!(mappings.contains_key("CityGML 3 Writer"));
        let writers = mappings
            .keys()
            .filter(|name| name.starts_with("CityGML") && name.ends_with("Writer"))
            .count();
        assert_eq!(writers, 2);
    }

    #[test]
    fn lod_4_is_refused_under_3_0_only() {
        assert!(build_lod_mask(&Some(vec![4]), CityGmlVersion::V2).is_ok());
        let error = build_lod_mask(&Some(vec![4]), CityGmlVersion::V3).unwrap_err();
        assert_eq!(
            error,
            "`lodFilter` holds 4; CityGML 3.0 levels of detail run from 0 to 3"
        );
    }

    #[test]
    fn the_citygml_writer_accepts_lod_4() {
        build_with_as(CityGmlWriterFactory::V2, vec![("lodFilter", json!([4]))]).unwrap();
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn the_3_writer_refuses_lod_4() {
        let error =
            build_with_as(CityGmlWriterFactory::V3, vec![("lodFilter", json!([4]))]).unwrap_err();
        assert!(
            error.contains("`lodFilter` holds 4; CityGML 3.0 levels of detail run from 0 to 3"),
            "{error}"
        );
        build_with_as(CityGmlWriterFactory::V3, vec![("lodFilter", json!([0, 3]))]).unwrap();
    }

    #[cfg(not(feature = "new-geometry"))]
    #[test]
    fn the_3_writer_is_refused_without_new_geometry() {
        let error = build_with_as(CityGmlWriterFactory::V3, vec![]).unwrap_err();
        assert!(
            error.contains("the CityGML 3 Writer needs the new-geometry engine"),
            "{error}"
        );
        assert!(error.contains("use the CityGML Writer"), "{error}");
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn the_3_writer_builds_with_new_geometry() {
        build_with_as(CityGmlWriterFactory::V3, vec![]).unwrap();
    }

    fn schema_of(factory: CityGmlWriterFactory) -> Value {
        serde_json::to_value(factory.parameter_schema().unwrap()).unwrap()
    }

    #[test]
    fn no_writer_schema_holds_a_citygml_version() {
        for factory in [CityGmlWriterFactory::V2, CityGmlWriterFactory::V3] {
            let schema = schema_of(factory);
            assert!(schema.pointer("/properties/citygmlVersion").is_none());
            assert!(schema.pointer("/definitions/CityGmlVersion").is_none());
            assert!(!schema.to_string().contains("citygmlVersion"));
        }
    }

    #[test]
    fn each_writer_schema_gives_its_own_lod_range() {
        let lod_filter = |factory| {
            let schema = schema_of(factory);
            (
                schema["properties"]["lodFilter"]["items"]["maximum"].clone(),
                schema["properties"]["lodFilter"]["description"]
                    .as_str()
                    .unwrap()
                    .to_string(),
            )
        };
        let (maximum, doc) = lod_filter(CityGmlWriterFactory::V2);
        assert_eq!(maximum, json!(4.0));
        assert!(
            doc.contains("each from 0 to 4") && !doc.contains("3.0"),
            "{doc}"
        );
        let (maximum, doc) = lod_filter(CityGmlWriterFactory::V3);
        assert_eq!(maximum, json!(3.0));
        assert!(
            doc.contains("each from 0 to 3") && !doc.contains("2.0"),
            "{doc}"
        );
    }

    #[test]
    fn the_3_writer_schema_names_no_citygml_2_0_class_or_version() {
        let schema = schema_of(CityGmlWriterFactory::V3).to_string();
        assert!(!schema.contains("2.0"), "{schema}");
        assert!(!schema.contains("GenericCityObject"), "{schema}");
        assert!(schema.contains("GenericOccupiedSpace"), "{schema}");
        assert!(schema.contains("textures and codelists"), "{schema}");
        for example in ["lod0RoofEdge", "i-UR", "uro:", "`uro`"] {
            assert!(!schema.contains(example), "{example} in {schema}");
        }
    }

    #[test]
    fn the_writer_builds_without_attribute_keys() {
        assert!(build(None).is_ok());
    }

    #[test]
    fn the_writer_builds_with_attribute_keys() {
        assert!(build(Some(json!({ "lod": "level", "featureType": "kind" }))).is_ok());
    }

    #[test]
    fn a_blank_attribute_key_fails_the_build() {
        let message = build(Some(json!({ "gmlId": " " }))).unwrap_err();

        assert!(message.contains("attributeKeys.gmlId"), "{message}");
    }
}

/// Attributes and codelists through `write_citygml_to_storage`.
/// Each world builds the same one-solid LOD1 building its own way; everything
/// after conversion is shared, so every test runs in both.
#[cfg(test)]
mod attributes_tests {
    use std::collections::HashMap;
    use std::str::FromStr;
    use std::sync::Arc;

    use reearth_flow_common::uri::Uri;
    use reearth_flow_diagnostics::ErrorCode;
    use reearth_flow_runtime::diagnostics::NodeDiagnosticsHandle;
    use reearth_flow_runtime::node::NodeHandle;
    use reearth_flow_storage::resolve::StorageResolver;
    use reearth_flow_types::lod::LodMask;
    use reearth_flow_types::{AttributeValue, Attributes, Feature};
    use serde_json::{Value, json};
    use tempfile::{TempDir, tempdir};

    use super::attribute_keys::{AttributeKeys, ResolvedKeys};
    use super::classes::Prefixes;
    use super::{CityGmlVersion, SchemaSet, core_schema, write_citygml_to_storage};

    fn attributes(value: Value) -> Attributes {
        match AttributeValue::from(value) {
            AttributeValue::Map(map) => map,
            other => panic!("expected a map, got {other:?}"),
        }
    }

    #[cfg(not(feature = "new-geometry"))]
    fn lod1_building(attributes: Attributes) -> Feature {
        use reearth_flow_geometry::types::coordinate::Coordinate3D;
        use reearth_flow_geometry::types::line_string::LineString3D;
        use reearth_flow_geometry::types::polygon::Polygon3D;
        use reearth_flow_types::Geometry;
        use reearth_flow_types::geometry::{
            CityGmlGeometry, GeometryType, GeometryValue, GmlGeometry,
        };

        let face = Polygon3D::new(
            LineString3D::new(vec![
                Coordinate3D::new__(139.0, 35.0, 0.0),
                Coordinate3D::new__(139.1, 35.0, 0.0),
                Coordinate3D::new__(139.0, 35.1, 0.0),
                Coordinate3D::new__(139.0, 35.0, 0.0),
            ]),
            vec![],
        );
        let solid = GmlGeometry {
            polygons: vec![face],
            len: 1,
            ..GmlGeometry::new(GeometryType::Solid, Some(1))
        };
        let geometry = CityGmlGeometry {
            gml_geometries: vec![solid],
            ..Default::default()
        };
        Feature::new_with_attributes_and_geometry(
            attributes,
            Geometry::new_with(6697, GeometryValue::CityGmlGeometry(geometry)),
        )
    }

    #[cfg(feature = "new-geometry")]
    fn lod1_building(attributes: Attributes) -> Feature {
        use reearth_flow_citygml::pipeline::{MEMBER_GML_PROPERTY_NAME_KEY, MEMBER_LOD_KEY};
        use reearth_flow_geometry::coordinate::{CoordinateFrame, EpsgCode};
        use reearth_flow_geometry::polygon_mesh::PolygonMesh3DData;
        use reearth_flow_geometry::solid::{Shell, Solid};
        use reearth_flow_geometry::{Euclidean3DGeometry, Geometry, GeometryCollection};
        use reearth_flow_types::Attribute;

        let exterior = Shell::PolygonMesh(
            PolygonMesh3DData::from_parts(
                vec![
                    [35.0, 139.0, 0.0],
                    [35.1, 139.0, 0.0],
                    [35.0, 139.1, 0.0],
                    [35.1, 139.1, 0.0],
                ],
                [[0u32, 1, 2], [1, 3, 2]],
            )
            .unwrap(),
        );
        let solid = Euclidean3DGeometry::Solid(Box::new(Solid::new(
            CoordinateFrame::Crs(EpsgCode::new(6697)),
            exterior,
            Vec::new(),
        )));
        let mut member = Attributes::new();
        member.insert(
            Attribute::new(MEMBER_LOD_KEY),
            AttributeValue::Number(1.into()),
        );
        member.insert(
            Attribute::new(MEMBER_GML_PROPERTY_NAME_KEY),
            AttributeValue::String("lod1Solid".to_string()),
        );
        Feature::new_with_attributes_and_geometry(
            attributes,
            Geometry::GeometryCollection(
                GeometryCollection::with_attributes(
                    vec![Geometry::Euclidean3D(solid)],
                    vec![member],
                )
                .unwrap(),
            ),
        )
    }

    fn diagnostics() -> NodeDiagnosticsHandle {
        NodeDiagnosticsHandle::new(
            "n1".to_string(),
            NodeHandle::for_test("n1"),
            "writer".into(),
            "CityGML Writer".into(),
            Arc::default(),
            Arc::default(),
            true,
        )
    }

    /// How many times `code` was reported, across the handle's summaries.
    fn reported(handle: &NodeDiagnosticsHandle, code: ErrorCode) -> u64 {
        handle
            .inner
            .drain_summaries()
            .iter()
            .filter(|summary| summary.code == code)
            .map(|summary| summary.aggregated.as_ref().map_or(1, |info| info.count))
            .sum()
    }

    fn position(gml: &str, needle: &str) -> usize {
        gml.find(needle)
            .unwrap_or_else(|| panic!("no `{needle}` in {gml}"))
    }

    /// A temp directory whose `out/` is the sandbox, with `out/city.gml` the
    /// output, so files outside the sandbox can stand in for source codelists.
    struct Job {
        dir: TempDir,
        sandbox_root: Uri,
        output: Uri,
        resolver: Arc<StorageResolver>,
    }

    impl Job {
        fn new() -> Self {
            let dir = tempdir().unwrap();
            let root = dir.path().display().to_string();
            Self {
                sandbox_root: Uri::from_str(&format!("file://{root}/out")).unwrap(),
                output: Uri::from_str(&format!("file://{root}/out/city.gml")).unwrap(),
                resolver: Arc::new(StorageResolver::new()),
                dir,
            }
        }

        fn url(&self, relative: &str) -> String {
            format!("file://{}/{relative}", self.dir.path().display())
        }

        fn write(
            &self,
            feature: Feature,
            keys: &ResolvedKeys,
            diagnostics: Option<&NodeDiagnosticsHandle>,
        ) -> String {
            self.write_with(
                feature,
                keys,
                diagnostics,
                core_schema(CityGmlVersion::V2).unwrap(),
                &Prefixes::citygml2(),
            )
        }

        /// `write` against `schema` and `prefixes`, declaring each ADE at a
        /// placeholder location.
        fn write_with(
            &self,
            feature: Feature,
            keys: &ResolvedKeys,
            diagnostics: Option<&NodeDiagnosticsHandle>,
            schema: &SchemaSet,
            prefixes: &Prefixes,
        ) -> String {
            let ade_locations: Vec<(String, String)> = prefixes
                .ade()
                .map(|(prefix, namespace)| (namespace.to_string(), format!("{prefix}.xsd")))
                .collect();
            write_citygml_to_storage(
                &self.output,
                &self.sandbox_root,
                &[feature],
                &LodMask::all(),
                keys,
                None,
                false,
                &self.resolver,
                diagnostics,
                schema,
                prefixes,
                &ade_locations,
            )
            .unwrap();
            std::fs::read_to_string(self.dir.path().join("out/city.gml")).unwrap()
        }
    }

    fn building_with_source_properties(extra: &[(&str, Value)]) -> Feature {
        let mut value = json!({
            "__citygml_feature_type": "bldg:Building",
            "bldg:measuredHeight": "10.5",
            "bldg:measuredHeight@uom": "m",
            "gen:stringAttribute": { "gen:value": "x" },
            "gen:stringAttribute@name": "a",
        });
        for (key, extra) in extra {
            value[*key] = extra.clone();
        }
        lod1_building(attributes(value))
    }

    #[test]
    fn source_properties_are_written_in_schema_order_before_the_geometry() {
        let job = Job::new();

        let gml = job.write(
            building_with_source_properties(&[]),
            &ResolvedKeys::default(),
            None,
        );

        let generic = position(&gml, r#"<gen:stringAttribute name="a">"#);
        let height = position(
            &gml,
            r#"<bldg:measuredHeight uom="m">10.5</bldg:measuredHeight>"#,
        );
        let solid = position(&gml, "<bldg:lod1Solid");
        assert!(generic < height && height < solid, "{gml}");
    }

    #[test]
    fn a_2_0_generic_city_object_writes_its_class() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = lod1_building(attributes(json!({
            "__citygml_feature_type": "gen:GenericCityObject",
            "gen:class": "1000",
            "gen:class@codeSpace": "../codelists/class.xml",
        })));

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        let class = position(&gml, "<gen:class codeSpace=");
        let geometry = position(&gml, "<gen:lod1");
        assert!(class < geometry, "{gml}");
        assert!(
            gml.contains(r#"<gen:class codeSpace="../codelists/class.xml">1000</gen:class>"#),
            "{gml}"
        );
        assert!(handle.inner.drain_summaries().is_empty());
    }

    /// A workflow writes a value it computed as a generic attribute by giving
    /// it the shape the reader gives one: a map with `gen:value`, a sibling
    /// `{element}@name`, and `gen:value@uom` for a measure.
    #[test]
    fn hand_built_generic_attribute_maps_are_written() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[
            ("gen:stringAttribute", json!({ "gen:value": "住宅" })),
            ("gen:stringAttribute@name", json!("用途")),
            ("gen:intAttribute", json!({ "gen:value": 3 })),
            ("gen:intAttribute@name", json!("階数")),
            (
                "gen:measureAttribute",
                json!({ "gen:value": 12.5, "gen:value@uom": "m" }),
            ),
            ("gen:measureAttribute@name", json!("高さ")),
        ]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        for written in [
            r#"<gen:stringAttribute name="用途"><gen:value>住宅</gen:value></gen:stringAttribute>"#,
            r#"<gen:intAttribute name="階数"><gen:value>3</gen:value></gen:intAttribute>"#,
            r#"<gen:measureAttribute name="高さ"><gen:value uom="m">12.5</gen:value></gen:measureAttribute>"#,
        ] {
            assert!(gml.contains(written), "{written} in {gml}");
        }
        assert_eq!(reported(&handle, ErrorCode::CitygmlAttributeNotPlaced), 0);
        assert_eq!(reported(&handle, ErrorCode::CitygmlEmptyValueNotWritten), 0);
    }

    #[test]
    fn a_configured_map_is_read_instead_of_the_features_own_attributes() {
        let job = Job::new();
        let keys = serde_json::from_value::<AttributeKeys>(json!({ "cityGmlAttributes": "cga" }))
            .unwrap()
            .resolve()
            .unwrap();
        let feature = lod1_building(attributes(json!({
            "__citygml_feature_type": "bldg:Building",
            "cga": { "bldg:class": "3001" },
            "bldg:class": "9999",
        })));

        let gml = job.write(feature, &keys, None);

        assert!(gml.contains("<bldg:class>3001</bldg:class>"), "{gml}");
        assert!(!gml.contains("9999"), "{gml}");
    }

    #[test]
    fn a_feature_is_reported_once_per_code_however_many_attributes_are_left_out() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[
            (
                "uro:buildingIDAttribute",
                json!({ "uro:buildingID": "13104-bldg-1" }),
            ),
            (
                "uro:buildingDetailAttribute",
                json!({ "uro:totalFloorArea": "100" }),
            ),
        ]);

        job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert_eq!(reported(&handle, ErrorCode::CitygmlAttributeNotPlaced), 1);
    }

    #[test]
    fn a_property_outside_the_known_namespaces_is_reported_and_the_feature_still_written() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[(
            "uro:buildingIDAttribute",
            json!({ "uro:buildingID": "13104-bldg-1" }),
        )]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(gml.contains("<bldg:lod1Solid"), "{gml}");
        assert!(!gml.contains("buildingIDAttribute"), "{gml}");
        assert_eq!(reported(&handle, ErrorCode::CitygmlAttributeNotPlaced), 1);
    }

    /// Every code reported, with its count, from one drain of the handle.
    fn report_counts(handle: &NodeDiagnosticsHandle) -> HashMap<ErrorCode, u64> {
        let mut counts = HashMap::new();
        for summary in handle.inner.drain_summaries() {
            *counts.entry(summary.code).or_default() +=
                summary.aggregated.as_ref().map_or(1, |info| info.count);
        }
        counts
    }

    /// The codes the writer reports for attributes it could not place, summed.
    fn placement_reports(counts: &HashMap<ErrorCode, u64>) -> u64 {
        [
            ErrorCode::CitygmlAttributeNotPlaced,
            ErrorCode::CitygmlAttributeOverLimit,
            ErrorCode::CitygmlNestedObjectNotWritten,
        ]
        .iter()
        .filter_map(|code| counts.get(code))
        .sum()
    }

    fn attribute_reports(handle: &NodeDiagnosticsHandle) -> u64 {
        placement_reports(&report_counts(handle))
    }

    fn empty_reports(counts: &HashMap<ErrorCode, u64>) -> u64 {
        counts
            .get(&ErrorCode::CitygmlEmptyValueNotWritten)
            .copied()
            .unwrap_or(0)
    }

    /// As in FME, an empty string is no value: nothing is written for it, and
    /// it is reported so the gap can be filled upstream.
    #[test]
    fn an_empty_value_writes_nothing_and_is_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[("bldg:roofType", json!(""))]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(gml.contains("<bldg:measuredHeight"), "{gml}");
        assert!(!gml.contains("roofType"), "{gml}");
        let counts = report_counts(&handle);
        assert_eq!(empty_reports(&counts), 1);
        assert_eq!(placement_reports(&counts), 0);
    }

    /// `null` is no value: nothing was there, so nothing is written and
    /// nothing is reported.
    #[test]
    fn a_null_value_writes_nothing_and_is_not_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[
            ("bldg:function", json!(null)),
            ("bldg:class", json!("3001")),
            ("bldg:class@codeSpace", json!(null)),
        ]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(!gml.contains("bldg:function"), "{gml}");
        assert!(gml.contains("<bldg:class>3001</bldg:class>"), "{gml}");
        assert!(report_counts(&handle).is_empty());
    }

    /// `uom` describes a value and never stands for one, so a measure without
    /// a value writes nothing, and is reported.
    #[test]
    fn an_element_with_only_a_unit_is_not_written_and_is_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[("bldg:measuredHeight", json!(""))]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(!gml.contains("measuredHeight"), "{gml}");
        assert_eq!(empty_reports(&report_counts(&handle)), 1);
    }

    /// An `xlink:href` is a reference, content of its own, so the element is
    /// written with nothing else and nothing is reported.
    #[test]
    fn an_element_holding_only_a_reference_is_written_and_not_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[
            ("bldg:address", json!("")),
            ("bldg:address@xlink:href", json!("#a1")),
        ]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(
            gml.contains(r##"<bldg:address xlink:href="#a1"/>"##),
            "{gml}"
        );
        assert!(report_counts(&handle).is_empty());
    }

    /// Under 2.0 only a reference property's own link is resolved, so a link
    /// nested in its data is written as given, even when its target is absent.
    /// The link sits in xAL content, which the 2.0 schema set does not model.
    #[test]
    fn a_2_0_link_nested_in_data_is_written_as_given_and_not_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[(
            "bldg:address",
            json!({ "core:Address": {
                "core:xalAddress": { "xAL:AddressDetails": {
                    "core:generalizesTo": "",
                    "core:generalizesTo@xlink:href": "#gone",
                } },
            } }),
        )]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(
            gml.contains(r##"<core:generalizesTo xlink:href="#gone"/></xAL:AddressDetails>"##),
            "{gml}"
        );
        assert_eq!(reported(&handle, ErrorCode::CitygmlLinkTargetNotWritten), 0);
    }

    /// An empty XML attribute is left off; the value it described is still
    /// written.
    #[test]
    fn an_empty_code_space_is_left_off_the_value_and_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[
            ("bldg:class", json!("3001")),
            ("bldg:class@codeSpace", json!("")),
        ]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(gml.contains("<bldg:class>3001</bldg:class>"), "{gml}");
        assert!(!gml.contains("codeSpace"), "{gml}");
        assert_eq!(empty_reports(&report_counts(&handle)), 1);
    }

    /// `gen:value` is required, so a generic attribute whose value is empty or
    /// null is dropped whole, as is a set left with no members. Each had a
    /// name, so each is reported.
    #[test]
    fn a_generic_attribute_with_an_empty_or_null_value_is_dropped_and_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[
            (
                "gen:stringAttribute",
                json!([{ "gen:value": "" }, { "gen:value": "x" }, { "gen:value": null }]),
            ),
            ("gen:stringAttribute@name", json!(["note", "a", "gone"])),
            (
                "gen:genericAttributeSet",
                json!({
                    "gen:stringAttribute": { "gen:value": "" },
                    "gen:stringAttribute@name": "inner"
                }),
            ),
            ("gen:genericAttributeSet@name", json!("set")),
        ]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(
            gml.contains(
                r#"<gen:stringAttribute name="a"><gen:value>x</gen:value></gen:stringAttribute>"#
            ),
            "{gml}"
        );
        assert_eq!(gml.matches("<gen:").count(), 2, "{gml}");
        for gone in ["note", "gone", "set", "inner"] {
            assert!(!gml.contains(&format!(r#"name="{gone}""#)), "{gml}");
        }
        let counts = report_counts(&handle);
        assert_eq!(empty_reports(&counts), 1);
        assert_eq!(placement_reports(&counts), 0);
    }

    /// `core:Address` requires `core:xalAddress`, so an address whose only
    /// content was empty is dropped with its `bldg:address`, and reported.
    #[test]
    fn an_address_left_without_its_required_content_is_dropped_and_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[(
            "bldg:address",
            json!({
                "core:Address": {
                    "core:xalAddress": { "xAL:AddressDetails": { "xAL:Country": { "xAL:CountryName": "" } } }
                },
                "core:Address@gml:id": "addr1"
            }),
        )]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(gml.contains("<bldg:measuredHeight"), "{gml}");
        assert!(!gml.contains("address"), "{gml}");
        assert!(!gml.contains("addr1"), "{gml}");
        let counts = report_counts(&handle);
        assert_eq!(empty_reports(&counts), 1);
        assert_eq!(placement_reports(&counts), 0);
    }

    /// Placement drops an address that still has other content once an empty
    /// value took its required `core:xalAddress`, and its `bldg:address` with
    /// it, and reports that.
    #[test]
    fn an_address_with_other_content_is_dropped_without_its_required_part_and_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[(
            "bldg:address",
            json!({
                "core:Address": {
                    "core:xalAddress": { "xAL:AddressDetails": "" },
                    "core:multiPoint": "",
                    "core:multiPoint@xlink:href": "#p1"
                },
                "core:Address@gml:id": "addr1"
            }),
        )]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(gml.contains("<bldg:measuredHeight"), "{gml}");
        assert!(!gml.contains("address"), "{gml}");
        assert!(!gml.contains("#p1"), "{gml}");
        let counts = report_counts(&handle);
        assert_eq!(empty_reports(&counts), 1);
        assert_eq!(placement_reports(&counts), 0);
    }

    /// The run summary counts each report as one affected feature, so however
    /// many values a feature loses, it is reported once, by its id.
    #[test]
    fn an_empty_value_is_reported_once_per_feature_with_its_id() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[
            ("bldg:roofType", json!("")),
            ("bldg:class", json!("3001")),
            ("bldg:class@codeSpace", json!("")),
            ("bldg:storeysAboveGround", json!("")),
            ("bldg:storeysAboveGround@uom", json!("m")),
            (
                "gen:stringAttribute",
                json!([{ "gen:value": "x" }, { "gen:value": "" }]),
            ),
            ("gen:stringAttribute@name", json!(["a", "b"])),
        ]);
        let id = feature.id;

        job.write(feature, &ResolvedKeys::default(), Some(&handle));

        let summaries: Vec<_> = handle
            .inner
            .drain_summaries()
            .into_iter()
            .filter(|summary| summary.code == ErrorCode::CitygmlEmptyValueNotWritten)
            .collect();
        assert_eq!(summaries.len(), 1);
        let aggregated = summaries[0].aggregated.as_ref().unwrap();
        assert_eq!(aggregated.count, 1);
        assert_eq!(aggregated.sample_feature_ids, [id]);
    }

    /// Unprefixed top-level attributes are Flow data, never written, even when
    /// one is named like a property of the class.
    #[test]
    fn unprefixed_top_level_attributes_are_not_written_or_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let feature = building_with_source_properties(&[
            ("path", json!("a.gml")),
            ("totalSolarRadiation", json!(1.5)),
            ("name", json!("本館")),
            ("class", json!("3001")),
            ("measuredHeight", json!("12")),
        ]);

        let gml = job.write(feature, &ResolvedKeys::default(), Some(&handle));

        assert!(!gml.contains("本館"), "{gml}");
        assert!(!gml.contains(">3001<"), "{gml}");
        assert!(!gml.contains(">12<"), "{gml}");
        assert_eq!(attribute_reports(&handle), 0);
    }

    /// A configured map holds only what the reader read, so every unprefixed
    /// key in it is a source element.
    #[test]
    fn an_unprefixed_key_in_a_configured_map_is_reported() {
        let job = Job::new();
        let handle = diagnostics();
        let keys = serde_json::from_value::<AttributeKeys>(json!({ "cityGmlAttributes": "cga" }))
            .unwrap()
            .resolve()
            .unwrap();
        let feature = lod1_building(attributes(json!({
            "__citygml_feature_type": "bldg:Building",
            "cga": { "bldg:class": "3001", "buildingID": "13104-bldg-1" },
        })));

        let gml = job.write(feature, &keys, Some(&handle));

        assert!(gml.contains("<bldg:class>3001</bldg:class>"), "{gml}");
        assert_eq!(reported(&handle, ErrorCode::CitygmlAttributeNotPlaced), 1);
    }

    const URO: &str = "https://www.geospatial.jp/iur/uro/3.1";

    /// The PLATEAU fixture's i-UR 3.1 schema, with `uro` bound as `adeSchemas`
    /// binds it.
    fn iur() -> (SchemaSet, Prefixes) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/data/fixtures/plateau-citymodel/15202_nagaoka-shi_city_2024_citygml_1_op/schemas/iur/uro/3.1/urbanObject.xsd");
        let set = SchemaSet::with_ade(&[path]).unwrap();
        let prefixes = Prefixes::with_ade(&[("uro".into(), URO.into())]);
        (set, prefixes)
    }

    /// A `uro:UndergroundBuilding` carrying an i-UR attribute, as the reader
    /// hands it over.
    fn underground_building_with_an_iur_attribute() -> Feature {
        lod1_building(attributes(json!({
            "__citygml_feature_type": "uro:UndergroundBuilding",
            "uro:buildingIDAttribute": {
                "uro:BuildingIDAttribute": {
                    "uro:buildingID": "13104-bldg-1",
                    "uro:city": "13104",
                },
            },
        })))
    }

    #[test]
    fn an_ade_attribute_is_placed_under_its_namespace_when_its_ade_is_listed() {
        let job = Job::new();
        let handle = diagnostics();
        let (schema, prefixes) = iur();

        let gml = job.write_with(
            underground_building_with_an_iur_attribute(),
            &ResolvedKeys::default(),
            Some(&handle),
            &schema,
            &prefixes,
        );

        assert!(gml.contains(&format!(r#"xmlns:uro="{URO}""#)), "{gml}");
        assert!(gml.contains("<uro:UndergroundBuilding "), "{gml}");
        let attribute = position(
            &gml,
            "<uro:buildingIDAttribute><uro:BuildingIDAttribute>\
             <uro:buildingID>13104-bldg-1</uro:buildingID><uro:city>13104</uro:city>\
             </uro:BuildingIDAttribute></uro:buildingIDAttribute>",
        );
        // `bldg:_GenericApplicationPropertyOfAbstractBuilding`, the hook i-UR
        // substitutes into, closes the inherited sequence, so it follows the
        // geometry rather than arriving first.
        let solid = position(&gml, "</bldg:lod1Solid>");
        assert!(solid < attribute, "{gml}");
        assert_eq!(reported(&handle, ErrorCode::CitygmlAttributeNotPlaced), 0);
    }

    #[test]
    fn an_ade_attribute_is_not_placed_when_its_ade_is_not_listed() {
        let job = Job::new();
        let handle = diagnostics();

        let gml = job.write(
            underground_building_with_an_iur_attribute(),
            &ResolvedKeys::default(),
            Some(&handle),
        );

        assert!(!gml.contains("uro:"), "{gml}");
        assert!(gml.contains("<gen:GenericCityObject "), "{gml}");
        let summaries = handle.inner.drain_summaries();
        let count = |code: ErrorCode| {
            summaries
                .iter()
                .filter(|summary| summary.code == code)
                .map(|summary| summary.aggregated.as_ref().map_or(1, |info| info.count))
                .sum::<u64>()
        };
        assert_eq!(count(ErrorCode::CitygmlAttributeNotPlaced), 1);
        assert_eq!(count(ErrorCode::CitygmlUnknownFeatureType), 1);
    }

    pub(super) fn classified_building(code_space: &str) -> Feature {
        building_with_source_properties(&[
            ("bldg:class", json!("普通建物")),
            ("bldg:class_code", json!("3001")),
            ("bldg:class@codeSpace", json!(code_space)),
        ])
    }

    #[test]
    fn a_referenced_codelist_is_staged_beside_the_output() {
        let job = Job::new();
        let codelist = "<gml:Dictionary>3001</gml:Dictionary>\n";
        std::fs::create_dir(job.dir.path().join("codelists")).unwrap();
        std::fs::write(
            job.dir.path().join("codelists/Building_class.xml"),
            codelist,
        )
        .unwrap();
        let handle = diagnostics();

        let gml = job.write(
            classified_building(&job.url("codelists/Building_class.xml")),
            &ResolvedKeys::default(),
            Some(&handle),
        );

        assert!(
            gml.contains(
                r#"<bldg:class codeSpace="city_codelists/Building_class.xml">3001</bldg:class>"#
            ),
            "{gml}"
        );
        assert_eq!(
            std::fs::read_to_string(job.dir.path().join("out/city_codelists/Building_class.xml"))
                .unwrap(),
            codelist
        );
        assert_eq!(reported(&handle, ErrorCode::CitygmlCodelistNotStaged), 0);
    }

    #[test]
    fn an_unreadable_codelist_keeps_its_url_and_is_reported() {
        let job = Job::new();
        let url = job.url("codelists/Building_class.xml");
        let handle = diagnostics();

        let gml = job.write(
            classified_building(&url),
            &ResolvedKeys::default(),
            Some(&handle),
        );

        assert!(
            gml.contains(&format!(
                r#"<bldg:class codeSpace="{url}">3001</bldg:class>"#
            )),
            "{gml}"
        );
        assert_eq!(reported(&handle, ErrorCode::CitygmlCodelistNotStaged), 1);
    }

    /// Writes a building coded against `url` and asserts its codelist is left
    /// out, with the URL kept and the miss reported.
    fn assert_not_staged(job: &Job, url: &str) {
        let handle = diagnostics();
        let gml = job.write(
            classified_building(url),
            &ResolvedKeys::default(),
            Some(&handle),
        );
        assert!(gml.contains(&format!(r#"codeSpace="{url}""#)), "{gml}");
        assert!(!job.dir.path().join("out/city_codelists").exists(), "{url}");
        assert_eq!(reported(&handle, ErrorCode::CitygmlCodelistNotStaged), 1);
    }

    #[test]
    fn a_file_that_is_not_a_codelist_is_never_staged() {
        for content in [
            "secret",
            "",
            "<config><password>x</password></config>",
            "<config><gml:Dictionary/></config>",
            "secret <gml:Dictionary/>",
        ] {
            let job = Job::new();
            std::fs::write(job.dir.path().join("secret.xml"), content).unwrap();
            assert_not_staged(&job, &job.url("secret.xml"));
        }
    }

    #[test]
    fn a_codelist_is_told_by_its_root_element() {
        for content in [
            "<Dictionary/>",
            "<g:Dictionary xmlns:g=\"http://www.opengis.net/gml\"></g:Dictionary>",
            "\u{feff}<?xml version=\"1.0\"?>\r\n<!-- list -->\n<gml:Dictionary/>",
        ] {
            assert!(super::is_gml_dictionary(content.as_bytes()), "{content}");
        }
    }

    #[test]
    fn a_codelist_on_an_internal_address_is_never_requested() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let port = server.local_addr().unwrap().port();

        assert_not_staged(
            &Job::new(),
            &format!("http://127.0.0.1:{port}/codelists/Building_class.xml"),
        );

        let refused = server.accept().unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::WouldBlock);
    }

    /// A relative `codeSpace` is the source's own text, written as-is.
    #[test]
    fn a_relative_code_space_is_written_as_is_and_not_reported() {
        let job = Job::new();
        let handle = diagnostics();

        let gml = job.write(
            classified_building("../../codelists/Building_class.xml"),
            &ResolvedKeys::default(),
            Some(&handle),
        );

        assert!(
            gml.contains(
                r#"<bldg:class codeSpace="../../codelists/Building_class.xml">3001</bldg:class>"#
            ),
            "{gml}"
        );
        assert_eq!(reported(&handle, ErrorCode::CitygmlCodelistNotStaged), 0);
    }

    /// A relative `codeSpace` must never be resolved against the process's working directory.
    #[test]
    fn a_relative_code_space_never_stages_a_file_reached_from_the_working_directory() {
        let job = Job::new();
        std::fs::create_dir(job.dir.path().join("codelists")).unwrap();
        let unrelated = job.dir.path().join("codelists/Building_class.xml");
        std::fs::write(&unrelated, "<unrelated/>\n").unwrap();
        let depth = std::env::current_dir().unwrap().components().count() - 1;
        let relative = format!(
            "{}{}",
            "../".repeat(depth),
            unrelated.display().to_string().trim_start_matches('/')
        );

        let gml = job.write(
            classified_building(&relative),
            &ResolvedKeys::default(),
            None,
        );

        assert!(gml.contains(&format!(r#"codeSpace="{relative}""#)), "{gml}");
        assert!(
            !job.dir
                .path()
                .join("out/city_codelists/Building_class.xml")
                .exists()
        );
    }

    /// A hoisted attribute with a bound prefix is written, whatever its name.
    #[test]
    fn a_hoisted_attribute_outside_the_known_few_is_written() {
        let job = Job::new();
        let handle = diagnostics();

        let gml = job.write(
            building_with_source_properties(&[
                ("bldg:roofType", json!("1000")),
                ("bldg:roofType@xlink:title", json!("flat")),
            ]),
            &ResolvedKeys::default(),
            Some(&handle),
        );

        assert!(
            gml.contains(r#"<bldg:roofType xlink:title="flat">1000</bldg:roofType>"#),
            "{gml}"
        );
        assert_eq!(reported(&handle, ErrorCode::CitygmlAttributeNotPlaced), 0);
    }
}

#[cfg(test)]
mod ade_schemas_tests {
    use std::collections::HashMap;
    use std::str::FromStr;
    use std::sync::Arc;

    use reearth_flow_common::uri::Uri;
    use reearth_flow_diagnostics::ErrorCode;
    use reearth_flow_runtime::diagnostics::NodeDiagnosticsHandle;
    use reearth_flow_runtime::event::EventHub;
    use reearth_flow_runtime::executor_operation::{ExecutorContext, NodeContext};
    use reearth_flow_runtime::node::{FEATURES_PORT, NodeHandle, SinkFactory};
    use reearth_flow_types::{AttributeValue, Feature};
    use serde_json::{Value, json};
    use tempfile::tempdir;

    use super::{CityGmlVersion, CityGmlWriterFactory};

    const URO: &str = "https://www.geospatial.jp/iur/uro/3.1";

    /// A feature with one LOD0 triangle, which the writer always writes.
    #[cfg(not(feature = "new-geometry"))]
    fn writable() -> Feature {
        use reearth_flow_geometry::types::coordinate::Coordinate3D;
        use reearth_flow_geometry::types::line_string::LineString3D;
        use reearth_flow_geometry::types::polygon::Polygon3D;
        use reearth_flow_types::geometry::{
            CityGmlGeometry, GeometryType, GeometryValue, GmlGeometry,
        };
        use reearth_flow_types::{Attributes, Geometry};

        let ring = LineString3D::new(vec![
            Coordinate3D::new__(139.0, 35.0, 0.0),
            Coordinate3D::new__(139.1, 35.0, 0.0),
            Coordinate3D::new__(139.0, 35.1, 0.0),
            Coordinate3D::new__(139.0, 35.0, 0.0),
        ]);
        let mut surface = GmlGeometry::new(GeometryType::Surface, Some(0));
        surface.polygons.push(Polygon3D::new(ring, vec![]));
        Feature::new_with_attributes_and_geometry(
            Attributes::new(),
            Geometry::new_with(
                6697,
                GeometryValue::CityGmlGeometry(CityGmlGeometry::new(vec![surface], vec![], vec![])),
            ),
        )
    }

    /// A feature with one LOD0 triangle, which the writer always writes.
    #[cfg(feature = "new-geometry")]
    fn writable() -> Feature {
        use reearth_flow_geometry::coordinate::{CoordinateFrame, EpsgCode};
        use reearth_flow_geometry::polygon::Polygon3D;
        use reearth_flow_geometry::{Euclidean3DGeometry, Geometry};

        let ring = vec![
            [35.0, 139.0, 0.0],
            [35.1, 139.0, 0.0],
            [35.0, 139.1, 0.0],
            [35.0, 139.0, 0.0],
        ];
        let polygon = Polygon3D::from_rings(
            CoordinateFrame::Crs(EpsgCode::new(6697)),
            ring,
            Vec::<Vec<[f64; 3]>>::new(),
        );
        Feature::from(Geometry::Euclidean3D(Euclidean3DGeometry::Polygon(
            Box::new(polygon),
        )))
    }

    fn typed(feature_type: &str) -> Feature {
        let mut feature = writable();
        feature.insert(
            "__citygml_feature_type",
            AttributeValue::String(feature_type.to_string()),
        );
        feature
    }

    fn params(ade_schemas: Option<Value>) -> HashMap<String, Value> {
        let mut with: HashMap<String, Value> = [(
            "output".to_string(),
            json!({"type": "string", "value": "out.gml"}),
        )]
        .into();
        if let Some(ade_schemas) = ade_schemas {
            with.insert("adeSchemas".to_string(), ade_schemas);
        }
        with
    }

    fn build(ade_schemas: Value) -> Result<(), String> {
        CityGmlWriterFactory::V2
            .build(
                NodeContext::default(),
                EventHub::new(10),
                "CityGML Writer".to_string(),
                Some(params(Some(ade_schemas))),
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn entry(prefix: &str, namespace: &str, location: &str) -> Value {
        json!({ "prefix": prefix, "namespace": namespace, "schemaLocation": literal(location) })
    }

    fn literal(value: &str) -> Value {
        json!({ "type": "string", "value": value })
    }

    pub(super) fn context(
        sandbox: &std::path::Path,
        diagnostics: Option<Arc<NodeDiagnosticsHandle>>,
    ) -> NodeContext {
        NodeContext {
            sandbox_root: Uri::from_str(&format!("file://{}", sandbox.display())).unwrap(),
            diagnostics,
            ..NodeContext::default()
        }
    }

    /// Build the writer, feed it `features` and finish it.
    fn run(
        ctx: &NodeContext,
        ade_schemas: Option<Value>,
        features: Vec<Feature>,
    ) -> Result<(), String> {
        run_with(ctx, params(ade_schemas), features)
    }

    /// [`run`] with the writer's whole `with` map.
    pub(super) fn run_with(
        ctx: &NodeContext,
        with: HashMap<String, Value>,
        features: Vec<Feature>,
    ) -> Result<(), String> {
        run_as(CityGmlWriterFactory::V2, ctx, with, features)
    }

    /// [`run_with`] through the writer `factory` builds.
    pub(super) fn run_as(
        factory: CityGmlWriterFactory,
        ctx: &NodeContext,
        with: HashMap<String, Value>,
        features: Vec<Feature>,
    ) -> Result<(), String> {
        let mut sink = factory
            .build(
                ctx.clone(),
                EventHub::new(10),
                factory.name().to_string(),
                Some(with),
            )
            .map_err(|e| e.to_string())?;
        for feature in features {
            sink.process(ExecutorContext::new_with_node_context_feature_and_port(
                ctx,
                feature,
                FEATURES_PORT.clone(),
            ))
            .map_err(|e| e.to_string())?;
        }
        sink.finish(ctx.clone()).map_err(|e| e.to_string())
    }

    /// The written document and how many times `CitygmlUnknownFeatureType`
    /// was reported.
    fn write(ade_schemas: Option<Value>, features: Vec<Feature>) -> (String, u64) {
        let (xml, summaries) = write_reporting(ade_schemas, features);
        let unknown = summaries
            .iter()
            .filter(|summary| summary.code == ErrorCode::CitygmlUnknownFeatureType)
            .map(|summary| summary.aggregated.as_ref().unwrap().count)
            .sum();
        (xml, unknown)
    }

    /// The written document and every diagnostic summary the write produced.
    fn write_reporting(
        ade_schemas: Option<Value>,
        features: Vec<Feature>,
    ) -> (String, Vec<reearth_flow_diagnostics::Diagnostic>) {
        let tmp = tempdir().unwrap();
        let handle = diagnostics();
        let ctx = context(tmp.path(), Some(handle.clone()));
        run(&ctx, ade_schemas, features).unwrap();

        let xml = std::fs::read_to_string(tmp.path().join("out.gml")).unwrap();
        (xml, handle.inner.drain_summaries())
    }

    /// A diagnostics handle that keeps every report for the test to drain.
    pub(super) fn diagnostics() -> Arc<NodeDiagnosticsHandle> {
        Arc::new(NodeDiagnosticsHandle::new(
            "n1".to_string(),
            NodeHandle::for_test("n1"),
            "writer".into(),
            "CityGML Writer".into(),
            Arc::default(),
            Arc::new(reearth_flow_diagnostics::DispositionPolicy::default()),
            true,
        ))
    }

    /// The PLATEAU fixture's i-UR 3.1 schema, as a `file://` URL.
    fn iur_location() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/data/fixtures/plateau-citymodel/15202_nagaoka-shi_city_2024_citygml_1_op/schemas/iur/uro/3.1/urbanObject.xsd")
            .canonicalize()
            .unwrap();
        url::Url::from_file_path(path).unwrap().to_string()
    }

    #[test]
    fn the_writer_builds_with_an_ade_schema() {
        let result = build(json!([entry("uro", URO, &iur_location())]));
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn a_blank_prefix_fails_the_build() {
        let message = build(json!([entry(" ", URO, "file:///schemas/uro.xsd")])).unwrap_err();
        assert!(message.contains("adeSchemas[0].prefix"), "{message}");
    }

    #[test]
    fn a_prefix_that_is_not_an_ncname_fails_the_build() {
        let message = build(json!([entry("1uro", URO, "file:///schemas/uro.xsd")])).unwrap_err();
        assert!(message.contains("adeSchemas[0].prefix"), "{message}");
    }

    #[test]
    fn a_built_in_prefix_fails_the_build() {
        let message = build(json!([entry("bldg", URO, "file:///schemas/uro.xsd")])).unwrap_err();
        assert!(message.contains("adeSchemas[0].prefix"), "{message}");
    }

    #[test]
    fn a_duplicate_prefix_fails_the_build() {
        let message = build(json!([
            entry("uro", URO, "file:///schemas/uro.xsd"),
            entry(
                "uro",
                "https://example.com/other",
                "file:///schemas/other.xsd"
            ),
        ]))
        .unwrap_err();
        assert!(message.contains("adeSchemas[1].prefix"), "{message}");
    }

    #[test]
    fn a_duplicate_namespace_fails_the_build() {
        let message = build(json!([
            entry("uro", URO, "file:///schemas/uro.xsd"),
            entry("uro2", URO, "file:///schemas/other.xsd"),
        ]))
        .unwrap_err();
        assert!(message.contains("adeSchemas[1].namespace"), "{message}");
    }

    #[test]
    fn a_blank_namespace_fails_the_build() {
        let message = build(json!([entry("uro", "", "file:///schemas/uro.xsd")])).unwrap_err();
        assert!(message.contains("adeSchemas[0].namespace"), "{message}");
    }

    #[test]
    fn an_entry_saved_with_the_former_file_type_still_builds() {
        let mut saved = entry("uro", URO, &iur_location());
        saved["type"] = json!("file");
        build(json!([saved])).unwrap();
    }

    /// Checked without building the writer, which would fetch the schema.
    #[test]
    fn an_https_schema_location_is_accepted() {
        let location = "https://www.geospatial.jp/iur/schemas/uro/3.1/urbanObject.xsd";
        let entry: super::AdeSchema = serde_json::from_value(entry("uro", URO, location)).unwrap();
        super::validate_ade_schemas(&[entry], &[location.to_string()], CityGmlVersion::V2).unwrap();
    }

    fn ade_entry(prefix: &str, namespace: &str) -> super::AdeSchema {
        serde_json::from_value(entry(prefix, namespace, "https://example.com/x.xsd")).unwrap()
    }

    #[test]
    fn an_ade_prefix_reserved_only_in_3_0_is_refused_under_3_0() {
        // `con` is a built-in prefix in 3.0 and free in 2.0.
        let entry = ade_entry("con", "urn:x");
        let locations = ["https://example.com/x.xsd".to_string()];
        super::validate_ade_schemas(std::slice::from_ref(&entry), &locations, CityGmlVersion::V2)
            .unwrap();
        let error =
            super::validate_ade_schemas(&[entry], &locations, CityGmlVersion::V3).unwrap_err();
        assert!(error.contains("`adeSchemas[0].prefix`"), "{error}");
    }

    /// The fetch goes through the egress guard, which refuses a loopback
    /// address before connecting, so no server is needed.
    #[test]
    fn an_http_schema_location_on_an_internal_address_fails_the_build() {
        let message = build(json!([entry("uro", URO, "http://127.0.0.1:9/uro.xsd")])).unwrap_err();
        assert!(message.contains("adeSchemas"), "{message}");
        assert!(message.contains("blocked"), "{message}");
    }

    #[test]
    fn an_s3_schema_location_fails_the_build() {
        let message = build(json!([entry("uro", URO, "s3://bucket/uro.xsd")])).unwrap_err();
        assert!(
            message.contains("adeSchemas[0].schemaLocation"),
            "{message}"
        );
        assert!(message.contains("`s3`"), "{message}");
        assert!(message.contains("`gs://`"), "{message}");
    }

    #[test]
    fn whitespace_in_the_namespace_fails_the_build() {
        let message = build(json!([entry(
            "uro",
            "https://example.com/a b",
            "file:///schemas/uro.xsd"
        )]))
        .unwrap_err();
        assert!(message.contains("adeSchemas[0].namespace"), "{message}");
    }

    #[test]
    fn whitespace_in_the_declared_location_fails_the_build() {
        let message = build(json!([{
            "prefix": "uro",
            "namespace": URO,
            "schemaLocation": literal("file:///schemas/uro.xsd"),
            "declaredLocation": "../schemas/a b/uro.xsd",
        }]))
        .unwrap_err();
        assert!(
            message.contains("adeSchemas[0].declaredLocation"),
            "{message}"
        );
    }

    #[test]
    fn a_relative_schema_location_fails_the_build() {
        let message = build(json!([entry("uro", URO, "schemas/uro.xsd")])).unwrap_err();
        assert!(
            message.contains("adeSchemas[0].schemaLocation"),
            "{message}"
        );
    }

    #[test]
    fn a_blank_declared_location_fails_the_build() {
        let message = build(json!([{
            "prefix": "uro",
            "namespace": URO,
            "schemaLocation": literal("file:///schemas/uro.xsd"),
            "declaredLocation": " ",
        }]))
        .unwrap_err();
        assert!(
            message.contains("adeSchemas[0].declaredLocation"),
            "{message}"
        );
    }

    #[test]
    fn an_unknown_class_is_reported_once_per_feature() {
        let features = (0..3).map(|_| typed("my_building_export_v2")).collect();

        let (xml, unknown) = write(None, features);

        assert_eq!(xml.matches("<gen:GenericCityObject ").count(), 3, "{xml}");
        assert_eq!(unknown, 3);
    }

    /// `writable()` carries one LOD0 surface with no source property name, and
    /// `building.xsd` declares neither `lod0MultiSurface` nor `lod0Geometry`.
    /// The building is written without it, and the drop is reported against
    /// the feature.
    #[test]
    fn geometry_its_class_has_no_property_for_is_reported_with_the_feature_id() {
        let feature = typed("bldg:Building");
        let id = feature.id;

        let (xml, summaries) = write_reporting(None, vec![feature]);

        assert!(xml.contains("<bldg:Building "), "{xml}");
        assert!(!xml.contains("lod0MultiSurface"), "{xml}");
        assert!(!xml.contains("<gml:MultiSurface"), "{xml}");
        let reported: Vec<_> = summaries
            .iter()
            .filter(|summary| summary.code == ErrorCode::CitygmlGeometryNotWritten)
            .collect();
        assert_eq!(reported.len(), 1, "{summaries:?}");
        let aggregated = reported[0].aggregated.as_ref().unwrap();
        assert_eq!(aggregated.count, 1);
        assert_eq!(aggregated.sample_feature_ids, vec![id]);
    }

    #[test]
    fn geometry_its_class_declares_is_not_reported() {
        let (xml, summaries) = write_reporting(None, vec![typed("gen:GenericCityObject")]);

        assert!(xml.contains("<gen:lod0Geometry>"), "{xml}");
        assert!(
            !summaries
                .iter()
                .any(|summary| summary.code == ErrorCode::CitygmlGeometryNotWritten),
            "{summaries:?}"
        );
    }

    #[test]
    fn a_missing_feature_type_is_generic_and_not_reported() {
        let (xml, unknown) = write(None, vec![writable()]);

        assert_eq!(xml.matches("<gen:GenericCityObject ").count(), 1, "{xml}");
        assert_eq!(unknown, 0);
    }

    #[test]
    fn an_ade_class_is_written_when_its_schema_is_listed() {
        let ade_schemas = json!([{
            "prefix": "uro",
            "namespace": URO,
            "schemaLocation": literal(&iur_location()),
            "declaredLocation": "../schemas/iur/uro/3.1/urbanObject.xsd",
        }]);

        let (xml, unknown) = write(Some(ade_schemas), vec![typed("uro:UndergroundBuilding")]);

        assert!(xml.contains("<uro:UndergroundBuilding "), "{xml}");
        assert!(xml.contains(&format!(r#"xmlns:uro="{URO}""#)), "{xml}");
        assert!(
            xml.contains(&format!("{URO} ../schemas/iur/uro/3.1/urbanObject.xsd")),
            "{xml}"
        );
        assert_eq!(unknown, 0);
    }

    /// A CityGML 2.0 ADE property typed anonymously holds no city object, so a
    /// building naming an ADE object as its parent stays top-level and is reported.
    #[cfg(feature = "new-geometry")]
    #[test]
    fn an_anonymously_typed_ade_property_holds_no_child_under_2_0() {
        const ADE: &str = "urn:reearth:test-ade";
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("ade.xsd");
        std::fs::write(
            &path,
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
    xmlns:core="http://www.opengis.net/citygml/2.0"
    xmlns:ade="{ADE}" targetNamespace="{ADE}" elementFormDefault="qualified">
  <xs:import namespace="http://www.opengis.net/citygml/2.0"
      schemaLocation="http://schemas.opengis.net/citygml/2.0/cityGMLBase.xsd"/>
  <xs:element name="Holder" type="ade:HolderType" substitutionGroup="core:_CityObject"/>
  <xs:complexType name="HolderType">
    <xs:complexContent>
      <xs:extension base="core:AbstractCityObjectType">
        <xs:sequence>
          <xs:element name="holds" minOccurs="0" maxOccurs="unbounded">
            <xs:complexType>
              <xs:sequence><xs:element ref="core:_CityObject"/></xs:sequence>
            </xs:complexType>
          </xs:element>
        </xs:sequence>
      </xs:extension>
    </xs:complexContent>
  </xs:complexType>
</xs:schema>"#
            ),
        )
        .unwrap();
        let location = url::Url::from_file_path(&path).unwrap().to_string();
        let mut holder = typed("ade:Holder");
        holder.insert(
            reearth_flow_types::CITYGML_GML_ID_KEY,
            AttributeValue::String("h1".into()),
        );
        let mut building = typed("bldg:Building");
        building.insert(
            reearth_flow_types::CITYGML_GML_ID_KEY,
            AttributeValue::String("b1".into()),
        );
        building.insert(
            reearth_flow_types::CITYGML_PARENT_GML_ID_KEY,
            AttributeValue::String("h1".into()),
        );
        let building_id = building.id;

        let (xml, summaries) = write_reporting(
            Some(json!([entry("ade", ADE, &location)])),
            vec![holder, building],
        );

        assert!(!xml.contains("<ade:holds>"), "{xml}");
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 2, "{xml}");
        let reported: Vec<_> = summaries
            .iter()
            .filter(|summary| summary.code == ErrorCode::CitygmlParentCannotHold)
            .collect();
        assert_eq!(reported.len(), 1, "{summaries:?}");
        assert_eq!(
            reported[0].aggregated.as_ref().unwrap().sample_feature_ids,
            vec![building_id]
        );
    }

    /// A copy of the i-UR schema under a directory whose name has a space and
    /// Japanese, as PLATEAU data often does. Returns the dir guard and the path.
    fn iur_copy_under_awkward_names() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("a b").join("スキーマ");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("urbanObject.xsd");
        let source = url::Url::parse(&iur_location())
            .unwrap()
            .to_file_path()
            .unwrap();
        std::fs::copy(source, &path).unwrap();
        (tmp, path)
    }

    fn writes_underground_building_from(location: String) {
        let ade_schemas = json!([entry("uro", URO, &location)]);

        let (xml, unknown) = write(Some(ade_schemas), vec![typed("uro:UndergroundBuilding")]);

        assert!(xml.contains("<uro:UndergroundBuilding "), "{xml}");
        assert_eq!(unknown, 0);
        // With no `declaredLocation`, the root declares the normalized `schemaLocation`.
        let normalized = url::Url::parse(&location).unwrap();
        assert!(xml.contains(&format!("{URO} {normalized}")), "{xml}");
    }

    #[test]
    fn an_ade_schema_under_a_percent_encoded_path_is_read() {
        let (_tmp, path) = iur_copy_under_awkward_names();
        let location = url::Url::from_file_path(&path).unwrap().to_string();
        assert!(location.contains("%20"), "{location}");

        writes_underground_building_from(location);
    }

    #[test]
    fn an_ade_schema_under_a_raw_path_with_a_space_and_japanese_is_read() {
        let (_tmp, path) = iur_copy_under_awkward_names();

        writes_underground_building_from(format!("file://{}", path.display()));
    }

    #[test]
    fn a_schema_location_expression_is_evaluated_against_the_variables() {
        let tmp = tempdir().unwrap();
        let ctx = NodeContext {
            variables: Arc::new(
                [("uroSchema".to_string(), Value::String(iur_location()))]
                    .into_iter()
                    .collect(),
            ),
            ..context(tmp.path(), None)
        };
        let ade_schemas = json!([{
            "prefix": "uro",
            "namespace": URO,
            "schemaLocation": { "type": "flowExpr", "value": "variables[\"uroSchema\"]" },
        }]);

        run(
            &ctx,
            Some(ade_schemas),
            vec![typed("uro:UndergroundBuilding")],
        )
        .unwrap();

        let xml = std::fs::read_to_string(tmp.path().join("out.gml")).unwrap();
        assert!(xml.contains("<uro:UndergroundBuilding "), "{xml}");
    }

    #[test]
    fn an_object_storage_location_is_read_with_its_path_decoded() {
        let uri = super::storage_uri("gs://bucket/a%20b/%E3%82%B9/uro.xsd").unwrap();

        assert_eq!(uri.as_str(), "gs://bucket/a b/ス/uro.xsd");
        assert_eq!(uri.path(), std::path::PathBuf::from("/a b/ス/uro.xsd"));
    }

    #[test]
    fn an_ade_class_without_its_schema_is_generic_and_reported() {
        let (xml, unknown) = write(None, vec![typed("uro:UndergroundBuilding")]);

        assert!(!xml.contains("uro:"), "{xml}");
        assert_eq!(xml.matches("<gen:GenericCityObject ").count(), 1, "{xml}");
        assert_eq!(unknown, 1);
    }

    /// Before any feature arrives, so a bad location does not wait for the
    /// rest of the workflow.
    #[test]
    fn an_unreadable_ade_schema_fails_the_build() {
        let tmp = tempdir().unwrap();
        let missing = format!("file://{}/absent.xsd", tmp.path().display());

        let message = build(json!([entry("uro", URO, &missing)])).unwrap_err();

        assert!(message.contains("adeSchemas"), "{message}");
        assert!(message.contains("absent.xsd"), "{message}");
    }
}

/// CityGML read by the reader and written back, nested objects included.
#[cfg(all(test, feature = "new-geometry"))]
mod hierarchy_tests {
    use std::collections::{HashMap, HashSet};

    use pretty_assertions::assert_eq;

    use reearth_flow_citygml::parser::{CityGmlVersion, Parser};
    use reearth_flow_citygml::pipeline::build_features;
    use reearth_flow_diagnostics::{Diagnostic, ErrorCode};
    use reearth_flow_types::{AttributeValue, Feature};
    use serde_json::{Value, json};
    use tempfile::tempdir;
    use url::Url;

    use super::CityGmlWriterFactory;
    use super::ade_schemas_tests::{context, diagnostics, run_as, run_with};

    const HEADER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:gml="http://www.opengis.net/gml" xmlns:core="http://www.opengis.net/citygml/2.0" xmlns:bldg="http://www.opengis.net/citygml/building/2.0">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:lowerCorner>35.0 135.0 0</gml:lowerCorner><gml:upperCorner>35.001 135.001 10</gml:upperCorner></gml:Envelope></gml:boundedBy>
<core:cityObjectMember>"#;

    const FOOTER: &str = "</core:cityObjectMember>\n</core:CityModel>\n";

    /// A `property` holding one triangle at height `z`.
    fn surface(property: &str, z: u32) -> String {
        format!(
            "<bldg:{property}><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing>\
             <gml:posList>35.0 135.0 {z} 35.0 135.001 {z} 35.001 135.0 {z} 35.0 135.0 {z}</gml:posList>\
             </gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></bldg:{property}>"
        )
    }

    /// Building `b1`: wall `w1` with a name and LOD2 geometry, holding window
    /// `win1` with a name and LOD3 geometry, and building part `p1`.
    fn building() -> String {
        format!(
            r#"{HEADER}<bldg:Building gml:id="b1">
<bldg:boundedBy><bldg:WallSurface gml:id="w1"><gml:name>north wall</gml:name>{wall}
<bldg:opening><bldg:Window gml:id="win1"><gml:name>window</gml:name>{window}</bldg:Window></bldg:opening>
</bldg:WallSurface></bldg:boundedBy>
<bldg:consistsOfBuildingPart><bldg:BuildingPart gml:id="p1">{part}</bldg:BuildingPart></bldg:consistsOfBuildingPart>
</bldg:Building>{FOOTER}"#,
            wall = surface("lod2MultiSurface", 0),
            window = surface("lod3MultiSurface", 1),
            part = surface("lod2MultiSurface", 2),
        )
    }

    /// Read `files`, each a name and its content, with the CityGML 2 reader's
    /// pipeline, as the CityGML reader action does.
    fn read(
        files: &[(&str, &str)],
        tags: &[&str],
        hoist: bool,
        attributes_key: Option<&str>,
    ) -> Vec<Feature> {
        read_as(CityGmlVersion::V2, files, tags, hoist, attributes_key)
    }

    /// [`read`] with the reader for CityGML `version`.
    fn read_as(
        version: CityGmlVersion,
        files: &[(&str, &str)],
        tags: &[&str],
        hoist: bool,
        attributes_key: Option<&str>,
    ) -> Vec<Feature> {
        let files: Vec<(Url, &str)> = files
            .iter()
            .map(|(name, content)| {
                (
                    Url::parse(&format!("file:///data/{name}")).unwrap(),
                    *content,
                )
            })
            .collect();
        read_urls(version, &files, tags, hoist, attributes_key)
    }

    /// [`read_as`] with each file at its own URL, so the references it makes
    /// resolve against where it really is.
    fn read_urls(
        version: CityGmlVersion,
        files: &[(Url, &str)],
        tags: &[&str],
        hoist: bool,
        attributes_key: Option<&str>,
    ) -> Vec<Feature> {
        let hoist_attributes: Vec<String> = if hoist {
            ["gml:id", "xlink:href", "xml:lang", "name"]
                .map(String::from)
                .to_vec()
        } else {
            Vec::new()
        };
        let tags: HashSet<String> = tags.iter().map(|tag| tag.to_string()).collect();
        let mut parser = Parser::with_extract_tags(version, tags.clone());
        for (url, content) in files {
            parser.parse(content.as_bytes(), url).unwrap();
        }
        build_features(
            parser,
            &tags,
            &HashMap::new(),
            attributes_key,
            &hoist_attributes,
            false,
        )
    }

    /// Write `features` with the writer's `params`, unindented, and return the
    /// document and what was reported.
    fn write(features: Vec<Feature>, params: Value) -> (String, Vec<Diagnostic>) {
        write_as(CityGmlWriterFactory::V2, features, params)
    }

    /// [`write`] through the CityGML 3 Writer.
    fn write3(features: Vec<Feature>, params: Value) -> (String, Vec<Diagnostic>) {
        write_as(CityGmlWriterFactory::V3, features, params)
    }

    /// [`write`] through the writer `factory` builds.
    fn write_as(
        factory: CityGmlWriterFactory,
        features: Vec<Feature>,
        params: Value,
    ) -> (String, Vec<Diagnostic>) {
        let (xml, diagnostics, _) = write_staging(factory, features, params);
        (xml, diagnostics)
    }

    /// [`write_as`], also returning every other file written beside the
    /// document, relative to its directory.
    fn write_staging(
        factory: CityGmlWriterFactory,
        features: Vec<Feature>,
        params: Value,
    ) -> (String, Vec<Diagnostic>, Vec<String>) {
        let tmp = tempdir().unwrap();
        let handle = diagnostics();
        let ctx = context(tmp.path(), Some(handle.clone()));
        let mut with: HashMap<String, Value> = HashMap::from([
            (
                "output".to_string(),
                json!({"type": "string", "value": "out.gml"}),
            ),
            ("prettyPrint".to_string(), json!(false)),
        ]);
        if let Value::Object(params) = params {
            with.extend(params);
        }
        run_as(factory, &ctx, with, features).unwrap();
        let xml = std::fs::read_to_string(tmp.path().join("out.gml")).unwrap();
        let mut staged = Vec::new();
        let mut dirs = vec![tmp.path().to_path_buf()];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path != tmp.path().join("out.gml") {
                    let relative = path.strip_prefix(tmp.path()).unwrap();
                    staged.push(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        staged.sort();
        (xml, handle.inner.drain_summaries(), staged)
    }

    /// Write `features` with the writer's `params`, expecting no document, and
    /// return what was reported.
    fn write_nothing(features: Vec<Feature>, params: Value) -> Vec<Diagnostic> {
        let tmp = tempdir().unwrap();
        let handle = diagnostics();
        let ctx = context(tmp.path(), Some(handle.clone()));
        let mut with: HashMap<String, Value> = HashMap::from([(
            "output".to_string(),
            json!({"type": "string", "value": "out.gml"}),
        )]);
        if let Value::Object(params) = params {
            with.extend(params);
        }
        run_with(&ctx, with, features).unwrap();
        assert!(!tmp.path().join("out.gml").exists());
        handle.inner.drain_summaries()
    }

    /// How many features `code` was reported for.
    fn reported(diagnostics: &[Diagnostic], code: ErrorCode) -> u64 {
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == code)
            .map(|diagnostic| diagnostic.aggregated.as_ref().map_or(1, |info| info.count))
            .sum()
    }

    /// The text inside the first element whose start tag begins with `start`,
    /// up to the first `end` after it.
    fn inside<'x>(xml: &'x str, start: &str, end: &str) -> &'x str {
        let from = xml.find(start).unwrap_or_else(|| panic!("{start}: {xml}"));
        let body = &xml[from..];
        let open = body.find('>').unwrap() + 1;
        let close = body.find(end).unwrap_or_else(|| panic!("{end}: {xml}"));
        &body[open..close]
    }

    fn assert_nested(xml: &str) {
        assert!(
            xml.contains(r#"<bldg:boundedBy><bldg:WallSurface gml:id="w1">"#),
            "{xml}"
        );
        assert!(
            inside(xml, "<bldg:WallSurface ", "</bldg:WallSurface>")
                .starts_with("<gml:name>north wall</gml:name>"),
            "{xml}"
        );
        assert!(
            xml.contains(r#"<bldg:opening><bldg:Window gml:id="win1">"#),
            "{xml}"
        );
        assert!(
            xml.contains(r#"<bldg:consistsOfBuildingPart><bldg:BuildingPart gml:id="p1">"#),
            "{xml}"
        );
        // One in the wall and one in the part: none was flattened onto the
        // building.
        assert_eq!(xml.matches("<bldg:lod2MultiSurface>").count(), 2, "{xml}");
        assert!(
            inside(xml, "<bldg:WallSurface ", "</bldg:WallSurface>")
                .contains("<bldg:lod2MultiSurface>"),
            "{xml}"
        );
        assert!(
            inside(xml, "<bldg:BuildingPart ", "</bldg:BuildingPart>")
                .contains("<bldg:lod2MultiSurface>"),
            "{xml}"
        );
    }

    #[test]
    fn a_read_building_is_written_with_walls_window_and_part_nested() {
        let features = read(&[("hierarchy.gml", &building())], &[], true, None);

        let (xml, diagnostics) = write(features, json!({}));

        assert_nested(&xml);
        assert!(
            inside(&xml, "<bldg:Window ", "</bldg:Window>")
                .starts_with("<gml:name>window</gml:name><bldg:lod3MultiSurface>"),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_nested_object_whose_geometry_is_filtered_out_keeps_its_place_and_data() {
        let features = read(&[("hierarchy.gml", &building())], &[], true, None);

        let (xml, _) = write(features, json!({"lodFilter": [2]}));

        assert!(
            xml.contains(
                r#"<bldg:opening><bldg:Window gml:id="win1"><gml:name>window</gml:name></bldg:Window></bldg:opening>"#
            ),
            "{xml}"
        );
        assert!(!xml.contains("lod3"), "{xml}");
    }

    #[test]
    fn nested_objects_are_read_from_a_configured_attribute_map() {
        let features = read(&[("hierarchy.gml", &building())], &[], true, Some("cga"));

        let (xml, diagnostics) = write(
            features,
            json!({"attributeKeys": {"cityGmlAttributes": "cga"}}),
        );

        assert_nested(&xml);
        assert!(
            inside(&xml, "<bldg:Window ", "</bldg:Window>")
                .starts_with("<gml:name>window</gml:name><bldg:lod3MultiSurface>"),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// Without `id` hoisted the reader drops each nested object's
    /// `gml:id`, so nothing matches the geometry to its object: it is written
    /// on the feature and reported. The objects keep their data, with minted
    /// ids, and an object left with no data is not written and is reported.
    /// Geometry a feature takes over, because the object its owner names is
    /// not in the feature's attribute tree, is written, so the document has to
    /// answer for it.
    ///
    /// The document folded the envelope, the `srsName` and the staged images
    /// over each entry's owner key, and an owner the document does not write
    /// counted for nothing. An owner that matched nothing is exactly that, so
    /// this building, whose every coordinate arrives on a wall, a window and a
    /// part the reader hoisted no `gml:id` for, went out with its geometry
    /// written, no `gml:boundedBy` at all, and `srsName` left at the default
    /// rather than the CRS those coordinates are in.
    #[test]
    fn geometry_the_feature_takes_over_is_covered_by_the_document() {
        let features = read(&[("hierarchy.gml", &building())], &[], false, None);

        let (xml, _) = write(features, json!({}));

        assert_eq!(
            inside(&xml, "<gml:Envelope", "</gml:Envelope>"),
            "<gml:lowerCorner>35 135 0</gml:lowerCorner>\
             <gml:upperCorner>35.001 135.001 2</gml:upperCorner>",
            "{xml}"
        );
        assert!(
            xml.contains(r#"srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:surfaceMember>"#),
            "{xml}"
        );
    }

    #[test]
    fn without_hoisted_ids_nested_geometry_goes_on_the_feature_and_is_reported() {
        let features = read(&[("hierarchy.gml", &building())], &[], false, None);
        let id = features[0].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(
                r#"<bldg:WallSurface gml:id="wallsurface_1"><gml:name>north wall</gml:name><bldg:opening><bldg:Window gml:id="window_1"><gml:name>window</gml:name></bldg:Window></bldg:opening></bldg:WallSurface>"#
            ),
            "{xml}"
        );
        assert!(!xml.contains("<bldg:BuildingPart"), "{xml}");
        let building = inside(&xml, r#"<bldg:Building gml:id="b1""#, "</bldg:Building>");
        assert!(building.starts_with("<bldg:lod2MultiSurface>"), "{xml}");
        assert!(building.contains("<bldg:lod3MultiSurface>"), "{xml}");
        assert!(!xml.contains(r#"gml:id="w1""#), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlNestedDataNotMatched),
            std::slice::from_ref(&id)
        );
        // The part, read with nothing but its dropped id, is an empty value.
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyValueNotWritten),
            [id]
        );
        assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    }

    /// Objects are matched by `gml:id` alone, so an id-less surface keeps its
    /// data, under a minted id, while its geometry goes on the feature and is
    /// reported. No reader-internal key is ever written.
    #[test]
    fn an_id_less_surfaces_geometry_goes_on_the_feature_and_is_reported() {
        let gml = format!(
            r#"{HEADER}<bldg:Building gml:id="b1">
<bldg:boundedBy><bldg:WallSurface><gml:name>id-less wall</gml:name>{wall}</bldg:WallSurface></bldg:boundedBy>
</bldg:Building>{FOOTER}"#,
            wall = surface("lod2MultiSurface", 0),
        );
        let features = read(&[("hierarchy.gml", &gml)], &[], true, None);
        let id = features[0].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(r#"<bldg:Building gml:id="b1"><bldg:lod2MultiSurface>"#),
            "{xml}"
        );
        assert!(
            xml.contains(
                r#"<bldg:boundedBy><bldg:WallSurface gml:id="wallsurface_1"><gml:name>id-less wall</gml:name></bldg:WallSurface></bldg:boundedBy>"#
            ),
            "{xml}"
        );
        assert!(!xml.contains("_synid"), "{xml}");
        assert!(!xml.contains("__citygml_synthetic"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlNestedDataNotMatched),
            [id]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn a_nested_parts_lod1_shell_conflict_is_reported_against_its_feature() {
        let face = |a: &str, b: &str, c: &str| {
            format!(
                "<gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing>\
                 <gml:posList>{a} {b} {c} {a}</gml:posList>\
                 </gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember>"
            )
        };
        let (o, x, y, z) = (
            "35.0 135.0 0",
            "35.001 135.0 0",
            "35.0 135.001 0",
            "35.0 135.0 10",
        );
        let solid = format!(
            "<bldg:lod1Solid><gml:Solid><gml:exterior><gml:Shell>{}{}{}{}</gml:Shell></gml:exterior></gml:Solid></bldg:lod1Solid>",
            face(o, y, x),
            face(o, x, z),
            face(o, z, y),
            face(x, y, z),
        );
        let gml = format!(
            r#"{HEADER}<bldg:Building gml:id="b1">
<bldg:consistsOfBuildingPart><bldg:BuildingPart gml:id="p1">{solid}{surface}</bldg:BuildingPart></bldg:consistsOfBuildingPart>
</bldg:Building>{FOOTER}"#,
            surface = surface("lod1MultiSurface", 0),
        );
        let features = read(&[("hierarchy.gml", &gml)], &[], true, None);

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            inside(&xml, "<bldg:BuildingPart ", "</bldg:BuildingPart>")
                .starts_with("<bldg:lod1Solid>"),
            "{xml}"
        );
        assert!(!xml.contains("lod1MultiSurface"), "{xml}");
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlLod1ShellConflict),
            1
        );
    }

    /// A nested installation's `lod2MultiSurface`, which its class does not
    /// declare, falls back to its `lod2Geometry` and is not reported. A wall's
    /// `lod1MultiSurface` has no property at all, so it is left out and
    /// reported once, against the wall's own feature rather than the
    /// building's.
    #[test]
    fn nested_geometry_falls_back_or_is_reported_against_its_own_feature() {
        let gml = format!(
            r#"{HEADER}<bldg:Building gml:id="b1">
<bldg:outerBuildingInstallation><bldg:BuildingInstallation gml:id="i1">{installation}</bldg:BuildingInstallation></bldg:outerBuildingInstallation>
<bldg:boundedBy><bldg:WallSurface gml:id="w1">{lod1}{lod2}</bldg:WallSurface></bldg:boundedBy>
</bldg:Building>{FOOTER}"#,
            installation = surface("lod2MultiSurface", 4),
            lod1 = surface("lod1MultiSurface", 3),
            lod2 = surface("lod2MultiSurface", 0),
        );
        let features = read(
            &[("hierarchy.gml", &gml)],
            &["Building", "WallSurface"],
            true,
            None,
        );
        let wall = features
            .iter()
            .find(|feature| gml_id_of(feature).as_deref() == Some("w1"))
            .unwrap()
            .id
            .to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(
                r#"<bldg:outerBuildingInstallation><bldg:BuildingInstallation gml:id="i1"><bldg:lod2Geometry><gml:MultiSurface"#
            ),
            "{xml}"
        );
        assert!(
            inside(&xml, "<bldg:WallSurface ", "</bldg:WallSurface>")
                .starts_with("<bldg:lod2MultiSurface>"),
            "{xml}"
        );
        assert_eq!(xml.matches("<bldg:lod2MultiSurface>").count(), 1, "{xml}");
        assert!(!xml.contains("lod1"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlGeometryNotWritten),
            vec![wall]
        );
    }

    #[test]
    fn an_object_held_only_inside_a_reference_is_written_as_a_link_and_reported() {
        // The reader gives an inline object and the copy it inlines for an
        // xlink:href the same shape, so both are written as a link.
        let gml = format!(
            r#"{HEADER}<bldg:Building gml:id="b1">{own}
<core:generalizesTo><bldg:Building gml:id="g1"><gml:name>generalized</gml:name></bldg:Building></core:generalizesTo>
</bldg:Building>{FOOTER}"#,
            own = surface("lod2MultiSurface", 0),
        );
        let features = read(&[("hierarchy.gml", &gml)], &[], true, None);
        let b1 = features[0].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert!(xml.contains(r#"<bldg:Building gml:id="b1">"#), "{xml}");
        assert!(
            xml.contains(r##"<core:generalizesTo xlink:href="#g1"/>"##),
            "{xml}"
        );
        assert!(!xml.contains("generalized"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlLinkTargetNotWritten),
            [b1]
        );
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlNestedObjectNotWritten),
            0
        );
    }

    #[test]
    fn lod4_geometry_under_3_0_is_reported_not_written() {
        use super::converter::tests::fixture::{crs, feature, member_attrs, solid, triangle};
        use reearth_flow_types::AttributeValue;

        // No member names a source property, so each is placed by its LOD alone.
        let mut building = feature(vec![
            (member_attrs(Some(2), None), solid(crs(6697), 0)),
            (member_attrs(Some(4), None), triangle(crs(6697), 0.0)),
        ]);
        building.insert(
            "__citygml_feature_type",
            AttributeValue::String("bldg:Building".into()),
        );
        building.insert("__citygml_gml_id", AttributeValue::String("b1".into()));
        let id = building.id.to_string();

        let (xml, diagnostics) = write3(vec![building], json!({}));

        assert!(xml.contains("<core:lod2Solid>"), "{xml}");
        assert!(!xml.contains("lod4"), "{xml}");
        assert!(!xml.contains("lod3"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlGeometryNotWritten),
            vec![id]
        );
    }

    /// One `bldg:Building` with an LOD 2 solid and nothing a 3.0 write
    /// leaves out.
    pub(super) fn one_lod2_building() -> Vec<Feature> {
        use super::converter::tests::fixture::{crs, feature, member_attrs, solid};
        use reearth_flow_types::AttributeValue;

        let mut building = feature(vec![(member_attrs(Some(2), None), solid(crs(6697), 0))]);
        building.insert(
            reearth_flow_types::CITYGML_FEATURE_TYPE_KEY,
            AttributeValue::String("bldg:Building".into()),
        );
        building.insert(
            reearth_flow_types::CITYGML_GML_ID_KEY,
            AttributeValue::String("lod2_building".into()),
        );
        vec![building]
    }

    /// A 3.0 building and its building part, read as one feature, whose LOD 2
    /// solid and LOD 2 surface share one polygon.
    fn building_with_part_sharing_a_polygon() -> Vec<Feature> {
        let face = "<gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing>\
             <gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList>\
             </gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember>";
        let solid = format!(
            "<core:lod2Solid><gml:Solid><gml:exterior><gml:Shell>{face}</gml:Shell></gml:exterior></gml:Solid></core:lod2Solid>"
        );
        let polygon = format!(
            "<core:lod2MultiSurface><gml:MultiSurface>{face}</gml:MultiSurface></core:lod2MultiSurface>"
        );
        let gml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:bldg="http://www.opengis.net/citygml/building/3.0">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:lowerCorner>35.0 135.0 0</gml:lowerCorner><gml:upperCorner>35.001 135.001 0</gml:upperCorner></gml:Envelope></gml:boundedBy>
<core:cityObjectMember><bldg:Building gml:id="b1">{solid}
<bldg:buildingPart><bldg:BuildingPart gml:id="p1">{polygon}</bldg:BuildingPart></bldg:buildingPart>
</bldg:Building></core:cityObjectMember>
</core:CityModel>
"#
        );
        read_as(CityGmlVersion::V3, &[("shared.gml", &gml)], &[], true, None)
    }

    /// Every `xlink:href` value in `xml`, in document order.
    fn hrefs(xml: &str) -> Vec<&str> {
        xml.split("xlink:href=\"")
            .skip(1)
            .map(|rest| &rest[..rest.find('"').unwrap()])
            .collect()
    }

    #[test]
    fn a_3_0_document_declares_the_3_0_namespaces() {
        let (xml, _) = write3(one_lod2_building(), json!({}));
        assert!(
            xml.contains(r#"<core:CityModel xmlns:core="http://www.opengis.net/citygml/3.0""#),
            "{xml}"
        );
        assert!(
            xml.contains(r#"xmlns:gml="http://www.opengis.net/gml/3.2""#),
            "{xml}"
        );
        assert!(
            xml.contains("http://schemas.opengis.net/citygml/3.0/core.xsd"),
            "{xml}"
        );
        assert!(xml.contains("<core:lod2Solid>"), "{xml}");
        assert!(xml.contains("<gml:exterior><gml:Shell>"), "{xml}");
        assert!(!xml.contains("/citygml/2.0"), "{xml}");
        assert!(!xml.contains("gml/3.1.1"), "{xml}");
        assert!(!xml.contains("CompositeSurface"), "{xml}");
    }

    #[test]
    fn two_3_0_objects_sharing_a_polygon_leave_no_dangling_href() {
        let (xml, diagnostics) = write3(building_with_part_sharing_a_polygon(), json!({}));
        assert!(
            inside(&xml, r#"<bldg:Building gml:id="b1""#, "</bldg:Building>")
                .contains(r#"<bldg:BuildingPart gml:id="p1">"#),
            "the part is nested in its building: {xml}"
        );
        assert!(
            !hrefs(&xml).is_empty(),
            "the shared polygon is referenced: {xml}"
        );
        assert!(
            inside(&xml, "<core:lod2Solid>", "</core:lod2Solid>")
                .contains(r#"<gml:exterior><gml:Shell><gml:surfaceMember xlink:href="#),
            "the solid's face is the reference: {xml}"
        );
        for href in hrefs(&xml) {
            assert!(
                xml.contains(&format!(r#"gml:id="{}""#, href.trim_start_matches('#'))),
                "{href} dangles in {xml}"
            );
        }
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// A CityGML 3.0 document holding `members`, with the namespaces they use.
    fn citygml3(members: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:app="http://www.opengis.net/citygml/appearance/3.0" xmlns:dem="http://www.opengis.net/citygml/relief/3.0" xmlns:pcl="http://www.opengis.net/citygml/pointcloud/3.0">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:lowerCorner>35.0 135.0 0</gml:lowerCorner><gml:upperCorner>35.001 135.001 10</gml:upperCorner></gml:Envelope></gml:boundedBy>
{members}
</core:CityModel>
"#
        )
    }

    /// A 3.0 building whose one LOD 2 wall is painted by a texture whose image
    /// is `wall.png`, which lies beside the document only when it is read with
    /// [`read_textured_3_0`].
    fn textured_3_0_building() -> String {
        citygml3(TEXTURED_3_0_MEMBERS)
    }

    /// The members of [`textured_3_0_building`]: building `b1` and the
    /// appearance painting its wall.
    const TEXTURED_3_0_MEMBERS: &str = r##"<core:cityObjectMember><bldg:Building gml:id="b1"><core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon gml:id="wall-poly-1"><gml:exterior><gml:LinearRing gml:id="wall-ring-1"><gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface></bldg:Building></core:cityObjectMember>
<core:appearanceMember><app:Appearance><app:theme>rgbTexture</app:theme><app:surfaceData><app:ParameterizedTexture><app:imageURI>wall.png</app:imageURI><app:textureParameterization><app:TextureAssociation><app:target>#wall-poly-1</app:target><app:textureParameterization><app:TexCoordList><app:textureCoordinates>0 0 1 0 1 1 0 1 0 0</app:textureCoordinates><app:ring>#wall-ring-1</app:ring></app:TexCoordList></app:textureParameterization></app:TextureAssociation></app:textureParameterization></app:ParameterizedTexture></app:surfaceData></app:Appearance></core:appearanceMember>"##;

    #[test]
    fn a_3_0_local_texture_uses_the_decoded_filename_and_an_encoded_uri() {
        let tmp = tempdir().unwrap();
        let source = tmp.path().join("建物 1");
        std::fs::create_dir(&source).unwrap();
        std::fs::write(source.join("south wall#%.png"), b"png bytes").unwrap();
        let url = Url::from_file_path(source.join("input.gml")).unwrap();
        let gml = textured_3_0_building().replace("wall.png", "south%20wall%23%25.png");
        let features = read_urls(CityGmlVersion::V3, &[(url, &gml)], &[], true, None);

        let (xml, _, staged) = write_staging(CityGmlWriterFactory::V3, features, json!({}));
        assert_eq!(staged, ["out_appearance/south wall#%.png"]);
        assert_eq!(
            inside(&xml, "<app:imageURI>", "</app:imageURI>"),
            "out_appearance/south%20wall%23%25.png"
        );
    }

    #[test]
    fn one_3_0_image_with_two_wrap_modes_is_staged_once() {
        let first = textured_3_0_building()
            .replace(
                "</app:imageURI>",
                "</app:imageURI><app:wrapMode>mirror</app:wrapMode>",
            )
            .replace("0 0 1 0 1 1 0 1 0 0", "0 0 2 0 2 1 0 1 0 0");
        let second = first
            .replace("wall-poly-1", "wall-poly-2")
            .replace("wall-ring-1", "wall-ring-2")
            .replace("mirror", "clamp");
        let surface = inside(&second, "<gml:surfaceMember>", "</gml:surfaceMember>");
        let texture = inside(&second, "<app:surfaceData>", "</app:surfaceData>");
        let gml = first
            .replace(
                "</gml:MultiSurface>",
                &format!("<gml:surfaceMember>{surface}</gml:surfaceMember></gml:MultiSurface>"),
            )
            .replace(
                "</app:Appearance>",
                &format!("<app:surfaceData>{texture}</app:surfaceData></app:Appearance>"),
            );

        let (xml, _, staged) =
            write_staging(CityGmlWriterFactory::V3, read_textured_3_0(&gml), json!({}));
        assert_eq!(staged, ["out_appearance/wall.png"]);
        let textures: Vec<_> = xml
            .split("<app:ParameterizedTexture>")
            .skip(1)
            .map(|t| t.split_once("</app:ParameterizedTexture>").unwrap().0)
            .collect();
        assert_eq!(textures.len(), 2, "{xml}");
        for (index, mode) in ["mirror", "clamp"].into_iter().enumerate() {
            let texture = textures[index];
            assert_eq!(inside(texture, "<app:wrapMode>", "</app:wrapMode>"), mode);
            assert_eq!(
                inside(texture, "<app:imageURI>", "</app:imageURI>"),
                "out_appearance/wall.png"
            );
            assert_eq!(
                inside(texture, "<app:target>", "</app:target>"),
                format!("#poly_{}", index + 1)
            );
        }
    }

    #[test]
    fn a_3_0_gif_keeps_its_mime_type() {
        let tmp = tempdir().unwrap();
        let gif = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff,\
                    \x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;";
        std::fs::write(tmp.path().join("wall.gif"), gif).unwrap();
        let url = Url::from_file_path(tmp.path().join("input.gml")).unwrap();
        let gml = textured_3_0_building().replace(
            "wall.png</app:imageURI>",
            "wall.gif</app:imageURI><app:mimeType>image/gif</app:mimeType>",
        );
        let features = read_urls(CityGmlVersion::V3, &[(url, &gml)], &[], true, None);
        let (xml, _, staged) = write_staging(CityGmlWriterFactory::V3, features, json!({}));
        assert_eq!(staged, ["out_appearance/wall.gif"]);
        assert_eq!(
            inside(&xml, "<app:mimeType>", "</app:mimeType>"),
            "image/gif"
        );
    }

    #[test]
    fn a_3_0_missing_hole_uv_skips_the_whole_wall_texture() {
        let gml = include_str!(
            "../../../../testing/data/testcases/citygml_writer/citygml3_textured/input.gml"
        );
        let gml = gml
            .lines()
            .filter(|line| !line.contains("0.375 0.25") && !line.contains("<app:ring>#R_WALL_I"))
            .collect::<Vec<_>>()
            .join("\n");
        let (xml, _) = write3(read_textured_3_0(&gml), json!({}));
        let bench = inside(&xml, "<frn:CityFurniture ", "</frn:CityFurniture>");
        let polygon = written_id(bench, "<gml:Polygon ");
        assert_eq!(xml.matches("<app:TextureAssociation>").count(), 1);
        let association = inside(
            &xml,
            "<app:TextureAssociation>",
            "</app:TextureAssociation>",
        );
        assert_eq!(
            inside(association, "<app:target>", "</app:target>"),
            format!("#{polygon}")
        );
    }

    /// Read the 3.0 document `gml` as if it lay in the textured case's
    /// directory, so `wall.png` resolves.
    fn read_textured_3_0(gml: &str) -> Vec<Feature> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/data/testcases/citygml_writer/textured")
            .canonicalize()
            .unwrap();
        let url = Url::from_file_path(dir.join("input_3_0.gml")).unwrap();
        read_urls(CityGmlVersion::V3, &[(url, gml)], &[], true, None)
    }

    /// The `gml:id` of the first element in `xml` whose start tag begins with
    /// `start`.
    fn written_id<'x>(xml: &'x str, start: &str) -> &'x str {
        let from = xml.find(start).unwrap_or_else(|| panic!("{start}: {xml}"));
        let tag = &xml[from..from + xml[from..].find('>').unwrap()];
        let id = tag
            .split(r#"gml:id=""#)
            .nth(1)
            .unwrap_or_else(|| panic!("{tag}"));
        &id[..id.find('"').unwrap()]
    }

    /// A 3.0 `dem:TINRelief` at `dem:lod` 1 holding one triangle.
    fn terrain_3_0() -> String {
        citygml3(&format!(
            r#"<core:cityObjectMember><dem:TINRelief gml:id="t1"><dem:lod>1</dem:lod><dem:tin><gml:TriangulatedSurface><gml:patches><gml:Triangle><gml:exterior><gml:LinearRing><gml:posList>{TRIANGLE}</gml:posList></gml:LinearRing></gml:exterior></gml:Triangle></gml:patches></gml:TriangulatedSurface></dem:tin></dem:TINRelief></core:cityObjectMember>"#
        ))
    }

    /// A 3.0 building with an LOD 1 tetrahedron and a `core:pointCloud` naming a
    /// point file, read as CityGML 3 Reader leaves it: a point cloud geometry
    /// and the property kept in the attributes.
    fn building_with_point_file() -> Vec<Feature> {
        let face = |pos: &str| {
            format!(
                "<gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>{pos}</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember>"
            )
        };
        let faces = [
            "35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0",
            "35.0 135.0 0 35.001 135.0 0 35.0 135.0 10 35.0 135.0 0",
            "35.001 135.0 0 35.0 135.001 0 35.0 135.0 10 35.001 135.0 0",
            "35.0 135.001 0 35.0 135.0 0 35.0 135.0 10 35.0 135.001 0",
        ]
        .map(face)
        .concat();
        let gml = citygml3(&format!(
            r#"<core:cityObjectMember><bldg:Building gml:id="b1"><core:lod1Solid><gml:Solid><gml:exterior><gml:Shell>{faces}</gml:Shell></gml:exterior></gml:Solid></core:lod1Solid><core:pointCloud><pcl:PointCloud gml:id="pc1"><pcl:mimeType>application/vnd.las</pcl:mimeType><pcl:pointFile>./b1_pointcloud/b1.las</pcl:pointFile></pcl:PointCloud></core:pointCloud></bldg:Building></core:cityObjectMember>"#
        ));
        read_as(CityGmlVersion::V3, &[("pcl.gml", &gml)], &[], true, None)
    }

    /// The textured case's CityGML 2.0 input, read where it lies so its image
    /// resolves.
    fn textured_2_0_case() -> Vec<Feature> {
        read_textured_2_0(str::to_owned)
    }

    /// [`textured_2_0_case`] with its text changed by `edit`.
    fn read_textured_2_0(edit: impl Fn(&str) -> String) -> Vec<Feature> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/data/testcases/citygml_writer/textured/input.gml")
            .canonicalize()
            .unwrap();
        let gml = edit(&std::fs::read_to_string(&path).unwrap());
        let url = Url::from_file_path(&path).unwrap();
        read_urls(CityGmlVersion::V2, &[(url, gml.as_str())], &[], true, None)
    }

    #[test]
    fn a_textured_3_0_building_round_trips_its_texture() {
        let features = read_textured_3_0(&textured_3_0_building());
        assert_eq!(features.len(), 1);

        let (xml, diagnostics, staged) =
            write_staging(CityGmlWriterFactory::V3, features, json!({}));

        let polygon = written_id(&xml, "<gml:Polygon ");
        let ring = written_id(&xml, "<gml:LinearRing ");
        assert_eq!(xml.matches("<core:appearanceMember>").count(), 1, "{xml}");
        let association = inside(
            &xml,
            "<app:TextureAssociation>",
            "</app:TextureAssociation>",
        );
        assert!(
            association.contains(&format!("<app:target>#{polygon}</app:target>")),
            "{xml}"
        );
        assert!(
            association.contains(&format!("<app:ring>#{ring}</app:ring>")),
            "{xml}"
        );
        assert!(
            association
                .contains("<app:textureCoordinates>0 0 1 0 1 1 0 1 0 0</app:textureCoordinates>"),
            "{xml}"
        );
        assert!(!xml.contains("surfaceDataMember"), "{xml}");
        let body = inside(&xml, "<bldg:Building ", "</bldg:Building>");
        assert!(!body.contains("core:appearance"), "{xml}");
        assert!(!body.contains("app:appearance"), "{xml}");
        assert_eq!(staged, ["out_appearance/wall.png"]);
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV3NotYetWritten), 0);
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV2ContentInV3), 0);
    }

    #[test]
    fn terrain_under_3_0_is_not_written_and_warns() {
        let features = read_as(
            CityGmlVersion::V3,
            &[("terrain.gml", &terrain_3_0())],
            &[],
            true,
            None,
        );
        let terrain_id = features[0].id.to_string();

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains("dem:"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlV3NotYetWritten),
            [terrain_id]
        );
    }

    #[test]
    fn terrain_beside_a_building_under_3_0_leaves_the_building() {
        let mut features = read_as(
            CityGmlVersion::V3,
            &[("terrain.gml", &terrain_3_0())],
            &[],
            true,
            None,
        );
        let terrain_id = features[0].id.to_string();
        features.extend(one_lod2_building());

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains("dem:"), "{xml}");
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 1, "{xml}");
        assert!(xml.contains("<core:lod2Solid>"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlV3NotYetWritten),
            [terrain_id]
        );
    }

    fn building_with_local_material() -> String {
        citygml3(
            r##"<core:cityObjectMember><bldg:Building gml:id="b1"><core:appearance><app:Appearance><app:theme>rgbTexture</app:theme><app:surfaceData><app:X3DMaterial><app:diffuseColor>0.5 0.5 0.5</app:diffuseColor><app:target>#wall-poly-1</app:target></app:X3DMaterial></app:surfaceData></app:Appearance></core:appearance><core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon gml:id="wall-poly-1"><gml:exterior><gml:LinearRing><gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface></bldg:Building></core:cityObjectMember>"##,
        )
    }

    #[test]
    fn a_3_0_unresolved_local_material_warns_for_its_feature() {
        let gml = building_with_local_material().replace("#wall-poly-1", "#absent");
        let features = read_textured_3_0(&gml);
        let id = features[0].id.to_string();
        let (xml, diagnostics) = write3(features, json!({}));
        assert!(xml.contains("<gml:Polygon"), "{xml}");
        assert!(!xml.contains("<core:appearanceMember>"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
            [id]
        );
    }

    fn with_second_wall(gml: &str, lod: u8) -> String {
        let wall = inside(gml, "<core:lod2MultiSurface>", "</core:lod2MultiSurface>")
            .replace("wall-poly-1", "wall-poly-2")
            .replace("wall-ring-1", "wall-ring-2")
            .replace("135.001", "135.002");
        gml.replace(
            "</bldg:Building>",
            &format!(
                "<core:lod{lod}MultiSurface>{wall}</core:lod{lod}MultiSurface></bldg:Building>"
            ),
        )
    }

    #[test]
    fn partial_local_material_warns_once_and_keeps_the_valid_target() {
        let gml = building_with_local_material().replace(
            "</app:X3DMaterial>",
            "<app:target>#missing</app:target><app:target>#also-missing</app:target></app:X3DMaterial>",
        );
        let features = read_textured_3_0(&gml);
        let id = features[0].id.to_string();
        let (xml, diagnostics) = write3(features, json!({}));
        assert_eq!(xml.matches("<app:target>").count(), 1);
        assert_eq!(
            inside(&xml, "<app:target>", "</app:target>"),
            format!("#{}", written_id(&xml, "<gml:Polygon "))
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
            [id]
        );
    }

    #[test]
    fn partial_local_material_cannot_be_hidden_by_an_unrelated_global_target() {
        let gml = with_second_wall(&building_with_local_material(), 3);
        let global = inside(&gml, "<core:appearance>", "</core:appearance>")
            .replace("#wall-poly-1", "#wall-poly-2");
        let gml = gml.replace("#wall-poly-1", "#missing").replace(
            "</core:CityModel>",
            &format!("<core:appearanceMember>{global}</core:appearanceMember></core:CityModel>"),
        );
        let (xml, diagnostics) = write3(read_textured_3_0(&gml), json!({}));
        assert_eq!(xml.matches("<app:target>").count(), 1);
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
            1
        );
    }

    #[test]
    fn partial_local_material_tracks_lod_filtering_without_warning_on_complete_output() {
        let gml = with_second_wall(&building_with_local_material(), 3).replace(
            "</app:X3DMaterial>",
            "<app:target>#wall-poly-2</app:target></app:X3DMaterial>",
        );
        let features = read_textured_3_0(&gml);
        let (xml, diagnostics) = write3(features.clone(), json!({}));
        assert_eq!(xml.matches("<app:target>").count(), 2);
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
            0
        );
        let (xml, diagnostics) = write3(features, json!({"lodFilter": [2]}));
        assert_eq!(xml.matches("<app:target>").count(), 1);
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
            1
        );
    }

    #[test]
    fn partial_local_texture_keeps_the_valid_association_and_reports_incomplete_uvs() {
        let building = inside(
            TEXTURED_3_0_MEMBERS,
            "<core:cityObjectMember>",
            "</core:cityObjectMember>",
        );
        let appearance = inside(
            TEXTURED_3_0_MEMBERS,
            "<core:appearanceMember>",
            "</core:appearanceMember>",
        );
        let association = inside(
            appearance,
            "<app:TextureAssociation>",
            "</app:TextureAssociation>",
        )
        .replace("wall-poly-1", "wall-poly-2")
        .replace("wall-ring-1", "wall-ring-2");
        let appearance = appearance.replace(
            "</app:ParameterizedTexture>",
            &format!("<app:textureParameterization><app:TextureAssociation>{association}</app:TextureAssociation></app:textureParameterization></app:ParameterizedTexture>"),
        );
        let building = building.replace(
            "<core:lod2MultiSurface>",
            &format!("<core:appearance>{appearance}</core:appearance><core:lod2MultiSurface>"),
        );
        let gml = with_second_wall(
            &citygml3(&format!(
                "<core:cityObjectMember>{building}</core:cityObjectMember>"
            )),
            3,
        );
        for (ring, count, warnings) in [("#wall-ring-2", 2, 0), ("#missing", 1, 1)] {
            let features = read_textured_3_0(&gml.replace("#wall-ring-2", ring));
            let (xml, diagnostics, staged) =
                write_staging(CityGmlWriterFactory::V3, features, json!({}));
            assert_eq!(staged, ["out_appearance/wall.png"]);
            assert_eq!(xml.matches("<app:TextureAssociation>").count(), count);
            assert_eq!(
                reported(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
                warnings
            );
        }
    }

    #[test]
    fn partial_local_texture_on_an_aggregate_requires_every_face() {
        let wall = inside(
            TEXTURED_3_0_MEMBERS,
            "<gml:MultiSurface>",
            "</gml:MultiSurface>",
        );
        let second = wall
            .replace("wall-poly-1", "wall-poly-2")
            .replace("wall-ring-1", "wall-ring-2")
            .replace("135.001", "135.002");
        let appearance = inside(
            TEXTURED_3_0_MEMBERS,
            "<core:appearanceMember>",
            "</core:appearanceMember>",
        )
        .replace("#wall-poly-1", "#walls");
        let gml = citygml3(&format!(
            r#"<core:cityObjectMember><bldg:Building gml:id="b1"><core:appearance>{appearance}</core:appearance><core:lod2MultiSurface><gml:MultiSurface gml:id="walls">{wall}{second}</gml:MultiSurface></core:lod2MultiSurface></bldg:Building></core:cityObjectMember>"#
        ));
        let complete = gml.replace("<app:ring>#wall-ring-1</app:ring>",
            "<app:textureCoordinates>0 0 1 0 1 1 0 1 0 0</app:textureCoordinates><app:ring>#wall-ring-1</app:ring><app:ring>#wall-ring-2</app:ring>");
        for (document, count, warnings) in [(&complete, 2, 0), (&gml, 1, 1)] {
            let (xml, diagnostics) = write3(read_textured_3_0(document), json!({}));
            assert_eq!(xml.matches("<app:TextureAssociation>").count(), count);
            assert_eq!(
                reported(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
                warnings
            );
        }
    }

    #[test]
    fn partial_local_texture_does_not_discard_the_same_walls_material() {
        let texture = inside(
            TEXTURED_3_0_MEMBERS,
            "<app:surfaceData>",
            "</app:surfaceData>",
        );
        let gml = building_with_local_material()
            .replace(
                "<gml:LinearRing>",
                r#"<gml:LinearRing gml:id="wall-ring-1">"#,
            )
            .replace(
                "</app:Appearance>",
                &format!("<app:surfaceData>{texture}</app:surfaceData></app:Appearance>"),
            );
        for (ring, textures, warnings) in [("#wall-ring-1", 1, 0), ("#absent", 0, 1)] {
            let features = read_textured_3_0(&gml.replace("#wall-ring-1", ring));
            let (xml, diagnostics, staged) =
                write_staging(CityGmlWriterFactory::V3, features, json!({}));
            assert_eq!(xml.matches("<app:X3DMaterial>").count(), 1, "{xml}");
            assert_eq!(
                inside(&xml, "<app:diffuseColor>", "</app:diffuseColor>"),
                "0.5 0.5 0.5"
            );
            assert_eq!(xml.matches("<app:TextureAssociation>").count(), textures);
            assert_eq!(staged.len(), textures);
            assert_eq!(
                reported(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
                warnings
            );
        }
    }

    #[test]
    fn partial_local_appearance_reports_a_second_theme_on_the_same_target() {
        let gml = building_with_local_material();
        let other =
            inside(&gml, "<core:appearance>", "</core:appearance>").replace("rgbTexture", "winter");
        let gml = gml.replace(
            "</core:appearance>",
            &format!("</core:appearance><core:appearance>{other}</core:appearance>"),
        );
        let (xml, diagnostics) = write3(read_textured_3_0(&gml), json!({}));
        assert_eq!(xml.matches("<app:X3DMaterial>").count(), 1);
        assert_eq!(inside(&xml, "<app:theme>", "</app:theme>"), "rgbTexture");
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
            1
        );
    }

    #[test]
    fn a_3_0_point_cloud_still_warns_alongside_a_written_appearance() {
        let gml = building_with_local_material().replace(
            "</bldg:Building>",
            r#"<core:pointCloud><pcl:PointCloud gml:id="pc1"><pcl:mimeType>application/vnd.las</pcl:mimeType><pcl:pointFile>./b1_pointcloud/b1.las</pcl:pointFile></pcl:PointCloud></core:pointCloud></bldg:Building>"#,
        );
        let (xml, diagnostics) = write3(read_textured_3_0(&gml), json!({}));
        assert!(!xml.contains("<core:pointCloud>"));
        assert!(xml.contains("<app:X3DMaterial>"));
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV3NotYetWritten), 1);
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
            0
        );
    }

    #[test]
    fn a_3_0_core_appearance_on_an_object_is_written_in_the_footer() {
        let gml = building_with_local_material();
        let features = read_as(CityGmlVersion::V3, &[("nested.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 1);

        let (xml, diagnostics) = write3(features, json!({}));

        let polygon = written_id(&xml, "<gml:Polygon ");
        let member = inside(&xml, "<core:appearanceMember>", "</core:appearanceMember>");
        assert!(
            member.contains("<app:X3DMaterial><app:ambientIntensity>"),
            "{xml}"
        );
        assert!(
            member.contains(&format!(
                "<app:target>#{polygon}</app:target></app:X3DMaterial>"
            )),
            "{xml}"
        );
        let body = inside(&xml, r#"<bldg:Building gml:id="b1""#, "</bldg:Building>");
        assert!(!body.contains("appearance"), "{xml}");
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlAppearanceNotWritten),
            0
        );
        assert!(body.contains("<core:lod2MultiSurface>"), "{xml}");
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV3NotYetWritten), 0);
    }

    #[test]
    fn a_point_cloud_under_3_0_is_not_written_and_warns() {
        let features = building_with_point_file();
        assert_eq!(features.len(), 1);
        let building = features[0].id.to_string();

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(
            !xml.contains("pointCloud") && !xml.contains("pcl:"),
            "{xml}"
        );
        assert!(xml.contains("<core:lod1Solid>"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlV3NotYetWritten),
            [building]
        );
    }

    /// `property` in the 3.0 core namespace, holding one triangle at height `z`.
    fn surface_3_0(property: &str, z: u32) -> String {
        format!(
            "<core:{property}><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing>\
             <gml:posList>35.0 135.0 {z} 35.0 135.001 {z} 35.001 135.0 {z} 35.0 135.0 {z}</gml:posList>\
             </gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:{property}>"
        )
    }

    /// A 3.0 document holding group `g1`, with `members` and a parent link to
    /// `b1`, then the city object members `rest`.
    fn group_3_0(members: &str, rest: &str) -> String {
        citygml3(&format!(
            r##"<core:cityObjectMember><grp:CityObjectGroup gml:id="g1"><gml:name>floor</gml:name>
{members}
<grp:parent xlink:href="#b1"/>
</grp:CityObjectGroup></core:cityObjectMember>
{rest}"##
        ))
        .replace(
            "xmlns:gml=",
            r#"xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:grp="http://www.opengis.net/citygml/cityobjectgroup/3.0" xmlns:gml="#,
        )
    }

    /// A 3.0 building `id` with LOD 2 geometry at height `z`, holding `content`.
    fn building_member_3_0(id: &str, z: u32, content: &str) -> String {
        format!(
            r#"<core:cityObjectMember><bldg:Building gml:id="{id}">{own}
{content}
</bldg:Building></core:cityObjectMember>"#,
            own = surface_3_0("lod2MultiSurface", z),
        )
    }

    /// A 3.0 room `id` with a function and LOD 3 geometry.
    fn room_3_0(id: &str) -> String {
        format!(
            r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="{id}">{room}<bldg:function>office</bldg:function></bldg:BuildingRoom></bldg:buildingRoom>"#,
            room = surface_3_0("lod3MultiSurface", 1),
        )
    }

    #[test]
    fn a_group_under_3_0_is_written_with_its_roles() {
        let gml = group_3_0(
            r##"<grp:groupMember><grp:Role><grp:groupMember xlink:href="#r1"/></grp:Role></grp:groupMember>
<grp:groupMember><grp:Role><grp:role>office</grp:role><grp:groupMember xlink:href="#r1"/></grp:Role></grp:groupMember>"##,
            &building_member_3_0("b1", 0, &room_3_0("r1")),
        );
        let features = read_as(CityGmlVersion::V3, &[("group.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(
            xml.contains(r#"<grp:CityObjectGroup gml:id="g1">"#),
            "{xml}"
        );
        assert!(
            xml.contains(
                r##"<grp:groupMember><grp:Role><grp:groupMember xlink:href="#r1"/></grp:Role></grp:groupMember>"##
            ),
            "{xml}"
        );
        assert!(
            xml.contains(
                r##"<grp:groupMember><grp:Role><grp:role>office</grp:role><grp:groupMember xlink:href="#r1"/></grp:Role></grp:groupMember>"##
            ),
            "{xml}"
        );
        assert!(xml.contains(r##"<grp:parent xlink:href="#b1"/>"##), "{xml}");
        assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        assert_eq!(
            xml.matches(r#"xmlns:grp="http://www.opengis.net/citygml/cityobjectgroup/3.0""#)
                .count(),
            1,
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_3_0_group_member_holding_a_unit_is_one_link() {
        // The unit's copy under the group carries a copy of its room.
        let unit = format!(
            r#"<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1">{room}</bldg:BuildingUnit></bldg:buildingSubdivision>"#,
            room = room_3_0("r2"),
        );
        let gml = group_3_0(
            r##"<grp:groupMember><grp:Role><grp:groupMember xlink:href="#u1"/></grp:Role></grp:groupMember>"##,
            &building_member_3_0("b1", 0, &unit),
        );
        let features = read_as(CityGmlVersion::V3, &[("group.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);

        let (xml, diagnostics) = write3(features, json!({}));

        let group = inside(
            &xml,
            r#"<grp:CityObjectGroup gml:id="g1">"#,
            "</grp:CityObjectGroup>",
        );
        assert_eq!(
            group
                .matches(r##"<grp:Role><grp:groupMember xlink:href="#u1"/></grp:Role>"##)
                .count(),
            1,
            "{xml}"
        );
        assert!(!group.contains("bldg:BuildingRoom"), "{xml}");
        assert_eq!(xml.matches(r#"gml:id="u1""#).count(), 1, "{xml}");
        assert_eq!(xml.matches(r#"gml:id="r2""#).count(), 1, "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_textured_member_of_a_3_0_group_is_textured_once() {
        let gml = group_3_0(
            r##"<grp:groupMember><grp:Role><grp:groupMember xlink:href="#b1"/></grp:Role></grp:groupMember>"##,
            TEXTURED_3_0_MEMBERS,
        );
        let features = read_textured_3_0(&gml);
        assert_eq!(features.len(), 2);

        let (xml, diagnostics, staged) =
            write_staging(CityGmlWriterFactory::V3, features, json!({}));

        let polygon = written_id(&xml, "<gml:Polygon ");
        assert_eq!(xml.matches("<gml:Polygon ").count(), 1, "{xml}");
        assert_eq!(xml.matches("<app:TextureAssociation>").count(), 1, "{xml}");
        assert!(
            xml.contains(&format!(
                "<app:TextureAssociation><app:target>#{polygon}</app:target>"
            )),
            "{xml}"
        );
        assert_eq!(xml.matches("<core:appearanceMember>").count(), 1, "{xml}");
        let group = inside(
            &xml,
            r#"<grp:CityObjectGroup gml:id="g1">"#,
            "</grp:CityObjectGroup>",
        );
        assert!(!group.contains("appearance"), "{xml}");
        assert_eq!(staged, ["out_appearance/wall.png"]);
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV3NotYetWritten), 0);
    }

    #[test]
    fn an_image_outside_the_documents_directory_is_never_staged() {
        let elsewhere = tempdir().unwrap();
        let secret = elsewhere.path().join("secret.txt");
        std::fs::write(&secret, "secret").unwrap();
        let absolute = Url::from_file_path(&secret).unwrap().to_string();
        // More `..` than any directory is deep.
        let relative = format!("{}{}", "../".repeat(64), secret.display());
        for image in [absolute, relative.replace("//", "/")] {
            let with_image = |gml: &str| {
                let from = gml.find("<app:imageURI>").unwrap() + "<app:imageURI>".len();
                let to = gml.find("</app:imageURI>").unwrap();
                format!("{}{image}{}", &gml[..from], &gml[to..])
            };
            let v3 = read_textured_3_0(&with_image(&textured_3_0_building()));
            let v2 = read_textured_2_0(with_image);
            for (factory, features) in [
                (CityGmlWriterFactory::V3, v3),
                (CityGmlWriterFactory::V2, v2),
            ] {
                assert!(!features.is_empty());
                let (xml, _, staged) = write_staging(factory, features, json!({}));
                assert_eq!(staged, [""; 0], "{factory:?} {image}");
                assert!(!xml.contains("secret"), "{factory:?} {xml}");
            }
        }
    }

    #[test]
    fn one_image_two_3_0_features_is_staged_once() {
        let wall = |n: u32, z: u32| {
            format!(
                r#"<core:cityObjectMember><bldg:Building gml:id="b{n}"><core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon gml:id="wall-poly-{n}"><gml:exterior><gml:LinearRing gml:id="wall-ring-{n}"><gml:posList>35.0 135.0 {z} 35.0 135.001 {z} 35.001 135.001 {z} 35.001 135.0 {z} 35.0 135.0 {z}</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface></bldg:Building></core:cityObjectMember>"#
            )
        };
        let association = |n: u32| {
            format!(
                r##"<app:textureParameterization><app:TextureAssociation><app:target>#wall-poly-{n}</app:target><app:textureParameterization><app:TexCoordList><app:textureCoordinates>0 0 1 0 1 1 0 1 0 0</app:textureCoordinates><app:ring>#wall-ring-{n}</app:ring></app:TexCoordList></app:textureParameterization></app:TextureAssociation></app:textureParameterization>"##
            )
        };
        let gml = citygml3(&format!(
            "{}\n{}\n<core:appearanceMember><app:Appearance><app:theme>rgbTexture</app:theme><app:surfaceData><app:ParameterizedTexture><app:imageURI>wall.png</app:imageURI>{}{}</app:ParameterizedTexture></app:surfaceData></app:Appearance></core:appearanceMember>",
            wall(1, 0),
            wall(2, 2),
            association(1),
            association(2),
        ));
        let features = read_textured_3_0(&gml);
        assert_eq!(features.len(), 2);

        let (xml, diagnostics, staged) =
            write_staging(CityGmlWriterFactory::V3, features, json!({}));

        assert_eq!(staged, ["out_appearance/wall.png"]);
        let uris: Vec<&str> = xml
            .split("<app:imageURI>")
            .skip(1)
            .map(|rest| &rest[..rest.find("</app:imageURI>").unwrap()])
            .collect();
        assert_eq!(uris, ["out_appearance/wall.png"; 2], "{xml}");
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV3NotYetWritten), 0);
    }

    fn assert_city_object_relation(tags: &[&str]) {
        let relation = r##"<core:relatedTo><core:CityObjectRelation><core:relationType>adjacent</core:relationType><core:relatedTo xlink:href="#b2"/></core:CityObjectRelation></core:relatedTo>"##;
        let gml = citygml3(&format!(
            "{}\n{}",
            building_member_3_0("b1", 0, "").replace(
                r#"<bldg:Building gml:id="b1">"#,
                &format!(r#"<bldg:Building gml:id="b1">{relation}"#),
            ),
            building_member_3_0("b2", 2, ""),
        ))
        .replace(
            "xmlns:gml=",
            r#"xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:gml="#,
        );
        let features = read_as(
            CityGmlVersion::V3,
            &[("related.gml", &gml)],
            tags,
            true,
            None,
        );
        assert_eq!(features.len(), if tags.is_empty() { 2 } else { 3 });

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(xml.contains(relation), "{xml}");
        assert_eq!(xml.matches(r#"gml:id="b2""#).count(), 1, "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_3_0_city_object_relation_is_written_as_a_link() {
        assert_city_object_relation(&[]);
    }

    #[test]
    fn a_relation_to_an_extracted_building_keeps_its_target() {
        assert_city_object_relation(&["bldg:Building"]);
    }

    #[test]
    fn a_3_0_group_member_filtered_out_dangles_and_warns() {
        let gml = group_3_0(
            r##"<grp:groupMember><grp:Role><grp:groupMember xlink:href="#r1"/></grp:Role></grp:groupMember>"##,
            &format!(
                "{}\n{}",
                building_member_3_0("b1", 0, ""),
                building_member_3_0("b2", 2, &room_3_0("r1")),
            ),
        );
        let mut features = read_as(CityGmlVersion::V3, &[("group.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 3);
        // As if a filter had removed building b2, and the room with it.
        features.retain(|feature| gml_id_of(feature).as_deref() != Some("b2"));
        assert_eq!(features.len(), 2);
        let group = features
            .iter()
            .find(|feature| gml_id_of(feature).as_deref() == Some("g1"))
            .unwrap()
            .id
            .to_string();

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(
            inside(
                &xml,
                r#"<grp:CityObjectGroup gml:id="g1">"#,
                "</grp:CityObjectGroup>"
            )
            .contains(
                r##"<grp:groupMember><grp:Role><grp:groupMember xlink:href="#r1"/></grp:Role></grp:groupMember>"##
            ),
            "{xml}"
        );
        assert!(!xml.contains(r#"gml:id="r1""#), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlLinkTargetNotWritten),
            [group]
        );
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV2ContentInV3), 0);
    }

    /// `members` in a 3.0 document that declares `xlink`.
    fn linked_3_0(members: &str) -> String {
        citygml3(members).replace(
            "xmlns:gml=",
            r#"xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:gml="#,
        )
    }

    fn unit_with_rooms(rooms: &[&str]) -> String {
        let links = rooms
            .iter()
            .map(|room| format!(r##"<bldg:buildingRoom xlink:href="#{room}"/>"##))
            .collect::<String>();
        format!(
            r#"<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name>{links}</bldg:BuildingUnit></bldg:buildingSubdivision>"#
        )
    }

    fn part_with_room() -> String {
        format!(
            r#"<bldg:buildingPart><bldg:BuildingPart gml:id="p1">{}</bldg:BuildingPart></bldg:buildingPart>"#,
            room_3_0("r1")
        )
    }

    fn assert_room_in_part(members: &str) {
        let gml = linked_3_0(members);
        let features = read_as(
            CityGmlVersion::V3,
            &[("part.gml", &gml)],
            &["bldg:Building", "bldg:BuildingPart", "bldg:BuildingRoom"],
            true,
            None,
        );
        let (xml, diagnostics) = write3(features, json!({}));
        let part = inside(
            &xml,
            r#"<bldg:BuildingPart gml:id="p1">"#,
            "</bldg:BuildingPart>",
        );
        assert!(part.contains(r#"<bldg:BuildingRoom gml:id="r1">"#), "{xml}");
        assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        assert_eq!(
            xml.matches(r##"<bldg:buildingRoom xlink:href="#r1"/>"##)
                .count(),
            1,
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_room_stays_in_an_extracted_part_when_another_building_references_it() {
        let holding = building_member_3_0("b1", 0, &part_with_room());
        let referencing = building_member_3_0("b2", 4, &unit_with_rooms(&["r1"]));
        assert_room_in_part(&format!("{holding}{referencing}"));
        assert_room_in_part(&format!("{referencing}{holding}"));
    }

    #[test]
    fn a_room_stays_in_an_extracted_part_when_its_building_references_it() {
        let contents = format!("{}{}", unit_with_rooms(&["r1"]), part_with_room());
        assert_room_in_part(&building_member_3_0("b1", 0, &contents));
    }

    const STOREY_WITH_UNIT_LINK: &str = r##"<bldg:buildingSubdivision><bldg:Storey gml:id="s1"><gml:name>1F</gml:name><bldg:buildingUnit xlink:href="#u1"/></bldg:Storey></bldg:buildingSubdivision>"##;

    fn assert_one_linked_unit(members: &str, tags: &[&str], rooms: &[&str]) {
        let gml = linked_3_0(members);
        let features = read_as(CityGmlVersion::V3, &[("unit.gml", &gml)], tags, true, None);
        let (xml, diagnostics) = write3(features, json!({}));
        assert_eq!(xml.matches("<bldg:BuildingUnit ").count(), 1, "{xml}");
        assert!(xml.contains(STOREY_WITH_UNIT_LINK), "{xml}");
        let unit = inside(
            &xml,
            r#"<bldg:BuildingUnit gml:id="u1">"#,
            "</bldg:BuildingUnit>",
        );
        assert_eq!(
            unit.matches("<bldg:buildingRoom").count(),
            rooms.len(),
            "{xml}"
        );
        for room in rooms {
            let link = format!(r##"<bldg:buildingRoom xlink:href="#{room}"/>"##);
            assert_eq!(unit.matches(&link).count(), 1, "{xml}");
            assert_eq!(
                xml.matches(&format!(r#"gml:id="{room}""#)).count(),
                1,
                "{xml}"
            );
        }
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn another_buildings_storey_links_to_the_unit_after_its_rooms_become_links() {
        for rooms in [&["r1"][..], &["r1", "r2"][..]] {
            let held = rooms.iter().map(|id| room_3_0(id)).collect::<String>();
            let b1 = building_member_3_0("b1", 0, &format!("{held}{}", unit_with_rooms(rooms)));
            let b2 = building_member_3_0("b2", 2, STOREY_WITH_UNIT_LINK);
            assert_one_linked_unit(&format!("{b1}{b2}"), &[], rooms);
            assert_one_linked_unit(&format!("{b2}{b1}"), &[], rooms);
        }
    }

    #[test]
    fn an_extracted_storey_links_to_a_unit_with_a_room_reference() {
        let contents = format!(
            "{}{}{STOREY_WITH_UNIT_LINK}",
            room_3_0("r1"),
            unit_with_rooms(&["r1"])
        );
        assert_one_linked_unit(
            &building_member_3_0("b1", 0, &contents),
            &["bldg:Building", "bldg:Storey"],
            &["r1"],
        );
    }

    #[test]
    fn duplicate_room_links_in_one_unit_are_reported_and_written_once() {
        let content = format!("{}{}", room_3_0("r1"), unit_with_rooms(&["r1", "r1"]));
        let gml = linked_3_0(&building_member_3_0("b1", 0, &content));
        let features = read_as(CityGmlVersion::V3, &[("repeat.gml", &gml)], &[], true, None);
        let (xml, diagnostics) = write3(features, json!({}));
        assert_eq!(
            xml.matches(r##"<bldg:buildingRoom xlink:href="#r1"/>"##)
                .count(),
            1,
            "{xml}"
        );
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            1
        );
    }

    /// Writes `features` with an output path for `placed` only, and expects
    /// room `r1` once with nothing linking to it.
    fn assert_writable_room(features: Vec<Feature>, placed: &str) {
        use super::{
            Destination, LodMask, NoEvents, Prefixes, ResolvedKeys, StorageResolver, Uri,
            core_schema, write_citygml_documents,
        };
        use std::str::FromStr;
        use std::sync::Arc;
        let tmp = tempdir().unwrap();
        let sandbox_root = Uri::from_str(&format!("file://{}", tmp.path().display())).unwrap();
        let output = Uri::from_str(&format!("file://{}/out.gml", tmp.path().display())).unwrap();
        let resolver = Arc::new(StorageResolver::new());
        let docs: Vec<_> = features
            .iter()
            .map(|feature| (gml_id_of(feature).as_deref() == Some(placed)).then_some(0))
            .collect();
        let handle = diagnostics();
        write_citygml_documents(
            &[Destination::Storage {
                output: &output,
                sandbox_root: &sandbox_root,
            }],
            &docs,
            &mut NoEvents,
            &features,
            &LodMask::all(),
            &ResolvedKeys::default(),
            None,
            false,
            &resolver,
            Some(&handle),
            core_schema(CityGmlVersion::V3).unwrap(),
            &Prefixes::for_version(CityGmlVersion::V3),
            &[],
        )
        .unwrap();
        let xml = std::fs::read_to_string(tmp.path().join("out.gml")).unwrap();
        assert_eq!(
            xml.matches(r#"<bldg:BuildingRoom gml:id="r1">"#).count(),
            1,
            "{xml}"
        );
        assert!(!xml.contains(r##"xlink:href="#r1""##), "{xml}");
        assert_eq!(
            reported(
                &handle.inner.drain_summaries(),
                ErrorCode::CitygmlLinkTargetNotWritten
            ),
            0
        );
    }

    #[test]
    fn nested_rooms_follow_the_writable_building_even_when_a_unit_has_no_path() {
        for tags in [&[][..], &["bldg:Building", "bldg:BuildingUnit"][..]] {
            for holder_first in [false, true] {
                assert_writable_room(cross_building_unit_3_0(tags, holder_first), "b2");
            }
        }
    }

    #[test]
    fn extracted_rooms_follow_the_writable_building() {
        let tags = &["bldg:Building", "bldg:BuildingUnit", "bldg:BuildingRoom"];
        for holder_first in [false, true] {
            assert_writable_room(cross_building_unit_3_0(tags, holder_first), "b2");
        }
    }

    const ROOMS_AND_UNITS: &[&str] = &["bldg:Building", "bldg:BuildingRoom", "bldg:BuildingUnit"];

    /// A top-level room `r1`, with `geometry`, and building `b1` whose unit
    /// `u1` references it, in the order `room_first` gives.
    fn standalone_room_3_0(tags: &[&str], geometry: &str, room_first: bool) -> Vec<Feature> {
        let room = format!(
            r#"<core:cityObjectMember><bldg:BuildingRoom gml:id="r1">{geometry}<bldg:function>office</bldg:function></bldg:BuildingRoom></core:cityObjectMember>"#
        );
        let building = building_member_3_0("b1", 0, &unit_with_rooms(&["r1"]));
        let gml = linked_3_0(&if room_first {
            format!("{room}{building}")
        } else {
            format!("{building}{room}")
        });
        read_as(CityGmlVersion::V3, &[("room.gml", &gml)], tags, true, None)
    }

    #[test]
    fn a_building_keeps_its_direct_room_when_the_standalone_target_has_no_geometry() {
        let room = r#"<core:cityObjectMember><bldg:BuildingRoom gml:id="r1"><gml:name>Office</gml:name></bldg:BuildingRoom></core:cityObjectMember>"#;
        let building = building_member_3_0("b2", 2, r##"<bldg:buildingRoom xlink:href="#r1"/>"##);
        for members in [format!("{room}{building}"), format!("{building}{room}")] {
            let gml = linked_3_0(&members);
            let features = read_as(CityGmlVersion::V3, &[("room.gml", &gml)], &[], true, None);
            let (xml, diagnostics) = write3(features, json!({}));
            let owner = inside(&xml, r#"<bldg:Building gml:id="b2">"#, "</bldg:Building>");
            assert!(owner.contains(r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1"><gml:name>Office</gml:name>"#), "{xml}");
            assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
            assert!(!xml.contains(r##"xlink:href="#r1""##), "{xml}");
            assert_eq!(
                reported(&diagnostics, ErrorCode::CitygmlLinkTargetNotWritten),
                0
            );
        }
    }

    #[test]
    fn a_building_keeps_its_direct_room_when_the_standalone_target_has_no_path() {
        let geometry = surface_3_0("lod3MultiSurface", 1);
        let room = format!(
            r#"<core:cityObjectMember><bldg:BuildingRoom gml:id="r1">{geometry}</bldg:BuildingRoom></core:cityObjectMember>"#
        );
        let building = building_member_3_0("b2", 2, r##"<bldg:buildingRoom xlink:href="#r1"/>"##);
        for members in [format!("{room}{building}"), format!("{building}{room}")] {
            let gml = linked_3_0(&members);
            let features = read_as(CityGmlVersion::V3, &[("room.gml", &gml)], &[], true, None);
            assert_writable_room(features, "b2");
        }
    }

    #[test]
    fn a_standalone_room_without_geometry_leaves_the_units_copy_written() {
        for tags in [&[][..], ROOMS_AND_UNITS] {
            for room_first in [false, true] {
                let (xml, diagnostics) =
                    write3(standalone_room_3_0(tags, "", room_first), json!({}));
                assert_eq!(
                    xml.matches(r#"<bldg:BuildingRoom gml:id="r1">"#).count(),
                    1,
                    "{tags:?} {room_first}: {xml}"
                );
                assert!(!xml.contains("xlink:href"), "{tags:?} {room_first}: {xml}");
                assert_eq!(
                    reported(&diagnostics, ErrorCode::CitygmlLinkTargetNotWritten),
                    0,
                    "{tags:?} {room_first}"
                );
            }
        }
    }

    #[test]
    fn a_standalone_room_without_an_output_path_leaves_the_units_copy_written() {
        let geometry = surface_3_0("lod3MultiSurface", 1);
        for tags in [&[][..], ROOMS_AND_UNITS] {
            for room_first in [false, true] {
                assert_writable_room(standalone_room_3_0(tags, &geometry, room_first), "b1");
            }
        }
    }

    #[test]
    fn a_standalone_room_that_can_be_written_is_linked_from_the_unit() {
        let geometry = surface_3_0("lod3MultiSurface", 1);
        for tags in [&[][..], ROOMS_AND_UNITS] {
            for room_first in [false, true] {
                let (xml, diagnostics) =
                    write3(standalone_room_3_0(tags, &geometry, room_first), json!({}));
                assert!(
                    xml.contains(r#"<core:cityObjectMember><bldg:BuildingRoom gml:id="r1">"#),
                    "{tags:?} {room_first}: {xml}"
                );
                assert!(xml.contains(&unit_with_rooms(&["r1"])), "{xml}");
                assert!(diagnostics.is_empty(), "{diagnostics:?}");
            }
        }
    }

    #[test]
    fn a_storeys_reference_to_another_room_does_not_move_its_buildings_room() {
        // The storey is not extracted, so `b1` is named the parent of `r2` too.
        let storey = r##"<bldg:buildingSubdivision><bldg:Storey gml:id="s1"><gml:name>1F</gml:name><bldg:buildingRoom xlink:href="#r2"/></bldg:Storey></bldg:buildingSubdivision>"##;
        let b1 = building_member_3_0("b1", 0, &format!("{}{storey}", room_3_0("r1")));
        let b2 = building_member_3_0("b2", 2, &unit_with_rooms(&["r1"]));
        let b3 = building_member_3_0("b3", 4, &room_3_0("r2"));
        for members in [[&b1, &b2, &b3], [&b3, &b2, &b1], [&b2, &b3, &b1]] {
            let gml = linked_3_0(&members.map(String::as_str).concat());
            let features = read_as(
                CityGmlVersion::V3,
                &[("storey.gml", &gml)],
                ROOMS_AND_UNITS,
                true,
                None,
            );
            let (xml, diagnostics) = write3(features, json!({}));
            assert_eq!(xml.matches("<bldg:BuildingRoom ").count(), 2, "{xml}");
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
            for (building, room) in [("b1", "r1"), ("b3", "r2")] {
                assert!(
                    inside(
                        &xml,
                        &format!(r#"<bldg:Building gml:id="{building}">"#),
                        "</bldg:Building>"
                    )
                    .contains(&format!(
                        r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="{room}">"#
                    )),
                    "{room}: {xml}"
                );
            }
            assert!(xml.contains(&unit_with_rooms(&["r1"])), "{xml}");
        }
    }

    #[test]
    fn a_room_a_unit_holds_does_not_move_its_buildings_room() {
        // `b1` holds `r1` and its unit holds `r2`, so `b1` is named the parent
        // of both, and `b1` relates to `r3`, which arrives ahead of them.
        let relation = r##"<core:relatedTo><core:CityObjectRelation><core:relationType>adjacent</core:relationType><core:relatedTo xlink:href="#r3"/></core:CityObjectRelation></core:relatedTo>"##;
        let storey = format!(
            r#"<bldg:buildingSubdivision><bldg:Storey gml:id="s1"><gml:name>1F</gml:name>{}</bldg:Storey></bldg:buildingSubdivision>"#,
            room_3_0("r2")
        );
        let b1 = building_member_3_0("b1", 0, &format!("{}{storey}", room_3_0("r1"))).replace(
            r#"<bldg:Building gml:id="b1">"#,
            &format!(r#"<bldg:Building gml:id="b1">{relation}"#),
        );
        let b2 = building_member_3_0("b2", 2, &unit_with_rooms(&["r1"]));
        let b3 = building_member_3_0("b3", 4, &room_3_0("r3"));
        for members in [[&b1, &b2, &b3], [&b3, &b2, &b1]] {
            let gml = linked_3_0(&members.map(String::as_str).concat());
            let features = read_as(
                CityGmlVersion::V3,
                &[("holds.gml", &gml)],
                ROOMS_AND_UNITS,
                true,
                None,
            );
            let (xml, diagnostics) = write3(features, json!({}));
            for (building, room) in [("b1", "r1"), ("b3", "r3")] {
                assert!(
                    inside(
                        &xml,
                        &format!(r#"<bldg:Building gml:id="{building}">"#),
                        "</bldg:Building>"
                    )
                    .contains(&format!(
                        r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="{room}">"#
                    )),
                    "{room}: {xml}"
                );
            }
            assert!(xml.contains(&unit_with_rooms(&["r1"])), "{xml}");
            assert_eq!(xml.matches("#r3").count(), 1, "{xml}");
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
        }
    }

    #[test]
    fn furniture_in_a_room_does_not_move_its_buildings_furniture() {
        // 3.0 puts rooms ahead of the building's own furniture, so the room's
        // `f2` arrives before the building's `f1`.
        let furniture = |id: &str| {
            format!(
                r#"<bldg:buildingFurniture><bldg:BuildingFurniture gml:id="{id}">{}</bldg:BuildingFurniture></bldg:buildingFurniture>"#,
                surface_3_0("lod3MultiSurface", 1)
            )
        };
        let room = format!(
            r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1">{}</bldg:BuildingRoom></bldg:buildingRoom>"#,
            furniture("f2")
        );
        let b1 = building_member_3_0("b1", 0, &format!("{room}{}", furniture("f1")));
        let unit = r##"<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:buildingFurniture xlink:href="#f1"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##;
        let b2 = building_member_3_0("b2", 2, unit);
        for members in [[&b1, &b2], [&b2, &b1]] {
            let gml = linked_3_0(&members.map(String::as_str).concat());
            let features = read_as(
                CityGmlVersion::V3,
                &[("furniture.gml", &gml)],
                &[
                    "bldg:Building",
                    "bldg:BuildingFurniture",
                    "bldg:BuildingUnit",
                ],
                true,
                None,
            );
            let (xml, _) = write3(features, json!({}));
            assert!(
                inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                    .contains(r#"<bldg:BuildingFurniture gml:id="f1">"#),
                "{xml}"
            );
            assert!(xml.contains(unit), "{xml}");
        }
    }

    /// `core:relatedTo` to `target`, as the 3 Writer writes it.
    fn relation_3_0(target: &str) -> String {
        format!(
            r##"<core:relatedTo><core:CityObjectRelation><core:relationType>adjacent</core:relationType><core:relatedTo xlink:href="#{target}"/></core:CityObjectRelation></core:relatedTo>"##
        )
    }

    /// Reads `members` with buildings and rooms, but not units, extracted.
    fn write_without_units(members: &str) -> (String, Vec<Diagnostic>) {
        let features = read_as(
            CityGmlVersion::V3,
            &[("nested.gml", &linked_3_0(members))],
            &["bldg:Building", "bldg:BuildingRoom"],
            true,
            None,
        );
        write3(features, json!({}))
    }

    #[test]
    fn a_repeated_room_is_kept_where_its_parent_can_hold_it() {
        // A wall surface cannot hold a room, so the unit's deeper copy is kept.
        let wall = |content: &str| {
            format!(
                r#"<core:boundary><con:WallSurface gml:id="w1"><gml:name>wall</gml:name>{content}</con:WallSurface></core:boundary>"#
            )
        };
        let part = |content: &str| {
            format!(
                r#"<bldg:buildingPart><bldg:BuildingPart gml:id="p1"><bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name>{content}</bldg:BuildingUnit></bldg:buildingSubdivision></bldg:BuildingPart></bldg:buildingPart>"#
            )
        };
        let room = room_3_0("r1");
        let link = r##"<bldg:buildingRoom xlink:href="#r1"/>"##;
        for content in [
            format!("{}{}", wall(&room), part(link)),
            format!("{}{}", wall(link), part(&room)),
        ] {
            let gml = linked_3_0(&building_member_3_0("b1", 0, &content)).replace(
                "xmlns:gml=",
                r#"xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:gml="#,
            );
            let features = read_as(CityGmlVersion::V3, &[("wall.gml", &gml)], &[], true, None);
            let (xml, _) = write3(features, json!({}));
            assert!(
                inside(
                    &xml,
                    r#"<bldg:BuildingUnit gml:id="u1">"#,
                    "</bldg:BuildingUnit>"
                )
                .contains(r#"<bldg:BuildingRoom gml:id="r1">"#),
                "{xml}"
            );
            assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        }
    }

    #[test]
    fn a_repeated_unit_and_its_room_are_each_written_once_wherever_they_are_linked() {
        // Slots 0 to 3 are a wall surface, which holds neither, the building,
        // a part and a storey in the part. Bit 0 of a slot's links is the
        // unit's, bit 1 the room's; at most two links at once.
        let unit_link = r##"<bldg:buildingRoom xlink:href="#u1"/>"##;
        let room_link = r##"<bldg:buildingRoom xlink:href="#r1"/>"##;
        let mut failures = Vec::new();
        for (unit_at, room_at, links) in (0..4)
            .flat_map(|unit| (0..5).map(move |room| (unit, room)))
            .flat_map(|(unit, room)| (0..256usize).map(move |links| (unit, room, links)))
            .filter(|(_, _, links)| links.count_ones() <= 2)
        {
            // A slot that holds an object does not link it too.
            let linked = |slot: usize, bit: usize| links >> (2 * slot + bit) & 1 == 1;
            if linked(unit_at, 0) || (room_at < 4 && linked(room_at, 1)) {
                continue;
            }
            let room = room_3_0("r1");
            let slot = |slot: usize| {
                let mut content = String::new();
                if unit_at == slot {
                    let inner = if room_at == 4 {
                        room.as_str()
                    } else {
                        room_link
                    };
                    let property = if slot == 3 {
                        "buildingUnit"
                    } else {
                        "buildingSubdivision"
                    };
                    content += &format!(
                        r#"<bldg:{property}><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name>{inner}</bldg:BuildingUnit></bldg:{property}>"#
                    );
                }
                if room_at == slot {
                    content += &room;
                }
                if linked(slot, 0) {
                    content += unit_link;
                }
                if linked(slot, 1) {
                    content += room_link;
                }
                content
            };
            let wall = format!(
                r#"<core:boundary><con:WallSurface gml:id="w1"><gml:name>wall</gml:name>{}</con:WallSurface></core:boundary>"#,
                slot(0)
            );
            let part = format!(
                r#"<bldg:buildingPart><bldg:BuildingPart gml:id="p1">{}<bldg:buildingSubdivision><bldg:Storey gml:id="st1"><gml:name>storey</gml:name>{}</bldg:Storey></bldg:buildingSubdivision></bldg:BuildingPart></bldg:buildingPart>"#,
                slot(2),
                slot(3)
            );
            for content in [
                format!("{wall}{}{part}", slot(1)),
                format!("{part}{}{wall}", slot(1)),
            ] {
                let gml = linked_3_0(&building_member_3_0("b1", 0, &content)).replace(
                    "xmlns:gml=",
                    r#"xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:gml="#,
                );
                let features = read_as(CityGmlVersion::V3, &[("s.gml", &gml)], &[], true, None);
                let (xml, diagnostics) = write3(features, json!({}));
                let counts =
                    ["u1", "r1"].map(|id| xml.matches(&format!(r#"gml:id="{id}""#)).count());
                let dangling = reported(&diagnostics, ErrorCode::CitygmlLinkTargetNotWritten);
                if counts != [1, 1] || dangling != 0 {
                    failures.push((unit_at, room_at, links, counts, dangling));
                }
            }
        }
        assert!(
            failures.is_empty(),
            "{} {:?}",
            failures.len(),
            &failures[..failures.len().min(12)]
        );
    }

    #[test]
    fn a_room_in_a_repeated_unit_is_written_with_the_unit_kept() {
        // The unit under the wall surface is left out, so its room is no
        // candidate, however shallow it is.
        let unit =
            unit_with_rooms(&[]).replace("</gml:name>", &format!("</gml:name>{}", room_3_0("r1")));
        let unit = unit.replace("bldg:buildingSubdivision", "bldg:buildingUnit");
        let part = format!(
            r#"<bldg:buildingPart><bldg:BuildingPart gml:id="p1"><bldg:buildingSubdivision><bldg:Storey gml:id="st1">{unit}</bldg:Storey></bldg:buildingSubdivision></bldg:BuildingPart></bldg:buildingPart>"#
        );
        let link = r##"<bldg:buildingRoom xlink:href="#u1"/>"##;
        let wall = format!(
            r#"<core:boundary><con:WallSurface gml:id="w1"><gml:name>wall</gml:name>{link}</con:WallSurface></core:boundary>"#
        );
        // A building that names the unit in its room property can hold it.
        for content in [
            format!("{wall}{part}"),
            format!("{part}{wall}"),
            format!("{link}{part}"),
            format!("{part}{link}"),
        ] {
            let gml = linked_3_0(&building_member_3_0("b1", 0, &content)).replace(
                "xmlns:gml=",
                r#"xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:gml="#,
            );
            let features = read_as(CityGmlVersion::V3, &[("unit.gml", &gml)], &[], true, None);
            let (xml, diagnostics) = write3(features, json!({}));
            assert!(
                inside(
                    &xml,
                    r#"<bldg:BuildingUnit gml:id="u1">"#,
                    "</bldg:BuildingUnit>"
                )
                .contains(r#"<bldg:BuildingRoom gml:id="r1">"#),
                "{content}\n{xml}"
            );
            assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
            assert_eq!(
                reported(&diagnostics, ErrorCode::CitygmlLinkTargetNotWritten),
                0,
                "{diagnostics:?}"
            );
        }
    }

    #[test]
    fn a_room_an_unextracted_unit_relates_to_is_not_linked_from_its_building() {
        let relation = relation_3_0("r1");
        let unit = unit_with_rooms(&[]).replace("</gml:name>", &format!("</gml:name>{relation}"));
        let b1 = building_member_3_0("b1", 0, &room_3_0("r1"));
        let b2 = building_member_3_0("b2", 2, &unit);
        for members in [[&b1, &b2], [&b2, &b1]] {
            let (xml, diagnostics) = write_without_units(&members.map(String::as_str).concat());
            assert!(xml.contains(&unit), "{xml}");
            assert_eq!(xml.matches("#r1").count(), 1, "{xml}");
            assert!(
                inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                    .contains(r#"<bldg:BuildingRoom gml:id="r1">"#),
                "{xml}"
            );
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
        }
    }

    #[test]
    fn a_unit_relating_to_its_buildings_room_does_not_make_another_units_room_the_buildings() {
        // `b1` holds `r1`, `u2` references `b2`'s `r2`, and `u3` relates to
        // `r1`, so copies of `r1` arrive on both sides of `r2`.
        let unit = |id: &str, content: &str| {
            format!(
                r#"<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="{id}"><gml:name>unit</gml:name>{content}</bldg:BuildingUnit></bldg:buildingSubdivision>"#
            )
        };
        let b1 = building_member_3_0(
            "b1",
            0,
            &format!(
                "{}{}{}",
                room_3_0("r1"),
                unit("u2", r##"<bldg:buildingRoom xlink:href="#r2"/>"##),
                unit("u3", &relation_3_0("r1")),
            ),
        );
        let b2 = building_member_3_0(
            "b2",
            2,
            &format!(
                r#"<bldg:buildingPart><bldg:BuildingPart gml:id="p2">{}</bldg:BuildingPart></bldg:buildingPart>"#,
                room_3_0("r2")
            ),
        );
        for members in [[&b1, &b2], [&b2, &b1]] {
            let features = read_as(
                CityGmlVersion::V3,
                &[(
                    "nested.gml",
                    &linked_3_0(&members.map(String::as_str).concat()),
                )],
                &["bldg:Building", "bldg:BuildingPart", "bldg:BuildingRoom"],
                true,
                None,
            );
            let (xml, _) = write3(features, json!({}));
            assert!(
                inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                    .contains(r#"<bldg:BuildingRoom gml:id="r1">"#),
                "{xml}"
            );
            assert!(
                inside(
                    &xml,
                    r#"<bldg:BuildingPart gml:id="p2">"#,
                    "</bldg:BuildingPart>"
                )
                .contains(r#"<bldg:BuildingRoom gml:id="r2">"#),
                "{xml}"
            );
        }
    }

    #[test]
    fn a_unit_referencing_local_and_remote_rooms_is_written_once_in_any_order() {
        for rooms in [["r1", "r2"], ["r2", "r1"]] {
            let b1 = building_member_3_0(
                "b1",
                0,
                &format!("{}{}", room_3_0("r1"), unit_with_rooms(&rooms)),
            );
            let b2 = building_member_3_0("b2", 2, STOREY_WITH_UNIT_LINK);
            let b3 = building_member_3_0("b3", 4, &room_3_0("r2"));
            for members in [[&b1, &b2, &b3], [&b3, &b2, &b1], [&b2, &b1, &b3]] {
                assert_one_linked_unit(&members.map(String::as_str).concat(), &[], &rooms);
            }
        }
    }

    #[test]
    fn a_shared_unit_keeps_both_room_links_when_each_building_owns_one_room() {
        for rooms in [["r1", "r2"], ["r2", "r1"]] {
            let b1 = building_member_3_0(
                "b1",
                0,
                &format!("{}{}", room_3_0("r1"), unit_with_rooms(&rooms)),
            );
            let b2 = building_member_3_0(
                "b2",
                2,
                &format!("{}{STOREY_WITH_UNIT_LINK}", room_3_0("r2")),
            );
            for members in [format!("{b1}{b2}"), format!("{b2}{b1}")] {
                assert_one_linked_unit(&members, &[], &rooms);
            }
        }
    }

    #[test]
    fn a_unit_keeps_its_relation_and_membership_to_another_buildings_room() {
        let relation = relation_3_0("r1");
        let membership = r##"<bldg:buildingRoom xlink:href="#r1"/>"##;
        let unit =
            unit_with_rooms(&["r1"]).replace("</gml:name>", &format!("</gml:name>{relation}"));
        let b1 = building_member_3_0("b1", 0, &unit);
        let b2 = building_member_3_0("b2", 2, &room_3_0("r1"));
        for members in [format!("{b1}{b2}"), format!("{b2}{b1}")] {
            let gml = linked_3_0(&members);
            let features = read_as(
                CityGmlVersion::V3,
                &[("both.gml", &gml)],
                ROOMS_AND_UNITS,
                true,
                None,
            );
            let (xml, diagnostics) = write3(features, json!({}));
            let unit = inside(
                &xml,
                r#"<bldg:BuildingUnit gml:id="u1">"#,
                "</bldg:BuildingUnit>",
            );
            assert_eq!(unit.matches(&relation).count(), 1, "{xml}");
            assert_eq!(unit.matches(membership).count(), 1, "{xml}");
            let owner = inside(&xml, r#"<bldg:Building gml:id="b2">"#, "</bldg:Building>");
            assert!(
                owner.contains(r#"<bldg:BuildingRoom gml:id="r1">"#),
                "{xml}"
            );
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
        }
    }

    #[test]
    fn an_extracted_room_a_unit_both_holds_and_relates_to_keeps_both_links() {
        let relation = r##"<core:relatedTo><core:CityObjectRelation><core:relationType>adjacent</core:relationType><core:relatedTo xlink:href="#r1"/></core:CityObjectRelation></core:relatedTo>"##;
        let membership = r##"<bldg:buildingRoom xlink:href="#r1"/>"##;
        for (links, memberships) in [(&["r1"][..], 1), (&[][..], 0)] {
            let unit =
                unit_with_rooms(links).replace("</gml:name>", &format!("</gml:name>{relation}"));
            let gml = linked_3_0(&building_member_3_0(
                "b1",
                0,
                &format!("{}{unit}", room_3_0("r1")),
            ));
            for copies in [1, 2] {
                let files = vec![("both.gml", gml.as_str()); copies];
                let features = read_as(CityGmlVersion::V3, &files, ROOMS_AND_UNITS, true, None);
                let (xml, diagnostics) = write3(features, json!({}));
                assert_eq!(
                    xml.matches(relation).count(),
                    1,
                    "{links:?} {copies}: {xml}"
                );
                assert_eq!(
                    xml.matches(membership).count(),
                    memberships,
                    "{links:?} {copies}: {xml}"
                );
                assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
                if copies == 1 {
                    assert!(diagnostics.is_empty(), "{diagnostics:?}");
                }
            }
        }
    }

    /// Building `b1` holding rooms `r1` and `r2`, unit `u1` that references
    /// both rooms, and storey `s1` that references `r1` and `u1`.
    fn spaces_3_0() -> String {
        building_member_3_0(
            "b1",
            0,
            &format!(
                r##"{r1}{r2}
<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/><bldg:buildingRoom xlink:href="#r2"/></bldg:BuildingUnit></bldg:buildingSubdivision>
<bldg:buildingSubdivision><bldg:Storey gml:id="s1"><gml:name>1F</gml:name><bldg:buildingRoom xlink:href="#r1"/><bldg:buildingUnit xlink:href="#u1"/></bldg:Storey></bldg:buildingSubdivision>"##,
                r1 = room_3_0("r1"),
                r2 = room_3_0("r2"),
            ),
        )
    }

    #[test]
    fn a_unit_and_a_storey_reference_rooms_by_link_under_3_0() {
        let gml = linked_3_0(&spaces_3_0());
        let features = read_as(CityGmlVersion::V3, &[("spaces.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 1);

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(
            xml.contains(
                r##"<bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/><bldg:buildingRoom xlink:href="#r2"/></bldg:BuildingUnit>"##
            ),
            "{xml}"
        );
        assert!(
            xml.contains(
                r##"<bldg:Storey gml:id="s1"><gml:name>1F</gml:name><bldg:buildingRoom xlink:href="#r1"/><bldg:buildingUnit xlink:href="#u1"/></bldg:Storey>"##
            ),
            "{xml}"
        );
        assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        assert_eq!(xml.matches(r#"gml:id="r2""#).count(), 1, "{xml}");
        assert_eq!(xml.matches(r#"gml:id="u1""#).count(), 1, "{xml}");
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            0
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_unit_and_a_storey_that_reference_each_other_are_each_written_once() {
        let gml = linked_3_0(&building_member_3_0(
            "b1",
            0,
            r##"<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:storey xlink:href="#s1"/></bldg:BuildingUnit></bldg:buildingSubdivision>
<bldg:buildingSubdivision><bldg:Storey gml:id="s1"><gml:name>1F</gml:name><bldg:buildingUnit xlink:href="#u1"/></bldg:Storey></bldg:buildingSubdivision>"##,
        ));
        let features = read_as(CityGmlVersion::V3, &[("cycle.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 1);

        let (xml, diagnostics) = write3(features, json!({}));

        assert_eq!(xml.matches(r#"gml:id="u1""#).count(), 1, "{xml}");
        assert_eq!(xml.matches(r#"gml:id="s1""#).count(), 1, "{xml}");
        // The reader drops the reference that closes the cycle, so only the
        // unit's link to the storey reaches the writer.
        assert!(
            xml.contains(
                r##"<bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:storey xlink:href="#s1"/></bldg:BuildingUnit>"##
            ),
            "{xml}"
        );
        assert!(
            xml.contains(r#"<bldg:Storey gml:id="s1"><gml:name>1F</gml:name></bldg:Storey>"#),
            "{xml}"
        );
        assert_eq!(xml.matches("xlink:href").count(), 1, "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// Building `b1` with room `r1` and unit `u1` referencing it, read with
    /// `tags` extracted.
    fn extracted_spaces_3_0(tags: &[&str]) -> Vec<Feature> {
        let gml = linked_3_0(&building_member_3_0(
            "b1",
            0,
            &format!(
                r##"{r1}
<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##,
                r1 = room_3_0("r1"),
            ),
        ));
        read_as(
            CityGmlVersion::V3,
            &[("spaces.gml", &gml)],
            tags,
            true,
            None,
        )
    }

    #[test]
    fn an_extracted_room_copy_in_a_unit_becomes_a_link() {
        let features =
            extracted_spaces_3_0(&["bldg:Building", "bldg:BuildingRoom", "bldg:BuildingUnit"]);
        // The room twice: once from the building, once from the unit.
        let rooms = features
            .iter()
            .filter(|feature| gml_id_of(feature).as_deref() == Some("r1"))
            .count();
        assert_eq!(rooms, 2);

        let (xml, diagnostics) = write3(features, json!({}));

        assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        assert!(
            inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                .contains(r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1">"#),
            "{xml}"
        );
        assert!(
            inside(
                &xml,
                r#"<bldg:BuildingUnit gml:id="u1">"#,
                "</bldg:BuildingUnit>"
            )
            .contains(r##"<bldg:buildingRoom xlink:href="#r1"/>"##),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn an_extracted_room_copy_whose_unit_is_not_extracted_is_left_out() {
        let features = extracted_spaces_3_0(&["bldg:Building", "bldg:BuildingRoom"]);
        let rooms: Vec<String> = features
            .iter()
            .filter(|feature| gml_id_of(feature).as_deref() == Some("r1"))
            .map(|feature| feature.id.to_string())
            .collect();
        assert_eq!(rooms.len(), 2);

        let (xml, diagnostics) = write3(features, json!({}));

        // The reader names the building as the copy's parent here, so it cannot be put back in the unit.
        assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        assert!(
            xml.contains(r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1">"#),
            "{xml}"
        );
        assert!(!xml.contains("xlink:href"), "{xml}");
        let duplicates = reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten);
        assert_eq!(duplicates.len(), 1, "{diagnostics:?}");
        assert!(rooms.contains(&duplicates[0]), "{diagnostics:?}");
        assert_eq!(
            codes(&diagnostics),
            HashSet::from([ErrorCode::CitygmlDuplicateObjectNotWritten])
        );
    }

    /// Building `b1` holding unit `u1` that references room `r1`, and storey
    /// `s1` that holds `r1`, in the order `unit_first` gives.
    fn rooms_at_equal_depth_3_0(unit_first: bool) -> String {
        let unit = r##"<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##;
        let storey = format!(
            r#"<bldg:buildingSubdivision><bldg:Storey gml:id="s1"><gml:name>1F</gml:name>{}</bldg:Storey></bldg:buildingSubdivision>"#,
            room_3_0("r1")
        );
        let content = if unit_first {
            format!("{unit}\n{storey}")
        } else {
            format!("{storey}\n{unit}")
        };
        linked_3_0(&building_member_3_0("b1", 0, &content))
    }

    #[test]
    fn copies_at_equal_depth_go_by_arrival_order_under_3_0() {
        for unit_first in [true, false] {
            let gml = rooms_at_equal_depth_3_0(unit_first);
            let features = read_as(CityGmlVersion::V3, &[("depth.gml", &gml)], &[], true, None);

            let (xml, diagnostics) = write3(features, json!({}));

            let (holder, linker) = if unit_first {
                ("BuildingUnit", "Storey")
            } else {
                ("Storey", "BuildingUnit")
            };
            assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
            assert!(
                inside(
                    &xml,
                    &format!("<bldg:{holder} "),
                    &format!("</bldg:{holder}>")
                )
                .contains(r#"<bldg:BuildingRoom gml:id="r1">"#),
                "{unit_first}: {xml}"
            );
            assert!(
                inside(
                    &xml,
                    &format!("<bldg:{linker} "),
                    &format!("</bldg:{linker}>")
                )
                .contains(r##"<bldg:buildingRoom xlink:href="#r1"/>"##),
                "{unit_first}: {xml}"
            );
            assert!(diagnostics.is_empty(), "{diagnostics:?}");
        }
    }

    #[test]
    fn a_shallower_copy_in_a_later_feature_is_kept_under_3_0() {
        // `b2`, first, reaches room `r1` through its unit, deeper than `b1` holds it.
        let gml = linked_3_0(&format!(
            "{}\n{}",
            building_member_3_0(
                "b2",
                4,
                r##"<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u2"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##,
            ),
            building_member_3_0("b1", 0, &room_3_0("r1")),
        ));
        let features = read_as(CityGmlVersion::V3, &[("later.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);

        let (xml, diagnostics) = write3(features, json!({}));

        assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        assert!(
            inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                .contains(r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1">"#),
            "{xml}"
        );
        assert!(
            inside(
                &xml,
                r#"<bldg:BuildingUnit gml:id="u2">"#,
                "</bldg:BuildingUnit>"
            )
            .contains(r##"<bldg:buildingRoom xlink:href="#r1"/>"##),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_whole_copy_whose_parent_cannot_hold_it_is_still_reported() {
        // No written object has the key, or the one that has it is a room,
        // which holds no room.
        for parent in ["nowhere", "r2"] {
            let gml = linked_3_0(&building_member_3_0(
                "b1",
                0,
                &format!("{}{}", room_3_0("r1"), room_3_0("r2")),
            ));
            let mut features = read_as(
                CityGmlVersion::V3,
                &[("rooms.gml", &gml)],
                &["bldg:Building", "bldg:BuildingRoom"],
                true,
                None,
            );
            let room = features
                .iter()
                .find(|feature| gml_id_of(feature).as_deref() == Some("r1"))
                .unwrap()
                .clone();
            let mut copy = room.clone();
            copy.id = uuid::Uuid::new_v4();
            copy.insert(
                reearth_flow_types::CITYGML_PARENT_GML_ID_KEY,
                AttributeValue::String(parent.into()),
            );
            let copy_id = copy.id.to_string();
            features.push(copy);

            let (xml, diagnostics) = write3(features, json!({}));

            assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{parent}: {xml}");
            assert!(!xml.contains(r##"xlink:href="#r1""##), "{parent}: {xml}");
            assert_eq!(
                reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
                [copy_id],
                "{parent}"
            );
        }
    }

    #[test]
    fn a_3_0_document_read_twice_links_no_room_to_itself() {
        let gml = linked_3_0(&building_member_3_0("b1", 0, &room_3_0("r1")));
        let features = read_as(
            CityGmlVersion::V3,
            &[("a.gml", &gml), ("a.gml", &gml)],
            &["bldg:Building", "bldg:BuildingRoom"],
            true,
            None,
        );
        assert_eq!(features.len(), 4);

        let (xml, diagnostics) = write3(features, json!({}));

        assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        assert!(!xml.contains("xlink:href"), "{xml}");
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            2
        );
    }

    #[test]
    fn a_room_copy_in_a_group_and_a_unit_resolves_to_the_one_room() {
        let gml = group_3_0(
            r##"<grp:groupMember><grp:Role><grp:role>office</grp:role><grp:groupMember xlink:href="#r1"/></grp:Role></grp:groupMember>
<grp:groupMember><grp:Role><grp:groupMember xlink:href="#u1"/></grp:Role></grp:groupMember>"##,
            &spaces_3_0(),
        );
        let features = read_as(CityGmlVersion::V3, &[("group.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);

        let (xml, diagnostics) = write3(features, json!({}));

        let group = inside(
            &xml,
            r#"<grp:CityObjectGroup gml:id="g1">"#,
            "</grp:CityObjectGroup>",
        );
        assert!(
            group.contains(
                r##"<grp:groupMember><grp:Role><grp:role>office</grp:role><grp:groupMember xlink:href="#r1"/></grp:Role></grp:groupMember>"##
            ),
            "{xml}"
        );
        assert!(
            group.contains(
                r##"<grp:groupMember><grp:Role><grp:groupMember xlink:href="#u1"/></grp:Role></grp:groupMember>"##
            ),
            "{xml}"
        );
        assert!(
            inside(
                &xml,
                r#"<bldg:BuildingUnit gml:id="u1">"#,
                "</bldg:BuildingUnit>"
            )
            .contains(r##"<bldg:buildingRoom xlink:href="#r1"/>"##),
            "{xml}"
        );
        assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        assert_eq!(xml.matches(r#"gml:id="u1""#).count(), 1, "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_nested_copy_in_another_feature_becomes_a_link_under_3_0() {
        let gml = linked_3_0(&format!(
            "{}\n{}",
            building_member_3_0(
                "b1",
                0,
                &format!(
                    r#"<bldg:buildingPart><bldg:BuildingPart gml:id="p1">{}</bldg:BuildingPart></bldg:buildingPart>"#,
                    surface_3_0("lod2MultiSurface", 2)
                ),
            ),
            building_member_3_0("b2", 4, r##"<bldg:buildingPart xlink:href="#p1"/>"##),
        ));
        let features = read_as(CityGmlVersion::V3, &[("parts.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);

        let (xml, diagnostics) = write3(features, json!({}));

        assert_eq!(xml.matches(r#"gml:id="p1""#).count(), 1, "{xml}");
        assert!(
            inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                .contains(r#"<bldg:buildingPart><bldg:BuildingPart gml:id="p1">"#),
            "{xml}"
        );
        assert!(
            inside(&xml, r#"<bldg:Building gml:id="b2">"#, "</bldg:Building>")
                .contains(r##"<bldg:buildingPart xlink:href="#p1"/>"##),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// Building `b2`, holding unit `u2` that references room `r1`, and
    /// building `b1` holding `r1`, `b2` first unless `holder_first`, read with
    /// `tags` extracted.
    fn cross_building_unit_3_0(tags: &[&str], holder_first: bool) -> Vec<Feature> {
        let referencing = building_member_3_0(
            "b2",
            4,
            r##"<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u2"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##,
        );
        let holding = building_member_3_0("b1", 0, &room_3_0("r1"));
        let gml = linked_3_0(&if holder_first {
            format!("{holding}\n{referencing}")
        } else {
            format!("{referencing}\n{holding}")
        });
        read_as(CityGmlVersion::V3, &[("cross.gml", &gml)], tags, true, None)
    }

    #[test]
    fn a_unit_in_another_building_links_to_the_room_when_units_are_extracted() {
        for (tags, holder_first) in [
            &["bldg:Building", "bldg:BuildingUnit"][..],
            &["bldg:Building", "bldg:BuildingRoom", "bldg:BuildingUnit"][..],
        ]
        .into_iter()
        .flat_map(|tags| [(tags, false), (tags, true)])
        {
            let features = cross_building_unit_3_0(tags, holder_first);

            let (xml, diagnostics) = write3(features, json!({}));

            assert_eq!(
                xml.matches(r#"gml:id="r1""#).count(),
                1,
                "{tags:?} {holder_first}: {xml}"
            );
            assert!(
                inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                    .contains(r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1">"#),
                "{tags:?} {holder_first}: {xml}"
            );
            assert!(
                inside(
                    &xml,
                    r#"<bldg:BuildingUnit gml:id="u2">"#,
                    "</bldg:BuildingUnit>"
                )
                .contains(r##"<bldg:buildingRoom xlink:href="#r1"/>"##),
                "{tags:?} {holder_first}: {xml}"
            );
            assert!(
                diagnostics.is_empty(),
                "{tags:?} {holder_first}: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn a_room_another_building_references_stays_in_its_holder_without_units_extracted() {
        // The unit is not extracted, so the reader names `b2` as the parent of
        // the room copy it inlines there, alike in place and depth to `b1`'s.
        for holder_first in [false, true] {
            let features =
                cross_building_unit_3_0(&["bldg:Building", "bldg:BuildingRoom"], holder_first);
            assert_eq!(features.len(), 4);

            let (xml, diagnostics) = write3(features, json!({}));

            assert_eq!(
                xml.matches(r#"gml:id="r1""#).count(),
                1,
                "{holder_first}: {xml}"
            );
            assert!(
                inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                    .contains(r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1">"#),
                "{holder_first}: {xml}"
            );
            let b2 = inside(&xml, r#"<bldg:Building gml:id="b2">"#, "</bldg:Building>");
            assert_eq!(
                b2.matches(r##"<bldg:buildingRoom xlink:href="#r1"/>"##)
                    .count(),
                1,
                "{holder_first}: {xml}"
            );
            assert!(!b2.contains("<bldg:BuildingRoom"), "{holder_first}: {xml}");
            assert!(diagnostics.is_empty(), "{holder_first}: {diagnostics:?}");
        }
    }

    #[test]
    fn a_room_two_buildings_hold_alike_is_written_once_and_reported() {
        // Each building holds the room directly, so neither is known to be
        // its real holder: the first is kept and the other copy reported.
        for b1_first in [false, true] {
            let referencing =
                building_member_3_0("b2", 4, r##"<bldg:buildingRoom xlink:href="#r1"/>"##);
            let holding = building_member_3_0("b1", 0, &room_3_0("r1"));
            let gml = linked_3_0(&if b1_first {
                format!("{holding}\n{referencing}")
            } else {
                format!("{referencing}\n{holding}")
            });
            let features = read_as(
                CityGmlVersion::V3,
                &[("cross.gml", &gml)],
                &["bldg:Building", "bldg:BuildingRoom"],
                true,
                None,
            );
            assert_eq!(features.len(), 4);

            let (xml, diagnostics) = write3(features, json!({}));

            assert_eq!(
                xml.matches(r#"gml:id="r1""#).count(),
                1,
                "{b1_first}: {xml}"
            );
            assert!(!xml.contains(r##"xlink:href="#r1""##), "{b1_first}: {xml}");
            assert_eq!(
                reported(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
                1,
                "{b1_first}"
            );
        }
    }

    /// Building `b1` holding room `r1` and unit `u1` that references it, and
    /// building `b2` holding unit `u2` that references `r1`, `b2` first unless
    /// `holder_first`.
    fn shared_room_3_0(holder_first: bool) -> String {
        let referencing = building_member_3_0(
            "b2",
            4,
            r##"<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u2"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##,
        );
        let holding = building_member_3_0(
            "b1",
            0,
            &format!(
                r##"{room}
<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##,
                room = room_3_0("r1")
            ),
        );
        linked_3_0(&if holder_first {
            format!("{holding}\n{referencing}")
        } else {
            format!("{referencing}\n{holding}")
        })
    }

    #[test]
    fn a_room_its_own_unit_and_another_building_reference_stays_in_its_holder() {
        // Without units extracted, `b1` is named the parent of two copies of
        // `r1` but holds one directly, and `b2` of one through its unit.
        for holder_first in [false, true] {
            let features = read_as(
                CityGmlVersion::V3,
                &[("cross.gml", &shared_room_3_0(holder_first))],
                &["bldg:Building", "bldg:BuildingRoom"],
                true,
                None,
            );
            assert_eq!(features.len(), 5, "{holder_first}");

            let (xml, diagnostics) = write3(features, json!({}));

            assert_eq!(
                xml.matches(r#"gml:id="r1""#).count(),
                1,
                "{holder_first}: {xml}"
            );
            assert!(
                inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                    .contains(r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1">"#),
                "{holder_first}: {xml}"
            );
            let b2 = inside(&xml, r#"<bldg:Building gml:id="b2">"#, "</bldg:Building>");
            assert_eq!(
                b2.matches(r##"<bldg:buildingRoom xlink:href="#r1"/>"##)
                    .count(),
                1,
                "{holder_first}: {xml}"
            );
            assert!(!b2.contains("<bldg:BuildingRoom"), "{holder_first}: {xml}");
            // Only the copy `u1` inlined is left out, as without `b2`.
            assert_eq!(
                reported(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
                1,
                "{holder_first}: {diagnostics:?}"
            );
            assert_eq!(diagnostics.len(), 1, "{holder_first}: {diagnostics:?}");
        }
    }

    #[test]
    fn a_room_another_building_holding_its_own_references_stays_in_its_holder() {
        // `b2` holds `r2` directly, so it has an emptied room property, but
        // one for two rooms it is named the parent of.
        for holder_first in [false, true] {
            let referencing = building_member_3_0(
                "b2",
                4,
                &format!(
                    r##"{room}
<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u2"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##,
                    room = room_3_0("r2")
                ),
            );
            let holding = building_member_3_0("b1", 0, &room_3_0("r1"));
            let gml = linked_3_0(&if holder_first {
                format!("{holding}\n{referencing}")
            } else {
                format!("{referencing}\n{holding}")
            });
            let features = read_as(
                CityGmlVersion::V3,
                &[("cross.gml", &gml)],
                &["bldg:Building", "bldg:BuildingRoom"],
                true,
                None,
            );
            assert_eq!(features.len(), 5, "{holder_first}");

            let (xml, diagnostics) = write3(features, json!({}));

            assert_eq!(
                xml.matches(r#"gml:id="r1""#).count(),
                1,
                "{holder_first}: {xml}"
            );
            assert!(
                inside(&xml, r#"<bldg:Building gml:id="b1">"#, "</bldg:Building>")
                    .contains(r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1">"#),
                "{holder_first}: {xml}"
            );
            let b2 = inside(&xml, r#"<bldg:Building gml:id="b2">"#, "</bldg:Building>");
            assert!(
                b2.contains(r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r2">"#),
                "{holder_first}: {xml}"
            );
            assert_eq!(
                b2.matches(r##"<bldg:buildingRoom xlink:href="#r1"/>"##)
                    .count(),
                1,
                "{holder_first}: {xml}"
            );
            assert!(diagnostics.is_empty(), "{holder_first}: {diagnostics:?}");
        }
    }

    #[test]
    fn a_copy_link_whose_room_goes_to_another_document_dangles_and_warns() {
        let mut features = cross_building_unit_3_0(&[], false);
        assert_eq!(features.len(), 2);
        for feature in &mut features {
            let document = match gml_id_of(feature).as_deref() {
                Some("b1") => "other",
                _ => "out",
            };
            feature.insert("_document", AttributeValue::String(document.to_string()));
        }
        let b2 = features
            .iter()
            .find(|feature| gml_id_of(feature).as_deref() == Some("b2"))
            .unwrap()
            .id
            .to_string();
        let tmp = tempdir().unwrap();
        let handle = diagnostics();
        let ctx = context(tmp.path(), Some(handle.clone()));
        let with: HashMap<String, Value> = HashMap::from([
            (
                "output".to_string(),
                json!({"type": "flowExpr", "value": r#"attributes["_document"] + ".gml""#}),
            ),
            ("prettyPrint".to_string(), json!(false)),
        ]);

        run_as(CityGmlWriterFactory::V3, &ctx, with, features).unwrap();

        let xml = std::fs::read_to_string(tmp.path().join("out.gml")).unwrap();
        let other = std::fs::read_to_string(tmp.path().join("other.gml")).unwrap();
        assert!(
            other.contains(r#"<bldg:BuildingRoom gml:id="r1">"#),
            "{other}"
        );
        assert!(!xml.contains(r#"gml:id="r1""#), "{xml}");
        assert!(
            inside(
                &xml,
                r#"<bldg:BuildingUnit gml:id="u2">"#,
                "</bldg:BuildingUnit>"
            )
            .contains(r##"<bldg:buildingRoom xlink:href="#r1"/>"##),
            "{xml}"
        );
        let diagnostics = handle.inner.drain_summaries();
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlLinkTargetNotWritten),
            [b2]
        );
    }

    #[test]
    fn a_copy_link_names_the_id_minted_for_its_room() {
        // `1r` is not an NCName, so the room is written under a minted id.
        let gml = linked_3_0(&building_member_3_0(
            "b1",
            0,
            &format!(
                r##"{room}
<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#1r"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##,
                room = room_3_0("1r"),
            ),
        ));
        let features = read_as(CityGmlVersion::V3, &[("minted.gml", &gml)], &[], true, None);

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains(r#""1r""#) && !xml.contains("#1r"), "{xml}");
        let room = xml
            .split(r#"<bldg:BuildingRoom gml:id=""#)
            .nth(1)
            .map(|rest| &rest[..rest.find('"').unwrap()])
            .unwrap_or_else(|| panic!("{xml}"));
        assert!(
            inside(
                &xml,
                r#"<bldg:BuildingUnit gml:id="u1">"#,
                "</bldg:BuildingUnit>"
            )
            .contains(&format!(r##"<bldg:buildingRoom xlink:href="#{room}"/>"##)),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_document_read_twice_with_units_extracted_links_each_room_once() {
        let gml = linked_3_0(&building_member_3_0(
            "b1",
            0,
            &format!(
                r##"{r1}
<bldg:buildingSubdivision><bldg:BuildingUnit gml:id="u1"><gml:name>unit</gml:name><bldg:buildingRoom xlink:href="#r1"/></bldg:BuildingUnit></bldg:buildingSubdivision>"##,
                r1 = room_3_0("r1"),
            ),
        ));
        let features = read_as(
            CityGmlVersion::V3,
            &[("a.gml", &gml), ("a.gml", &gml)],
            &["bldg:Building", "bldg:BuildingRoom", "bldg:BuildingUnit"],
            true,
            None,
        );

        let (xml, diagnostics) = write3(features, json!({}));

        assert_eq!(xml.matches(r#"gml:id="r1""#).count(), 1, "{xml}");
        assert_eq!(xml.matches(r#"gml:id="u1""#).count(), 1, "{xml}");
        assert_eq!(
            inside(
                &xml,
                r#"<bldg:BuildingUnit gml:id="u1">"#,
                "</bldg:BuildingUnit>"
            )
            .matches(r##"<bldg:buildingRoom xlink:href="#r1"/>"##)
            .count(),
            1,
            "{xml}"
        );
        // The second read's building, unit, room and the unit's room copy.
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            4,
            "{diagnostics:?}"
        );
    }

    #[test]
    fn a_nested_copy_under_2_0_is_still_left_out_and_reported() {
        let gml = format!(
            r##"{HEADER}<bldg:Building gml:id="b1">{own}
<bldg:consistsOfBuildingPart><bldg:BuildingPart gml:id="p1">{part}</bldg:BuildingPart></bldg:consistsOfBuildingPart>
</bldg:Building></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b2">{other}
<bldg:consistsOfBuildingPart xlink:href="#p1"/>
</bldg:Building>{FOOTER}"##,
            own = surface("lod2MultiSurface", 0),
            part = surface("lod2MultiSurface", 2),
            other = surface("lod2MultiSurface", 4),
        )
        .replace(
            "xmlns:gml=",
            r#"xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:gml="#,
        );
        let features = read(&[("parts.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);
        let second = features[1].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert_eq!(xml.matches(r#"gml:id="p1""#).count(), 1, "{xml}");
        assert!(!xml.contains(r##"xlink:href="#p1""##), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            [second]
        );
    }

    #[test]
    fn the_same_textured_building_under_2_0_is_unchanged() {
        let (xml, diagnostics) = write(textured_2_0_case(), json!({}));

        assert!(xml.contains("<app:appearanceMember>"), "{xml}");
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV3NotYetWritten), 0);
    }

    const SHARED_GEOMETRY: &str =
        include_str!("../../../../testing/data/testcases/citygml_writer/shared_geometry/input.gml");

    /// A CityGML 2.0 building whose only geometry is an LOD 0 roof edge.
    const ROOF_EDGE_ONLY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:gml="http://www.opengis.net/gml" xmlns:core="http://www.opengis.net/citygml/2.0" xmlns:bldg="http://www.opengis.net/citygml/building/2.0">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:lowerCorner>35.0 135.0 0</gml:lowerCorner><gml:upperCorner>35.001 135.001 0</gml:upperCorner></gml:Envelope></gml:boundedBy>
<core:cityObjectMember><bldg:Building gml:id="re1"><bldg:lod0RoofEdge><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></bldg:lod0RoofEdge></bldg:Building></core:cityObjectMember>
</core:CityModel>
"#;

    /// The id of the one feature nested in no other.
    fn root_id(features: &[Feature]) -> String {
        let roots: Vec<String> = features
            .iter()
            .filter(|feature| {
                feature
                    .get(reearth_flow_types::CITYGML_PARENT_GML_ID_KEY)
                    .is_none()
            })
            .map(|feature| feature.id.to_string())
            .collect();
        assert_eq!(roots.len(), 1, "{roots:?}");
        roots.into_iter().next().unwrap()
    }

    #[test]
    fn a_2_0_building_under_3_0_is_left_out_whole_and_warns() {
        let features = read(&[("building.gml", SHARED_GEOMETRY)], &[], true, None);
        let root = root_id(&features);

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains("bldg:") && !xml.contains("con:"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlV2ContentInV3),
            [root]
        );
        assert_eq!(
            codes(&diagnostics),
            HashSet::from([ErrorCode::CitygmlV2ContentInV3])
        );
    }

    #[test]
    fn a_3_0_object_beside_a_2_0_one_is_still_written() {
        let mut features = read(&[("building.gml", SHARED_GEOMETRY)], &[], true, None);
        features.extend(one_lod2_building());

        let (xml, diagnostics) = write3(features, json!({}));

        assert_eq!(xml.matches("<bldg:Building ").count(), 1, "{xml}");
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV2ContentInV3), 1);
    }

    /// A 3.0 water body whose LOD 1 surface sits on a water surface with no
    /// gml:id, so the reader keeps the geometry on the water body.
    const WATER_BODY_3_0: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:wtr="http://www.opengis.net/citygml/waterbody/3.0">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:lowerCorner>35.0 135.0 0</gml:lowerCorner><gml:upperCorner>35.001 135.001 0</gml:upperCorner></gml:Envelope></gml:boundedBy>
<core:cityObjectMember><wtr:WaterBody gml:id="wb1"><core:boundary><wtr:WaterSurface><core:lod1MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod1MultiSurface></wtr:WaterSurface></core:boundary><wtr:class>1140</wtr:class></wtr:WaterBody></core:cityObjectMember>
</core:CityModel>
"#;

    #[test]
    fn a_3_0_surface_geometry_kept_on_a_water_body_is_not_written_and_warns() {
        let features = read_as(
            CityGmlVersion::V3,
            &[("water.gml", WATER_BODY_3_0)],
            &[],
            true,
            None,
        );

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(xml.contains(r#"<wtr:WaterBody gml:id="wb1""#), "{xml}");
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlGeometryNotWritten),
            1
        );
    }

    /// A 3.0 building holding a part that holds another part.
    const PART_IN_PART_3_0: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:bldg="http://www.opengis.net/citygml/building/3.0">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:lowerCorner>35.0 135.0 0</gml:lowerCorner><gml:upperCorner>35.001 135.001 0</gml:upperCorner></gml:Envelope></gml:boundedBy>
<core:cityObjectMember><bldg:Building gml:id="b1"><gml:name>whole</gml:name><core:lod1Solid><gml:Solid><gml:exterior><gml:Shell><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.0 135.0 0 35.001 135.0 0 35.0 135.0 10 35.0 135.0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.001 135.0 0 35.0 135.001 0 35.0 135.0 10 35.001 135.0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.0 135.001 0 35.0 135.0 0 35.0 135.0 10 35.0 135.001 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:Shell></gml:exterior></gml:Solid></core:lod1Solid><bldg:buildingPart><bldg:BuildingPart gml:id="outer"><gml:name>outer</gml:name><bldg:buildingPart><bldg:BuildingPart gml:id="inner"><gml:name>inner</gml:name></bldg:BuildingPart></bldg:buildingPart></bldg:BuildingPart></bldg:buildingPart></bldg:Building></core:cityObjectMember>
</core:CityModel>
"#;

    #[test]
    fn a_3_0_part_inside_a_part_is_not_placed_and_warns() {
        let features = read_as(
            CityGmlVersion::V3,
            &[("parts.gml", PART_IN_PART_3_0)],
            &[],
            true,
            None,
        );

        let (xml, diagnostics) = write3(features, json!({}));

        let outer = inside(
            &xml,
            "<bldg:BuildingPart gml:id=\"outer\"",
            "</bldg:BuildingPart>",
        );
        assert!(!outer.contains("bldg:buildingPart"), "{xml}");
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 2, "{xml}");
        assert!(
            xml.contains(r#"<bldg:BuildingPart gml:id="inner""#),
            "{xml}"
        );
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlParentCannotHold),
            1
        );
        assert_eq!(
            codes(&diagnostics),
            HashSet::from([ErrorCode::CitygmlParentCannotHold])
        );
    }

    #[test]
    fn under_2_0_the_same_building_is_written_and_nothing_is_reported() {
        let features = read(&[("building.gml", SHARED_GEOMETRY)], &[], true, None);

        let (xml, diagnostics) = write(features, json!({}));

        assert!(xml.contains("<bldg:Building "), "{xml}");
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV2ContentInV3), 0);
    }

    /// The codes reported, each once.
    fn codes(diagnostics: &[Diagnostic]) -> HashSet<ErrorCode> {
        diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code)
            .collect()
    }

    /// `feature` stamped as read from a CityGML `version` document, or unstamped.
    fn stamp(feature: &mut Feature, version: Option<&str>) {
        match version {
            Some(version) => {
                feature.insert(
                    reearth_flow_types::CITYGML_VERSION_KEY,
                    AttributeValue::String(version.into()),
                );
            }
            None => {
                feature.remove(reearth_flow_types::CITYGML_VERSION_KEY);
            }
        }
    }

    #[test]
    fn a_feature_stamped_2_0_is_left_out_until_the_stamp_is_removed() {
        let mut building = one_lod2_building();
        stamp(&mut building[0], Some("2.0"));
        let id = building[0].id.to_string();

        let (xml, diagnostics) = write3(building.clone(), json!({}));
        assert!(!xml.contains("<core:cityObjectMember>"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlV2ContentInV3),
            [id]
        );
        assert_eq!(
            codes(&diagnostics),
            HashSet::from([ErrorCode::CitygmlV2ContentInV3])
        );

        stamp(&mut building[0], None);
        let (xml, diagnostics) = write3(building, json!({}));
        assert!(xml.contains("<bldg:Building "), "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// Of two copies of one building, the stamped one never displaces the
    /// other, whichever arrives first.
    #[test]
    fn of_two_copies_the_unstamped_one_is_written_in_either_order() {
        for stamped_first in [true, false] {
            let mut stamped = one_lod2_building().remove(0);
            stamp(&mut stamped, Some("2.0"));
            let plain = one_lod2_building().remove(0);
            assert_ne!(stamped.id, plain.id);
            let stamped_id = stamped.id.to_string();
            let features = if stamped_first {
                vec![stamped, plain]
            } else {
                vec![plain, stamped]
            };

            let (xml, diagnostics) = write3(features, json!({}));

            assert_eq!(
                xml.matches("<bldg:Building ").count(),
                1,
                "stamped first: {stamped_first}: {xml}"
            );
            assert_eq!(
                reported_for(&diagnostics, ErrorCode::CitygmlV2ContentInV3),
                [stamped_id],
                "stamped first: {stamped_first}"
            );
            assert_eq!(
                codes(&diagnostics),
                HashSet::from([ErrorCode::CitygmlV2ContentInV3]),
                "stamped first: {stamped_first}"
            );
        }
    }

    /// `members` in a 3.0 document that also binds the construction and
    /// XLink namespaces.
    fn citygml3_with_walls(members: &str) -> String {
        citygml3(members).replace(
            "xmlns:gml=",
            r#"xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:gml="#,
        )
    }

    /// `features` as given, and in reverse.
    fn both_orders(features: Vec<Feature>) -> [(bool, Vec<Feature>); 2] {
        let mut reversed = features.clone();
        reversed.reverse();
        [(true, features), (false, reversed)]
    }

    /// Two buildings sharing wall `w1`, the one holding it stamped 2.0 and
    /// the other linking it: the wall is written once, in the building that
    /// is written, whichever arrives first.
    #[test]
    fn a_nested_object_shared_with_a_2_0_building_is_written_in_the_other() {
        let gml = citygml3_with_walls(&format!(
            r##"<core:cityObjectMember><bldg:Building gml:id="b1">{own1}<core:boundary><con:WallSurface gml:id="w1">{wall}</con:WallSurface></core:boundary></bldg:Building></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b2">{own2}<core:boundary xlink:href="#w1"/></bldg:Building></core:cityObjectMember>"##,
            own1 = surface_3_0("lod2MultiSurface", 0),
            own2 = surface_3_0("lod2MultiSurface", 2),
            wall = surface_3_0("lod2MultiSurface", 1),
        ));
        let mut features = read_as(CityGmlVersion::V3, &[("shared.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);
        let b1 = features
            .iter_mut()
            .find(|feature| gml_id_of(feature).as_deref() == Some("b1"))
            .unwrap();
        stamp(b1, Some("2.0"));
        let b1 = b1.id.to_string();

        for (as_read, features) in both_orders(features) {
            let (xml, diagnostics) = write3(features, json!({}));

            assert_eq!(
                gml_ids(&xml).iter().filter(|id| **id == "w1").count(),
                1,
                "as read: {as_read}: {xml}"
            );
            assert!(!xml.contains(r#"gml:id="b1""#), "as read: {as_read}: {xml}");
            assert!(
                inside(&xml, r#"<bldg:Building gml:id="b2""#, "</bldg:Building>")
                    .contains(r#"<con:WallSurface gml:id="w1">"#),
                "as read: {as_read}: {xml}"
            );
            assert_eq!(
                reported_for(&diagnostics, ErrorCode::CitygmlV2ContentInV3),
                std::slice::from_ref(&b1),
                "as read: {as_read}"
            );
            assert_eq!(
                codes(&diagnostics),
                HashSet::from([ErrorCode::CitygmlV2ContentInV3]),
                "as read: {as_read}"
            );
        }
    }

    /// Wall `w1` read from two documents, once under a building stamped 2.0
    /// and once under one that is not: the copy under the building written is
    /// kept, whichever arrives first.
    #[test]
    fn of_two_copies_of_a_wall_the_one_in_the_tree_written_is_kept() {
        let document = |building: &str, z: u32| {
            citygml3_with_walls(&format!(
                r#"<core:cityObjectMember><bldg:Building gml:id="{building}">{own}<core:boundary><con:WallSurface gml:id="w1">{wall}</con:WallSurface></core:boundary></bldg:Building></core:cityObjectMember>"#,
                own = surface_3_0("lod2MultiSurface", z),
                wall = surface_3_0("lod2MultiSurface", 1),
            ))
        };
        let (stamped, clean) = (document("bA", 0), document("bB", 2));
        let mut features = read_as(
            CityGmlVersion::V3,
            &[("a.gml", &stamped), ("b.gml", &clean)],
            &["Building", "WallSurface"],
            true,
            None,
        );
        assert_eq!(features.len(), 4);
        let b_a = features
            .iter_mut()
            .find(|feature| gml_id_of(feature).as_deref() == Some("bA"))
            .unwrap();
        stamp(b_a, Some("2.0"));
        let b_a = b_a.id.to_string();

        for (as_read, features) in both_orders(features) {
            let (xml, diagnostics) = write3(features, json!({}));

            assert_eq!(
                gml_ids(&xml).iter().filter(|id| **id == "w1").count(),
                1,
                "as read: {as_read}: {xml}"
            );
            assert!(!xml.contains(r#"gml:id="bA""#), "as read: {as_read}: {xml}");
            assert!(
                inside(&xml, r#"<bldg:Building gml:id="bB""#, "</bldg:Building>")
                    .contains(r#"<con:WallSurface gml:id="w1">"#),
                "as read: {as_read}: {xml}"
            );
            assert_eq!(
                reported_for(&diagnostics, ErrorCode::CitygmlV2ContentInV3),
                std::slice::from_ref(&b_a),
                "as read: {as_read}"
            );
            assert_eq!(
                codes(&diagnostics),
                HashSet::from([ErrorCode::CitygmlV2ContentInV3]),
                "as read: {as_read}"
            );
        }
    }

    /// A 3.0 building `b1` holding wall `w1`, each with an LOD 2 surface.
    fn building_with_wall_3_0() -> String {
        let surface = |z: u32| {
            format!(
                "<core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing>\
                 <gml:posList>35.0 135.0 {z} 35.0 135.001 {z} 35.001 135.0 {z} 35.0 135.0 {z}</gml:posList>\
                 </gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface>"
            )
        };
        citygml3(&format!(
            r#"<core:cityObjectMember><bldg:Building gml:id="b1">{own}<core:boundary><con:WallSurface gml:id="w1">{wall}</con:WallSurface></core:boundary></bldg:Building></core:cityObjectMember>"#,
            own = surface(0),
            wall = surface(1),
        ))
        .replace(
            "xmlns:gml=",
            r#"xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:gml="#,
        )
    }

    #[test]
    fn a_stamped_2_0_child_joined_under_an_unstamped_root_takes_the_tree_out() {
        let mut features = read_as(
            CityGmlVersion::V3,
            &[("wall.gml", &building_with_wall_3_0())],
            &["Building", "WallSurface"],
            true,
            None,
        );
        assert_eq!(features.len(), 2);
        let (xml, diagnostics) = write3(features.clone(), json!({}));
        assert!(
            inside(&xml, "<bldg:Building ", "</bldg:Building>").contains(r#"gml:id="w1""#),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let mut root = String::new();
        for feature in &mut features {
            if gml_id_of(feature).as_deref() == Some("w1") {
                stamp(feature, Some("2.0"));
            } else {
                stamp(feature, None);
                root = feature.id.to_string();
            }
        }

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains("<core:cityObjectMember>"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlV2ContentInV3),
            [root]
        );
        assert_eq!(
            codes(&diagnostics),
            HashSet::from([ErrorCode::CitygmlV2ContentInV3])
        );
    }

    /// Names only CityGML 2.0 has do not leave out a feature no CityGML
    /// reader stamped; each is dropped and warned like any other unplaceable name.
    #[test]
    fn an_unstamped_feature_with_2_0_names_is_written_without_them() {
        let mut building = one_lod2_building();
        building[0].insert("bldg:measuredHeight", AttributeValue::String("10".into()));
        building[0].insert(
            "gen:stringAttribute",
            AttributeValue::from(json!({ "gen:value": "x" })),
        );
        building[0].insert("bldg:boundedBy", AttributeValue::String(String::new()));
        let id = building[0].id.to_string();

        let (xml, diagnostics) = write3(building, json!({}));

        assert_eq!(xml.matches("<bldg:Building ").count(), 1, "{xml}");
        assert!(
            !xml.contains("measuredHeight") && !xml.contains("stringAttribute"),
            "{xml}"
        );
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlV2ContentInV3), 0);
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            [id]
        );
    }

    #[test]
    fn a_feature_stamped_3_0_is_written() {
        let features = read_as(
            CityGmlVersion::V3,
            &[("b3.gml", &building_3_0(""))],
            &[],
            true,
            None,
        );
        assert_eq!(
            features[0].get(reearth_flow_types::CITYGML_VERSION_KEY),
            Some(&AttributeValue::String("3.0".into()))
        );

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(xml.contains(r#"<bldg:Building gml:id="b3">"#), "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn under_2_0_the_stamp_changes_nothing() {
        let plain = one_lod2_building();
        let mut stamped = plain.clone();
        stamp(&mut stamped[0], Some("2.0"));

        let (plain_xml, plain_diagnostics) = write(plain, json!({}));
        let (stamped_xml, stamped_diagnostics) = write(stamped, json!({}));

        assert!(stamped_xml.contains("<bldg:Building "), "{stamped_xml}");
        assert_eq!(stamped_xml, plain_xml);
        assert_eq!(stamped_diagnostics.len(), plain_diagnostics.len());
        assert_eq!(
            reported(&stamped_diagnostics, ErrorCode::CitygmlV2ContentInV3),
            0
        );
    }

    /// A 3.0 building `b3` with an LOD 2 surface and `content` before it.
    fn building_3_0(content: &str) -> String {
        citygml3(&format!(
            r#"<core:cityObjectMember><bldg:Building gml:id="b3">{content}<core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface></bldg:Building></core:cityObjectMember>"#
        ))
    }

    #[test]
    fn a_3_0_external_reference_and_address_are_written_under_3_0() {
        let gml = building_3_0(
            r#"<core:creationDate>2020-01-01T00:00:00</core:creationDate><core:externalReference><core:ExternalReference><core:targetResource>http://example.org/abc</core:targetResource><core:informationSystem>http://example.org/</core:informationSystem></core:ExternalReference></core:externalReference><bldg:address><core:Address><core:xalAddress><xAL:Address xmlns:xAL="urn:oasis:names:tc:ciq:xal:3"><xAL:Country><xAL:NameElement>日本</xAL:NameElement></xAL:Country></xAL:Address></core:xalAddress></core:Address></bldg:address>"#,
        );
        let features = read_as(CityGmlVersion::V3, &[("b3.gml", &gml)], &[], true, None);

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(
            xml.contains("<core:creationDate>2020-01-01T00:00:00</core:creationDate>"),
            "{xml}"
        );
        assert!(
            xml.contains("<core:externalReference><core:ExternalReference><core:targetResource>"),
            "{xml}"
        );
        assert!(
            xml.contains(r#"<xAL:Address xmlns:xAL="urn:oasis:names:tc:ciq:xal:3">"#),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// A 3.0 address holding `extra` after its `core:xalAddress`.
    fn address_3_0(extra: &str) -> String {
        format!(
            r#"<bldg:address><core:Address><core:xalAddress><xAL:Address xmlns:xAL="urn:oasis:names:tc:ciq:xal:3"><xAL:Country><xAL:NameElement>日本</xAL:NameElement></xAL:Country></xAL:Address></core:xalAddress>{extra}</core:Address></bldg:address>"#
        )
    }

    #[test]
    fn a_child_3_0_does_not_allow_in_an_address_is_left_out_and_reported() {
        let gml = building_3_0(&address_3_0("<core:fooBar>x</core:fooBar>"));
        let features = read_as(CityGmlVersion::V3, &[("b3.gml", &gml)], &[], true, None);
        let id = features[0].id.to_string();

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains("fooBar"), "{xml}");
        assert!(
            xml.contains(
                r#"<bldg:address><core:Address><core:xalAddress><xAL:Address xmlns:xAL="urn:oasis:names:tc:ciq:xal:3"><xAL:Country><xAL:NameElement>日本</xAL:NameElement></xAL:Country></xAL:Address></core:xalAddress></core:Address></bldg:address>"#
            ),
            "{xml}"
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            [id]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    /// A 3.0 `gen:GenericAttributeSet` named `set` holding `members`.
    fn generic_set_3_0(members: &str) -> String {
        building_3_0(&format!(
            r#"<core:genericAttribute><gen:GenericAttributeSet xmlns:gen="http://www.opengis.net/citygml/generics/3.0"><gen:name>set</gen:name>{members}</gen:GenericAttributeSet></core:genericAttribute>"#
        ))
    }

    const STRING_ATTRIBUTE_3_0: &str = "<gen:genericAttribute><gen:StringAttribute><gen:name>kept</gen:name><gen:value>v</gen:value></gen:StringAttribute></gen:genericAttribute>";

    #[test]
    fn a_2_0_generic_attribute_in_a_3_0_set_is_left_out_beside_a_valid_one() {
        let gml = generic_set_3_0(&format!(
            "<gen:stringAttribute><gen:value>x</gen:value></gen:stringAttribute>{STRING_ATTRIBUTE_3_0}"
        ));
        let features = read_as(CityGmlVersion::V3, &[("b3.gml", &gml)], &[], true, None);
        let id = features[0].id.to_string();

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains("stringAttribute"), "{xml}");
        assert!(
            xml.contains(
                "<gen:GenericAttributeSet><gen:name>set</gen:name><gen:genericAttribute><gen:StringAttribute><gen:name>kept</gen:name><gen:value>v</gen:value></gen:StringAttribute></gen:genericAttribute></gen:GenericAttributeSet>"
            ),
            "{xml}"
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            [id]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    /// A set requires a member, so one whose only member is left out goes
    /// too, with the property holding it.
    #[test]
    fn a_set_left_without_a_member_is_left_out_and_reported() {
        let gml =
            generic_set_3_0("<gen:stringAttribute><gen:value>x</gen:value></gen:stringAttribute>");
        let features = read_as(CityGmlVersion::V3, &[("b3.gml", &gml)], &[], true, None);
        let id = features[0].id.to_string();

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(xml.contains(r#"<bldg:Building gml:id="b3">"#), "{xml}");
        assert!(!xml.contains("genericAttribute"), "{xml}");
        assert!(!xml.contains("GenericAttributeSet"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            [id]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    /// A generic attribute reached through `core:genericAttribute`'s
    /// substitution group is checked against its own model.
    #[test]
    fn a_child_3_0_does_not_allow_in_a_string_attribute_is_left_out_and_the_attribute_stays() {
        let gml = building_3_0(
            r#"<core:genericAttribute><gen:StringAttribute xmlns:gen="http://www.opengis.net/citygml/generics/3.0"><gen:name>kept</gen:name><gen:value>v</gen:value><core:fooBar>x</core:fooBar></gen:StringAttribute></core:genericAttribute>"#,
        );
        let features = read_as(CityGmlVersion::V3, &[("b3.gml", &gml)], &[], true, None);
        let id = features[0].id.to_string();

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains("fooBar"), "{xml}");
        assert!(
            xml.contains(
                "<core:genericAttribute><gen:StringAttribute><gen:name>kept</gen:name><gen:value>v</gen:value></gen:StringAttribute></core:genericAttribute>"
            ),
            "{xml}"
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            [id]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn nested_children_out_of_schema_order_are_written_in_it() {
        let mut building = one_lod2_building();
        building[0].insert(
            "core:externalReference",
            AttributeValue::from(json!({ "core:ExternalReference": {
                "core:relationType": "http://example.org/rel",
                "core:informationSystem": "http://example.org/",
                "core:targetResource": "http://example.org/abc",
            } })),
        );

        let (xml, diagnostics) = write3(building, json!({}));

        assert!(
            xml.contains(
                "<core:ExternalReference><core:targetResource>http://example.org/abc</core:targetResource><core:informationSystem>http://example.org/</core:informationSystem><core:relationType>http://example.org/rel</core:relationType></core:ExternalReference>"
            ),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// A 2.0 building `b2` with an LOD 2 surface and `content` before it.
    fn building_2_0(content: &str) -> String {
        format!(
            r#"{HEADER}<bldg:Building gml:id="b2" xmlns:xAL="urn:oasis:names:tc:ciq:xsdschema:xAL:2.0">{content}{surface}</bldg:Building>{FOOTER}"#,
            surface = surface("lod2MultiSurface", 0),
        )
    }

    const ADDRESS_DETAILS_2_0: &str = "<xAL:AddressDetails><xAL:Country><xAL:CountryName>日本</xAL:CountryName></xAL:Country></xAL:AddressDetails>";

    /// `xml` as the writer writes it, which declares xAL on its first element.
    fn with_xal_2_0_declared(xml: &str) -> String {
        xml.replace(
            "<xAL:AddressDetails>",
            r#"<xAL:AddressDetails xmlns:xAL="urn:oasis:names:tc:ciq:xsdschema:xAL:2.0">"#,
        )
    }

    #[test]
    fn a_child_2_0_does_not_allow_in_an_address_is_left_out_and_a_valid_one_is_unchanged() {
        let address = |extra: &str| {
            format!(
                "<bldg:address><core:Address><core:xalAddress>{ADDRESS_DETAILS_2_0}</core:xalAddress>{extra}</core:Address></bldg:address>"
            )
        };
        let valid = read(&[("b2.gml", &building_2_0(&address("")))], &[], true, None);
        let (valid_xml, diagnostics) = write(valid, json!({}));
        assert!(
            valid_xml.contains(&with_xal_2_0_declared(&address(""))),
            "{valid_xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let features = read(
            &[(
                "b2.gml",
                &building_2_0(&address("<core:fooBar>x</core:fooBar>")),
            )],
            &[],
            true,
            None,
        );
        let id = features[0].id.to_string();
        let (xml, diagnostics) = write(features, json!({}));

        assert_eq!(xml, valid_xml);
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            [id]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    /// xAL 2.0 types its parts anonymously, which the 2.0 set does not model,
    /// and GML content is never checked: both are written as given.
    #[test]
    fn content_with_no_model_and_gml_content_are_written_unchanged() {
        let content = "<bldg:address><core:Address><gml:name>n<core:fooBar>x</core:fooBar></gml:name><core:xalAddress><xAL:AddressDetails><xAL:Country><xAL:Unknown>u</xAL:Unknown><xAL:CountryName>日本</xAL:CountryName></xAL:Country></xAL:AddressDetails></core:xalAddress></core:Address></bldg:address>";
        let features = read(&[("b2.gml", &building_2_0(content))], &[], true, None);

        let (xml, diagnostics) = write(features, json!({}));

        assert!(xml.contains(&with_xal_2_0_declared(content)), "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_date_only_creation_date_read_from_3_0_is_left_out_and_reported() {
        let gml = building_3_0("<core:creationDate>2020-01-01</core:creationDate>");
        let features = read_as(CityGmlVersion::V3, &[("b3.gml", &gml)], &[], true, None);
        let id = features[0].id.to_string();

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(xml.contains(r#"<bldg:Building gml:id="b3">"#), "{xml}");
        assert!(!xml.contains("creationDate"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            [id]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn an_authored_date_only_lifespan_is_left_out_of_3_0_but_not_2_0() {
        use reearth_flow_types::AttributeValue;

        let mut building = one_lod2_building();
        building[0].insert(
            "core:creationDate",
            AttributeValue::String("2020-01-01".into()),
        );
        building[0].insert(
            "core:terminationDate",
            AttributeValue::String("2030-01-01T00:00:00Z".into()),
        );
        let id = building[0].id.to_string();

        let (xml, diagnostics) = write3(building.clone(), json!({}));
        assert!(!xml.contains("creationDate"), "{xml}");
        assert!(
            xml.contains("<core:terminationDate>2030-01-01T00:00:00Z</core:terminationDate>"),
            "{xml}"
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            [id]
        );

        let (xml, diagnostics) = write(building, json!({}));
        assert!(
            xml.contains("<core:creationDate>2020-01-01</core:creationDate>"),
            "{xml}"
        );
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            0
        );
    }

    #[test]
    fn a_date_only_valid_from_is_left_out_of_3_0() {
        use reearth_flow_types::AttributeValue;

        let mut building = one_lod2_building();
        building[0].insert(
            "core:validFrom",
            AttributeValue::String("2020-01-01".into()),
        );
        building[0].insert(
            "core:validTo",
            AttributeValue::String("2030-01-01T00:00:00".into()),
        );
        let id = building[0].id.to_string();

        let (xml, diagnostics) = write3(building, json!({}));

        assert!(!xml.contains("validFrom"), "{xml}");
        assert!(
            xml.contains("<core:validTo>2030-01-01T00:00:00</core:validTo>"),
            "{xml}"
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlAttributeNotPlaced),
            [id]
        );
    }

    /// A 2.0 building left out, holding a tree it cannot nest, which is
    /// written top-level unless left out too.
    #[test]
    fn the_orphan_of_a_building_left_out_is_left_out_with_it() {
        let gml = ROOF_EDGE_ONLY
            .replace(
                "</bldg:Building>",
                r#"<bldg:opening><veg:SolitaryVegetationObject gml:id="tree1"><gml:name>tree</gml:name></veg:SolitaryVegetationObject></bldg:opening></bldg:Building>"#,
            )
            .replace(
                "xmlns:gml=",
                r#"xmlns:veg="http://www.opengis.net/citygml/vegetation/2.0" xmlns:gml="#,
            );
        let features = read(&[("orphan.gml", &gml)], &[], true, None);
        let root = root_id(&features);

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains("<core:cityObjectMember>"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlV2ContentInV3),
            [root]
        );
        assert_eq!(
            codes(&diagnostics),
            HashSet::from([ErrorCode::CitygmlV2ContentInV3])
        );
    }

    /// A second copy of a building left out as 2.0 content is that content
    /// too, not an object already written.
    #[test]
    fn a_copy_of_a_building_left_out_as_2_0_is_reported_as_2_0() {
        let features = read(
            &[
                ("roof_edge.gml", ROOF_EDGE_ONLY),
                ("roof_edge.gml", ROOF_EDGE_ONLY),
            ],
            &[],
            true,
            None,
        );
        assert_eq!(features.len(), 2);
        let ids: Vec<String> = features.iter().map(|f| f.id.to_string()).collect();

        let (xml, diagnostics) = write3(features, json!({}));

        assert!(!xml.contains("<core:cityObjectMember>"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlV2ContentInV3),
            ids
        );
        assert_eq!(
            codes(&diagnostics),
            HashSet::from([ErrorCode::CitygmlV2ContentInV3])
        );
    }

    /// A 3.0 building `b3` holding room `r1` with `content`, read with the room
    /// extracted as its own feature.
    fn extracted_room_3_0(content: &str) -> Vec<Feature> {
        let gml = building_3_0(&format!(
            r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="r1"><gml:name>r</gml:name>{content}</bldg:BuildingRoom></bldg:buildingRoom>"#
        ));
        read_as(
            CityGmlVersion::V3,
            &[("b3.gml", &gml)],
            &["bldg:Building", "bldg:BuildingRoom"],
            true,
            None,
        )
    }

    #[test]
    fn an_extracted_3_0_room_is_written_inside_its_building() {
        let features = extracted_room_3_0(
            "<core:creationDate>2020-01-01T00:00:00</core:creationDate><bldg:function>office</bldg:function>",
        );
        assert_eq!(features.len(), 2);

        let (xml, diagnostics) = write3(features, json!({}));

        let room = inside(
            &xml,
            r#"<bldg:BuildingRoom gml:id="r1""#,
            "</bldg:BuildingRoom>",
        );
        assert!(
            room.contains("<core:creationDate>2020-01-01T00:00:00</core:creationDate>"),
            "{xml}"
        );
        assert!(
            room.contains("<bldg:function>office</bldg:function>"),
            "{xml}"
        );
        assert_eq!(codes(&diagnostics), HashSet::new());
    }

    /// The ids of the features `code` was reported for.
    fn reported_for(diagnostics: &[Diagnostic], code: ErrorCode) -> Vec<String> {
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == code)
            .flat_map(|diagnostic| {
                let samples = diagnostic
                    .aggregated
                    .as_ref()
                    .map(|info| info.sample_feature_ids.clone())
                    .unwrap_or_default();
                samples.into_iter().chain(diagnostic.feature_id)
            })
            .map(|id| id.to_string())
            .collect()
    }

    /// Every `gml:id` value in `xml`, in document order.
    fn gml_ids(xml: &str) -> Vec<&str> {
        xml.split("gml:id=\"")
            .skip(1)
            .map(|rest| &rest[..rest.find('"').unwrap()])
            .collect()
    }

    fn gml_id_of(feature: &Feature) -> Option<String> {
        feature
            .get(reearth_flow_types::CITYGML_GML_ID_KEY)
            .and_then(|value| value.as_string())
    }

    /// Extracting the building and the window but not the wall between them
    /// leaves the window naming the building as its parent, which cannot hold
    /// it: the window is written top-level and reported.
    #[test]
    fn extract_tags_skipping_the_wall_leave_the_window_top_level_and_reported() {
        let features = read(
            &[("hierarchy.gml", &building())],
            &["Building", "Window"],
            true,
            None,
        );
        assert_eq!(features.len(), 2);
        let window = features
            .iter()
            .find(|feature| gml_id_of(feature).as_deref() == Some("win1"))
            .unwrap()
            .id
            .to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(
                r#"<core:cityObjectMember><bldg:Window gml:id="win1"><gml:name>window</gml:name><bldg:lod3MultiSurface>"#
            ),
            "{xml}"
        );
        assert!(
            !inside(&xml, "<bldg:WallSurface ", "</bldg:WallSurface>").contains("<bldg:opening>"),
            "{xml}"
        );
        assert_eq!(xml.matches("<bldg:Building ").count(), 1, "{xml}");
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 2, "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlParentCannotHold),
            [window]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn extract_tags_at_every_level_land_the_window_in_its_wall() {
        let features = read(
            &[("hierarchy.gml", &building())],
            &["Building", "WallSurface", "Window"],
            true,
            None,
        );
        assert_eq!(features.len(), 3);

        let (xml, diagnostics) = write(features, json!({}));

        assert_nested(&xml);
        assert!(
            inside(&xml, "<bldg:WallSurface ", "</bldg:WallSurface>").contains(
                r#"<bldg:opening><bldg:Window gml:id="win1"><gml:name>window</gml:name>"#
            ),
            "{xml}"
        );
        assert_eq!(xml.matches("<bldg:Building ").count(), 1, "{xml}");
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 1, "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn an_extracted_feature_nests_under_its_parent_gml_id() {
        let features = read(
            &[("hierarchy.gml", &building())],
            &["Building", "WallSurface"],
            true,
            None,
        );
        let wall = features
            .iter()
            .find(|feature| gml_id_of(feature).as_deref() == Some("w1"))
            .unwrap();
        assert_eq!(
            wall.get(reearth_flow_types::CITYGML_PARENT_GML_ID_KEY)
                .and_then(|value| value.as_string())
                .as_deref(),
            Some("b1")
        );

        let (xml, diagnostics) = write(features, json!({}));

        assert_nested(&xml);
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 1, "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// A wall and a window given other meshes than their building's still
    /// go into the building's document, nested where they belong.
    #[test]
    fn nested_features_follow_their_building_into_its_document() {
        let mut features = read(
            &[("hierarchy.gml", &building())],
            &["Building", "WallSurface", "Window"],
            true,
            None,
        );
        assert_eq!(features.len(), 3);
        for feature in &mut features {
            let mesh = match gml_id_of(feature).as_deref() {
                Some("b1") => "a",
                Some("w1") => "b",
                _ => "c",
            };
            feature.insert(
                "_meshcode",
                reearth_flow_types::AttributeValue::String(mesh.to_string()),
            );
        }
        let tmp = tempdir().unwrap();
        let handle = diagnostics();
        let ctx = context(tmp.path(), Some(handle.clone()));
        let with: HashMap<String, Value> = HashMap::from([
            (
                "output".to_string(),
                json!({"type": "flowExpr", "value": r#"attributes["_meshcode"] + ".gml""#}),
            ),
            ("prettyPrint".to_string(), json!(false)),
        ]);

        run_with(&ctx, with, features).unwrap();

        assert!(!tmp.path().join("b.gml").exists());
        assert!(!tmp.path().join("c.gml").exists());
        let xml = std::fs::read_to_string(tmp.path().join("a.gml")).unwrap();
        assert_nested(&xml);
        assert!(
            inside(&xml, "<bldg:WallSurface ", "</bldg:WallSurface>")
                .contains(r#"<bldg:opening><bldg:Window gml:id="win1">"#),
            "{xml}"
        );
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 1, "{xml}");
        assert!(handle.inner.drain_summaries().is_empty());
    }

    #[test]
    fn a_nested_feature_whose_paths_fail_follows_its_building() {
        let mut features = read(
            &[("hierarchy.gml", &building())],
            &["Building", "WallSurface", "Window"],
            true,
            None,
        );
        // Only the building has the attribute the path reads.
        for feature in &mut features {
            if gml_id_of(feature).as_deref() == Some("b1") {
                feature.insert(
                    "_meshcode",
                    reearth_flow_types::AttributeValue::String("a".to_string()),
                );
            }
        }
        let tmp = tempdir().unwrap();
        let handle = diagnostics();
        let ctx = context(tmp.path(), Some(handle.clone()));
        let with: HashMap<String, Value> = HashMap::from([
            (
                "output".to_string(),
                json!({"type": "flowExpr", "value": r#"attributes["_meshcode"] + ".gml""#}),
            ),
            ("prettyPrint".to_string(), json!(false)),
        ]);

        run_with(&ctx, with, features).unwrap();

        let xml = std::fs::read_to_string(tmp.path().join("a.gml")).unwrap();
        assert_nested(&xml);
        assert!(
            inside(&xml, "<bldg:WallSurface ", "</bldg:WallSurface>")
                .contains(r#"<bldg:opening><bldg:Window gml:id="win1">"#),
            "{xml}"
        );
        assert!(handle.inner.drain_summaries().is_empty());
    }

    /// `features` with `_meshcode` set from each feature's `gml:id`.
    fn with_meshcodes(
        features: &mut [Feature],
        mesh_of: impl Fn(Option<&str>) -> Option<&'static str>,
    ) {
        for feature in features {
            if let Some(mesh) = mesh_of(gml_id_of(feature).as_deref()) {
                feature.insert(
                    "_meshcode",
                    reearth_flow_types::AttributeValue::String(mesh.to_string()),
                );
            }
        }
    }

    fn output_from(expression: &str) -> HashMap<String, Value> {
        HashMap::from([
            (
                "output".to_string(),
                json!({"type": "flowExpr", "value": expression}),
            ),
            ("prettyPrint".to_string(), json!(false)),
        ])
    }

    #[test]
    fn a_path_only_nested_objects_were_given_is_not_checked_or_written() {
        let mut features = read(
            &[("hierarchy.gml", &building())],
            &["Building", "WallSurface", "Window"],
            true,
            None,
        );
        // `a.xml` would share `a.gml`'s staged folders, but only the wall
        // was given it, and the wall goes with its building.
        with_meshcodes(&mut features, |id| match id {
            Some("w1") => Some("a.xml"),
            _ => Some("a.gml"),
        });
        let tmp = tempdir().unwrap();
        let ctx = context(tmp.path(), Some(diagnostics()));

        run_with(&ctx, output_from(r#"attributes["_meshcode"]"#), features).unwrap();

        assert!(!tmp.path().join("a.xml").exists());
        let xml = std::fs::read_to_string(tmp.path().join("a.gml")).unwrap();
        assert_nested(&xml);
    }

    #[test]
    fn of_two_copies_of_a_building_the_one_whose_path_works_is_kept() {
        let mut features = read(
            &[("a.gml", &building()), ("a.gml", &building())],
            &["Building"],
            true,
            None,
        );
        assert_eq!(features.len(), 2);
        // Only the copy that arrives second can be placed.
        features[1].insert(
            "_meshcode",
            reearth_flow_types::AttributeValue::String("a".to_string()),
        );
        let tmp = tempdir().unwrap();
        let ctx = context(tmp.path(), Some(diagnostics()));

        run_with(
            &ctx,
            output_from(r#"attributes["_meshcode"] + ".gml""#),
            features,
        )
        .unwrap();

        let xml = std::fs::read_to_string(tmp.path().join("a.gml")).unwrap();
        assert_eq!(xml.matches("<bldg:Building ").count(), 1, "{xml}");
    }

    #[test]
    fn a_geometry_less_parent_of_joined_children_is_written_and_not_reported_empty() {
        let features = read(
            &[("hierarchy.gml", &building())],
            &["Building", "WallSurface", "BuildingPart"],
            true,
            None,
        );
        let b1 = features
            .iter()
            .find(|feature| gml_id_of(feature).as_deref() == Some("b1"))
            .unwrap();
        assert!(!b1.has_geometry());

        let (xml, diagnostics) = write(features, json!({}));

        assert!(xml.contains(r#"<bldg:Building gml:id="b1">"#), "{xml}");
        assert_nested(&xml);
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlEmptyGeometry), 0);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_geometry_less_feature_with_nothing_joined_is_still_reported_empty() {
        let bare = format!(
            r#"{HEADER}<bldg:Building gml:id="b2"><gml:name>bare</gml:name></bldg:Building>{FOOTER}"#
        );
        let features = read(
            &[("hierarchy.gml", &building()), ("bare.gml", &bare)],
            &[],
            true,
            None,
        );
        assert_eq!(features.len(), 2);
        let bare_id = features[1].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert_nested(&xml);
        assert!(!xml.contains(r#"gml:id="b2""#), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyGeometry),
            [bare_id]
        );
    }

    #[test]
    fn the_same_document_read_twice_writes_one_complete_copy() {
        let doc = building();
        let features = read(&[("a.gml", &doc), ("a.gml", &doc)], &[], true, None);
        assert_eq!(features.len(), 2);
        let second = features[1].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert_nested(&xml);
        assert_eq!(xml.matches(r#"gml:id="w1""#).count(), 1, "{xml}");
        let ids = gml_ids(&xml);
        let unique: HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "{ids:?}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            std::slice::from_ref(&second)
        );
        // Left with nothing to write once its copies are left out, the
        // second building is reported as a copy, not as empty.
        assert_eq!(reported(&diagnostics, ErrorCode::CitygmlEmptyGeometry), 0);
    }

    /// A copy left out takes no part in `srsName`: before, the second copy's
    /// CRS made the write fail as mixed, though none of it reaches the file.
    #[test]
    fn a_copy_left_out_does_not_count_towards_the_crs() {
        let doc = building();
        let other_crs = doc.replace("EPSG/0/6697", "EPSG/0/6668");
        assert_ne!(doc, other_crs);
        let features = read(&[("a.gml", &doc), ("a.gml", &other_crs)], &[], true, None);

        let (xml, diagnostics) = write(features, json!({}));

        assert!(xml.contains("EPSG/0/6697"), "{xml}");
        assert!(!xml.contains("EPSG/0/6668"), "{xml}");
        assert_eq!(xml.matches(r#"gml:id="w1""#).count(), 1, "{xml}");
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            1
        );
    }

    #[test]
    fn a_document_read_twice_writes_its_building_with_own_geometry_once() {
        let doc = building().replace(
            r#"<bldg:Building gml:id="b1">"#,
            &format!(
                r#"<bldg:Building gml:id="b1">{}"#,
                surface("lod2MultiSurface", 5)
            ),
        );
        let features = read(
            &[("a.gml", &doc), ("a.gml", &doc)],
            &["Building"],
            true,
            None,
        );
        assert_eq!(features.len(), 2);
        assert!(features.iter().all(|feature| feature.has_geometry()));
        let second = features[1].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(r#"<bldg:boundedBy><bldg:WallSurface gml:id="w1">"#),
            "{xml}"
        );
        assert!(
            xml.contains(r#"<bldg:opening><bldg:Window gml:id="win1">"#),
            "{xml}"
        );
        assert!(
            xml.contains(r#"<bldg:consistsOfBuildingPart><bldg:BuildingPart gml:id="p1">"#),
            "{xml}"
        );
        // The building's own, the wall's and the part's: one copy of each.
        assert_eq!(xml.matches("<bldg:lod2MultiSurface>").count(), 3, "{xml}");
        assert_eq!(xml.matches("<bldg:Building ").count(), 1, "{xml}");
        for id in ["b1", "w1", "win1", "p1"] {
            assert_eq!(
                xml.matches(&format!(r#"gml:id="{id}""#)).count(),
                1,
                "{id}: {xml}"
            );
        }
        let ids = gml_ids(&xml);
        let unique: HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "{ids:?}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            [second]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn an_emptied_wrapper_is_absent_but_an_empty_value_is_still_reported() {
        let other = format!(
            r#"{HEADER}<bldg:Building gml:id="b2">{own}</bldg:Building>{FOOTER}"#,
            own = surface("lod2MultiSurface", 0),
        );
        let mut features = read(
            &[("hierarchy.gml", &building()), ("other.gml", &other)],
            &["Building", "WallSurface", "Window"],
            true,
            None,
        );
        let wall = features
            .iter()
            .find(|feature| gml_id_of(feature).as_deref() == Some("w1"))
            .unwrap();
        // The reader leaves the extracted window's wrapper as an empty value.
        assert_eq!(
            wall.get("bldg:opening"),
            Some(&reearth_flow_types::AttributeValue::String(String::new())),
            "{wall:?}"
        );
        let b2 = features
            .iter_mut()
            .find(|feature| gml_id_of(feature).as_deref() == Some("b2"))
            .unwrap();
        b2.insert(
            "bldg:measuredHeight",
            reearth_flow_types::AttributeValue::String(String::new()),
        );
        let b2_id = b2.id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(r#"<bldg:opening><bldg:Window gml:id="win1">"#),
            "{xml}"
        );
        assert!(xml.contains(r#"<bldg:Building gml:id="b2">"#), "{xml}");
        assert!(!xml.contains("measuredHeight"), "{xml}");
        // Only the empty value, not the emptied wrapper of the wall.
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyValueNotWritten),
            [b2_id]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn an_inlined_xlink_copy_is_written_once() {
        let gml = format!(
            r##"{HEADER}<bldg:Building gml:id="b1">
<bldg:consistsOfBuildingPart><bldg:BuildingPart gml:id="p1">{part}</bldg:BuildingPart></bldg:consistsOfBuildingPart>
</bldg:Building></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b2">{own}
<bldg:consistsOfBuildingPart xlink:href="#p1"/>
</bldg:Building>{FOOTER}"##,
            part = surface("lod2MultiSurface", 0),
            own = surface("lod2MultiSurface", 1),
        )
        .replace(
            "xmlns:gml=",
            r#"xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:gml="#,
        );
        let features = read(&[("xlink.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);
        let b2 = features[1].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert_eq!(xml.matches(r#"gml:id="p1""#).count(), 1, "{xml}");
        assert!(
            inside(&xml, r#"<bldg:Building gml:id="b1""#, "</bldg:Building>")
                .contains(r#"<bldg:BuildingPart gml:id="p1">"#),
            "{xml}"
        );
        assert!(xml.contains(r#"<bldg:Building gml:id="b2">"#), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            [b2]
        );
    }

    /// With every level extracted, the reader gives an extracted id-less
    /// wall a generated `gml:id` (`_synid<n>`) and its window that id as
    /// parent, so the window lands in its own document's wall. The writer
    /// takes the generated id as the wall's, as it takes any `gml:id`.
    #[test]
    fn an_extracted_id_less_wall_holds_its_window_by_the_readers_generated_id() {
        let doc = |building: &str, window: &str| {
            format!(
                r#"{HEADER}<bldg:Building gml:id="{building}">
<bldg:boundedBy><bldg:WallSurface>{wall}
<bldg:opening><bldg:Window gml:id="{window}">{glass}</bldg:Window></bldg:opening>
</bldg:WallSurface></bldg:boundedBy>
</bldg:Building>{FOOTER}"#,
                wall = surface("lod2MultiSurface", 0),
                glass = surface("lod3MultiSurface", 1),
            )
        };
        let features = read(
            &[
                ("x/a.gml", &doc("b1", "win1")),
                ("y/a.gml", &doc("b2", "win2")),
            ],
            &["Building", "WallSurface", "Window"],
            true,
            None,
        );
        assert_eq!(features.len(), 6);

        let (xml, diagnostics) = write(features, json!({}));

        for (building, window) in [("b1", "win1"), ("b2", "win2")] {
            let tree = inside(
                &xml,
                &format!(r#"<bldg:Building gml:id="{building}""#),
                "</bldg:Building>",
            );
            assert!(
                tree.starts_with(r#"<bldg:boundedBy><bldg:WallSurface gml:id="_synid"#),
                "{xml}"
            );
            assert!(
                tree.contains(&format!(r#"<bldg:opening><bldg:Window gml:id="{window}">"#)),
                "{xml}"
            );
        }
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 2, "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    /// Extracting the building and the window but not the id-less wall
    /// between them: the window is top-level, and the wall, left with no
    /// data, is not written, its geometry going on the building. Both are
    /// reported.
    #[test]
    fn a_window_of_an_unextracted_id_less_wall_is_top_level_and_reported() {
        let gml = format!(
            r#"{HEADER}<bldg:Building gml:id="b1">
<bldg:boundedBy><bldg:WallSurface>{wall}
<bldg:opening><bldg:Window gml:id="win1">{glass}</bldg:Window></bldg:opening>
</bldg:WallSurface></bldg:boundedBy>
</bldg:Building>{FOOTER}"#,
            wall = surface("lod2MultiSurface", 0),
            glass = surface("lod3MultiSurface", 1),
        );
        let features = read(&[("a.gml", &gml)], &["Building", "Window"], true, None);
        let id_of = |gml_id: &str| {
            features
                .iter()
                .find(|feature| gml_id_of(feature).as_deref() == Some(gml_id))
                .unwrap()
                .id
                .to_string()
        };
        let (building, window) = (id_of("b1"), id_of("win1"));

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(r#"<bldg:Building gml:id="b1"><bldg:lod2MultiSurface>"#),
            "{xml}"
        );
        assert!(!xml.contains("<bldg:WallSurface"), "{xml}");
        assert!(
            xml.contains(r#"<core:cityObjectMember><bldg:Window gml:id="win1">"#),
            "{xml}"
        );
        assert!(!xml.contains("_synid"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlNestedDataNotMatched),
            [building]
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlParentCannotHold),
            [window]
        );
        assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    }

    /// `HEADER` with the xlink and group namespaces declared too.
    fn header_with_groups() -> String {
        HEADER.replace(
            "xmlns:gml=",
            r#"xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:grp="http://www.opengis.net/citygml/cityobjectgroup/2.0" xmlns:gml="#,
        )
    }

    /// Building `b2`, whose part `p2` references room `r1`, and building `b1`
    /// holding `r1`, under 2.0, `b2` first unless `holder_first`.
    fn shared_room_2_0(holder_first: bool) -> String {
        let referencing = format!(
            r##"<bldg:Building gml:id="b2">{own}
<bldg:consistsOfBuildingPart><bldg:BuildingPart gml:id="p2"><bldg:interiorRoom xlink:href="#r1"/></bldg:BuildingPart></bldg:consistsOfBuildingPart>
</bldg:Building>"##,
            own = surface("lod2MultiSurface", 4),
        );
        let holding = format!(
            r#"<bldg:Building gml:id="b1">{own}
<bldg:interiorRoom><bldg:Room gml:id="r1"><bldg:function>office</bldg:function>{room}</bldg:Room></bldg:interiorRoom>
</bldg:Building>"#,
            own = surface("lod2MultiSurface", 0),
            room = surface("lod4MultiSurface", 1),
        );
        let (first, second) = if holder_first {
            (holding, referencing)
        } else {
            (referencing, holding)
        };
        format!(
            "{header}{first}</core:cityObjectMember>\n<core:cityObjectMember>{second}{FOOTER}",
            header = header_with_groups(),
        )
    }

    #[test]
    fn a_room_copy_under_2_0_is_kept_by_arrival() {
        // Under 2.0 copies placed alike are kept by arrival, so the room is
        // written in whichever building comes first, the referencing one
        // included. That misplacement is a defect; this pins that 2.0 output
        // does not depend on the 3.0 tie-break.
        for holder_first in [false, true] {
            let features = read(
                &[("cross.gml", &shared_room_2_0(holder_first))],
                &["bldg:Building", "bldg:Room"],
                true,
                None,
            );
            assert_eq!(features.len(), 4, "{holder_first}");

            let (xml, diagnostics) = write(features, json!({}));

            assert_eq!(
                xml.matches("<bldg:Room ").count(),
                1,
                "{holder_first}: {xml}"
            );
            let first = if holder_first { "b1" } else { "b2" };
            assert!(
                inside(
                    &xml,
                    &format!(r#"<bldg:Building gml:id="{first}""#),
                    "</bldg:Building>"
                )
                .contains(r#"<bldg:Room gml:id="r1">"#),
                "{holder_first}: {xml}"
            );
            assert!(
                !xml.contains(r##"xlink:href="#r1""##),
                "{holder_first}: {xml}"
            );
            assert_eq!(
                reported(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
                1,
                "{holder_first}"
            );
        }
    }

    #[test]
    fn a_group_listed_before_its_building_leaves_the_room_in_the_building() {
        // The PLATEAU underground building shape: a group naming a room of the
        // building and the building itself, both through xlinks, ahead of it.
        let gml = format!(
            r##"{header}<grp:CityObjectGroup gml:id="g1"><gml:name>floor</gml:name>
<grp:groupMember xlink:href="#r1"/>
<grp:parent xlink:href="#b1"/>
</grp:CityObjectGroup></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b1">{own}
<bldg:interiorRoom><bldg:Room gml:id="r1"><bldg:function>office</bldg:function>{room}</bldg:Room></bldg:interiorRoom>
</bldg:Building>{FOOTER}"##,
            header = header_with_groups(),
            own = surface("lod2MultiSurface", 0),
            room = surface("lod4MultiSurface", 1),
        );
        let features = read(&[("group.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            inside(&xml, r#"<bldg:Building gml:id="b1""#, "</bldg:Building>").contains(
                r#"<bldg:interiorRoom><bldg:Room gml:id="r1"><bldg:function>office</bldg:function><bldg:lod4MultiSurface>"#
            ),
            "{xml}"
        );
        assert_eq!(xml.matches("<bldg:Room ").count(), 1, "{xml}");
        // The group goes first, as in the source, linking forward to the room
        // and the building rather than holding copies of them.
        assert!(
            xml.contains(
                r##"<core:cityObjectMember><grp:CityObjectGroup gml:id="g1"><gml:name>floor</gml:name><grp:groupMember xlink:href="#r1"/><grp:parent xlink:href="#b1"/></grp:CityObjectGroup></core:cityObjectMember><core:cityObjectMember><bldg:Building gml:id="b1">"##
            ),
            "{xml}"
        );
        assert!(
            xml.contains(r#"xmlns:grp="http://www.opengis.net/citygml/cityobjectgroup/2.0""#),
            "{xml}"
        );
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 2, "{xml}");
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlParentCannotHold),
            0
        );
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            0
        );
        // A group is written without geometry of its own, and every link
        // resolves, so nothing is reported.
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        // Read back, the links resolve to the room and the building.
        let again = read(&[("written.gml", &xml)], &[], true, None);
        let group = again
            .iter()
            .find(|feature| gml_id_of(feature).as_deref() == Some("g1"))
            .unwrap();
        let member = group.get("grp:groupMember").unwrap();
        assert_eq!(
            serde_json::to_value(member).unwrap()["bldg:Room@gml:id"],
            "r1"
        );
        let parent = group.get("grp:parent").unwrap();
        assert_eq!(
            serde_json::to_value(parent).unwrap()["bldg:Building@gml:id"],
            "b1"
        );
    }

    /// A group naming room `r1` and building `b1`, then the building holding
    /// the room. `member` is the group member element, so a test can add a
    /// role or change the target.
    fn grouped_building(member: &str) -> String {
        format!(
            r##"{header}<grp:CityObjectGroup gml:id="g1"><gml:name>floor</gml:name>
{member}
<grp:parent xlink:href="#b1"/>
</grp:CityObjectGroup></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b1">{own}
<bldg:interiorRoom><bldg:Room gml:id="r1">{room}</bldg:Room></bldg:interiorRoom>
</bldg:Building>{FOOTER}"##,
            header = header_with_groups(),
            own = surface("lod2MultiSurface", 0),
            room = surface("lod4MultiSurface", 1),
        )
    }

    #[test]
    fn a_link_to_an_object_left_out_upstream_is_kept_and_reported() {
        let gml = grouped_building(r##"<grp:groupMember xlink:href="#r1"/>"##);
        let mut features = read(&[("group.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);
        // As if a filter had removed the building, and the room with it.
        features.truncate(1);
        let group = features[0].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        let body = inside(
            &xml,
            r#"<grp:CityObjectGroup gml:id="g1">"#,
            "</grp:CityObjectGroup>",
        );
        assert_eq!(
            body,
            r##"<gml:name>floor</gml:name><grp:groupMember xlink:href="#r1"/><grp:parent xlink:href="#b1"/>"##
        );
        // The group's feature carries its members' geometry, none of which is
        // written, so the document has no extent to declare.
        assert!(!xml.contains("<gml:boundedBy>"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlLinkTargetNotWritten),
            [group]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn an_id_a_kept_link_names_is_never_minted_for_another_object() {
        // The member is the id-less building's would-be id, bldg_1, and it is
        // not in the document, so the building is minted another id.
        let gml = format!(
            r##"{header}<grp:CityObjectGroup gml:id="g1"><grp:groupMember xlink:href="#bldg_1"/></grp:CityObjectGroup></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="bldg_1"><gml:name>gone</gml:name></bldg:Building></core:cityObjectMember>
<core:cityObjectMember><bldg:Building>{own}</bldg:Building>{FOOTER}"##,
            header = header_with_groups(),
            own = surface("lod2MultiSurface", 5),
        );
        let features = read(&[("group.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 3);

        let group = features[0].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        // bldg_1 had no geometry, so it is not written; the link stays.
        assert!(
            xml.contains(r##"<grp:groupMember xlink:href="#bldg_1"/>"##),
            "{xml}"
        );
        assert!(!xml.contains(r#"gml:id="bldg_1""#), "{xml}");
        assert!(xml.contains(r#"<bldg:Building gml:id="bldg_2">"#), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlLinkTargetNotWritten),
            [group]
        );
    }

    /// A `gml:id` two written objects hold resolves to neither.
    ///
    /// One source document's `gml:id`s are unique inside it, but a write joins
    /// several into one document, where two of them can carry the same one.
    /// The ids claimed up front were kept per source `gml:id`, first object
    /// wins, so the link was pointed at that first object: a link to the wrong
    /// element, written as confidently as a right one and with nothing said.
    /// It is kept as the source wrote it instead, as a link to an object the
    /// document does not write is, and reported.
    #[test]
    fn a_link_to_an_id_two_written_objects_hold_is_kept_and_reported() {
        // `1m` is not an NCName, so neither building is written under it and a
        // link resolved against the first would name a minted id.
        let group = format!(
            r##"{header}<grp:CityObjectGroup gml:id="g1"><grp:groupMember xlink:href="#1m"/></grp:CityObjectGroup></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="1m">{own}</bldg:Building>{FOOTER}"##,
            header = header_with_groups(),
            own = surface("lod2MultiSurface", 0),
        );
        let other = format!(
            r##"{header}<bldg:Building gml:id="1m">{own}</bldg:Building>{FOOTER}"##,
            header = header_with_groups(),
            own = surface("lod2MultiSurface", 7),
        );
        let features = read(&[("a.gml", &group), ("b.gml", &other)], &[], true, None);
        assert_eq!(features.len(), 3);
        let group_feature = features[0].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        // Both buildings are written, under ids of their own.
        assert!(xml.contains(r#"<bldg:Building gml:id="bldg_1m">"#), "{xml}");
        assert!(xml.contains(r#"<bldg:Building gml:id="bldg_1">"#), "{xml}");
        assert!(
            xml.contains(r##"<grp:groupMember xlink:href="#1m"/>"##),
            "{xml}"
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlLinkTargetAmbiguous),
            [group_feature]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    /// Neither object written from a shared `gml:id` keeps it, so the kept
    /// link names no element rather than whichever object was claimed first.
    #[test]
    fn an_id_two_written_objects_hold_is_written_for_neither() {
        use reearth_flow_types::CitygmlFeatureExt;

        let other = format!(
            r##"{HEADER}<bldg:Building gml:id="b1">{own}</bldg:Building>{FOOTER}"##,
            own = surface("lod2MultiSurface", 7),
        );
        let group = format!(
            r##"{header}<grp:CityObjectGroup gml:id="g1"><grp:groupMember xlink:href="#b1"/></grp:CityObjectGroup></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b1">{own}</bldg:Building>{FOOTER}"##,
            header = header_with_groups(),
            own = surface("lod2MultiSurface", 0),
        );
        // The other document is read first, so its building is claimed first.
        let features = read(&[("b.gml", &other), ("a.gml", &group)], &[], true, None);
        assert_eq!(features.len(), 3);
        let group_feature = features
            .iter()
            .find(|feature| feature.feature_type().as_deref() == Some("grp:CityObjectGroup"))
            .expect("the group is read")
            .id
            .to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert!(!xml.contains(r#"gml:id="b1""#), "{xml}");
        assert_eq!(xml.matches("<bldg:Building gml:id=").count(), 2, "{xml}");
        assert!(
            xml.contains(r##"<grp:groupMember xlink:href="#b1"/>"##),
            "{xml}"
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlLinkTargetAmbiguous),
            [group_feature]
        );
    }

    /// A data element keeps its source `gml:id` over an id the writer mints
    /// for an object, since links to it are never rewritten.
    #[test]
    fn a_minted_object_id_never_takes_an_address_id() {
        let gml = format!(
            r##"{HEADER}<bldg:Building>{own}</bldg:Building></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b2">{other}
<bldg:address><core:Address gml:id="bldg_1"><core:xalAddress><xAL:AddressDetails><xAL:Country><xAL:CountryName>Japan</xAL:CountryName></xAL:Country></xAL:AddressDetails></core:xalAddress></core:Address></bldg:address>
</bldg:Building>{FOOTER}"##,
            own = surface("lod2MultiSurface", 0),
            other = surface("lod2MultiSurface", 3),
        )
        .replace(
            "xmlns:gml=",
            r#"xmlns:xAL="urn:oasis:names:tc:ciq:xsdschema:xAL:2.0" xmlns:gml="#,
        );
        let features = read(&[("address.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);

        let (xml, _) = write(features, json!({}));

        assert!(xml.contains(r#"<core:Address gml:id="bldg_1">"#), "{xml}");
        assert!(xml.contains(r#"<bldg:Building gml:id="bldg_2">"#), "{xml}");
    }

    #[test]
    fn a_link_follows_the_id_its_target_is_written_under() {
        // `1r` is not an NCName, so the room is written under a generated id,
        // and the link names that id.
        let gml = grouped_building(r##"<grp:groupMember xlink:href="#1r"/>"##)
            .replace(r#"<bldg:Room gml:id="r1">"#, r#"<bldg:Room gml:id="1r">"#);
        let features = read(&[("group.gml", &gml)], &[], true, None);

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(r##"<grp:groupMember xlink:href="#room_1"/>"##),
            "{xml}"
        );
        assert!(xml.contains(r#"<bldg:Room gml:id="room_1">"#), "{xml}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_group_member_keeps_its_role() {
        let gml = grouped_building(r##"<grp:groupMember xlink:href="#r1"/>"##);
        let mut features = read(&[("group.gml", &gml)], &[], true, None);
        // The reader does not carry a reference property's own XML attributes,
        // so the member's `role` is set here as a reader that hoists it would
        // hand it over: a sibling of the property it sits on.
        features[0].insert(
            "grp:groupMember@role",
            reearth_flow_types::AttributeValue::String("office".to_string()),
        );
        let features = features;

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(r##"<grp:groupMember role="office" xlink:href="#r1"/>"##),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_member_the_reader_could_not_resolve_is_reported_empty() {
        // The reader drops an xlink:href that names nothing, so the member
        // reaches the writer with no target left to write.
        let gml = grouped_building(
            r##"<grp:groupMember xlink:href="#r1"/><grp:groupMember xlink:href="#gone"/>"##,
        );
        let features = read(&[("group.gml", &gml)], &[], true, None);
        let group = features[0].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert_eq!(xml.matches("<grp:groupMember ").count(), 1, "{xml}");
        assert!(!xml.contains("gone"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyValueNotWritten),
            [group]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn a_group_with_nothing_but_a_name_is_written() {
        let gml = format!(
            r#"{header}<grp:CityObjectGroup gml:id="g1"><gml:name>empty</gml:name></grp:CityObjectGroup>{FOOTER}"#,
            header = header_with_groups(),
        );
        let features = read(&[("group.gml", &gml)], &[], true, None);

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(r#"<core:cityObjectMember><grp:CityObjectGroup gml:id="g1"><gml:name>empty</gml:name></grp:CityObjectGroup></core:cityObjectMember>"#),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_document_without_a_group_does_not_declare_the_group_module() {
        let features = read(&[("building.gml", &building())], &[], true, None);

        let (xml, _) = write(features, json!({}));

        assert!(!xml.contains("xmlns:grp"), "{xml}");
        assert!(!xml.contains("cityObjectGroup.xsd"), "{xml}");
    }

    #[test]
    fn a_groups_own_geometry_is_written_back_as_read() {
        // The reader keeps grp:geometry in the attribute tree, as it reads
        // geometry only from lodN and tin properties, so it is written back
        // verbatim, coordinates as read.
        let gml = format!(
            r#"{header}<grp:CityObjectGroup gml:id="g1"><grp:geometry><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></grp:geometry></grp:CityObjectGroup>{FOOTER}"#,
            header = header_with_groups(),
        );
        let features = read(&[("group.gml", &gml)], &[], true, None);

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            xml.contains(r#"<grp:CityObjectGroup gml:id="g1"><grp:geometry><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList>"#),
            "{xml}"
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn walls_sharing_a_key_in_two_buildings_are_both_written() {
        let doc = |building: &str, z: u32| {
            format!(
                r#"{HEADER}<bldg:Building gml:id="{building}">
<bldg:boundedBy><bldg:WallSurface gml:id="w1">{wall}</bldg:WallSurface></bldg:boundedBy>
</bldg:Building>{FOOTER}"#,
                wall = surface("lod2MultiSurface", z),
            )
        };
        let features = read(
            &[("a.gml", &doc("b1", 0)), ("b.gml", &doc("b2", 3))],
            &[],
            true,
            None,
        );

        let (xml, diagnostics) = write(features, json!({}));

        // The second wall keeps its place and geometry under a generated id.
        for (building, wall, z) in [("b1", "w1", 0), ("b2", "wallsurface_1", 3)] {
            let body = inside(
                &xml,
                &format!(r#"<bldg:Building gml:id="{building}""#),
                "</bldg:Building>",
            );
            assert!(
                body.contains(&format!(
                    r#"<bldg:boundedBy><bldg:WallSurface gml:id="{wall}">"#
                )),
                "{xml}"
            );
            assert!(body.contains(&format!("<gml:posList>35 135 {z} ")), "{xml}");
        }
        assert_eq!(xml.matches(r#"gml:id="w1""#).count(), 1, "{xml}");
        let ids = gml_ids(&xml);
        let unique: HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "{ids:?}");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn a_document_read_twice_without_extract_tags_writes_its_building_once() {
        let doc = building().replace(
            r#"<bldg:Building gml:id="b1">"#,
            &format!(
                r#"<bldg:Building gml:id="b1">{}"#,
                surface("lod2MultiSurface", 5)
            ),
        );
        let features = read(&[("a.gml", &doc), ("a.gml", &doc)], &[], true, None);
        assert_eq!(features.len(), 2);
        let second = features[1].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        // The building's own, the wall's and the part's: one copy of each.
        assert_eq!(xml.matches("<bldg:lod2MultiSurface>").count(), 3, "{xml}");
        assert_eq!(xml.matches("<bldg:Building ").count(), 1, "{xml}");
        for id in ["b1", "w1", "win1", "p1"] {
            assert_eq!(
                xml.matches(&format!(r#"gml:id="{id}""#)).count(),
                1,
                "{id}: {xml}"
            );
        }
        let ids = gml_ids(&xml);
        let unique: HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "{ids:?}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            [second]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    #[test]
    fn a_geometry_less_feature_that_loses_only_a_nested_copy_is_reported_empty() {
        let gml = format!(
            r##"{HEADER}<bldg:Building gml:id="b1">
<bldg:consistsOfBuildingPart><bldg:BuildingPart gml:id="p1">{part}</bldg:BuildingPart></bldg:consistsOfBuildingPart>
</bldg:Building></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b2"><gml:name>no geometry</gml:name>
<bldg:consistsOfBuildingPart xlink:href="#p1"/>
</bldg:Building>{FOOTER}"##,
            part = surface("lod2MultiSurface", 0),
        )
        .replace(
            "xmlns:gml=",
            r#"xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:gml="#,
        );
        let features = read(&[("xlink.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);
        let b2 = features[1].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert_eq!(xml.matches(r#"gml:id="p1""#).count(), 1, "{xml}");
        assert!(!xml.contains(r#"gml:id="b2""#), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            std::slice::from_ref(&b2)
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyGeometry),
            [b2]
        );
    }

    #[test]
    fn an_extracted_room_stays_in_its_building_when_a_group_comes_first() {
        // The PLATEAU underground building shape read with extractTags: the
        // reader also extracts the room and the building from the group's
        // xlinks, ahead of the real ones, and those copies name the group, or
        // the building copy reached through it, as their parent.
        let gml = format!(
            r##"{header}<grp:CityObjectGroup gml:id="g1"><gml:name>floor</gml:name>
<grp:groupMember xlink:href="#r1"/>
<grp:parent xlink:href="#b1"/>
</grp:CityObjectGroup></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b1">{own}
<bldg:interiorRoom><bldg:Room gml:id="r1"><bldg:function>office</bldg:function>{room}</bldg:Room></bldg:interiorRoom>
</bldg:Building>{FOOTER}"##,
            header = header_with_groups(),
            own = surface("lod2MultiSurface", 0),
            room = surface("lod4MultiSurface", 1),
        );
        let features = read(&[("group.gml", &gml)], &["Building", "Room"], true, None);
        let document = |feature: &Feature| {
            feature
                .get(reearth_flow_types::CITYGML_ROOT_GML_ID_KEY)
                .and_then(|value| value.as_string())
        };
        let (through_group, real): (Vec<&Feature>, Vec<&Feature>) = features
            .iter()
            .partition(|feature| document(feature).as_deref() == Some("g1"));
        // The real building and room come after their copies from the group.
        assert_eq!(real.len(), 2, "{features:?}");
        assert!(!through_group.is_empty());
        let copies: HashSet<String> = through_group.iter().map(|f| f.id.to_string()).collect();
        let real: Vec<String> = real.iter().map(|f| f.id.to_string()).collect();
        assert!(copies.contains(&features[0].id.to_string()));

        let (xml, diagnostics) = write(features, json!({}));

        assert!(
            inside(&xml, r#"<bldg:Building gml:id="b1""#, "</bldg:Building>").contains(
                r#"<bldg:interiorRoom><bldg:Room gml:id="r1"><bldg:function>office</bldg:function><bldg:lod4MultiSurface>"#
            ),
            "{xml}"
        );
        assert_eq!(xml.matches("<bldg:Room ").count(), 1, "{xml}");
        assert_eq!(xml.matches("<bldg:Building ").count(), 1, "{xml}");
        assert_eq!(xml.matches("<core:cityObjectMember>").count(), 1, "{xml}");
        assert_eq!(
            reported(&diagnostics, ErrorCode::CitygmlParentNotFound),
            0,
            "{diagnostics:?}"
        );
        // Only the copies reached through the group are reported as copies.
        let duplicates = reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten);
        assert!(
            duplicates.iter().all(|id| copies.contains(id)),
            "{duplicates:?} {real:?}"
        );
        for id in &real {
            assert!(!duplicates.contains(id), "{duplicates:?} {real:?}");
        }
    }

    /// Building `b1` with geometry of its own and one id-less wall, the shape
    /// of the `hierarchy_idless` input.
    fn building_with_an_id_less_wall() -> String {
        format!(
            r#"{HEADER}<bldg:Building gml:id="b1">{own}
<bldg:boundedBy><bldg:WallSurface>{wall}</bldg:WallSurface></bldg:boundedBy>
</bldg:Building>{FOOTER}"#,
            own = surface("lod2MultiSurface", 5),
            wall = surface("lod2MultiSurface", 0),
        )
    }

    #[test]
    fn a_document_with_id_less_objects_read_twice_writes_its_building_once() {
        let doc = building_with_an_id_less_wall();
        let features = read(&[("a.gml", &doc), ("a.gml", &doc)], &[], true, None);
        assert_eq!(features.len(), 2);
        let first = features[0].id.to_string();
        let second = features[1].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        // The id-less wall's geometry goes on the building, which leaves the
        // wall with nothing to write.
        assert_eq!(xml.matches("<bldg:Building ").count(), 1, "{xml}");
        assert!(!xml.contains("<bldg:WallSurface"), "{xml}");
        assert_eq!(xml.matches("<bldg:lod2MultiSurface>").count(), 1, "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            [second]
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlNestedDataNotMatched),
            std::slice::from_ref(&first)
        );
        // The wall, read with nothing but its geometry, is an empty value.
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyValueNotWritten),
            [first]
        );
        assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
    }

    #[test]
    fn an_inlined_xlink_copy_holding_an_id_less_object_is_written_once() {
        let gml = format!(
            r##"{HEADER}<bldg:Building gml:id="b1">
<bldg:consistsOfBuildingPart><bldg:BuildingPart gml:id="p1">{part}
<bldg:boundedBy><bldg:WallSurface>{wall}</bldg:WallSurface></bldg:boundedBy>
</bldg:BuildingPart></bldg:consistsOfBuildingPart>
</bldg:Building></core:cityObjectMember>
<core:cityObjectMember><bldg:Building gml:id="b2">{own}
<bldg:consistsOfBuildingPart xlink:href="#p1"/>
</bldg:Building>{FOOTER}"##,
            part = surface("lod2MultiSurface", 0),
            wall = surface("lod2MultiSurface", 2),
            own = surface("lod2MultiSurface", 1),
        )
        .replace(
            "xmlns:gml=",
            r#"xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:gml="#,
        );
        let features = read(&[("xlink.gml", &gml)], &[], true, None);
        assert_eq!(features.len(), 2);
        let b1 = features[0].id.to_string();
        let b2 = features[1].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert_eq!(xml.matches("<bldg:BuildingPart ").count(), 1, "{xml}");
        // The id-less wall's geometry goes on its feature, b1, leaving the
        // wall nothing to write.
        assert!(!xml.contains("<bldg:WallSurface"), "{xml}");
        assert!(
            xml.contains(r#"<bldg:Building gml:id="b1"><bldg:lod2MultiSurface>"#),
            "{xml}"
        );
        assert!(
            inside(&xml, r#"<bldg:Building gml:id="b1""#, "</bldg:Building>")
                .contains(r#"<bldg:BuildingPart gml:id="p1">"#),
            "{xml}"
        );
        assert!(xml.contains(r#"<bldg:Building gml:id="b2">"#), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlDuplicateObjectNotWritten),
            std::slice::from_ref(&b2)
        );
        // The inlined copy's id-less wall cannot be told from the original,
        // so its geometry goes on b2 as well, and is reported there too.
        assert_eq!(
            inside(&xml, r#"<bldg:Building gml:id="b2""#, "</bldg:Building>")
                .matches("<gml:Polygon>")
                .count(),
            2,
            "{xml}"
        );
        let mut unmatched = reported_for(&diagnostics, ErrorCode::CitygmlNestedDataNotMatched);
        unmatched.sort();
        let mut both = vec![b1, b2.clone()];
        both.sort();
        assert_eq!(unmatched, both);
    }

    /// A terrain triangle that carried a material in its source (a polygon in a
    /// multi-surface, which can be a texture target) is written bare as a
    /// triangle patch and reported once, against its own feature.
    #[test]
    fn a_textured_terrain_is_written_bare_and_reported_once() {
        let gml = r##"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:gml="http://www.opengis.net/gml" xmlns:core="http://www.opengis.net/citygml/2.0" xmlns:dem="http://www.opengis.net/citygml/relief/2.0" xmlns:app="http://www.opengis.net/citygml/appearance/2.0">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:lowerCorner>35.0 135.0 0</gml:lowerCorner><gml:upperCorner>35.001 135.001 10</gml:upperCorner></gml:Envelope></gml:boundedBy>
<core:cityObjectMember><dem:TINRelief gml:id="t1"><dem:lod>1</dem:lod><dem:tin><gml:MultiSurface><gml:surfaceMember><gml:Polygon gml:id="p1"><gml:exterior><gml:LinearRing>
<gml:posList>35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0</gml:posList>
</gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></dem:tin>
<app:appearance><app:Appearance><app:surfaceDataMember><app:X3DMaterial><app:diffuseColor>0.5 0.5 0.5</app:diffuseColor><app:target>#p1</app:target></app:X3DMaterial></app:surfaceDataMember></app:Appearance></app:appearance>
</dem:TINRelief></core:cityObjectMember>
</core:CityModel>
"##;
        let features = read(&[("terrain.gml", gml)], &[], true, None);
        let terrain = features[0].id.to_string();

        let (xml, diagnostics) = write(features, json!({}));

        assert!(xml.contains("<dem:tin><gml:TriangulatedSurface"), "{xml}");
        assert!(!xml.contains("app:target"), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlTinAppearanceDropped),
            [terrain]
        );
    }

    /// One `dem:TINRelief` at `dem:lod` 1 whose terrain is the `posList`s given,
    /// one polygon each.
    fn terrain(polygons: &[&str]) -> String {
        let members: String = polygons
            .iter()
            .map(|pos| {
                format!(
                    "<gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>{pos}</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember>"
                )
            })
            .collect();
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:gml="http://www.opengis.net/gml" xmlns:core="http://www.opengis.net/citygml/2.0" xmlns:dem="http://www.opengis.net/citygml/relief/2.0">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:lowerCorner>35.0 135.0 0</gml:lowerCorner><gml:upperCorner>35.001 135.001 10</gml:upperCorner></gml:Envelope></gml:boundedBy>
<core:cityObjectMember><dem:TINRelief gml:id="t1"><dem:lod>1</dem:lod><dem:tin><gml:MultiSurface>{members}</gml:MultiSurface></dem:tin></dem:TINRelief></core:cityObjectMember>
</core:CityModel>
"#
        )
    }

    const TRIANGLE: &str = "35.0 135.0 0 35.0 135.001 0 35.001 135.0 0 35.0 135.0 0";
    const QUAD: &str = "35.0 135.0 0 35.0 135.001 0 35.001 135.001 0 35.001 135.0 0 35.0 135.0 0";

    /// A run whose only terrain is rejected writes no document, and the
    /// feature is told why alongside being reported empty.
    #[test]
    fn terrain_with_only_quads_writes_no_document_and_reports_why() {
        let features = read(&[("terrain.gml", &terrain(&[QUAD]))], &[], true, None);
        let id = features[0].id.to_string();

        let diagnostics = write_nothing(features, json!({}));

        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlTinNotTriangles),
            std::slice::from_ref(&id)
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyGeometry),
            [id]
        );
    }

    /// Review Focus 3: terrain `lodFilter` removed had nothing wrong with it,
    /// so it is only reported empty.
    /// Write `features` through `factory` into `dir`, with the terrain among
    /// them naming `dir/codelists/Names.xml` as its `gml:name` code space, and
    /// return every staged codelist file.
    fn stage_terrain_codelist(
        factory: CityGmlWriterFactory,
        dir: &std::path::Path,
        mut features: Vec<Feature>,
    ) -> Vec<String> {
        use reearth_flow_types::AttributeValue;

        std::fs::create_dir(dir.join("codelists")).unwrap();
        std::fs::write(dir.join("codelists/Names.xml"), "<gml:Dictionary/>\n").unwrap();
        let terrain = features
            .iter_mut()
            .find(|feature| {
                feature
                    .get(reearth_flow_types::CITYGML_FEATURE_TYPE_KEY)
                    .and_then(|value| value.as_string())
                    .as_deref()
                    == Some("dem:TINRelief")
            })
            .unwrap();
        terrain.insert("gml:name", AttributeValue::String("hill".into()));
        terrain.insert(
            "gml:name@codeSpace",
            AttributeValue::String(format!("file://{}/codelists/Names.xml", dir.display())),
        );
        let ctx = context(dir, Some(diagnostics()));
        let with: HashMap<String, Value> = HashMap::from([(
            "output".to_string(),
            json!({"type": "string", "value": "out/city.gml"}),
        )]);
        run_as(factory, &ctx, with, features).unwrap();
        let mut staged: Vec<String> = std::fs::read_dir(dir.join("out"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name != "city.gml")
            .collect();
        staged.sort();
        staged
    }

    #[test]
    fn terrain_left_out_of_3_0_stages_no_codelist() {
        let mut features = read_as(
            CityGmlVersion::V3,
            &[("terrain.gml", &terrain_3_0())],
            &[],
            true,
            None,
        );
        features.extend(one_lod2_building());
        let tmp = tempdir().unwrap();

        let staged = stage_terrain_codelist(CityGmlWriterFactory::V3, tmp.path(), features);

        assert!(staged.is_empty(), "{staged:?}");
    }

    #[test]
    fn terrain_written_in_2_0_stages_its_codelist() {
        let mut features = read(&[("terrain.gml", &terrain(&[TRIANGLE]))], &[], true, None);
        features.extend(one_lod2_building());
        let tmp = tempdir().unwrap();

        let staged = stage_terrain_codelist(CityGmlWriterFactory::V2, tmp.path(), features);

        assert_eq!(staged, ["city_codelists"]);
        assert!(tmp.path().join("out/city_codelists/Names.xml").exists());
    }

    #[test]
    fn terrain_filtered_by_lod_reports_only_empty_geometry() {
        let features = read(&[("terrain.gml", &terrain(&[TRIANGLE]))], &[], true, None);
        let id = features[0].id.to_string();

        let diagnostics = write_nothing(features, json!({"lodFilter": [2]}));

        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyGeometry),
            [id]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    /// A relief feature `rf1` holding `t1` at `dem:lod` 1 with one triangle, and
    /// `t2` at `dem:lod` `t2_lod` whose terrain is `t2_pos`.
    fn relief_feature(t2_lod: u8, t2_pos: &str) -> String {
        let tin = |id: &str, lod: u8, pos: &str| {
            format!(
                "<dem:reliefComponent><dem:TINRelief gml:id=\"{id}\"><dem:lod>{lod}</dem:lod><dem:tin><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>{pos}</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></dem:tin></dem:TINRelief></dem:reliefComponent>"
            )
        };
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:gml="http://www.opengis.net/gml" xmlns:core="http://www.opengis.net/citygml/2.0" xmlns:dem="http://www.opengis.net/citygml/relief/2.0">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:lowerCorner>35.0 135.0 0</gml:lowerCorner><gml:upperCorner>35.001 135.001 10</gml:upperCorner></gml:Envelope></gml:boundedBy>
<core:cityObjectMember><dem:ReliefFeature gml:id="rf1"><dem:lod>1</dem:lod>{t1}{t2}</dem:ReliefFeature></core:cityObjectMember>
</core:CityModel>
"#,
            t1 = tin("t1", 1, TRIANGLE),
            t2 = tin("t2", t2_lod, t2_pos),
        )
    }

    /// Each component read as its own feature, joined back under `rf1`;
    /// returns them and `t2`'s feature id.
    fn relief_features(t2_lod: u8, t2_pos: &str) -> (Vec<Feature>, String) {
        let features = read(
            &[("relief.gml", &relief_feature(t2_lod, t2_pos))],
            &["ReliefFeature", "TINRelief"],
            true,
            None,
        );
        assert_eq!(features.len(), 3);
        let t2 = features
            .iter()
            .find(|feature| gml_id_of(feature).as_deref() == Some("t2"))
            .unwrap()
            .id
            .to_string();
        (features, t2)
    }

    /// A component `lodFilter` emptied inside a relief feature that is still
    /// written is reported empty, not lost without a word.
    #[test]
    fn a_component_filtered_out_of_a_written_relief_feature_is_reported_empty() {
        let (features, t2) = relief_features(2, TRIANGLE);

        let (xml, diagnostics) = write(features, json!({"lodFilter": [1]}));

        assert!(xml.contains(r#"<dem:TINRelief gml:id="t1">"#), "{xml}");
        assert!(!xml.contains(r#"gml:id="t2""#), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyGeometry),
            [t2]
        );
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    }

    /// A component rejected inside a relief feature that is still written is
    /// told why, and reported empty.
    #[test]
    fn a_component_rejected_from_a_written_relief_feature_reports_why_and_empty() {
        let (features, t2) = relief_features(1, QUAD);

        let (xml, diagnostics) = write(features, json!({}));

        assert!(xml.contains(r#"<dem:TINRelief gml:id="t1">"#), "{xml}");
        assert!(!xml.contains(r#"gml:id="t2""#), "{xml}");
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlTinNotTriangles),
            std::slice::from_ref(&t2)
        );
        assert_eq!(
            reported_for(&diagnostics, ErrorCode::CitygmlEmptyGeometry),
            [t2]
        );
    }
}

#[cfg(test)]
mod archive_tests {
    use std::collections::HashMap;
    use std::io::{Cursor, Read};
    use std::path::Path;

    use pretty_assertions::assert_eq;
    use reearth_flow_diagnostics::{Diagnostic, ErrorCode};
    use reearth_flow_runtime::errors::BoxedError;
    use reearth_flow_runtime::event::EventHub;
    use reearth_flow_runtime::executor_operation::{ExecutorContext, NodeContext};
    use reearth_flow_runtime::node::{FEATURES_PORT, SinkFactory};
    use reearth_flow_types::Feature;
    use serde_json::{Value, json};
    use tempfile::{TempDir, tempdir};

    use super::CityGmlWriterFactory;
    #[cfg(feature = "new-geometry")]
    use super::ade_schemas_tests::run_as;
    use super::ade_schemas_tests::{context, run_with};
    use super::attributes_tests::classified_building;

    /// A one-triangle generic object painted with the image at `texture`.
    #[cfg(not(feature = "new-geometry"))]
    fn textured(texture: &str) -> Feature {
        use reearth_flow_geometry::types::coordinate::{Coordinate, Coordinate3D};
        use reearth_flow_geometry::types::line_string::{LineString2D, LineString3D};
        use reearth_flow_geometry::types::multi_polygon::MultiPolygon2D;
        use reearth_flow_geometry::types::no_value::NoValue;
        use reearth_flow_geometry::types::polygon::{Polygon2D, Polygon3D};
        use reearth_flow_types::geometry::{
            CityGmlGeometry, GeometryType, GeometryValue, GmlGeometry,
        };
        use reearth_flow_types::material::Texture;
        use reearth_flow_types::{Attributes, Geometry};

        let ring = LineString3D::new(vec![
            Coordinate3D::new__(139.0, 35.0, 0.0),
            Coordinate3D::new__(139.1, 35.0, 0.0),
            Coordinate3D::new__(139.0, 35.1, 0.0),
            Coordinate3D::new__(139.0, 35.0, 0.0),
        ]);
        let mut surface = GmlGeometry::new(GeometryType::Surface, Some(0));
        surface.polygons.push(Polygon3D::new(ring, vec![]));
        surface.len = 1;
        let uv = LineString2D::new(
            [[0.0, 0.0], [1.0, 0.0], [0.5, 1.0], [0.0, 0.0]]
                .into_iter()
                .map(Coordinate::<f64, NoValue>::from)
                .collect(),
        );
        let geometry = CityGmlGeometry {
            polygon_textures: vec![Some(0)],
            polygon_uvs: MultiPolygon2D::new(vec![Polygon2D::new(uv, vec![])]),
            ..CityGmlGeometry::new(
                vec![surface],
                vec![],
                vec![Texture {
                    uri: url::Url::parse(texture).unwrap(),
                }],
            )
        };
        Feature::new_with_attributes_and_geometry(
            Attributes::new(),
            Geometry::new_with(6697, GeometryValue::CityGmlGeometry(geometry)),
        )
    }

    /// A one-triangle generic object painted with the image at `texture`.
    #[cfg(feature = "new-geometry")]
    fn textured(texture: &str) -> Feature {
        use std::str::FromStr;
        use std::sync::Arc;

        use reearth_flow_common::uri::Uri;
        use reearth_flow_geometry::appearance::{
            ChannelId, Material, PhongMaterial, Raster, Sampler, Texture, ThemeId, UvSource,
        };
        use reearth_flow_geometry::coordinate::{CoordinateFrame, EpsgCode};
        use reearth_flow_geometry::polygon::Polygon3D;
        use reearth_flow_geometry::{Euclidean3DGeometry, Geometry};

        let mut polygon = Polygon3D::from_rings(
            CoordinateFrame::Crs(EpsgCode::new(6697)),
            vec![
                [35.0, 139.0, 0.0],
                [35.1, 139.0, 0.0],
                [35.0, 139.1, 0.0],
                [35.0, 139.0, 0.0],
            ],
            Vec::<Vec<[f64; 3]>>::new(),
        );
        polygon
            .set_appearance(
                ThemeId(Arc::from("rgbTexture")),
                Material::Phong(PhongMaterial {
                    diffuse: [0.5, 0.5, 0.5],
                    specular: [0.0; 3],
                    emissive: [0.0; 3],
                    ambient_intensity: 0.5,
                    shininess: 0.0,
                    transparency: 0.0,
                    diffuse_map: Some(Texture {
                        raster: Arc::new(Raster::Uri(Uri::from_str(texture).unwrap())),
                        sampler: Sampler::default(),
                        transform: None,
                        uv_channel: ChannelId::default(),
                    }),
                    emissive_map: None,
                    normal_map: None,
                }),
                Some(UvSource::Explicit(
                    vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0], [0.0, 0.0]].into_boxed_slice(),
                )),
            )
            .unwrap();
        Feature::from(Geometry::Euclidean3D(Euclidean3DGeometry::Polygon(
            Box::new(polygon),
        )))
    }

    fn literal(value: &str) -> Value {
        json!({ "type": "string", "value": value })
    }

    fn with(output: &str, archive_path: Option<&str>) -> HashMap<String, Value> {
        with_codes(literal(output), archive_path.map(literal))
    }

    fn expression(value: &str) -> Value {
        json!({ "type": "flowExpr", "value": value })
    }

    fn with_codes(output: Value, archive_path: Option<Value>) -> HashMap<String, Value> {
        let mut with: HashMap<String, Value> = [("output".to_string(), output)].into();
        if let Some(archive_path) = archive_path {
            with.insert("pathInArchive".to_string(), archive_path);
        }
        with
    }

    /// `feature` with `_meshcode` set to `meshcode`.
    fn in_mesh(mut feature: Feature, meshcode: &str) -> Feature {
        feature.insert(
            "_meshcode",
            reearth_flow_types::AttributeValue::String(meshcode.to_string()),
        );
        feature
    }

    /// The PLATEAU layout: one document per mesh under `udx/bldg/`.
    const MESH_ENTRY: &str = r#""udx/bldg/" + attributes["_meshcode"] + "_bldg_6697_op.gml""#;

    /// A temp directory with the sandbox at `out/`, and a source image and
    /// codelist outside it.
    struct Job {
        dir: TempDir,
        ctx: NodeContext,
    }

    impl Job {
        fn new() -> Self {
            let dir = tempdir().unwrap();
            std::fs::create_dir_all(dir.path().join("out")).unwrap();
            std::fs::create_dir_all(dir.path().join("src")).unwrap();
            std::fs::write(dir.path().join("src/wall.png"), b"png bytes").unwrap();
            std::fs::write(
                dir.path().join("src/Building_class.xml"),
                "<gml:Dictionary>3001</gml:Dictionary>\n",
            )
            .unwrap();
            let ctx = context(&dir.path().join("out"), None);
            Self { dir, ctx }
        }

        fn source(&self, name: &str) -> String {
            format!("file://{}/src/{name}", self.dir.path().display())
        }

        fn sandbox(&self) -> std::path::PathBuf {
            self.dir.path().join("out")
        }

        fn run(&self, with: HashMap<String, Value>, features: Vec<Feature>) {
            run_with(&self.ctx, with, features).unwrap();
        }

        /// Every entry of the archive at `path` under the sandbox, by name.
        fn archive(&self, path: &str) -> Vec<(String, Vec<u8>)> {
            let bytes = std::fs::read(self.sandbox().join(path)).unwrap();
            let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
            let mut entries: Vec<(String, Vec<u8>)> = (0..archive.len())
                .map(|i| {
                    let mut entry = archive.by_index(i).unwrap();
                    let mut content = Vec::new();
                    entry.read_to_end(&mut content).unwrap();
                    (entry.name().unwrap().to_string(), content)
                })
                .collect();
            entries.sort();
            entries
        }

        /// The archive's entry names in the order they were written.
        fn archive_order(&self, path: &str) -> Vec<String> {
            let bytes = std::fs::read(self.sandbox().join(path)).unwrap();
            let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
            (0..archive.len())
                .map(|i| archive.by_index(i).unwrap().name().unwrap().to_string())
                .collect()
        }

        /// Every file under the sandbox, relative to it.
        fn sandbox_files(&self) -> Vec<String> {
            fn walk(root: &Path, dir: &Path, files: &mut Vec<String>) {
                for entry in std::fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        walk(root, &path, files);
                    } else {
                        let relative = path.strip_prefix(root).unwrap();
                        files.push(relative.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
            let mut files = Vec::new();
            walk(&self.sandbox(), &self.sandbox(), &mut files);
            files.sort();
            files
        }
    }

    fn names(entries: &[(String, Vec<u8>)]) -> Vec<&str> {
        entries.iter().map(|(name, _)| name.as_str()).collect()
    }

    fn entry<'a>(entries: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
        entries
            .iter()
            .find(|(entry, _)| entry == name)
            .map(|(_, content)| content.as_slice())
            .unwrap_or_else(|| panic!("no `{name}` in {:?}", names(entries)))
    }

    /// Fails on anything that is not well-formed XML.
    fn assert_well_formed(xml: &[u8]) {
        let mut reader = quick_xml::Reader::from_reader(xml);
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(quick_xml::events::Event::Eof) => break,
                Ok(_) => buf.clear(),
                Err(e) => panic!("the document does not parse: {e}"),
            }
        }
    }

    #[test]
    fn a_zip_output_holds_the_document_at_its_path_in_the_archive() {
        let job = Job::new();

        job.run(
            with("bunkyo.zip", Some("udx/bldg/x.gml")),
            vec![classified_building("3001")],
        );

        let entries = job.archive("bunkyo.zip");
        assert_eq!(names(&entries), ["udx/bldg/x.gml"]);
        let gml = entry(&entries, "udx/bldg/x.gml");
        assert_well_formed(gml);
        assert!(String::from_utf8_lossy(gml).contains("<bldg:Building"));
        assert_eq!(job.sandbox_files(), ["bunkyo.zip"]);
    }

    #[test]
    fn textures_go_into_the_archive_beside_the_document() {
        let job = Job::new();

        job.run(
            with("bunkyo.zip", Some("udx/bldg/x.gml")),
            vec![textured(&job.source("wall.png"))],
        );

        let entries = job.archive("bunkyo.zip");
        assert_eq!(
            names(&entries),
            ["udx/bldg/x.gml", "udx/bldg/x_appearance/wall.png"]
        );
        assert_eq!(
            entry(&entries, "udx/bldg/x_appearance/wall.png"),
            b"png bytes"
        );
        let gml = String::from_utf8_lossy(entry(&entries, "udx/bldg/x.gml")).into_owned();
        assert!(
            gml.contains("<app:imageURI>x_appearance/wall.png</app:imageURI>"),
            "{gml}"
        );
        // Nothing staged lands outside the archive.
        assert_eq!(job.sandbox_files(), ["bunkyo.zip"]);
    }

    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_3_0_texture_goes_into_the_archive() {
        let job = Job::new();

        run_as(
            CityGmlWriterFactory::V3,
            &job.ctx,
            with("bunkyo.zip", Some("udx/bldg/x.gml")),
            vec![textured(&job.source("wall.png"))],
        )
        .unwrap();

        let entries = job.archive("bunkyo.zip");
        assert_eq!(
            names(&entries),
            ["udx/bldg/x.gml", "udx/bldg/x_appearance/wall.png"]
        );
        assert_eq!(
            entry(&entries, "udx/bldg/x_appearance/wall.png"),
            b"png bytes"
        );
        let gml = String::from_utf8_lossy(entry(&entries, "udx/bldg/x.gml")).into_owned();
        assert!(gml.contains("<core:appearanceMember>"), "{gml}");
        assert!(
            gml.contains("<app:imageURI>x_appearance/wall.png</app:imageURI>"),
            "{gml}"
        );
        assert_eq!(job.sandbox_files(), ["bunkyo.zip"]);
    }

    #[test]
    fn codelists_go_into_the_archive_beside_the_document() {
        let job = Job::new();

        job.run(
            with("bunkyo.zip", Some("udx/bldg/x.gml")),
            vec![classified_building(&job.source("Building_class.xml"))],
        );

        let entries = job.archive("bunkyo.zip");
        assert_eq!(
            names(&entries),
            ["udx/bldg/x.gml", "udx/bldg/x_codelists/Building_class.xml"]
        );
        assert_eq!(
            entry(&entries, "udx/bldg/x_codelists/Building_class.xml"),
            b"<gml:Dictionary>3001</gml:Dictionary>\n"
        );
        let gml = String::from_utf8_lossy(entry(&entries, "udx/bldg/x.gml")).into_owned();
        assert!(
            gml.contains(r#"codeSpace="x_codelists/Building_class.xml""#),
            "{gml}"
        );
        assert_eq!(job.sandbox_files(), ["bunkyo.zip"]);
    }

    /// A local archive is built beside its file and moved onto it, with its
    /// staged files, rather than read back and written through storage.
    #[test]
    fn a_local_zip_output_is_not_written_through_storage() {
        let job = Job::new();
        let before = crate::output::writes_on_this_thread();

        job.run(
            with("out/bunkyo.zip", Some("udx/bldg/x.gml")),
            vec![
                textured(&job.source("wall.png")),
                classified_building(&job.source("Building_class.xml")),
            ],
        );

        assert_eq!(crate::output::writes_on_this_thread(), before);
        assert_eq!(
            names(&job.archive("out/bunkyo.zip")),
            [
                "udx/bldg/x.gml",
                "udx/bldg/x_appearance/wall.png",
                "udx/bldg/x_codelists/Building_class.xml",
            ]
        );
        // No temporary file is left beside it.
        assert_eq!(job.sandbox_files(), ["out/bunkyo.zip"]);
    }

    /// Storage that is not a local folder takes the finished archive in one
    /// write.
    #[test]
    fn a_zip_output_elsewhere_is_written_through_storage_once() {
        use std::str::FromStr;

        use reearth_flow_common::uri::Uri;

        let job = Job::new();
        let ctx = NodeContext {
            sandbox_root: Uri::from_str("ram:///jobs/archive/").unwrap(),
            ..job.ctx.clone()
        };
        let before = crate::output::writes_on_this_thread();

        run_with(
            &ctx,
            with("bunkyo.zip", Some("udx/bldg/x.gml")),
            vec![classified_building(&job.source("Building_class.xml"))],
        )
        .unwrap();

        assert_eq!(crate::output::writes_on_this_thread(), before + 1);
        let output = Uri::from_str("ram:///jobs/archive/bunkyo.zip").unwrap();
        let bytes = ctx
            .storage_resolver
            .resolve(&output)
            .unwrap()
            .get_sync(output.path().as_path())
            .unwrap();
        let archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut names: Vec<String> = archive
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["udx/bldg/x.gml", "udx/bldg/x_codelists/Building_class.xml"]
        );
    }

    #[test]
    fn without_a_path_in_archive_the_document_is_named_after_the_archive() {
        let job = Job::new();

        job.run(
            with("out/13105_bunkyo-ku_bldg.ZIP", None),
            vec![textured(&job.source("wall.png"))],
        );

        let entries = job.archive("out/13105_bunkyo-ku_bldg.ZIP");
        assert_eq!(
            names(&entries),
            [
                "13105_bunkyo-ku_bldg.gml",
                "13105_bunkyo-ku_bldg_appearance/wall.png"
            ]
        );
    }

    /// The archive holds the very document a loose write produces, so every
    /// relative reference in it resolves the same way inside the archive.
    #[test]
    fn the_archived_document_is_the_loose_document() {
        let loose = Job::new();
        loose.run(
            with("x.gml", None),
            vec![
                textured(&loose.source("wall.png")),
                classified_building(&loose.source("Building_class.xml")),
            ],
        );
        let archived = Job::new();
        archived.run(
            with("x.zip", None),
            vec![
                textured(&archived.source("wall.png")),
                classified_building(&archived.source("Building_class.xml")),
            ],
        );

        assert_eq!(
            loose.sandbox_files(),
            [
                "x.gml",
                "x_appearance/wall.png",
                "x_codelists/Building_class.xml"
            ]
        );
        let entries = archived.archive("x.zip");
        assert_eq!(
            names(&entries),
            [
                "x.gml",
                "x_appearance/wall.png",
                "x_codelists/Building_class.xml"
            ]
        );
        for name in names(&entries) {
            assert_eq!(
                String::from_utf8_lossy(entry(&entries, name)),
                String::from_utf8_lossy(&std::fs::read(loose.sandbox().join(name)).unwrap()),
                "{name}"
            );
        }
    }

    #[test]
    fn each_mesh_is_a_document_with_its_own_folders_in_one_archive() {
        let job = Job::new();

        job.run(
            with_codes(
                literal("13105_bunkyo-ku_bldg.zip"),
                Some(expression(MESH_ENTRY)),
            ),
            vec![
                in_mesh(textured(&job.source("wall.png")), "53394640"),
                in_mesh(textured(&job.source("wall.png")), "53394641"),
            ],
        );

        let entries = job.archive("13105_bunkyo-ku_bldg.zip");
        assert_eq!(
            names(&entries),
            [
                "udx/bldg/53394640_bldg_6697_op.gml",
                "udx/bldg/53394640_bldg_6697_op_appearance/wall.png",
                "udx/bldg/53394641_bldg_6697_op.gml",
                "udx/bldg/53394641_bldg_6697_op_appearance/wall.png",
            ]
        );
        for mesh in ["53394640", "53394641"] {
            let gml = entry(&entries, &format!("udx/bldg/{mesh}_bldg_6697_op.gml"));
            assert_well_formed(gml);
            let gml = String::from_utf8_lossy(gml);
            assert_eq!(gml.matches("<core:cityObjectMember>").count(), 1, "{gml}");
            assert!(
                gml.contains(&format!(
                    "<app:imageURI>{mesh}_bldg_6697_op_appearance/wall.png</app:imageURI>"
                )),
                "{gml}"
            );
        }
        assert_eq!(job.sandbox_files(), ["13105_bunkyo-ku_bldg.zip"]);
    }

    #[test]
    fn documents_are_written_in_path_order_whatever_order_features_arrive_in() {
        let job = Job::new();

        job.run(
            with_codes(literal("x.zip"), Some(expression(MESH_ENTRY))),
            vec![
                in_mesh(textured(&job.source("wall.png")), "b"),
                in_mesh(textured(&job.source("wall.png")), "a"),
            ],
        );

        assert_eq!(
            job.archive_order("x.zip"),
            [
                "udx/bldg/a_bldg_6697_op_appearance/wall.png",
                "udx/bldg/a_bldg_6697_op.gml",
                "udx/bldg/b_bldg_6697_op_appearance/wall.png",
                "udx/bldg/b_bldg_6697_op.gml",
            ]
        );
    }

    #[test]
    fn a_loose_output_is_split_by_attribute_too() {
        let job = Job::new();

        job.run(
            with_codes(
                expression(r#""bldg/" + attributes["_meshcode"] + ".gml""#),
                None,
            ),
            vec![
                in_mesh(textured(&job.source("wall.png")), "53394640"),
                in_mesh(textured(&job.source("wall.png")), "53394641"),
                in_mesh(textured(&job.source("wall.png")), "53394640"),
            ],
        );

        assert_eq!(
            job.sandbox_files(),
            [
                "bldg/53394640.gml",
                "bldg/53394640_appearance/wall.png",
                "bldg/53394641.gml",
                "bldg/53394641_appearance/wall.png",
            ]
        );
        let gml = std::fs::read_to_string(job.sandbox().join("bldg/53394640.gml")).unwrap();
        assert_eq!(gml.matches("<core:cityObjectMember>").count(), 2, "{gml}");
    }

    #[test]
    fn documents_that_would_share_staged_folders_fail_before_any_write() {
        let job = Job::new();

        let error = run_with(
            &job.ctx,
            with_codes(
                literal("x.zip"),
                Some(expression(r#""udx/a." + attributes["_meshcode"]"#)),
            ),
            vec![
                in_mesh(textured(&job.source("wall.png")), "gml"),
                in_mesh(textured(&job.source("wall.png")), "xml"),
            ],
        )
        .unwrap_err();

        assert!(error.contains("would share"), "{error}");
        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    #[test]
    fn a_document_inside_another_documents_staged_folder_fails_before_any_write() {
        let job = Job::new();

        let error = run_with(
            &job.ctx,
            with_codes(expression(r#"attributes["_meshcode"]"#), None),
            vec![
                in_mesh(textured(&job.source("wall.png")), "a.gml"),
                in_mesh(textured(&job.source("wall.png")), "a_appearance/b.gml"),
            ],
        )
        .unwrap_err();

        assert!(error.contains("is inside the folder"), "{error}");
        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    #[test]
    fn a_path_that_cannot_be_evaluated_for_a_feature_fails_the_run() {
        let job = Job::new();

        let error = run_with(
            &job.ctx,
            with_codes(literal("x.zip"), Some(expression(MESH_ENTRY))),
            vec![textured(&job.source("wall.png"))],
        )
        .unwrap_err();

        assert!(error.contains("Path in Archive"), "{error}");
        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    #[test]
    fn a_feature_whose_path_leaves_the_archive_fails_the_run() {
        let job = Job::new();

        let error = run_with(
            &job.ctx,
            with_codes(
                literal("x.zip"),
                Some(expression(r#""../" + attributes["_meshcode"] + ".gml""#)),
            ),
            vec![in_mesh(textured(&job.source("wall.png")), "a")],
        )
        .unwrap_err();

        assert!(error.contains("Path in Archive"), "{error}");
        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    /// `feature` with `_out` set to `output`.
    fn to_output(mut feature: Feature, output: &str) -> Feature {
        feature.insert(
            "_out",
            reearth_flow_types::AttributeValue::String(output.to_string()),
        );
        feature
    }

    /// Run the sink as the runtime does: every feature is processed whether
    /// or not one before it failed, and `finish` is called anyway. The errors
    /// `process` returned, and what `finish` returned.
    fn run_through(
        ctx: &NodeContext,
        with: HashMap<String, Value>,
        features: Vec<Feature>,
    ) -> (Vec<BoxedError>, Result<(), BoxedError>) {
        let mut sink = CityGmlWriterFactory::V2
            .build(
                ctx.clone(),
                EventHub::new(10),
                "CityGML Writer".to_string(),
                Some(with),
            )
            .unwrap();
        let errors = features
            .into_iter()
            .filter_map(|feature| {
                sink.process(ExecutorContext::new_with_node_context_feature_and_port(
                    ctx,
                    feature,
                    FEATURES_PORT.clone(),
                ))
                .err()
            })
            .collect();
        (errors, sink.finish(ctx.clone()))
    }

    fn code_of(error: &BoxedError) -> Option<ErrorCode> {
        error
            .downcast_ref::<Diagnostic>()
            .map(|diagnostic| diagnostic.code)
    }

    #[test]
    fn a_top_level_feature_whose_path_cannot_be_evaluated_fails_before_any_write() {
        let job = Job::new();

        let (errors, finished) = run_through(
            &job.ctx,
            with_codes(literal("x.zip"), Some(expression(MESH_ENTRY))),
            vec![
                in_mesh(textured(&job.source("wall.png")), "a"),
                textured(&job.source("wall.png")),
            ],
        );

        assert!(errors.is_empty());
        assert_eq!(
            code_of(&finished.unwrap_err()),
            Some(ErrorCode::ExprEvaluationFailed)
        );
        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    #[test]
    fn a_top_level_feature_whose_path_cannot_be_written_fails_before_any_write() {
        let job = Job::new();

        let (errors, finished) = run_through(
            &job.ctx,
            with_codes(
                literal("x.zip"),
                Some(expression(r#""../" + attributes["_meshcode"] + ".gml""#)),
            ),
            vec![
                in_mesh(textured(&job.source("wall.png")), "a"),
                in_mesh(textured(&job.source("wall.png")), "c"),
            ],
        );

        assert!(errors.is_empty());
        assert_eq!(
            code_of(&finished.unwrap_err()),
            Some(ErrorCode::CitygmlInvalidOutputPath)
        );
        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    #[test]
    fn an_output_file_that_leaves_the_output_folder_is_reported_for_its_feature() {
        let job = Job::new();

        let (errors, finished) = run_through(
            &job.ctx,
            with_codes(
                expression(r#""../" + attributes["_meshcode"] + ".gml""#),
                None,
            ),
            vec![in_mesh(classified_building("3001"), "a")],
        );

        assert!(errors.is_empty());
        let error = finished.unwrap_err();
        assert_eq!(code_of(&error), Some(ErrorCode::CitygmlInvalidOutputPath));
        assert!(error.to_string().contains("Output File"), "{error}");
        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    #[test]
    fn a_path_error_demoted_below_fatal_leaves_its_feature_out() {
        use reearth_flow_diagnostics::{
            Disposition, DispositionPolicy, OverrideInput, PolicyInput,
        };
        use reearth_flow_runtime::diagnostics::NodeDiagnosticsHandle;
        use reearth_flow_runtime::node::NodeHandle;

        let job = Job::new();
        let policy = DispositionPolicy::compile(PolicyInput {
            overrides: vec![OverrideInput {
                node: Some("n1".to_string()),
                code: Some("expr.evaluation_failed".to_string()),
                category: None,
                disposition: Disposition::WarnDrop,
            }],
            ..Default::default()
        })
        .unwrap();
        let handle = std::sync::Arc::new(NodeDiagnosticsHandle::new(
            "n1".to_string(),
            NodeHandle::for_test("n1"),
            "writer".into(),
            "CityGML Writer".into(),
            std::sync::Arc::default(),
            std::sync::Arc::new(policy),
            true,
        ));
        let ctx = context(&job.sandbox(), Some(handle.clone()));

        let (errors, finished) = run_through(
            &ctx,
            with_codes(literal("x.zip"), Some(expression(MESH_ENTRY))),
            vec![
                in_mesh(classified_building("3001"), "a"),
                classified_building("3001"),
            ],
        );

        assert!(errors.is_empty());
        assert!(finished.is_ok(), "{finished:?}");
        assert_eq!(
            names(&job.archive("x.zip")),
            ["udx/bldg/a_bldg_6697_op.gml"]
        );
        let summaries = handle.inner.drain_summaries();
        assert!(
            summaries
                .iter()
                .any(|summary| summary.code == ErrorCode::ExprEvaluationFailed),
            "{summaries:?}"
        );
    }

    #[test]
    fn outputs_that_resolve_to_one_file_are_one_archive() {
        let job = Job::new();

        job.run(
            with_codes(
                expression(r#"attributes["_out"]"#),
                Some(expression(MESH_ENTRY)),
            ),
            vec![
                to_output(in_mesh(classified_building("3001"), "a"), "x.zip"),
                to_output(in_mesh(classified_building("3001"), "b"), "./x.zip"),
            ],
        );

        let entries = job.archive("x.zip");
        assert_eq!(
            names(&entries),
            ["udx/bldg/a_bldg_6697_op.gml", "udx/bldg/b_bldg_6697_op.gml"]
        );
        assert_eq!(job.sandbox_files(), ["x.zip"]);
    }

    #[test]
    fn an_output_file_that_resolves_to_a_zip_is_that_archive() {
        let job = Job::new();

        job.run(
            with_codes(expression(r#"attributes["_out"]"#), None),
            vec![
                to_output(classified_building("3001"), "x.zip"),
                to_output(classified_building("3001"), "x.zip/."),
            ],
        );

        assert_eq!(names(&job.archive("x.zip")), ["x.gml"]);
        assert_eq!(job.sandbox_files(), ["x.zip"]);
    }

    #[test]
    fn an_output_file_inside_a_folder_named_like_a_zip_is_refused() {
        let error = build(with("out.zip/udx/bldg/a.gml", None)).unwrap_err();
        assert!(error.contains("folder named like a zip archive"), "{error}");
        assert!(error.contains("Path in Archive"), "{error}");
    }

    #[test]
    fn an_output_file_that_leaves_the_output_folder_fails_at_build() {
        let error = build(with("../x.gml", None)).unwrap_err();
        assert!(
            error.contains("Output File `../x.gml` cannot be written"),
            "{error}"
        );
    }

    #[test]
    fn each_archive_of_many_is_finished_with_its_own_documents() {
        let job = Job::new();

        job.run(
            with_codes(
                expression(r#"attributes["_meshcode"] + ".zip""#),
                Some(expression(MESH_ENTRY)),
            ),
            vec![
                in_mesh(textured(&job.source("wall.png")), "b"),
                in_mesh(classified_building("3001"), "a"),
                in_mesh(textured(&job.source("wall.png")), "c"),
                in_mesh(classified_building("3001"), "a"),
            ],
        );

        assert_eq!(job.sandbox_files(), ["a.zip", "b.zip", "c.zip"]);
        for mesh in ["a", "b", "c"] {
            let entries = job.archive(&format!("{mesh}.zip"));
            let gml = format!("udx/bldg/{mesh}_bldg_6697_op.gml");
            assert_well_formed(entry(&entries, &gml));
            assert!(
                names(&entries)
                    .iter()
                    .all(|name| name.starts_with(&format!("udx/bldg/{mesh}_"))),
                "{:?}",
                names(&entries)
            );
        }
    }

    #[test]
    fn a_document_whose_path_runs_through_another_fails_before_any_write() {
        let job = Job::new();

        let error = run_with(
            &job.ctx,
            with_codes(expression(r#"attributes["_meshcode"]"#), None),
            vec![
                in_mesh(classified_building("3001"), "a.gml"),
                in_mesh(classified_building("3001"), "a.gml/b.gml"),
            ],
        )
        .unwrap_err();

        assert!(error.contains("which is a file"), "{error}");
        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    #[test]
    fn a_document_named_as_another_documents_staged_folder_fails_before_any_write() {
        let job = Job::new();

        let error = run_with(
            &job.ctx,
            with_codes(expression(r#"attributes["_meshcode"]"#), None),
            vec![
                in_mesh(textured(&job.source("wall.png")), "a.gml"),
                in_mesh(classified_building("3001"), "a_appearance"),
            ],
        )
        .unwrap_err();

        assert!(error.contains("is the folder staged beside"), "{error}");
        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    #[test]
    fn a_path_over_variables_only_is_still_checked_at_build() {
        let error = build(with_codes(
            literal("x.zip"),
            Some(expression(r#""../" + "x.gml""#)),
        ))
        .unwrap_err();
        assert!(error.contains("Path in Archive"), "{error}");

        assert_eq!(
            build(with_codes(literal("x.zip"), Some(expression(MESH_ENTRY)))),
            Ok(())
        );
    }

    #[test]
    fn nothing_written_means_no_archive() {
        let job = Job::new();

        job.run(with("bunkyo.zip", Some("udx/bldg/x.gml")), vec![]);

        assert_eq!(job.sandbox_files(), Vec::<String>::new());
    }

    /// Build the writer in a job whose output folder is sandboxed.
    fn build(with: HashMap<String, Value>) -> Result<(), String> {
        let job = Job::new();
        CityGmlWriterFactory::V2
            .build(
                job.ctx.clone(),
                EventHub::new(10),
                "CityGML Writer".to_string(),
                Some(with),
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    #[test]
    fn a_path_in_archive_needs_a_zip_output() {
        let error = build(with("x.gml", Some("udx/bldg/x.gml"))).unwrap_err();
        assert!(error.contains("Path in Archive"), "{error}");
        assert!(error.contains("`.zip`"), "{error}");
    }

    #[test]
    fn a_path_in_archive_that_could_leave_it_is_refused() {
        for path in [
            "/udx/bldg/x.gml",
            "../x.gml",
            "udx/../../x.gml",
            "udx\\bldg\\x.gml",
        ] {
            let error = build(with("x.zip", Some(path))).unwrap_err();
            assert!(error.contains("Path in Archive"), "{path:?}: {error}");
        }
    }

    /// The editor sends an empty value for a field typed in and cleared.
    #[test]
    fn a_blank_path_in_archive_counts_as_left_out() {
        assert_eq!(build(with("x.gml", Some(""))), Ok(()));
        assert_eq!(build(with("x.zip", Some(" "))), Ok(()));
    }

    #[test]
    fn a_blank_path_in_archive_takes_the_default() {
        let job = Job::new();

        job.run(with("x.zip", Some("")), vec![classified_building("3001")]);

        assert_eq!(names(&job.archive("x.zip")), ["x.gml"]);
    }

    #[test]
    fn a_default_entry_that_cannot_be_an_entry_fails_at_build() {
        let error = build(with("a:b.zip", None)).unwrap_err();
        assert!(error.contains("Path in Archive"), "{error}");
    }

    #[test]
    fn a_valid_path_in_archive_builds() {
        assert_eq!(build(with("x.zip", Some("udx/bldg/x.gml"))), Ok(()));
        assert_eq!(build(with("x.zip", None)), Ok(()));
        assert_eq!(build(with("x.gml", None)), Ok(()));
    }
}
