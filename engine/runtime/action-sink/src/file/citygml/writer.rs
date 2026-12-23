use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Write;

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use reearth_flow_citygml::schema::{CityGmlVersion, ClassModel, QName, SchemaSet};
use reearth_flow_types::material::X3DMaterial;

// The seam is geometry-neutral and shared; only the `posList` formatter is
// world-specific, and `converter` resolves to the compiled world's module, so
// this file needs no `cfg` to pick the right one.
use super::classes::{CityClass, Prefixes};
use super::converter::format_pos_list;
use super::model::{
    AppearanceBundle, BoundingEnvelope, GeometryEntry, GmlElement, GmlSolid, GmlSurface,
    GmlTexture, GmlTriangles, ObjectNode,
};
use super::placement::{self, Placed};
use super::properties::XmlProperty;
#[cfg(feature = "new-geometry")]
use super::relief;
use super::shared::{self, Decision, SharedSurfaces, Site, SurfaceTree};
use super::version::Profile;
use crate::errors::SinkError;

/// Written when the source recorded no theme name; the theme PLATEAU's textured
/// models use.
const FALLBACK_THEME: &str = "rgbTexture";

/// Collected per-surface appearance info, built while writing geometry.
struct SurfaceAppearance {
    surface_id: String,
    material_idx: Option<u32>,
    texture_idx: Option<u32>,
    uv_exterior: Vec<[f64; 2]>,
    uv_interiors: Vec<Vec<[f64; 2]>>,
    /// The ids the rings were actually written with, carried rather than
    /// rebuilt from `surface_id`: a ring claims its id like any other element,
    /// so a collision changes it and `app:textureCoordinates` has to name what
    /// was written.
    ext_ring_id: Option<String>,
    int_ring_ids: Vec<String>,
}

/// What writing one object tree did that the caller reports.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WriteOutcome {
    /// `lod1MultiSurface` properties dropped by the LOD1 exclusive-shell rule,
    /// per [`ObjectNode::source`]. A source with none has no entry.
    pub lod1_surfaces_dropped: BTreeMap<usize, usize>,
    /// Geometry entries left out because the class of the object they belong
    /// to, top-level or nested, declares no property that can hold them, per
    /// [`ObjectNode::source`]. A source with none has no entry.
    pub geometry_not_written: BTreeMap<usize, usize>,
    /// Terrain whose triangles carried a material or texture, written without
    /// it because a `gml:Triangle` patch cannot be a texture target, per
    /// [`ObjectNode::source`]. A source with none has no entry.
    pub tin_appearance_dropped: BTreeMap<usize, usize>,
    /// Local bindings still unaccounted for after queuing painted surfaces.
    pub(super) appearance_not_written: BTreeMap<usize, LocalAppearance>,
    /// Terrain objects and `core:pointCloud` properties left out of a CityGML
    /// 3.0 document, which this writer does not write in 3.0 yet, per
    /// [`ObjectNode::source`]. A source with none has no entry.
    pub not_yet_written_in_3_0: BTreeMap<usize, usize>,
}

/// The footer emits only one theme and front side per feature. Retain the
/// original targets until the writer knows which bindings reached that footer.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct LocalAppearance {
    themes: BTreeSet<String>,
    materials: BTreeSet<String>,
    textures: BTreeSet<String>,
    unsupported: bool,
}

impl LocalAppearance {
    fn expect(&mut self, property: &XmlProperty) {
        fn children<'a>(
            node: &'a XmlProperty,
            name: &'static str,
        ) -> impl Iterator<Item = &'a XmlProperty> {
            node.children
                .iter()
                .filter(move |child| child.prefix == "app" && child.local == name)
        }
        fn value(node: &XmlProperty) -> Option<&str> {
            node.text
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
        }
        let Some(appearance) = children(property, "Appearance").next() else {
            self.unsupported = true;
            return;
        };
        let theme = children(appearance, "theme")
            .find_map(value)
            .unwrap_or_default();
        self.themes.insert(theme.to_owned());
        let mut any = false;
        for member in children(appearance, "surfaceData") {
            any = true;
            let Some(data) = member.children.first() else {
                self.unsupported = true;
                continue;
            };
            if children(data, "isFront").any(|side| matches!(value(side), Some("false" | "0"))) {
                self.unsupported = true;
                continue;
            }
            match data.local.as_str() {
                "X3DMaterial" => {
                    let mut ids = children(data, "target").filter_map(value).peekable();
                    self.unsupported |= ids.peek().is_none();
                    self.materials.extend(ids.map(str::to_owned));
                }
                "ParameterizedTexture" => {
                    let mut params = children(data, "textureParameterization").peekable();
                    self.unsupported |= params.peek().is_none();
                    for param in params {
                        if let Some(id) = children(param, "TextureAssociation")
                            .flat_map(|assoc| children(assoc, "target"))
                            .find_map(value)
                        {
                            self.textures.insert(id.to_owned());
                        } else {
                            self.unsupported = true;
                        }
                    }
                }
                _ => self.unsupported = true,
            }
        }
        self.unsupported |= !any;
    }

    fn covered_by(&self, palette: &AppearanceBundle, surfaces: &[SurfaceAppearance]) -> bool {
        if self.unsupported
            || self.themes.len() != 1
            || !self
                .themes
                .contains(palette.theme.as_deref().unwrap_or_default())
        {
            return false;
        }
        // Material slots belong to one member. A shared image index cannot
        // establish that its other associations survived filtering.
        let mut written = vec![(0usize, 0usize); palette.materials.len()];
        for surface in surfaces {
            if let Some(slot) = surface
                .material_idx
                .and_then(|i| written.get_mut(i as usize))
            {
                slot.0 += 1;
                slot.1 += usize::from(surface.texture_idx.is_some());
            }
        }
        let mut materials = HashSet::new();
        let mut textures = HashSet::new();
        for member in &palette.local_targets {
            let Some(slots) = written.get(member.slots.clone()) else {
                continue;
            };
            let (colors, maps) = slots.iter().fold((0, 0), |(c, t), (a, b)| (c + a, t + b));
            for (ids, count, covered) in [
                (&member.materials, colors, &mut materials),
                (&member.textures, maps, &mut textures),
            ] {
                let needed = ids
                    .iter()
                    .fold(0usize, |sum, (_, n)| sum.saturating_add(*n));
                if count >= needed {
                    covered.extend(ids.iter().map(|(id, _)| id));
                }
            }
        }
        self.materials.iter().all(|id| materials.contains(id))
            && self.textures.iter().all(|id| textures.contains(id))
    }
}

/// The state one [`CityGmlXmlWriter::write_object_tree`] call threads through
/// the objects it writes.
struct TreeWrite<'s, 'a> {
    schema: &'s SchemaSet,
    /// Indexed by [`ObjectNode::source`].
    appearances: &'a [Option<&'a AppearanceBundle>],
    /// The surfaces each source's appearance targets, by source in the order
    /// the sources were first met.
    surfaces: Vec<(usize, Vec<SurfaceAppearance>)>,
    outcome: WriteOutcome,
}

impl TreeWrite<'_, '_> {
    /// The index in `surfaces` of `source`'s list, added if it is new.
    fn surfaces_of(&mut self, source: usize) -> usize {
        match self.surfaces.iter().position(|(seen, _)| *seen == source) {
            Some(index) => index,
            None => {
                self.surfaces.push((source, Vec::new()));
                self.surfaces.len() - 1
            }
        }
    }
}

/// Where CityGML 2.0's CityObjectGroup module is located. A 2.0 root binds
/// `grp` only in a document that writes a group, so documents without one
/// keep exactly the root they always had; 3.0 binds it on every root.
const GROUP_2_0_SCHEMA_LOCATION: &str = concat!(
    "http://www.opengis.net/citygml/cityobjectgroup/2.0 ",
    "http://schemas.opengis.net/citygml/cityobjectgroup/2.0/cityObjectGroup.xsd",
);

pub struct CityGmlXmlWriter<'a, W: Write> {
    writer: Writer<W>,
    srs_name: String,
    /// The schemas classes are written against; `None` is the core set of
    /// `prefixes`' CityGML version.
    schema: Option<&'a SchemaSet>,
    /// Names the namespace each geometry property is declared in, and the
    /// CityGML version written.
    prefixes: Prefixes,
    /// One running count per prefix, so numbering a city object never shifts
    /// the `poly_N` ids beneath it.
    id_counters: HashMap<String, u64>,
    /// `xs:ID` is unique per document, so every id the writer emits is claimed here.
    used_ids: HashSet<String>,
    /// City object ids claimed ahead of the write by [`Self::claim_object_ids`],
    /// each taken by the object it was claimed for when that is written.
    reserved_ids: HashSet<String>,
    /// Source ids of the data elements the document writes, such as an
    /// address, kept off the object ids [`Self::claim_object_ids`] mints.
    /// Each is taken by the first element written with it.
    data_ids: HashSet<String>,
    /// Surfaces dropped by the LOD1 exclusive-shell rule, reported by the sink so
    /// the drop is visible rather than silent.
    dropped_lod1_surfaces: usize,
    pending_appearances: Vec<(AppearanceBundle, Vec<SurfaceAppearance>)>,
    /// Maps original texture URI strings to relative output paths.
    uri_remap: HashMap<String, String>,
    /// Whether the root declares the CityObjectGroup module.
    declares_groups: bool,
    /// The surfaces the tree being written repeats, and the `gml:id` each is
    /// written under. Planned per tree and empty between trees.
    shared: SharedSurfaces,
}

impl<'a, W: Write> CityGmlXmlWriter<'a, W> {
    pub fn new(inner: W, pretty: bool, srs_name: String) -> Self {
        let writer = if pretty {
            Writer::new_with_indent(inner, b' ', 2)
        } else {
            Writer::new(inner)
        };
        Self {
            writer,
            srs_name,
            schema: None,
            prefixes: Prefixes::citygml2(),
            id_counters: HashMap::new(),
            used_ids: HashSet::new(),
            reserved_ids: HashSet::new(),
            data_ids: HashSet::new(),
            dropped_lod1_surfaces: 0,
            pending_appearances: Vec::new(),
            uri_remap: HashMap::new(),
            declares_groups: false,
            shared: SharedSurfaces::default(),
        }
    }

    /// How many `lod1MultiSurface` properties were dropped because the object
    /// also carried a `lod1Solid`. Read once the document is written.
    pub fn dropped_lod1_surfaces(&self) -> usize {
        self.dropped_lod1_surfaces
    }

    pub fn set_uri_remap(&mut self, remap: HashMap<String, String>) {
        self.uri_remap = remap;
    }

    /// Write classes against `schema`, a set with ADEs loaded, whose
    /// namespaces `prefixes` binds.
    pub fn set_schema(&mut self, schema: &'a SchemaSet, prefixes: Prefixes) {
        self.schema = Some(schema);
        self.prefixes = prefixes;
    }

    /// Whether an object of `class` is left out, with everything nested in it,
    /// because this writer does not write it in CityGML 3.0 yet: terrain, whose
    /// `dem:tin` has no 3.0 writer.
    fn not_written_in_3_0(&self, class: &CityClass) -> bool {
        not_written_in_3_0(&self.prefixes, class)
    }

    fn generate_gml_id(&mut self, prefix: &str) -> String {
        let counter = self.id_counters.entry(prefix.to_string()).or_insert(0);
        *counter += 1;
        format!("{prefix}_{counter}")
    }

    /// Settle on a `gml:id` that is a legal `xs:ID` and unused in this document.
    ///
    /// `xs:ID` is an `NCName`, so it cannot start with a digit: a bare UUID is
    /// rejected by a validator roughly five times in eight. A candidate that is
    /// unusable, or already taken, falls back to a minted one.
    fn claim_gml_id(&mut self, candidate: Option<&str>, prefix: &str) -> String {
        let mut id = match candidate {
            Some(c) if is_ncname(c) => c.to_string(),
            Some(c) => format!("{prefix}_{}", sanitize_ncname(c)),
            None => self.generate_gml_id(prefix),
        };
        while !self.used_ids.insert(id.clone()) {
            id = self.generate_gml_id(prefix);
        }
        id
    }

    /// Claim the `gml:id` of every city object in `objects`, nested ones
    /// included, in the order [`Self::write_settled_tree`] writes them, and
    /// set each object's candidate to it. Returns what each source key was
    /// claimed under, as [`ClaimedIds`].
    ///
    /// An `xlink:href` to an object can then name the id the object is written
    /// with before the object itself is written, as a group listed ahead of
    /// its members needs: an id the writer mints, or changes because another
    /// object took it, is known up front.
    ///
    /// Takes settled trees, so the walk follows the children as
    /// [`settle_tree`] sorted them instead of sorting them the same way again:
    /// two orders that have to agree are one order.
    ///
    /// A key two objects hold that one of `link_targets` names is claimed by
    /// neither, so the link names no element. The source ids of written data
    /// elements are kept for those elements, whose links are never rewritten.
    pub(super) fn claim_object_ids(
        &mut self,
        objects: &mut [SettledNode],
        link_targets: &[String],
    ) -> ClaimedIds {
        fn count_keys<'n>(object: &'n SettledNode, counts: &mut HashMap<&'n str, usize>) {
            if let Some(key) = &object.key {
                *counts.entry(key.as_str()).or_insert(0) += 1;
            }
            for child in &object.children {
                count_keys(&child.object, counts);
            }
        }
        fn collect_data_ids(property: &XmlProperty, ids: &mut Vec<String>) {
            if let Some(id) = property.attr("gml:id")
                && is_ncname(id)
            {
                ids.push(id.to_owned());
            }
            for child in &property.children {
                collect_data_ids(child, ids);
            }
        }
        fn collect_tree_data_ids(object: &SettledNode, ids: &mut Vec<String>) {
            for placed in &object.properties {
                collect_data_ids(&placed.property, ids);
            }
            for child in &object.children {
                collect_tree_data_ids(&child.object, ids);
            }
        }
        fn claim<W: Write>(
            writer: &mut CityGmlXmlWriter<'_, W>,
            object: &mut SettledNode,
            claimed: &mut ClaimedIds,
        ) {
            let id = writer.claim_gml_id(object.gml_id.as_deref(), &object.class.id_prefix);
            if let Some(key) = &object.key {
                claimed.claim(key, &id);
            }
            writer.reserved_ids.insert(id.clone());
            object.gml_id = Some(id);
            for child in &mut object.children {
                claim(writer, &mut child.object, claimed);
            }
        }
        let mut counts = HashMap::new();
        for object in objects.iter() {
            count_keys(object, &mut counts);
        }
        let linked_shared: Vec<String> = link_targets
            .iter()
            .filter(|target| counts.get(target.as_str()).is_some_and(|count| *count > 1))
            .cloned()
            .collect();
        self.used_ids.extend(linked_shared);

        let mut data_ids = Vec::new();
        for object in objects.iter() {
            collect_tree_data_ids(object, &mut data_ids);
        }
        for id in data_ids {
            if self.used_ids.insert(id.clone()) {
                self.data_ids.insert(id);
            }
        }

        let mut claimed = ClaimedIds::default();
        for object in objects {
            claim(self, object, &mut claimed);
        }
        claimed
    }

    /// The schema [`Self::set_schema`] bound, or the core set of `prefixes`'
    /// CityGML version when nothing bound one.
    fn schema_set(&self) -> Result<&'a SchemaSet, SinkError> {
        match self.schema {
            Some(schema) => Ok(schema),
            None => {
                let version = self.prefixes.version();
                SchemaSet::core_of(version).map_err(|e| {
                    SinkError::CityGmlWriter(format!(
                        "the CityGML {} schemas failed to load: {e}",
                        version.as_str()
                    ))
                })
            }
        }
    }

    /// Keep `target`, a `gml:id` a link names that no written object has,
    /// off every id the writer claims, so the link never names an element it
    /// did not mean. Call before [`Self::claim_object_ids`].
    pub fn reserve_link_target(&mut self, target: &str) {
        self.used_ids.insert(target.to_owned());
    }

    /// Declare the CityObjectGroup module on the root, for a document that
    /// writes a group. Call before [`Self::write_header`].
    pub fn declare_groups(&mut self) {
        self.declares_groups = true;
    }

    /// Declares every ADE prefix `set_schema` bound, the same table classes
    /// are written with. `ade_locations` pairs each ADE namespace with the
    /// location the output declares for it.
    pub fn write_header(
        &mut self,
        envelope: Option<&BoundingEnvelope>,
        ade_locations: &[(String, String)],
    ) -> Result<(), SinkError> {
        self.writer
            .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        let profile = self.prefixes.profile();
        let declares_group_module = self.declares_groups && !binds_group_module(profile);
        let mut city_model = BytesStart::new("core:CityModel");
        for (prefix, uri) in profile.namespaces {
            city_model.push_attribute((*prefix, *uri));
        }
        if declares_group_module {
            city_model.push_attribute(("xmlns:grp", profile.group));
        }
        for (prefix, uri) in self.prefixes.ade() {
            city_model.push_attribute((format!("xmlns:{prefix}").as_str(), uri));
        }
        let mut schema_location = profile.schema_location.to_string();
        if declares_group_module {
            schema_location.push(' ');
            schema_location.push_str(GROUP_2_0_SCHEMA_LOCATION);
        }
        for (namespace, location) in ade_locations {
            schema_location.push_str(&format!(" {namespace} {location}"));
        }
        city_model.push_attribute(("xsi:schemaLocation", schema_location.as_str()));
        self.writer
            .write_event(Event::Start(city_model))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        if let Some(env) = envelope {
            self.write_bounded_by(env)?;
        }

        Ok(())
    }

    fn write_bounded_by(&mut self, envelope: &BoundingEnvelope) -> Result<(), SinkError> {
        self.writer
            .write_event(Event::Start(BytesStart::new("gml:boundedBy")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        let mut env_elem = BytesStart::new("gml:Envelope");
        env_elem.push_attribute(("srsName", self.srs_name.as_str()));
        env_elem.push_attribute(("srsDimension", "3"));
        self.writer
            .write_event(Event::Start(env_elem))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        // Corners go through the same formatter as `gml:posList`, so the
        // envelope always reads in the same axis order as the geometry it
        // bounds, in whichever world is compiled.
        self.write_text_element("gml:lowerCorner", &format_pos_list(&[envelope.lower]))?;
        self.write_text_element("gml:upperCorner", &format_pos_list(&[envelope.upper]))?;

        self.writer
            .write_event(Event::End(BytesEnd::new("gml:Envelope")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::End(BytesEnd::new("gml:boundedBy")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    /// Write one top-level city object with no objects nested in it.
    ///
    /// Returns how many of `geometries` were left out because `class` declares
    /// no property that can hold them; the object is written without them.
    pub fn write_city_object(
        &mut self,
        class: &CityClass,
        geometries: Vec<GeometryEntry>,
        properties: Vec<Placed>,
        gml_id: Option<&str>,
        appearance: Option<&AppearanceBundle>,
    ) -> Result<usize, SinkError> {
        let object = ObjectNode {
            class: class.clone(),
            key: None,
            gml_id: gml_id.map(str::to_owned),
            geometries,
            properties,
            children: Vec::new(),
            source: 0,
        };
        let outcome = self.write_object_tree(object, &[appearance])?;
        Ok(outcome.geometry_not_written.get(&0).copied().unwrap_or(0))
    }

    /// Write `object` as one `core:cityObjectMember`, each nested object
    /// inside its parent's property.
    ///
    /// `appearances` is indexed by [`ObjectNode::source`]: an object's
    /// surfaces resolve against its own source's palettes, and each source
    /// gets its own appearance member, in the order its objects are
    /// first met.
    pub fn write_object_tree(
        &mut self,
        object: ObjectNode,
        appearances: &[Option<&AppearanceBundle>],
    ) -> Result<WriteOutcome, SinkError> {
        let (settled, outcome) = settle_tree(object, self.schema_set()?, &self.prefixes)?;
        match settled {
            Some(settled) => self.write_settled_tree(settled, outcome, appearances),
            None => Ok(outcome),
        }
    }

    /// Write a tree [`settle_tree`] has already fixed as one
    /// `core:cityObjectMember`, carrying that call's `outcome` on.
    ///
    /// Geometry is settled for the whole tree before anything is written, so
    /// the shared-geometry plan sees exactly the surfaces that reach the
    /// document: one dropped by the LOD1 shell rule must not become the target
    /// of an `xlink:href` nothing resolves. The document settles ahead of its
    /// header for the same reason, and folds the envelope, the `srsName` and
    /// the staged images over what these calls write.
    pub(super) fn write_settled_tree(
        &mut self,
        settled: SettledNode,
        outcome: WriteOutcome,
        appearances: &[Option<&AppearanceBundle>],
    ) -> Result<WriteOutcome, SinkError> {
        let mut tree = TreeWrite {
            schema: self.schema_set()?,
            appearances,
            surfaces: Vec::new(),
            outcome,
        };
        self.dropped_lod1_surfaces += tree.outcome.lod1_surfaces_dropped.values().sum::<usize>();

        // A repeated surface is written in full once, so its `gml:id` has to
        // be settled before the first occurrence is written — which may be the
        // reference rather than the definition, since `lod2Solid` is declared
        // ahead of `boundedBy`.
        let bound: Vec<(shared::Draft, String)> = shared::plan(&settled)
            .into_iter()
            .map(|draft| {
                let id = self.claim_gml_id(draft.candidate_id.as_deref(), "poly");
                (draft, id)
            })
            .collect();
        self.shared = SharedSurfaces::from_drafts(bound);

        self.writer
            .write_event(Event::Start(BytesStart::new("core:cityObjectMember")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        self.write_object(settled, &mut tree, 0)?;

        self.writer
            .write_event(Event::End(BytesEnd::new("core:cityObjectMember")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        self.shared = SharedSurfaces::default();

        // Appearance is written at CityModel level, in an appearance member.
        for (source, surfaces) in tree.surfaces {
            if surfaces.is_empty() {
                continue;
            }
            if let Some(appearance) = appearances.get(source).copied().flatten() {
                if let Some(expected) = tree.outcome.appearance_not_written.get(&source)
                    && expected.covered_by(appearance, &surfaces)
                {
                    tree.outcome.appearance_not_written.remove(&source);
                }
                self.pending_appearances
                    .push((appearance.clone(), surfaces));
            }
        }

        Ok(tree.outcome)
    }

    /// Write one city object element and everything nested in it. `depth` is
    /// how far the object is nested, which decides where a repeated surface is
    /// written in full.
    fn write_object(
        &mut self,
        object: SettledNode,
        tree: &mut TreeWrite<'_, '_>,
        depth: u16,
    ) -> Result<(), SinkError> {
        let SettledNode {
            class,
            key: _,
            gml_id,
            entries: merged,
            properties,
            children: nested,
            source,
        } = object;

        let element_name = class.name();
        let mut city_obj_elem = BytesStart::new(element_name.as_str());
        let obj_id = match gml_id {
            Some(id) if self.reserved_ids.remove(&id) => id,
            other => self.claim_gml_id(other.as_deref(), &class.id_prefix),
        };
        city_obj_elem.push_attribute(("gml:id", obj_id.as_str()));
        self.writer
            .write_event(Event::Start(city_obj_elem))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        // The caller passes one entry per source, so a missing one is a bug,
        // not an object without appearance.
        debug_assert!(
            source < tree.appearances.len(),
            "no appearance entry for source {source}"
        );
        // Registered before anything inside is written, so a parent's source
        // comes before its children's.
        let surfaces_at = tree.surfaces_of(source);
        let need_appearance = tree
            .appearances
            .get(source)
            .copied()
            .flatten()
            .is_some_and(|a| a.has_content());

        let model = tree.schema.class_for_element(&class.element);

        enum Child<'a> {
            /// The wrapper's qualified name, `prefix:local`, and its geometry.
            Geometry(String, &'a GeometryEntry),
            Property(XmlProperty),
            /// The wrapper's qualified name and the object it holds.
            Nested(String, SettledNode),
        }
        // Geometry, then properties, then nested objects, so equal slots keep
        // that order under the stable sort.
        let mut children: Vec<(usize, Child)> = merged
            .iter()
            .map(|entry| {
                let local = geometry_property_name(entry, &class);
                let property = property_qname(model, &class, &self.prefixes, local);
                let slot = slot_position(model, &property);
                (
                    slot,
                    Child::Geometry(self.qualified(&property, &class), entry),
                )
            })
            .chain(
                properties
                    .into_iter()
                    .map(|placed| (placed.slot, Child::Property(placed.property))),
            )
            .chain(nested.into_iter().map(|nested| {
                (
                    nested.slot,
                    Child::Nested(self.qualified(&nested.property, &class), nested.object),
                )
            }))
            .collect();
        children.sort_by_key(|(slot, _)| *slot);

        let site = Site {
            depth,
            in_solid: false,
            source,
        };
        for (_, child) in children {
            match child {
                Child::Geometry(property, entry) => self.write_lod_geometry(
                    &property,
                    entry,
                    need_appearance,
                    site,
                    &mut tree.surfaces[surfaces_at].1,
                )?,
                Child::Property(property) => self.write_property(&property, false)?,
                Child::Nested(property, object) => {
                    self.writer
                        .write_event(Event::Start(BytesStart::new(property.as_str())))
                        .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
                    self.write_object(object, tree, depth + 1)?;
                    self.writer
                        .write_event(Event::End(BytesEnd::new(property.as_str())))
                        .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
                }
            }
        }

        self.writer
            .write_event(Event::End(BytesEnd::new(element_name.as_str())))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    /// `property` as an element name in an object of `class`: `prefix:local`,
    /// in the class's own prefix when no prefix is bound to its namespace.
    fn qualified(&self, property: &QName, class: &CityClass) -> String {
        let prefix = self
            .prefixes
            .prefix_of(&property.namespace)
            .unwrap_or(&class.prefix);
        format!("{prefix}:{}", property.local)
    }

    /// Write one attribute-built element and its descendants. `in_xal` is
    /// whether an ancestor already declared `xmlns:xAL`. A nested `gml:id` is
    /// claimed like every other, so it stays unique in the document.
    ///
    /// `xAL` is the one prefix in the table not declared on the root, so it is
    /// declared on the outermost element that uses it instead, and documents
    /// without such content keep exactly the root they always had.
    fn write_property(&mut self, property: &XmlProperty, in_xal: bool) -> Result<(), SinkError> {
        let name = format!("{}:{}", property.prefix, property.local);
        let mut start = BytesStart::new(name.as_str());
        let declares_xal = property.prefix == "xAL" && !in_xal;
        if declares_xal && let Some(uri) = self.prefixes.namespace("xAL") {
            start.push_attribute(("xmlns:xAL", uri));
        }
        for (key, value) in &property.attrs {
            if key == "gml:id" {
                let id = if self.data_ids.remove(value) {
                    value.clone()
                } else {
                    self.claim_gml_id(Some(value), &property.local)
                };
                start.push_attribute(("gml:id", id.as_str()));
            } else {
                start.push_attribute((key.as_str(), value.as_str()));
            }
        }
        if property.text.is_none() && property.children.is_empty() {
            return self
                .writer
                .write_event(Event::Empty(start))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()));
        }
        self.writer
            .write_event(Event::Start(start))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        if let Some(text) = &property.text {
            self.writer
                .write_event(Event::Text(BytesText::new(text)))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }
        for child in &property.children {
            self.write_property(child, in_xal || declares_xal)?;
        }
        self.writer
            .write_event(Event::End(BytesEnd::new(name.as_str())))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        Ok(())
    }

    /// `property` is the wrapper's qualified name, `prefix:local`.
    fn write_lod_geometry(
        &mut self,
        property: &str,
        entry: &GeometryEntry,
        need_appearance: bool,
        site: Site,
        surface_appearances: &mut Vec<SurfaceAppearance>,
    ) -> Result<(), SinkError> {
        self.writer
            .write_event(Event::Start(BytesStart::new(property)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        match &entry.element {
            GmlElement::Solid(solid) => {
                self.write_solid(solid, need_appearance, site, surface_appearances)?
            }
            GmlElement::MultiSolid { id, solids } => self.write_multi_solid(
                id.as_deref(),
                solids,
                need_appearance,
                site,
                surface_appearances,
            )?,
            GmlElement::MultiSurface { id, surfaces } => self.write_multi_surface(
                id.as_deref(),
                surfaces,
                need_appearance,
                site,
                surface_appearances,
            )?,
            GmlElement::MultiCurve { id, curves } => {
                self.write_multi_curve(id.as_deref(), curves)?
            }
            GmlElement::TriangulatedSurface { triangles } => {
                self.write_triangulated_surface(triangles)?
            }
        }

        self.writer
            .write_event(Event::End(BytesEnd::new(property)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    fn write_solid(
        &mut self,
        solid: &GmlSolid,
        need_appearance: bool,
        site: Site,
        surface_appearances: &mut Vec<SurfaceAppearance>,
    ) -> Result<(), SinkError> {
        let site = Site {
            in_solid: true,
            ..site
        };
        let mut solid_elem = BytesStart::new("gml:Solid");
        if let Some(gml_id) = solid.id.as_deref() {
            solid_elem.push_attribute(("gml:id", gml_id));
        }
        solid_elem.push_attribute(("srsName", self.srs_name.as_str()));
        solid_elem.push_attribute(("srsDimension", "3"));
        self.writer
            .write_event(Event::Start(solid_elem))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        self.write_shell(
            "gml:exterior",
            &solid.exterior,
            need_appearance,
            site,
            surface_appearances,
        )?;
        // One `gml:interior` per void. A solid converted from the legacy world
        // never has any: that reader discards interior shells at parse time.
        for shell in &solid.interiors {
            self.write_shell(
                "gml:interior",
                shell,
                need_appearance,
                site,
                surface_appearances,
            )?;
        }

        self.writer
            .write_event(Event::End(BytesEnd::new("gml:Solid")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    /// One shell of a solid: `wrapper` (`gml:exterior` or `gml:interior`)
    /// around the element holding its faces, `gml:CompositeSurface` in
    /// CityGML 2.0 and `gml:Shell` in 3.0.
    fn write_shell(
        &mut self,
        wrapper: &str,
        surfaces: &[GmlSurface],
        need_appearance: bool,
        site: Site,
        surface_appearances: &mut Vec<SurfaceAppearance>,
    ) -> Result<(), SinkError> {
        let shell = self.prefixes.profile().shell;
        self.writer
            .write_event(Event::Start(BytesStart::new(wrapper)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::Start(BytesStart::new(shell)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        for surface in surfaces {
            self.write_surface_member(surface, need_appearance, site, surface_appearances)?;
        }

        self.writer
            .write_event(Event::End(BytesEnd::new(shell)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::End(BytesEnd::new(wrapper)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    fn write_multi_solid(
        &mut self,
        id: Option<&str>,
        solids: &[GmlSolid],
        need_appearance: bool,
        site: Site,
        surface_appearances: &mut Vec<SurfaceAppearance>,
    ) -> Result<(), SinkError> {
        let mut ms = BytesStart::new("gml:MultiSolid");
        if let Some(gml_id) = id {
            ms.push_attribute(("gml:id", gml_id));
        }
        ms.push_attribute(("srsName", self.srs_name.as_str()));
        ms.push_attribute(("srsDimension", "3"));
        self.writer
            .write_event(Event::Start(ms))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        for solid in solids {
            self.writer
                .write_event(Event::Start(BytesStart::new("gml:solidMember")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            self.write_solid(solid, need_appearance, site, surface_appearances)?;
            self.writer
                .write_event(Event::End(BytesEnd::new("gml:solidMember")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }

        self.writer
            .write_event(Event::End(BytesEnd::new("gml:MultiSolid")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    fn write_multi_surface(
        &mut self,
        id: Option<&str>,
        surfaces: &[GmlSurface],
        need_appearance: bool,
        site: Site,
        surface_appearances: &mut Vec<SurfaceAppearance>,
    ) -> Result<(), SinkError> {
        let mut ms = BytesStart::new("gml:MultiSurface");
        if let Some(gml_id) = id {
            ms.push_attribute(("gml:id", gml_id));
        }
        ms.push_attribute(("srsName", self.srs_name.as_str()));
        ms.push_attribute(("srsDimension", "3"));
        self.writer
            .write_event(Event::Start(ms))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        for surface in surfaces {
            self.write_surface_member(surface, need_appearance, site, surface_appearances)?;
        }

        self.writer
            .write_event(Event::End(BytesEnd::new("gml:MultiSurface")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    /// A `gml:TriangulatedSurface`: one `gml:Triangle` patch per triangle, each
    /// its exterior ring alone, closed. A patch has no `gml:id`, so no triangle
    /// takes part in sharing or appearance, and the surface itself carries no id.
    fn write_triangulated_surface(&mut self, triangles: &GmlTriangles) -> Result<(), SinkError> {
        let patches = self.prefixes.profile().triangle_patches;
        let mut surface = BytesStart::new("gml:TriangulatedSurface");
        surface.push_attribute(("srsName", self.srs_name.as_str()));
        surface.push_attribute(("srsDimension", "3"));
        self.writer
            .write_event(Event::Start(surface))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::Start(BytesStart::new(patches)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        for [a, b, c] in triangles.corners() {
            self.writer
                .write_event(Event::Start(BytesStart::new("gml:Triangle")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            self.writer
                .write_event(Event::Start(BytesStart::new("gml:exterior")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            self.write_linear_ring(&[a, b, c, a], None)?;
            self.writer
                .write_event(Event::End(BytesEnd::new("gml:exterior")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            self.writer
                .write_event(Event::End(BytesEnd::new("gml:Triangle")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }

        self.writer
            .write_event(Event::End(BytesEnd::new(patches)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::End(BytesEnd::new("gml:TriangulatedSurface")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    /// Write one `gml:surfaceMember`. If the surface has appearance data, generates a
    /// `gml:id` for the polygon (and ring IDs for textures) and records them in
    /// `surface_appearances` for the caller to write the `<app:appearance>` block.
    ///
    /// A surface the tree writes more than once is written in full at one
    /// place only; everywhere else the member is an `xlink:href` to that
    /// polygon's `gml:id`. The reference may come first in the document, since
    /// `lod2Solid` is declared ahead of `boundedBy` and the boundary surface
    /// is where the polygon belongs. Nothing is lost by the merge: copies that
    /// differ in appearance or in their source `gml:id` are not one surface.
    fn write_surface_member(
        &mut self,
        surface: &GmlSurface,
        need_appearance: bool,
        site: Site,
        surface_appearances: &mut Vec<SurfaceAppearance>,
    ) -> Result<(), SinkError> {
        let decision = if self.shared.is_empty() {
            Decision::Alone
        } else {
            self.shared.site(surface, &site)
        };
        if let Decision::Reference(id) = decision {
            let mut member = BytesStart::new("gml:surfaceMember");
            member.push_attribute(("xlink:href", format!("#{id}").as_str()));
            return self
                .writer
                .write_event(Event::Empty(member))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()));
        }

        self.writer
            .write_event(Event::Start(BytesStart::new("gml:surfaceMember")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        // A shared surface is always written with the id its references point
        // at. Otherwise generate a polygon gml:id only when appearance data
        // references this surface.
        let poly_id = if let Decision::Define(id) = decision {
            Some(id)
        } else if need_appearance
            && (surface.material_idx.is_some() || surface.texture_idx.is_some())
        {
            Some(self.claim_gml_id(None, "poly"))
        } else {
            surface
                .id
                .as_deref()
                .map(|id| self.claim_gml_id(Some(id), "poly"))
        };

        let mut polygon = BytesStart::new("gml:Polygon");
        if let Some(ref id) = poly_id {
            polygon.push_attribute(("gml:id", id.as_str()));
        }
        self.writer
            .write_event(Event::Start(polygon))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        // Exterior ring — gets a gml:id when texture is present. Claimed, not
        // just formatted: `reserve_link_target` keeps a dangling link's target
        // off the ids the writer hands out, and a ring is one of those ids.
        // Without this a ring could take a reserved target, or an id an object
        // already holds, and the link would name the ring instead.
        let textured = surface.texture_idx.is_some();
        let ext_ring_id = if textured {
            poly_id
                .as_ref()
                .map(|id| self.claim_gml_id(Some(&format!("{id}_e")), "ring"))
        } else {
            None
        };
        self.writer
            .write_event(Event::Start(BytesStart::new("gml:exterior")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.write_linear_ring(&surface.exterior, ext_ring_id.as_deref())?;
        self.writer
            .write_event(Event::End(BytesEnd::new("gml:exterior")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        // Interior rings
        let mut int_ring_ids: Vec<String> = Vec::new();
        for (n, interior) in surface.interiors.iter().enumerate() {
            let int_ring_id = if textured {
                poly_id
                    .as_ref()
                    .map(|id| self.claim_gml_id(Some(&format!("{id}_i{n}")), "ring"))
            } else {
                None
            };
            if let Some(id) = &int_ring_id {
                int_ring_ids.push(id.clone());
            }
            self.writer
                .write_event(Event::Start(BytesStart::new("gml:interior")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            self.write_linear_ring(interior, int_ring_id.as_deref())?;
            self.writer
                .write_event(Event::End(BytesEnd::new("gml:interior")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }

        self.writer
            .write_event(Event::End(BytesEnd::new("gml:Polygon")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::End(BytesEnd::new("gml:surfaceMember")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        // Record appearance info using the generated ID
        if let Some(id) = poly_id
            && (surface.material_idx.is_some() || surface.texture_idx.is_some())
        {
            surface_appearances.push(SurfaceAppearance {
                surface_id: id,
                material_idx: surface.material_idx,
                texture_idx: surface.texture_idx,
                uv_exterior: surface.uv_exterior.clone(),
                uv_interiors: surface.uv_interiors.clone(),
                ext_ring_id,
                int_ring_ids,
            });
        }

        Ok(())
    }

    fn write_linear_ring(
        &mut self,
        coords: &[[f64; 3]],
        ring_id: Option<&str>,
    ) -> Result<(), SinkError> {
        let mut ring = BytesStart::new("gml:LinearRing");
        if let Some(id) = ring_id {
            ring.push_attribute(("gml:id", id));
        }
        self.writer
            .write_event(Event::Start(ring))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        self.write_text_element("gml:posList", &format_pos_list(coords))?;

        self.writer
            .write_event(Event::End(BytesEnd::new("gml:LinearRing")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    fn write_multi_curve(
        &mut self,
        id: Option<&str>,
        curves: &[Vec<[f64; 3]>],
    ) -> Result<(), SinkError> {
        let mut mc = BytesStart::new("gml:MultiCurve");
        if let Some(gml_id) = id {
            mc.push_attribute(("gml:id", gml_id));
        }
        // Add srsName to geometry for proper CRS reference
        mc.push_attribute(("srsName", self.srs_name.as_str()));
        mc.push_attribute(("srsDimension", "3"));
        self.writer
            .write_event(Event::Start(mc))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        for curve in curves {
            self.writer
                .write_event(Event::Start(BytesStart::new("gml:curveMember")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            self.writer
                .write_event(Event::Start(BytesStart::new("gml:LineString")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

            self.write_text_element("gml:posList", &format_pos_list(curve))?;

            self.writer
                .write_event(Event::End(BytesEnd::new("gml:LineString")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            self.writer
                .write_event(Event::End(BytesEnd::new("gml:curveMember")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }

        self.writer
            .write_event(Event::End(BytesEnd::new("gml:MultiCurve")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    /// Write `<app:appearance>` inside a city object, grouping surfaces by material/texture.
    fn write_appearance(
        &mut self,
        appearance: &AppearanceBundle,
        surface_appearances: &[SurfaceAppearance],
    ) -> Result<(), SinkError> {
        // Group surface IDs by material index
        let mut by_material: HashMap<u32, Vec<&str>> = HashMap::new();
        // Group targets by texture index: (surface_id, uv_exterior, uv_interiors)
        let mut by_texture: HashMap<u32, Vec<&SurfaceAppearance>> = HashMap::new();

        for sa in surface_appearances {
            if let Some(mat) = sa.material_idx {
                by_material.entry(mat).or_default().push(&sa.surface_id);
            }
            if let Some(tex) = sa.texture_idx {
                by_texture.entry(tex).or_default().push(sa);
            }
        }

        if by_material.is_empty() && by_texture.is_empty() {
            return Ok(());
        }

        self.writer
            .write_event(Event::Start(BytesStart::new("app:Appearance")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        // The theme the converter actually selected, so downstream appearance
        // selection keeps working; only a world that records no theme name at
        // all falls back to `FALLBACK_THEME`.
        let theme = appearance.theme.as_deref().unwrap_or(FALLBACK_THEME);
        self.write_text_element("app:theme", theme)?;

        let mut sorted_materials: Vec<_> = by_material.into_iter().collect();
        sorted_materials.sort_by_key(|(k, _)| *k);
        for (mat_idx, ids) in &sorted_materials {
            if let Some(material) = appearance.materials.get(*mat_idx as usize) {
                self.write_x3d_material(material, ids)?;
            }
        }

        let mut sorted_textures: Vec<_> = by_texture.into_iter().collect();
        sorted_textures.sort_by_key(|(k, _)| *k);
        for (tex_idx, targets) in &sorted_textures {
            if let Some(texture) = appearance.textures.get(*tex_idx as usize) {
                self.write_parameterized_texture(texture, targets)?;
            }
        }

        self.writer
            .write_event(Event::End(BytesEnd::new("app:Appearance")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    fn write_x3d_material(
        &mut self,
        material: &X3DMaterial,
        target_ids: &[&str],
    ) -> Result<(), SinkError> {
        let member = self.prefixes.profile().surface_data_member;
        self.writer
            .write_event(Event::Start(BytesStart::new(member)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::Start(BytesStart::new("app:X3DMaterial")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        self.write_text_element(
            "app:ambientIntensity",
            &material.ambient_intensity.to_string(),
        )?;
        let c = &material.diffuse_color;
        self.write_text_element("app:diffuseColor", &format!("{} {} {}", c.r, c.g, c.b))?;
        let c = &material.specular_color;
        self.write_text_element("app:specularColor", &format!("{} {} {}", c.r, c.g, c.b))?;
        for id in target_ids {
            self.write_text_element("app:target", &format!("#{id}"))?;
        }

        self.writer
            .write_event(Event::End(BytesEnd::new("app:X3DMaterial")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::End(BytesEnd::new(member)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    fn write_parameterized_texture(
        &mut self,
        texture: &GmlTexture,
        targets: &[&SurfaceAppearance],
    ) -> Result<(), SinkError> {
        let member = self.prefixes.profile().surface_data_member;
        self.writer
            .write_event(Event::Start(BytesStart::new(member)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::Start(BytesStart::new("app:ParameterizedTexture")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        // Keyed on what the texture was staged under, not on its URI: an
        // in-memory raster has no URI to key by. For a URI-backed one the key
        // *is* the URI string.
        let image_uri = self
            .uri_remap
            .get(texture.key.as_str())
            .cloned()
            .unwrap_or_else(|| texture.uri.clone());
        self.write_text_element("app:imageURI", image_uri.as_str())?;
        if let Ok(format) = image::ImageFormat::from_path(&image_uri) {
            self.write_text_element("app:mimeType", format.to_mime_type())?;
        }
        if let Some(mode) = texture.wrap_mode {
            self.write_text_element("app:wrapMode", mode)?;
        }

        if self.prefixes.version() == CityGmlVersion::V3 {
            for sa in targets {
                self.write_texture_association(sa)?;
            }
        } else {
            self.write_2_0_texture_targets(targets)?;
        }

        self.writer
            .write_event(Event::End(BytesEnd::new("app:ParameterizedTexture")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::End(BytesEnd::new(member)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

        Ok(())
    }

    /// Writes one `app:textureParameterization` holding a 3.0
    /// `app:TextureAssociation` for `target`, or nothing when none of its rings has an id.
    fn write_texture_association(&mut self, target: &SurfaceAppearance) -> Result<(), SinkError> {
        // One list feeds both `app:TexCoordList` sequences, so coordinates and
        // rings keep the same count and order: exterior, then interiors with an id.
        let rings: Vec<(&str, &[[f64; 2]])> = target
            .ext_ring_id
            .as_deref()
            .map(|id| (id, target.uv_exterior.as_slice()))
            .into_iter()
            .chain(
                target
                    .int_ring_ids
                    .iter()
                    .zip(&target.uv_interiors)
                    .map(|(id, uvs)| (id.as_str(), uvs.as_slice())),
            )
            .collect();
        if rings.is_empty() {
            return Ok(());
        }

        for tag in ["app:textureParameterization", "app:TextureAssociation"] {
            self.writer
                .write_event(Event::Start(BytesStart::new(tag)))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }
        self.write_text_element("app:target", &format!("#{}", target.surface_id))?;
        for tag in ["app:textureParameterization", "app:TexCoordList"] {
            self.writer
                .write_event(Event::Start(BytesStart::new(tag)))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }
        for (_, uvs) in &rings {
            self.write_text_element("app:textureCoordinates", &format_uv_coords(uvs))?;
        }
        for (id, _) in &rings {
            self.write_text_element("app:ring", &format!("#{id}"))?;
        }
        for tag in [
            "app:TexCoordList",
            "app:textureParameterization",
            "app:TextureAssociation",
            "app:textureParameterization",
        ] {
            self.writer
                .write_event(Event::End(BytesEnd::new(tag)))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }
        Ok(())
    }

    /// Writes a 2.0 `app:target` with its `app:TexCoordList` for each of `targets`.
    fn write_2_0_texture_targets(
        &mut self,
        targets: &[&SurfaceAppearance],
    ) -> Result<(), SinkError> {
        for sa in targets {
            let mut target_elem = BytesStart::new("app:target");
            target_elem.push_attribute(("uri", format!("#{}", sa.surface_id).as_str()));
            self.writer
                .write_event(Event::Start(target_elem))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

            self.writer
                .write_event(Event::Start(BytesStart::new("app:TexCoordList")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;

            // Exterior ring UV, named by the id the ring was written with.
            if let Some(ring) = &sa.ext_ring_id {
                let ext_ring_id = format!("#{ring}");
                let mut tex_coords = BytesStart::new("app:textureCoordinates");
                tex_coords.push_attribute(("ring", ext_ring_id.as_str()));
                self.writer
                    .write_event(Event::Start(tex_coords))
                    .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
                self.writer
                    .write_event(Event::Text(BytesText::new(&format_uv_coords(
                        &sa.uv_exterior,
                    ))))
                    .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
                self.writer
                    .write_event(Event::End(BytesEnd::new("app:textureCoordinates")))
                    .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            }

            // Interior rings UV. A UV list with no ring written for it names
            // nothing, so it is left out rather than pointed at a ring that is
            // not in the file.
            for (n, uv_int) in sa.uv_interiors.iter().enumerate() {
                let Some(ring) = sa.int_ring_ids.get(n) else {
                    continue;
                };
                let int_ring_id = format!("#{ring}");
                let mut tex_coords = BytesStart::new("app:textureCoordinates");
                tex_coords.push_attribute(("ring", int_ring_id.as_str()));
                self.writer
                    .write_event(Event::Start(tex_coords))
                    .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
                self.writer
                    .write_event(Event::Text(BytesText::new(&format_uv_coords(uv_int))))
                    .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
                self.writer
                    .write_event(Event::End(BytesEnd::new("app:textureCoordinates")))
                    .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            }

            self.writer
                .write_event(Event::End(BytesEnd::new("app:TexCoordList")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            self.writer
                .write_event(Event::End(BytesEnd::new("app:target")))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }
        Ok(())
    }

    fn write_text_element(&mut self, tag: &str, text: &str) -> Result<(), SinkError> {
        self.writer
            .write_event(Event::Start(BytesStart::new(tag)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::Text(BytesText::new(text)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        self.writer
            .write_event(Event::End(BytesEnd::new(tag)))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        Ok(())
    }

    pub fn flush_appearances(&mut self) -> Result<(), SinkError> {
        let pending = std::mem::take(&mut self.pending_appearances);
        let member = self.prefixes.profile().appearance_member;
        for (bundle, surfaces) in &pending {
            self.writer
                .write_event(Event::Start(BytesStart::new(member)))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
            self.write_appearance(bundle, surfaces)?;
            self.writer
                .write_event(Event::End(BytesEnd::new(member)))
                .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        }
        Ok(())
    }

    pub fn write_footer(&mut self) -> Result<(), SinkError> {
        self.flush_appearances()?;
        self.writer
            .write_event(Event::End(BytesEnd::new("core:CityModel")))
            .map_err(|e| SinkError::CityGmlWriter(e.to_string()))?;
        Ok(())
    }
}

/// Whether a top-level object of `class` is left out of a document written
/// with `prefixes`, with everything nested in it: terrain under CityGML 3.0.
pub(super) fn not_written_in_3_0(prefixes: &Prefixes, class: &CityClass) -> bool {
    prefixes.version() == CityGmlVersion::V3 && class.element.namespace == prefixes.profile().relief
}

/// Whether `profile`'s root binds the CityObjectGroup module on its own.
fn binds_group_module(profile: &Profile) -> bool {
    profile
        .namespaces
        .iter()
        .any(|(attribute, _)| *attribute == "xmlns:grp")
}

/// Count `object` and every object nested in it against its own source.
fn record_left_out(object: &ObjectNode, left_out: &mut BTreeMap<usize, usize>) {
    *left_out.entry(object.source).or_insert(0) += 1;
    for child in &object.children {
        record_left_out(&child.object, left_out);
    }
}

/// Whether `s` is an XML `NCName`, which is what `xs:ID` requires.
pub(super) fn is_ncname(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// Replace whatever an `NCName` cannot carry, so a prefixed id stays legal.
fn sanitize_ncname(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '_' | '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The local name of the property this geometry fills.
///
/// A source document's own property name wins, because the LOD digit cannot
/// recover it: `lod0FootPrint` and `lod0RoofEdge` share both LOD and GML family.
/// Everything else is synthesised from the class, the LOD and the family.
/// Either may be a name the class does not declare, which `settle_properties`
/// resolves before anything is written.
fn geometry_property_name(entry: &GeometryEntry, class: &CityClass) -> String {
    if let Some(property) = &entry.property {
        return property.clone();
    }
    if class.is_generic() {
        return format!("lod{}Geometry", entry.lod);
    }
    family_property_name(entry)
}

/// `lod{N}{Family}`, the property named after the entry's LOD and GML family:
/// `Solid`, `MultiSolid`, `MultiSurface` or `MultiCurve`. A triangulated surface
/// is named `MultiSurface` too: before its property settles it is a bare mesh
/// the converter kept compact, and it is written as a `gml:MultiSurface`
/// wherever it settles other than a `dem:tin`.
fn family_property_name(entry: &GeometryEntry) -> String {
    let family = match &entry.element {
        GmlElement::Solid(_) => "Solid",
        GmlElement::MultiSolid { .. } => "MultiSolid",
        GmlElement::MultiSurface { .. } => "MultiSurface",
        GmlElement::MultiCurve { .. } => "MultiCurve",
        GmlElement::TriangulatedSurface { .. } => "MultiSurface",
    };
    format!("lod{}{}", entry.lod, family)
}

/// Settle `object`'s geometry and that of everything nested in it, counting
/// what could not be written: the tree exactly as it will be written.
///
/// Free-standing, and not a [`CityGmlXmlWriter`] method, because the document
/// has to settle every tree before it can build a writer: the writer is
/// constructed with the `srsName`, and that is folded over the settled
/// geometry. Settling first is also what lets the envelope, the CRS and the
/// staged images answer for the geometry that reaches the file rather than
/// for everything the converter offered.
///
/// `None` when the version leaves the whole tree out, which the outcome
/// counts.
pub(super) fn settle_tree(
    object: ObjectNode,
    schema: &SchemaSet,
    prefixes: &Prefixes,
) -> Result<(Option<SettledNode>, WriteOutcome), SinkError> {
    let mut outcome = WriteOutcome::default();
    if not_written_in_3_0(prefixes, &object.class) {
        record_left_out(&object, &mut outcome.not_yet_written_in_3_0);
        return Ok((None, outcome));
    }
    let settled = settle_node(object, schema, prefixes, &mut outcome)?;
    Ok((Some(settled), outcome))
}

fn settle_node(
    object: ObjectNode,
    schema: &SchemaSet,
    prefixes: &Prefixes,
    outcome: &mut WriteOutcome,
) -> Result<SettledNode, SinkError> {
    let ObjectNode {
        class,
        key,
        gml_id,
        geometries,
        mut properties,
        children: mut nested,
        source,
    } = object;

    if prefixes.version() == CityGmlVersion::V3 {
        // Only a surface queued for the footer can replace the raw property.
        // A palette alone may belong to geometry that was filtered out.
        let core = prefixes.profile().core;
        let point_cloud = QName::new(core, "pointCloud");
        let appearance = QName::new(core, "appearance");
        let mut left_out = 0;
        properties.retain(|placed| {
            let name = placed.property.qname(prefixes);
            if name == appearance {
                outcome
                    .appearance_not_written
                    .entry(source)
                    .or_default()
                    .expect(&placed.property);
                return false;
            }
            left_out += usize::from(name == point_cloud);
            name != point_cloud
        });
        if left_out > 0 {
            *outcome.not_yet_written_in_3_0.entry(source).or_insert(0) += left_out;
        }
        nested.retain(|child| {
            let keep = !not_written_in_3_0(prefixes, &child.object.class);
            if !keep {
                record_left_out(&child.object, &mut outcome.not_yet_written_in_3_0);
            }
            keep
        });
    }

    // CityGML declares each class's properties as an `xs:sequence`, so
    // arrival order is not good enough: geometry, attribute properties and
    // nested objects share one list and are emitted in schema order. The
    // class model is the same for every entry, so look it up once; the key
    // is computed once per entry and the sort stays stable. Placement and
    // containment numbered the other slots against this same model.
    let model = schema.class_for_element(&class.element);

    let settled = settle_geometry(geometries, &class, model, schema, prefixes)?;
    if settled.lod1_surfaces_dropped > 0 {
        *outcome.lod1_surfaces_dropped.entry(source).or_insert(0) += settled.lod1_surfaces_dropped;
    }
    if settled.not_written > 0 {
        *outcome.geometry_not_written.entry(source).or_insert(0) += settled.not_written;
    }
    if settled.tin_appearance_dropped > 0 {
        *outcome.tin_appearance_dropped.entry(source).or_insert(0) +=
            settled.tin_appearance_dropped;
    }

    let mut children: Vec<SettledChild> = nested
        .into_iter()
        .map(|nested| {
            Ok(SettledChild {
                slot: nested.slot,
                property: nested.property,
                object: settle_node(nested.object, schema, prefixes, outcome)?,
            })
        })
        .collect::<Result<_, SinkError>>()?;
    // Sorted here rather than only at the point of writing, so the
    // shared-geometry plan meets siblings in the order the document shows
    // them: of two occurrences equally well placed, the first is the one
    // written in full. Everything that walks a settled tree afterwards, id
    // claiming included, follows this order rather than deriving it again.
    children.sort_by_key(|child| child.slot);

    Ok(SettledNode {
        class,
        key,
        gml_id,
        entries: settled.entries,
        properties,
        children,
        source,
    })
}

/// The `gml:id` each source key was written under, from
/// [`CityGmlXmlWriter::claim_object_ids`].
///
/// A key belongs to one object: copies of one object are dropped before the
/// write, so two objects left holding one key are two different objects that
/// arrived under the same `gml:id`, as two source documents joined into one
/// output document can. Neither of them owns the key, so the key resolves to
/// nothing rather than to whichever was claimed first: a link that cannot say
/// which object it means is kept as it was written, and reported, which is
/// what a link to an object the document does not write already does.
#[derive(Debug, Default)]
pub(super) struct ClaimedIds {
    by_key: HashMap<String, String>,
    ambiguous: HashSet<String>,
}

/// What a link's `gml:id` names among the objects the document writes.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum LinkTarget<'a> {
    /// One written object, which is written with this `gml:id`.
    Written(&'a str),
    /// No written object.
    NotWritten,
    /// More than one written object, so which is meant cannot be told.
    Ambiguous,
}

impl ClaimedIds {
    /// Record that the object keyed `key` is written with `id`.
    fn claim(&mut self, key: &str, id: &str) {
        if self.by_key.contains_key(key) {
            self.ambiguous.insert(key.to_owned());
            return;
        }
        self.by_key.insert(key.to_owned(), id.to_owned());
    }

    /// What `key` names among the written objects.
    pub(super) fn target(&self, key: &str) -> LinkTarget<'_> {
        if self.ambiguous.contains(key) {
            return LinkTarget::Ambiguous;
        }
        match self.by_key.get(key) {
            Some(id) => LinkTarget::Written(id),
            None => LinkTarget::NotWritten,
        }
    }
}

/// One object with its geometry settled, and the objects nested in it the
/// same way: the tree exactly as it will be written.
///
/// Settling the whole tree first is what lets the shared-geometry plan run
/// over the surfaces that reach the document rather than over the ones the
/// converter offered.
pub(super) struct SettledNode {
    pub(super) class: CityClass,
    /// The key the object was grouped and joined by, carried from
    /// [`ObjectNode::key`]: ids are claimed per source key after settling.
    pub(super) key: Option<String>,
    pub(super) gml_id: Option<String>,
    /// Each on a property the class declares, at most one per property.
    pub(super) entries: Vec<GeometryEntry>,
    pub(super) properties: Vec<Placed>,
    /// In the order they are written, which is by slot.
    pub(super) children: Vec<SettledChild>,
    pub(super) source: usize,
}

/// A settled object and the parent property it is written inside.
pub(super) struct SettledChild {
    pub(super) slot: usize,
    pub(super) property: QName,
    pub(super) object: SettledNode,
}

impl SurfaceTree for SettledNode {
    fn source(&self) -> usize {
        self.source
    }

    fn entries(&self) -> &[GeometryEntry] {
        &self.entries
    }

    fn children(&self) -> Vec<&Self> {
        self.children.iter().map(|child| &child.object).collect()
    }
}

/// What [`settle_geometry`] leaves one object to write, and what it left out.
struct SettledGeometry {
    /// Each on a property the class declares, at most one entry per property.
    entries: Vec<GeometryEntry>,
    /// `lod1MultiSurface` properties the LOD1 exclusive-shell rule dropped.
    lod1_surfaces_dropped: usize,
    /// Entries the class declares no property for.
    not_written: usize,
    /// Terrain entries whose triangles carried a material or texture, now
    /// written without it.
    tin_appearance_dropped: usize,
}

/// The geometry steps every object runs, top-level or nested, against its
/// own class, whose content model is `model`.
///
/// Each entry is first settled on a property the class declares, so two that
/// land on the same one collapse too. Schema order is the `xs:sequence` half of
/// the content model; cardinality is the other half, so duplicate geometry
/// collapses here, before the caller sorts, rather than being written as
/// siblings.
fn settle_geometry(
    entries: Vec<GeometryEntry>,
    class: &CityClass,
    model: Option<&ClassModel>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
) -> Result<SettledGeometry, SinkError> {
    let (mut settled, not_written) = settle_properties(entries, class, model, schema, prefixes);
    let tin_appearance_dropped = triangulate_tin(&mut settled, class, schema, prefixes)?;
    let mut entries = merge_duplicate_properties(settled, class);
    let lod1_surfaces_dropped = enforce_lod1_shell(&mut entries, class, schema);
    Ok(SettledGeometry {
        entries,
        lod1_surfaces_dropped,
        not_written,
        tin_appearance_dropped,
    })
}

/// Give every triangle mesh the element its settled property holds, and count
/// the entries whose triangles lose a material or texture on the way: a
/// `gml:Triangle` patch has no `gml:id` to be a target.
///
/// On a `dem:tin`, a `gml:MultiSurface` of triangles becomes the
/// `gml:TriangulatedSurface` the property holds. Anywhere else, a triangulated
/// surface the converter kept compact becomes a `gml:MultiSurface`, so a
/// building's triangles are written as polygons. Runs before entries on one
/// property merge, so a mesh and a polygon soup on one `dem:tin` merge as one
/// triangulated surface.
///
/// The sink's terrain pass rejects a face that is not a triangle before the
/// writer runs, so one here means the writer was called around that pass. It
/// is an error rather than a patch cut down to three corners.
#[cfg(feature = "new-geometry")]
fn triangulate_tin(
    entries: &mut [GeometryEntry],
    class: &CityClass,
    schema: &SchemaSet,
    prefixes: &Prefixes,
) -> Result<usize, SinkError> {
    let tin = relief::tin_property(schema, prefixes, class).map(|tin| tin.local);
    let mut dropped = 0;
    for entry in entries.iter_mut() {
        let on_tin = tin
            .as_ref()
            .is_some_and(|tin| geometry_property_name(entry, class) == *tin);
        match &mut entry.element {
            GmlElement::MultiSurface { surfaces, .. } if on_tin => {
                if !surfaces.iter().all(relief::is_triangle) {
                    return Err(SinkError::CityGmlWriter(format!(
                        "a {} holds a face that is not a triangle on its terrain property, which \
                         only a gml:TriangulatedSurface can fill",
                        class.element.local
                    )));
                }
                let surfaces = std::mem::take(surfaces);
                if surfaces
                    .iter()
                    .any(|surface| surface.material_idx.is_some() || surface.texture_idx.is_some())
                {
                    dropped += 1;
                }
                let mut triangles = GmlTriangles::default();
                // `is_triangle` holds for an open or closed ring of three
                // corners, so its first three positions are its corners.
                for surface in surfaces {
                    if let [a, b, c, ..] = surface.exterior[..] {
                        triangles.push([a, b, c]);
                    }
                }
                entry.element = GmlElement::TriangulatedSurface { triangles };
            }
            GmlElement::TriangulatedSurface { triangles } if !on_tin => {
                entry.element = GmlElement::MultiSurface {
                    id: None,
                    surfaces: std::mem::take(triangles).into_surfaces(),
                };
            }
            _ => {}
        }
    }
    Ok(dropped)
}

/// Legacy geometry has no terrain pass, and its converter emits no
/// triangulated surface.
#[cfg(not(feature = "new-geometry"))]
fn triangulate_tin(
    _entries: &mut [GeometryEntry],
    _class: &CityClass,
    _schema: &SchemaSet,
    _prefixes: &Prefixes,
) -> Result<usize, SinkError> {
    Ok(0)
}

/// Settle each entry on a property `class` declares, and count the entries it
/// declares none for.
///
/// The first name the class declares wins, tried in this order:
///
/// 1. the name the entry asks for, its source property or the one synthesised
///    from its LOD and family;
/// 2. the class's own `lod{N}{Family}` for the entry's LOD and GML family.
///    The legacy world flattens nested objects onto their feature, so a
///    `tun:TunnelInstallation`'s `lod3Geometry` arrives on a `tun:Tunnel`,
///    which declares no `lodNGeometry` but does declare `lod3MultiSurface`.
///    For a synthesised name this is the name step 1 already tried;
/// 3. that LOD's `lodNGeometry`, a `gml:GeometryPropertyType`, which holds any
///    GML geometry;
/// 4. for a lone `gml:Solid`, that LOD's `lodNMultiSolid`: `veg:PlantCover`
///    declares no `lodNSolid` and no `lodNGeometry`;
/// 5. for a class that holds terrain, its `dem:tin`.
///
/// Otherwise no element the class declares can carry the entry, so it is left
/// out rather than written as one the schemas reject: `frn:CityFurniture` has
/// no `lod2MultiSurface`, `bldg:Building` has neither `lod0MultiSurface` nor
/// `lod0Geometry`, and nothing exists above LOD4.
///
/// A lone solid stays a `gml:Solid` so `lodNSolid` names what it wraps, but a
/// property typed `gml:MultiSolidPropertyType` holds only a `gml:MultiSolid`,
/// so a solid settled on one, by its source name or by step 4, becomes a
/// multi-solid of one: a source `lod2MultiSolid` with a single member arrives
/// as a lone solid.
///
/// A source name is checked as well as a synthesised one, because it stops
/// being declared once the feature is written as a different class. The
/// settled name is stored on the entry, so merging and the LOD1 shell rule see
/// the name that is written: a renamed `lod3MultiSurface` merges with the
/// class's own.
fn settle_properties(
    entries: Vec<GeometryEntry>,
    class: &CityClass,
    model: Option<&ClassModel>,
    schema: &SchemaSet,
    prefixes: &Prefixes,
) -> (Vec<GeometryEntry>, usize) {
    let declares = |local: &str| {
        let property = property_qname(model, class, prefixes, local.to_string());
        model
            .and_then(|model| model.slot_index(&property))
            .is_some()
    };
    let holds_multi_solid = |local: &str| {
        let property = property_qname(model, class, prefixes, local.to_string());
        placement::property_type(schema, &class.element, &property).is_some_and(|ty| {
            ty.namespace == prefixes.profile().gml && ty.local == "MultiSolidPropertyType"
        })
    };
    // The last resort: a relief class holds geometry only in `dem:tin`, so
    // terrain needs no property name and no LOD that matches.
    #[cfg(feature = "new-geometry")]
    let tin = relief::tin_property(schema, prefixes, class).map(|tin| tin.local);
    let mut settled = Vec::with_capacity(entries.len());
    let mut not_written = 0;
    for mut entry in entries {
        let mut candidates = vec![
            geometry_property_name(&entry, class),
            family_property_name(&entry),
            format!("lod{}Geometry", entry.lod),
        ];
        if matches!(entry.element, GmlElement::Solid(_)) {
            candidates.push(format!("lod{}MultiSolid", entry.lod));
        }
        #[cfg(feature = "new-geometry")]
        candidates.extend(tin.clone());
        let Some(property) = candidates.into_iter().find(|name| declares(name)) else {
            not_written += 1;
            continue;
        };
        if holds_multi_solid(&property) {
            entry.element = match entry.element {
                GmlElement::Solid(solid) => GmlElement::MultiSolid {
                    id: None,
                    solids: vec![solid],
                },
                other => other,
            };
        }
        entry.property = Some(property);
        settled.push(entry);
    }
    (settled, not_written)
}

/// Collapse entries that resolve to the same property name into one element.
///
/// Every `lodNXxx` property is declared `minOccurs="0"` with no `maxOccurs` in
/// the CityGML schemas, so it may appear at most once; `boundedBy` is the only
/// repeating one. One object can still arrive with two entries naming the same
/// property: several geometry members of one owner, a non-city-object owner
/// folded into its parent, or, in the legacy world, nested objects flattened
/// onto the feature. Writing both produces a document no validator accepts, so
/// they merge into a single multi-geometry here.
///
/// This keeps the geometry while losing which member each piece came from.
/// Each piece belongs to the same object either way, so nothing survives the
/// merge that would have survived without it.
fn merge_duplicate_properties(
    entries: Vec<GeometryEntry>,
    class: &CityClass,
) -> Vec<GeometryEntry> {
    let mut merged: Vec<GeometryEntry> = Vec::with_capacity(entries.len());
    for entry in entries {
        let name = geometry_property_name(&entry, class);
        let unfolded = match merged
            .iter_mut()
            .find(|held| geometry_property_name(held, class) == name)
        {
            Some(held) => absorb(held, entry),
            None => Some(entry),
        };
        // Nothing that cannot be folded is thrown away: it stays a separate
        // entry, so the document keeps all of its geometry, and the schema gate
        // still sees the problem.
        if let Some(entry) = unfolded {
            merged.push(entry);
        }
    }
    merged
}

/// The heads whose substitutes carry the LOD1 exclusive-shell rule.
/// 2.0 only: 3.0 spaces declare no `lod1MultiSurface`, so the XSD already excludes the conflict.
const EXCLUSIVE_LOD1_SHELL_HEADS: [(&str, &str); 3] = [
    (
        "http://www.opengis.net/citygml/building/2.0",
        "_AbstractBuilding",
    ),
    (
        "http://www.opengis.net/citygml/bridge/2.0",
        "_AbstractBridge",
    ),
    (
        "http://www.opengis.net/citygml/tunnel/2.0",
        "_AbstractTunnel",
    ),
];

/// Whether this class inherits the LOD1 exclusive-shell rule.
///
/// CityGML 2.0 states it identically for `_AbstractBuilding` (§10.3.4),
/// `_AbstractTunnel` and `_AbstractBridge`: at LOD1 the volumetric and surface
/// parts of the exterior shell are identical, so either `lodNSolid` or
/// `lodNMultiSurface` must be used, but not both, and from LOD2 the two may be
/// modelled individually and complementary. `WaterBody` declares the same pair
/// at LOD1 and carries no such restriction, so it is deliberately absent here.
/// An ADE class substituting for one of the three inherits the rule with it.
fn has_exclusive_lod1_shell(class: &CityClass, schema: &SchemaSet) -> bool {
    EXCLUSIVE_LOD1_SHELL_HEADS.iter().any(|(namespace, local)| {
        schema.substitutes_for(&class.element, &QName::new(*namespace, *local))
    })
}

/// Drop `lod1MultiSurface` when `lod1Solid` is also present, and report it.
///
/// The XSD declares the two as independent optional elements, so a document
/// carrying both validates and the CI schema gate cannot catch this. The rule
/// exists only in the specification text, which is why it is enforced here.
///
/// The solid wins because `building.xsd` says the multi-surface form is the one
/// to use when the geometry is not a topologically clean solid, making the solid
/// the primary representation. Since the spec also defines the two as identical
/// at LOD1, the dropped surfaces are redundant rather than additional.
fn enforce_lod1_shell(
    entries: &mut Vec<GeometryEntry>,
    class: &CityClass,
    schema: &SchemaSet,
) -> usize {
    if !has_exclusive_lod1_shell(class, schema) {
        return 0;
    }
    let names: Vec<String> = entries
        .iter()
        .map(|entry| geometry_property_name(entry, class))
        .collect();
    if !names.iter().any(|name| name == "lod1Solid") {
        return 0;
    }
    let before = entries.len();
    let mut index = 0;
    entries.retain(|_| {
        let keep = names[index] != "lod1MultiSurface";
        index += 1;
        keep
    });
    before - entries.len()
}

/// Fold `extra`'s geometry into `held`, which already occupies that property.
/// Hands `extra` back if it cannot, which is whenever the GML families differ:
/// a second `gml:Solid` has nowhere to go inside a `SolidPropertyType` property.
fn absorb(held: &mut GeometryEntry, extra: GeometryEntry) -> Option<GeometryEntry> {
    match (&mut held.element, extra.element) {
        (
            GmlElement::MultiSurface { surfaces, .. },
            GmlElement::MultiSurface { surfaces: more, .. },
        ) => surfaces.extend(more),
        (GmlElement::MultiCurve { curves, .. }, GmlElement::MultiCurve { curves: more, .. }) => {
            curves.extend(more)
        }
        (GmlElement::MultiSolid { solids, .. }, GmlElement::MultiSolid { solids: more, .. }) => {
            solids.extend(more)
        }
        (
            GmlElement::TriangulatedSurface { triangles },
            GmlElement::TriangulatedSurface { triangles: more },
        ) => triangles.extend(more),
        (_, element) => {
            return Some(GeometryEntry {
                crs: Default::default(),
                lod: extra.lod,
                property: extra.property,
                owner: extra.owner,
                element,
            });
        }
    }
    None
}

/// Where the property `local` sits in `class`'s content model, or
/// `usize::MAX` for a name no slot accepts. `settle_properties` leaves such a
/// name out before anything is sorted, so only declared names reach the sort.
#[cfg(test)]
fn property_position(schema: &SchemaSet, class: &CityClass, local: &str) -> usize {
    let model = schema.class_for_element(&class.element);
    let property = property_qname(model, class, &Prefixes::citygml2(), local.to_string());
    slot_position(model, &property)
}

fn slot_position(model: Option<&ClassModel>, property: &QName) -> usize {
    model
        .and_then(|model| model.slot_index(property))
        .unwrap_or(usize::MAX)
}

/// The property `local` of `class`, in the namespace of the first slot that
/// declares that local name: an ADE class writes the `bldg:lod2Solid` it
/// inherits, not `uro:lod2Solid`. A name no slot declares, or one declared in a
/// namespace `prefixes` cannot write, stays in the class's own namespace.
fn property_qname(
    model: Option<&ClassModel>,
    class: &CityClass,
    prefixes: &Prefixes,
    local: String,
) -> QName {
    let namespace = model
        .into_iter()
        .flat_map(|model| model.slots())
        .filter_map(|slot| slot.declared.as_ref())
        .find(|declared| declared.local == local)
        .map(|declared| declared.namespace.as_str())
        .filter(|namespace| prefixes.prefix_of(namespace).is_some())
        .unwrap_or(class.element.namespace.as_str());
    QName::new(namespace, local)
}

fn format_uv_coords(uvs: &[[f64; 2]]) -> String {
    uvs.iter()
        .map(|uv| format!("{} {}", uv[0], uv[1]))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use reearth_flow_types::material::X3DMaterial;

    use super::*;
    use crate::file::citygml::model::NestedObject;

    const SRS: &str = "http://www.opengis.net/def/crs/EPSG/0/6697";

    use reearth_flow_citygml::schema::{CityGmlVersion, SchemaSet};

    use super::super::classes;

    const URO: &str = "https://www.geospatial.jp/iur/uro/3.1";

    /// The 17 classes the writer wrote before classes resolved by name.
    const ALL_CITY_TYPES: [&str; 17] = [
        "bldg:Building",
        "bldg:BuildingPart",
        "tran:Road",
        "tran:Railway",
        "tran:Track",
        "tran:Square",
        "brid:Bridge",
        "brid:BridgePart",
        "tun:Tunnel",
        "tun:TunnelPart",
        "wtr:WaterBody",
        "luse:LandUse",
        "veg:SolitaryVegetationObject",
        "veg:PlantCover",
        "frn:CityFurniture",
        "dem:ReliefFeature",
        "gen:GenericCityObject",
    ];

    /// A core class, resolved as the sink resolves it.
    fn class(value: &str) -> CityClass {
        classes::resolve(value, &Prefixes::citygml2(), SchemaSet::core().unwrap()).unwrap()
    }

    /// The i-UR 3.1 schema from the PLATEAU fixture, with `uro` bound.
    fn iur() -> (SchemaSet, Prefixes) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/data/fixtures/plateau-citymodel/15202_nagaoka-shi_city_2024_citygml_1_op/schemas/iur/uro/3.1/urbanObject.xsd");
        let set = SchemaSet::with_ade(&[path]).unwrap();
        let prefixes = Prefixes::with_ade(&[("uro".into(), URO.into())]);
        (set, prefixes)
    }

    /// Every name `geometry_property_name` can produce for a class.
    fn geometry_names(city_type: &CityClass) -> Vec<String> {
        let families: &[&str] = if city_type.is_generic() {
            &["Geometry"]
        } else {
            &["Solid", "MultiSolid", "MultiSurface", "MultiCurve"]
        };
        (0..=4)
            .flat_map(|lod| families.iter().map(move |f| format!("lod{lod}{f}")))
            .collect()
    }

    fn frozen_order() -> HashMap<String, Vec<String>> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../citygml/tests/data/content_model_2_0.txt");
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| {
                let (class, props) = line.split_once('\t').unwrap();
                (
                    class.to_owned(),
                    props.split(' ').map(str::to_owned).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn every_city_type_has_a_class_model() {
        let schema = SchemaSet::core().unwrap();
        for value in ALL_CITY_TYPES {
            assert!(
                schema.class_for_element(&class(value).element).is_some(),
                "{value}"
            );
        }
    }

    /// The switch must not reorder anything: a name the old table listed keeps
    /// its relative order, and a name it did not list still sorts last.
    #[test]
    fn geometry_properties_order_exactly_as_the_generated_table_did() {
        let schema = SchemaSet::core().unwrap();
        let frozen = frozen_order();
        for value in ALL_CITY_TYPES {
            let city_type = class(value);
            let old = &frozen[&city_type.element.local];
            let mut listed: Vec<(usize, usize)> = Vec::new();
            // The names the writer builds, plus every `lod*` property the old
            // table listed for the class: converters supply some of those
            // (`lodNGeometry`, terrain intersections, `lod0FootPrint`, ...).
            let mut names = geometry_names(&city_type);
            names.extend(old.iter().filter(|p| p.starts_with("lod")).cloned());
            names.sort();
            names.dedup();
            for name in names {
                let new = property_position(schema, &city_type, &name);
                match old.iter().position(|p| *p == name) {
                    Some(old_index) => {
                        assert_ne!(new, usize::MAX, "{value} {name} lost its slot");
                        listed.push((old_index, new));
                    }
                    None => assert_eq!(new, usize::MAX, "{value} {name} gained a slot"),
                }
            }
            listed.sort();
            assert!(
                listed.windows(2).all(|w| w[0].1 < w[1].1),
                "{value} order changed: {listed:?}"
            );
        }
    }

    /// Coordinates as the compiled world stores them, chosen so both formatters
    /// emit the *same* `posList`. That equality is the axis-order invariant, and
    /// it is why every expected XML string below is written once.
    #[cfg(not(feature = "new-geometry"))]
    mod fixture {
        /// Exterior: 3 coords → posList "35 139 0 35 139.1 0 35.1 139 0"
        /// (integer-valued floats drop the decimal).
        pub fn triangle() -> Vec<[f64; 3]> {
            vec![[139.0, 35.0, 0.0], [139.1, 35.0, 0.0], [139.0, 35.1, 0.0]]
        }

        /// Offset from `triangle()` so the two are distinguishable in an expected
        /// posList: "35.01 139.01 1 35.01 139.02 1 35.02 139.01 1".
        pub fn offset_triangle() -> Vec<[f64; 3]> {
            vec![
                [139.01, 35.01, 1.0],
                [139.02, 35.01, 1.0],
                [139.01, 35.02, 1.0],
            ]
        }
    }

    #[cfg(feature = "new-geometry")]
    mod fixture {
        /// The same triangle, stored in EPSG:6697's declared order (lat, lon,
        /// height), which the identity formatter writes unchanged.
        pub fn triangle() -> Vec<[f64; 3]> {
            vec![[35.0, 139.0, 0.0], [35.0, 139.1, 0.0], [35.1, 139.0, 0.0]]
        }

        pub fn offset_triangle() -> Vec<[f64; 3]> {
            vec![
                [35.01, 139.01, 1.0],
                [35.01, 139.02, 1.0],
                [35.02, 139.01, 1.0],
            ]
        }
    }

    use fixture::{offset_triangle, triangle};

    /// A geometry-only surface: no material, no texture, so the writer mints no
    /// `gml:id` for it and the expected XML stays about the nesting.
    fn plain_surface(exterior: Vec<[f64; 3]>) -> GmlSurface {
        GmlSurface {
            id: None,
            exterior,
            interiors: vec![],
            material_idx: None,
            texture_idx: None,
            uv_exterior: vec![],
            uv_interiors: vec![],
        }
    }

    /// Write several geometry entries as one Building city object and return the
    /// XML. Separate from `write_entry` because cardinality only shows up with
    /// more than one entry in hand.
    fn write_entries(entries: Vec<GeometryEntry>) -> String {
        write_entries_as(CityGmlVersion::V2, entries)
    }

    /// [`write_entries`] against the core schemas of `version`.
    fn write_entries_as(version: CityGmlVersion, entries: Vec<GeometryEntry>) -> String {
        let schema = SchemaSet::core_of(version).unwrap();
        let prefixes = Prefixes::for_version(version);
        let building = classes::resolve("bldg:Building", &prefixes, schema).unwrap();
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        w.set_schema(schema, prefixes);
        w.write_city_object(&building, entries, Vec::new(), Some("obj-001"), None)
            .unwrap();
        w.flush_appearances().unwrap();
        String::from_utf8(buf).unwrap()
    }

    /// A building whose LOD-2 geometry came from two boundary surfaces, which is
    /// what the reader hands over for a `bldg:Building` carrying two
    /// `bldg:WallSurface` children: one member each, both naming the same source
    /// property.
    ///
    /// `bldg:lod2MultiSurface` is declared `minOccurs="0"` with no `maxOccurs` in
    /// `building.xsd`, so it may appear **once**. Only `bldg:boundedBy` is
    /// `maxOccurs="unbounded"`. Emitting the property twice is therefore invalid
    /// against the schema, and no validator will accept the document.
    #[test]
    fn duplicate_lod_property_is_merged_into_one_element() {
        let entries = vec![
            GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2MultiSurface".to_string()),
                owner: Default::default(),
                element: GmlElement::MultiSurface {
                    id: None,
                    surfaces: vec![plain_surface(triangle())],
                },
            },
            GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2MultiSurface".to_string()),
                owner: Default::default(),
                element: GmlElement::MultiSurface {
                    id: None,
                    surfaces: vec![plain_surface(offset_triangle())],
                },
            },
        ];

        let xml = write_entries(entries);

        assert_eq!(
            xml.matches("<bldg:lod2MultiSurface>").count(),
            1,
            "the property may appear at most once, got {} occurrences:\n{xml}",
            xml.matches("<bldg:lod2MultiSurface>").count()
        );
        assert_eq!(
            xml.matches("<gml:surfaceMember>").count(),
            2,
            "merging must keep both surfaces, not drop one:\n{xml}"
        );
    }

    /// Curves collide the same way surfaces do: `lod0RoofEdge` is one property,
    /// and two source objects carrying it arrive as two entries. Merging must
    /// keep both curves rather than letting the second one fall on the floor.
    #[test]
    fn duplicate_curve_property_keeps_every_curve() {
        let entries = vec![
            GeometryEntry {
                crs: Default::default(),
                lod: 0,
                property: Some("lod0RoofEdge".to_string()),
                owner: Default::default(),
                element: GmlElement::MultiCurve {
                    id: None,
                    curves: vec![triangle()],
                },
            },
            GeometryEntry {
                crs: Default::default(),
                lod: 0,
                property: Some("lod0RoofEdge".to_string()),
                owner: Default::default(),
                element: GmlElement::MultiCurve {
                    id: None,
                    curves: vec![offset_triangle()],
                },
            },
        ];

        let xml = write_entries(entries);

        assert_eq!(
            xml.matches("<bldg:lod0RoofEdge>").count(),
            1,
            "the property may appear at most once:\n{xml}"
        );
        assert_eq!(
            xml.matches("<gml:curveMember>").count(),
            2,
            "merging must keep both curves, not drop one:\n{xml}"
        );
    }

    /// Two solids cannot share one `lod2Solid`, because `gml:SolidPropertyType`
    /// holds exactly one `gml:Solid`. There is no valid single-property output
    /// for this input, so the writer keeps both rather than silently discarding
    /// one: the document stays invalid and the schema gate still reports it,
    /// which is the lesser of the two failures.
    ///
    /// The real fix is nesting, since two solids at one LOD means two objects.
    /// Until that lands this is a known limitation, pinned here so a future
    /// change to drop-on-collide cannot slip in unnoticed.
    #[test]
    fn unmergeable_solids_are_kept_rather_than_dropped() {
        let solid = |exterior: Vec<[f64; 3]>| GmlSolid {
            id: None,
            exterior: vec![plain_surface(exterior)],
            interiors: vec![],
        };
        let entries = vec![
            GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2Solid".to_string()),
                owner: Default::default(),
                element: GmlElement::Solid(solid(triangle())),
            },
            GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2Solid".to_string()),
                owner: Default::default(),
                element: GmlElement::Solid(solid(offset_triangle())),
            },
        ];

        let xml = write_entries(entries);

        assert_eq!(
            xml.matches("<gml:Solid").count(),
            2,
            "neither solid may be discarded:\n{xml}"
        );
    }

    /// GML 3.2 bounds a solid with `gml:Shell`; `gml:CompositeSurface` is
    /// GML 3.1.1's shell and not allowed there.
    #[test]
    fn a_3_0_solid_shell_is_a_gml_shell() {
        let solid = GmlSolid {
            id: None,
            exterior: vec![plain_surface(triangle())],
            interiors: vec![vec![plain_surface(offset_triangle())]],
        };
        let xml = write_entries_as(
            CityGmlVersion::V3,
            vec![GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2Solid".to_string()),
                owner: Default::default(),
                element: GmlElement::Solid(solid),
            }],
        );
        assert!(
            xml.contains("<core:lod2Solid><gml:Solid"),
            "the solid is written: {xml}"
        );
        assert!(
            xml.contains("<gml:exterior><gml:Shell><gml:surfaceMember>"),
            "{xml}"
        );
        assert!(
            xml.contains("<gml:interior><gml:Shell><gml:surfaceMember>"),
            "{xml}"
        );
        assert!(!xml.contains("CompositeSurface"), "{xml}");
    }

    /// GML 3.2 holds a triangulated surface's triangles in `gml:patches`.
    #[test]
    fn a_3_0_tin_uses_gml_patches() {
        let version = CityGmlVersion::V3;
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        w.set_schema(
            SchemaSet::core_of(version).unwrap(),
            Prefixes::for_version(version),
        );
        w.write_triangulated_surface(&tris(&[0.0, 1.0])).unwrap();
        let xml = String::from_utf8(buf).unwrap();
        assert!(
            xml.contains("<gml:TriangulatedSurface srsName=")
                && xml.contains("<gml:patches><gml:Triangle>"),
            "{xml}"
        );
        assert!(xml.contains("</gml:Triangle></gml:patches>"), "{xml}");
        assert!(!xml.contains("trianglePatches"), "{xml}");
    }

    /// In 3.0 a city model holds its appearances in `core:appearanceMember`.
    #[test]
    fn a_3_0_appearance_member_is_a_core_property() {
        let version = CityGmlVersion::V3;
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        w.set_schema(
            SchemaSet::core_of(version).unwrap(),
            Prefixes::for_version(version),
        );
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: None,
            materials: vec![X3DMaterial::default()],
            textures: vec![],
        };
        let painted = SurfaceAppearance {
            surface_id: "poly_1".to_owned(),
            material_idx: Some(0),
            texture_idx: None,
            uv_exterior: vec![],
            uv_interiors: vec![],
            ext_ring_id: None,
            int_ring_ids: vec![],
        };
        w.pending_appearances.push((appearance, vec![painted]));
        w.flush_appearances().unwrap();
        let xml = String::from_utf8(buf).unwrap();
        assert!(xml.starts_with("<core:appearanceMember>"), "{xml}");
        assert!(xml.ends_with("</core:appearanceMember>"), "{xml}");
        assert!(!xml.contains("app:appearanceMember"), "{xml}");
    }

    /// Flushes one appearance for `surfaces` from a 3.0 writer and returns the markup.
    fn flush_3_0_appearance(
        appearance: AppearanceBundle,
        surfaces: Vec<SurfaceAppearance>,
    ) -> String {
        let version = CityGmlVersion::V3;
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        w.set_schema(
            SchemaSet::core_of(version).unwrap(),
            Prefixes::for_version(version),
        );
        w.pending_appearances.push((appearance, surfaces));
        w.flush_appearances().unwrap();
        String::from_utf8(buf).unwrap()
    }

    fn wall_texture() -> AppearanceBundle {
        AppearanceBundle {
            local_targets: Vec::new(),
            theme: None,
            materials: vec![],
            textures: vec![GmlTexture {
                wrap_mode: None,
                key: "wall.png".to_string(),
                uri: "wall.png".to_string(),
            }],
        }
    }

    fn textured(
        ext_ring_id: Option<&str>,
        uv_interiors: Vec<Vec<[f64; 2]>>,
        int_ring_ids: &[&str],
    ) -> SurfaceAppearance {
        SurfaceAppearance {
            surface_id: "poly_1".to_owned(),
            material_idx: None,
            texture_idx: Some(0),
            uv_exterior: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
            uv_interiors,
            ext_ring_id: ext_ring_id.map(str::to_owned),
            int_ring_ids: int_ring_ids.iter().map(|id| (*id).to_owned()).collect(),
        }
    }

    /// In 3.0 an appearance holds a material in `app:surfaceData`.
    #[test]
    fn a_3_0_material_is_written_in_surface_data() {
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: Some("rgbTexture".to_owned()),
            materials: vec![X3DMaterial::default()],
            textures: vec![],
        };
        let painted = SurfaceAppearance {
            surface_id: "poly_1".to_owned(),
            material_idx: Some(0),
            texture_idx: None,
            uv_exterior: vec![],
            uv_interiors: vec![],
            ext_ring_id: None,
            int_ring_ids: vec![],
        };
        let xml = flush_3_0_appearance(appearance, vec![painted]);
        assert!(xml.contains("<core:appearanceMember><app:Appearance><app:theme>rgbTexture</app:theme><app:surfaceData><app:X3DMaterial>"), "{xml}");
        assert!(xml.contains("<app:target>#poly_1</app:target></app:X3DMaterial></app:surfaceData></app:Appearance></core:appearanceMember>"), "{xml}");
        assert!(!xml.contains("surfaceDataMember"), "{xml}");
    }

    /// In 3.0 a texture names each surface it covers in an `app:TextureAssociation`.
    #[test]
    fn a_3_0_texture_target_is_a_texture_association() {
        let xml = flush_3_0_appearance(
            wall_texture(),
            vec![textured(Some("poly_1_e"), vec![], &[])],
        );
        assert!(xml.contains(concat!(
            "<app:surfaceData><app:ParameterizedTexture><app:imageURI>wall.png</app:imageURI><app:mimeType>image/png</app:mimeType>",
            "<app:textureParameterization><app:TextureAssociation><app:target>#poly_1</app:target>",
            "<app:textureParameterization><app:TexCoordList><app:textureCoordinates>0 0 1 0 0.5 1</app:textureCoordinates>",
            "<app:ring>#poly_1_e</app:ring></app:TexCoordList></app:textureParameterization>",
            "</app:TextureAssociation></app:textureParameterization></app:ParameterizedTexture></app:surfaceData>",
        )), "{xml}");
        assert!(!xml.contains("uri="), "{xml}");
    }

    #[test]
    fn a_texture_with_an_unknown_format_omits_its_mime_type() {
        let mut appearance = wall_texture();
        appearance.textures[0].uri = "wall.unknown".to_owned();
        let xml = flush_3_0_appearance(appearance, vec![textured(Some("poly_1_e"), vec![], &[])]);
        assert!(
            xml.contains("<app:imageURI>wall.unknown</app:imageURI>"),
            "{xml}"
        );
        assert!(!xml.contains("app:mimeType"), "{xml}");
    }

    /// A 3.0 `app:TexCoordList` lists every ring's coordinates, then every
    /// ring, both in the order exterior then interiors.
    #[test]
    fn a_3_0_texture_with_holes_lists_all_coordinates_then_all_rings() {
        let xml = flush_3_0_appearance(
            wall_texture(),
            vec![textured(
                Some("poly_1_e"),
                vec![
                    vec![[0.1, 0.1], [0.2, 0.1], [0.1, 0.2]],
                    vec![[0.6, 0.6], [0.7, 0.6], [0.6, 0.7]],
                ],
                &["poly_1_i0", "poly_1_i1"],
            )],
        );
        assert!(xml.contains(concat!(
            "<app:TexCoordList>",
            "<app:textureCoordinates>0 0 1 0 0.5 1</app:textureCoordinates>",
            "<app:textureCoordinates>0.1 0.1 0.2 0.1 0.1 0.2</app:textureCoordinates>",
            "<app:textureCoordinates>0.6 0.6 0.7 0.6 0.6 0.7</app:textureCoordinates>",
            "<app:ring>#poly_1_e</app:ring><app:ring>#poly_1_i0</app:ring><app:ring>#poly_1_i1</app:ring>",
            "</app:TexCoordList>",
        )), "{xml}");
    }

    /// An interior UV list with no ring written for it drops out of both lists.
    #[test]
    fn a_3_0_interior_without_a_ring_leaves_out_its_coordinates() {
        let xml = flush_3_0_appearance(
            wall_texture(),
            vec![textured(
                Some("poly_1_e"),
                vec![
                    vec![[0.1, 0.1], [0.2, 0.1], [0.1, 0.2]],
                    vec![[0.6, 0.6], [0.7, 0.6], [0.6, 0.7]],
                ],
                &["poly_1_i0"],
            )],
        );
        assert_eq!(xml.matches("<app:textureCoordinates>").count(), 2, "{xml}");
        assert_eq!(xml.matches("<app:ring>").count(), 2, "{xml}");
        assert!(!xml.contains("0.6 0.6"), "{xml}");
    }

    /// A 3.0 target with no ring id at all has nothing to associate the texture with.
    #[test]
    fn a_3_0_target_without_a_ring_writes_no_association() {
        let xml = flush_3_0_appearance(wall_texture(), vec![textured(None, vec![], &[])]);
        assert!(
            xml.contains(
                "<app:surfaceData><app:ParameterizedTexture><app:imageURI>wall.png</app:imageURI>"
            ),
            "{xml}"
        );
        assert!(!xml.contains("TextureAssociation"), "{xml}");
        assert!(!xml.contains("app:target"), "{xml}");
    }

    /// Minted ids are numbered per prefix, so a city object and the polygons
    /// inside it do not share one running count.
    ///
    /// This is what lets a feature with no source `gml:id` take a deterministic
    /// id without renumbering every `poly_N` beneath it, and a deterministic id
    /// is what lets the test framework compare ids instead of masking them.
    #[test]
    fn minted_ids_are_numbered_per_prefix() {
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());

        assert_eq!(w.claim_gml_id(None, "bldg"), "bldg_1");
        assert_eq!(w.claim_gml_id(None, "poly"), "poly_1");
        assert_eq!(w.claim_gml_id(None, "poly"), "poly_2");
        assert_eq!(w.claim_gml_id(None, "bldg"), "bldg_2");
    }

    fn solid_of(exterior: Vec<[f64; 3]>) -> GmlSolid {
        GmlSolid {
            id: None,
            exterior: vec![plain_surface(exterior)],
            interiors: vec![],
        }
    }

    fn shell_entries(lod: u8) -> Vec<GeometryEntry> {
        vec![
            GeometryEntry {
                crs: Default::default(),
                lod,
                property: Some(format!("lod{lod}Solid")),
                owner: Default::default(),
                element: GmlElement::Solid(solid_of(triangle())),
            },
            GeometryEntry {
                crs: Default::default(),
                lod,
                property: Some(format!("lod{lod}MultiSurface")),
                owner: Default::default(),
                element: GmlElement::MultiSurface {
                    id: None,
                    surfaces: vec![plain_surface(offset_triangle())],
                },
            },
        ]
    }

    /// CityGML 2.0 §10.3.4, conformance requirement 3: at LOD1 the volumetric and
    /// surface parts of the exterior shell are identical, so either `lod1Solid`
    /// or `lod1MultiSurface` must be used, **but not both**.
    ///
    /// The XSD declares them as two independent optional elements, so a document
    /// carrying both still passes schema validation and the CI gate cannot see
    /// it. The solid is kept because `building.xsd` says the multi-surface form
    /// is the one to use when the geometry is not a topologically clean solid,
    /// which makes the solid the primary representation.
    #[test]
    fn lod1_shell_keeps_the_solid_and_drops_the_multisurface() {
        let xml = write_entries(shell_entries(1));

        assert_eq!(
            xml.matches("<bldg:lod1Solid>").count(),
            1,
            "the solid is the primary form and must survive:\n{xml}"
        );
        assert_eq!(
            xml.matches("<bldg:lod1MultiSurface>").count(),
            0,
            "LOD1 may carry only one of the two:\n{xml}"
        );
    }

    /// The same spec paragraph: "Starting from LOD2, both properties may be
    /// modelled individually and complementary." So the LOD1 rule must not be
    /// generalised into a blanket exclusion.
    #[test]
    fn lod2_may_carry_both_solid_and_multisurface() {
        let xml = write_entries(shell_entries(2));

        assert_eq!(xml.matches("<bldg:lod2Solid>").count(), 1, "{xml}");
        assert_eq!(
            xml.matches("<bldg:lod2MultiSurface>").count(),
            1,
            "from LOD2 the two are complementary, not exclusive:\n{xml}"
        );
    }

    /// Write `entries` as one core `class_value` object with id `obj-001`.
    /// Returns the XML and how many entries the class had no property for.
    fn write_as(class_value: &str, entries: Vec<GeometryEntry>) -> (String, usize) {
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        let not_written = w
            .write_city_object(
                &class(class_value),
                entries,
                Vec::new(),
                Some("obj-001"),
                None,
            )
            .unwrap();
        (String::from_utf8(buf).unwrap(), not_written)
    }

    fn surfaces_at(lod: u8, property: Option<&str>, exterior: Vec<[f64; 3]>) -> GeometryEntry {
        GeometryEntry {
            crs: Default::default(),
            lod,
            property: property.map(str::to_string),
            owner: Default::default(),
            element: GmlElement::MultiSurface {
                id: None,
                surfaces: vec![plain_surface(exterior)],
            },
        }
    }

    fn solid_at(lod: u8, property: Option<&str>, exterior: Vec<[f64; 3]>) -> GeometryEntry {
        GeometryEntry {
            crs: Default::default(),
            lod,
            property: property.map(str::to_string),
            owner: Default::default(),
            element: GmlElement::Solid(solid_of(exterior)),
        }
    }

    /// `cityFurniture.xsd` declares no `lodNMultiSurface`, only `lodNGeometry`,
    /// which is a `gml:GeometryPropertyType` and so holds any GML geometry.
    #[test]
    fn an_undeclared_lod_property_falls_back_to_lod_geometry() {
        let (xml, not_written) =
            write_as("frn:CityFurniture", vec![surfaces_at(2, None, triangle())]);

        assert!(xml.contains("<frn:lod2Geometry><gml:MultiSurface"), "{xml}");
        assert!(!xml.contains("lod2MultiSurface"), "{xml}");
        assert_eq!(xml.matches("<gml:surfaceMember>").count(), 1, "{xml}");
        assert_eq!(not_written, 0);
    }

    /// `building.xsd` has no `lod0MultiSurface` and no `lod0Geometry`, so the
    /// LOD0 surfaces have nowhere valid to go. They are left out and counted;
    /// the building and its other geometry are still written.
    #[test]
    fn geometry_its_class_has_no_property_for_is_dropped_and_counted() {
        let (xml, not_written) = write_as(
            "bldg:Building",
            vec![
                surfaces_at(0, None, triangle()),
                solid_at(2, None, offset_triangle()),
            ],
        );

        assert!(xml.contains(r#"<bldg:Building gml:id="obj-001">"#), "{xml}");
        assert!(xml.contains("<bldg:lod2Solid>"), "{xml}");
        assert!(!xml.contains("lod0"), "{xml}");
        assert_eq!(xml.matches("<gml:Polygon>").count(), 1, "{xml}");
        assert_eq!(not_written, 1);
    }

    /// CityGML 2.0 stops at LOD4, `lodNGeometry` included, so nothing above it
    /// has a property, even on a generic object.
    #[test]
    fn nothing_is_declared_above_lod4() {
        for class_value in [
            "bldg:Building",
            "frn:CityFurniture",
            "gen:GenericCityObject",
        ] {
            let (xml, not_written) = write_as(class_value, vec![surfaces_at(5, None, triangle())]);

            assert!(
                xml.contains(&format!(r#"<{class_value} gml:id="obj-001">"#)),
                "{xml}"
            );
            assert!(!xml.contains("lod5"), "{xml}");
            assert!(!xml.contains("<gml:MultiSurface"), "{xml}");
            assert_eq!(not_written, 1, "{class_value}");
        }
    }

    #[test]
    fn a_declared_property_is_written_unchanged() {
        let (xml, not_written) = write_as(
            "bldg:Building",
            vec![
                surfaces_at(0, Some("lod0FootPrint"), triangle()),
                solid_at(2, None, offset_triangle()),
            ],
        );

        assert!(
            xml.contains("<bldg:lod0FootPrint><gml:MultiSurface"),
            "{xml}"
        );
        assert!(xml.contains("<bldg:lod2Solid><gml:Solid"), "{xml}");
        assert!(!xml.contains("Geometry>"), "{xml}");
        assert_eq!(not_written, 0);
    }

    /// The fallback settles the name before entries merge, so an entry that
    /// falls back to `lod2Geometry` joins one already named `lod2Geometry`:
    /// the property may still appear only once.
    #[test]
    fn entries_that_fall_back_to_one_property_still_merge() {
        let (xml, not_written) = write_as(
            "frn:CityFurniture",
            vec![
                surfaces_at(2, None, triangle()),
                surfaces_at(2, Some("lod2Geometry"), offset_triangle()),
            ],
        );

        assert_eq!(xml.matches("<frn:lod2Geometry>").count(), 1, "{xml}");
        assert!(!xml.contains("lod2MultiSurface"), "{xml}");
        assert_eq!(xml.matches("<gml:MultiSurface ").count(), 1, "{xml}");
        assert_eq!(xml.matches("<gml:surfaceMember>").count(), 2, "{xml}");
        assert_eq!(not_written, 0);
    }

    /// A source name stops being declared once the feature type changes: a
    /// building's `lod3Solid` or `lod0FootPrint` written as city furniture.
    #[test]
    fn an_undeclared_source_property_follows_the_same_rules() {
        let (xml, not_written) = write_as(
            "frn:CityFurniture",
            vec![solid_at(3, Some("lod3Solid"), triangle())],
        );
        assert!(xml.contains("<frn:lod3Geometry><gml:Solid"), "{xml}");
        assert!(!xml.contains("lod3Solid"), "{xml}");
        assert_eq!(not_written, 0);

        // `cityFurniture.xsd` starts at LOD1, so there is no lod0Geometry either.
        let (xml, not_written) = write_as(
            "frn:CityFurniture",
            vec![surfaces_at(0, Some("lod0FootPrint"), triangle())],
        );
        assert!(!xml.contains("lod0"), "{xml}");
        assert_eq!(not_written, 1);
    }

    /// A `tun:TunnelInstallation` flattened onto its tunnel keeps its source
    /// names, `lod3Geometry` and `lod4Geometry`, which `tun:Tunnel` does not
    /// declare and has no `lodNGeometry` to fall back to either. The tunnel's
    /// own family slot for that LOD carries the geometry instead of dropping it.
    #[test]
    fn an_undeclared_source_property_falls_back_to_the_class_family() {
        let (xml, not_written) = write_as(
            "tun:Tunnel",
            vec![surfaces_at(3, Some("lod3Geometry"), triangle())],
        );
        assert!(
            xml.contains("<tun:lod3MultiSurface><gml:MultiSurface"),
            "{xml}"
        );
        assert!(!xml.contains("Geometry>"), "{xml}");
        assert_eq!(xml.matches("<gml:surfaceMember>").count(), 1, "{xml}");
        assert_eq!(not_written, 0);

        let (xml, not_written) = write_as(
            "tun:Tunnel",
            vec![solid_at(4, Some("lod4Geometry"), triangle())],
        );
        assert!(xml.contains("<tun:lod4Solid><gml:Solid"), "{xml}");
        assert!(!xml.contains("Geometry>"), "{xml}");
        assert_eq!(not_written, 0);
    }

    /// The family fallback settles the name before entries merge, so the
    /// installation's renamed surfaces join the tunnel's own
    /// `lod3MultiSurface`: the property may still appear only once.
    #[test]
    fn a_family_fallback_merges_with_the_class_own_property() {
        let (xml, not_written) = write_as(
            "tun:Tunnel",
            vec![
                surfaces_at(3, Some("lod3MultiSurface"), triangle()),
                surfaces_at(3, Some("lod3Geometry"), offset_triangle()),
            ],
        );

        assert_eq!(xml.matches("<tun:lod3MultiSurface>").count(), 1, "{xml}");
        assert_eq!(xml.matches("<gml:MultiSurface ").count(), 1, "{xml}");
        assert_eq!(xml.matches("<gml:surfaceMember>").count(), 2, "{xml}");
        assert!(!xml.contains("Geometry>"), "{xml}");
        assert_eq!(not_written, 0);
    }

    /// Write `entries` as one `class` object with a minted id, through a writer
    /// given `schema` and `prefixes`. Returns the XML and the LOD1 drop count.
    fn write_with(
        schema: &SchemaSet,
        prefixes: &Prefixes,
        class: &CityClass,
        entries: Vec<GeometryEntry>,
    ) -> (String, usize) {
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        w.set_schema(schema, prefixes.clone());
        w.write_city_object(class, entries, Vec::new(), None, None)
            .unwrap();
        let dropped = w.dropped_lod1_surfaces();
        (String::from_utf8(buf).unwrap(), dropped)
    }

    /// The root start tag, without the XML declaration.
    fn root(prefixes: &Prefixes, ade_locations: &[(String, String)]) -> String {
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        w.set_schema(SchemaSet::core().unwrap(), prefixes.clone());
        w.write_header(None, ade_locations).unwrap();
        let xml = String::from_utf8(buf).unwrap();
        xml.split_once("?>").unwrap().1.to_string()
    }

    #[test]
    fn an_ade_class_writes_its_inherited_geometry_in_the_declaring_namespace() {
        // uro:UndergroundBuilding extends bldg:AbstractBuildingType, so lod2Solid belongs to bldg.
        let (set, prefixes) = iur();
        let class = classes::resolve("uro:UndergroundBuilding", &prefixes, &set).unwrap();
        let (xml, _) = write_with(&set, &prefixes, &class, shell_entries(2));
        assert!(
            xml.contains("<uro:UndergroundBuilding gml:id=\"undergroundbuilding_1\">"),
            "{xml}"
        );
        assert!(xml.contains("<bldg:lod2Solid>"), "{xml}");
        assert!(!xml.contains("uro:lod2Solid"), "{xml}");
    }

    #[test]
    fn the_lod1_shell_rule_follows_the_substitution_chain() {
        // shell_entries(1) carries lod1Solid and lod1MultiSurface; an ADE building keeps only the solid.
        let (set, prefixes) = iur();
        let class = classes::resolve("uro:UndergroundBuilding", &prefixes, &set).unwrap();
        let (xml, dropped_lod1_surfaces) = write_with(&set, &prefixes, &class, shell_entries(1));
        assert_eq!(dropped_lod1_surfaces, 1, "{xml}");
    }

    #[test]
    fn the_root_declares_each_ade_namespace_and_its_declared_location() {
        let prefixes = Prefixes::with_ade(&[("uro".into(), URO.into())]);
        let tag = root(
            &prefixes,
            &[(
                URO.to_string(),
                "../../schemas/iur/uro/3.1/urbanObject.xsd".to_string(),
            )],
        );
        assert!(
            tag.contains(r#"xmlns:uro="https://www.geospatial.jp/iur/uro/3.1""#),
            "{tag}"
        );
        let location = tag
            .split_once("xsi:schemaLocation=\"")
            .unwrap()
            .1
            .split_once('"')
            .unwrap()
            .0;
        assert!(
            location.ends_with(
                "https://www.geospatial.jp/iur/uro/3.1 ../../schemas/iur/uro/3.1/urbanObject.xsd"
            ),
            "{location}"
        );
    }

    #[test]
    fn with_no_ade_the_root_is_unchanged() {
        // Captured from the writer's output before classes resolved by name.
        let expected = concat!(
            r#"<core:CityModel"#,
            r#" xmlns:core="http://www.opengis.net/citygml/2.0""#,
            r#" xmlns:gml="http://www.opengis.net/gml""#,
            r#" xmlns:bldg="http://www.opengis.net/citygml/building/2.0""#,
            r#" xmlns:tran="http://www.opengis.net/citygml/transportation/2.0""#,
            r#" xmlns:brid="http://www.opengis.net/citygml/bridge/2.0""#,
            r#" xmlns:tun="http://www.opengis.net/citygml/tunnel/2.0""#,
            r#" xmlns:wtr="http://www.opengis.net/citygml/waterbody/2.0""#,
            r#" xmlns:luse="http://www.opengis.net/citygml/landuse/2.0""#,
            r#" xmlns:veg="http://www.opengis.net/citygml/vegetation/2.0""#,
            r#" xmlns:frn="http://www.opengis.net/citygml/cityfurniture/2.0""#,
            r#" xmlns:dem="http://www.opengis.net/citygml/relief/2.0""#,
            r#" xmlns:gen="http://www.opengis.net/citygml/generics/2.0""#,
            r#" xmlns:app="http://www.opengis.net/citygml/appearance/2.0""#,
            r#" xmlns:xlink="http://www.w3.org/1999/xlink""#,
            r#" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance""#,
            r#" xsi:schemaLocation=""#,
            r#"http://www.opengis.net/gml http://schemas.opengis.net/gml/3.1.1/base/gml.xsd"#,
            r#" http://www.opengis.net/citygml/2.0 http://schemas.opengis.net/citygml/2.0/cityGMLBase.xsd"#,
            r#" http://www.opengis.net/citygml/building/2.0 http://schemas.opengis.net/citygml/building/2.0/building.xsd"#,
            r#" http://www.opengis.net/citygml/transportation/2.0 http://schemas.opengis.net/citygml/transportation/2.0/transportation.xsd"#,
            r#" http://www.opengis.net/citygml/bridge/2.0 http://schemas.opengis.net/citygml/bridge/2.0/bridge.xsd"#,
            r#" http://www.opengis.net/citygml/tunnel/2.0 http://schemas.opengis.net/citygml/tunnel/2.0/tunnel.xsd"#,
            r#" http://www.opengis.net/citygml/waterbody/2.0 http://schemas.opengis.net/citygml/waterbody/2.0/waterBody.xsd"#,
            r#" http://www.opengis.net/citygml/landuse/2.0 http://schemas.opengis.net/citygml/landuse/2.0/landUse.xsd"#,
            r#" http://www.opengis.net/citygml/vegetation/2.0 http://schemas.opengis.net/citygml/vegetation/2.0/vegetation.xsd"#,
            r#" http://www.opengis.net/citygml/cityfurniture/2.0 http://schemas.opengis.net/citygml/cityfurniture/2.0/cityFurniture.xsd"#,
            r#" http://www.opengis.net/citygml/relief/2.0 http://schemas.opengis.net/citygml/relief/2.0/relief.xsd"#,
            r#" http://www.opengis.net/citygml/generics/2.0 http://schemas.opengis.net/citygml/generics/2.0/generics.xsd"#,
            r#" http://www.opengis.net/citygml/appearance/2.0 http://schemas.opengis.net/citygml/appearance/2.0/appearance.xsd"#,
            r#"">"#,
        );
        assert_eq!(root(&Prefixes::citygml2(), &[]), expected);
    }

    /// Write one geometry entry as a Building city object and return the XML.
    fn write_entry(entry: GeometryEntry, appearance: Option<&AppearanceBundle>) -> String {
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        w.write_city_object(
            &class("bldg:Building"),
            vec![entry],
            Vec::new(),
            Some("obj-001"),
            appearance,
        )
        .unwrap();
        w.flush_appearances().unwrap();
        String::from_utf8(buf).unwrap()
    }

    /// Write a single LOD-2 MultiSurface Building and return the XML output.
    fn write_building(surfaces: Vec<GmlSurface>, appearance: Option<&AppearanceBundle>) -> String {
        write_entry(
            GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: None,
                owner: Default::default(),
                element: GmlElement::MultiSurface { id: None, surfaces },
            },
            appearance,
        )
    }

    // X3DMaterial

    #[test]
    fn test_write_city_object_x3d_material() {
        // Surface references material index 0; no texture.
        // id_counter starts at 0 → first generate_gml_id("poly") → "poly_1".
        // LinearRing gets no gml:id (no texture).
        let surface = GmlSurface {
            id: None,
            exterior: triangle(),
            interiors: vec![],
            material_idx: Some(0),
            texture_idx: None,
            uv_exterior: vec![],
            uv_interiors: vec![],
        };
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: None,
            // X3DMaterial::default(): diffuse=0.7/0.7/0.7, specular=0.04/0.04/0.04, ambient=0.9
            materials: vec![X3DMaterial::default()],
            textures: vec![],
        };

        let xml = write_building(vec![surface], Some(&appearance));

        let expected = concat!(
            r#"<core:cityObjectMember>"#,
            r#"<bldg:Building gml:id="obj-001">"#,
            r#"<bldg:lod2MultiSurface>"#,
            r#"<gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:surfaceMember>"#,
            r#"<gml:Polygon gml:id="poly_1">"#,
            r#"<gml:exterior>"#,
            r#"<gml:LinearRing>"#, // no gml:id — material only, not texture
            r#"<gml:posList>35 139 0 35 139.1 0 35.1 139 0</gml:posList>"#,
            r#"</gml:LinearRing>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Polygon>"#,
            r#"</gml:surfaceMember>"#,
            r#"</gml:MultiSurface>"#,
            r#"</bldg:lod2MultiSurface>"#,
            r#"</bldg:Building>"#,
            r#"</core:cityObjectMember>"#,
            // Appearance is now a top-level app:appearanceMember
            r#"<app:appearanceMember>"#,
            r#"<app:Appearance>"#,
            r#"<app:theme>rgbTexture</app:theme>"#,
            r#"<app:surfaceDataMember><app:X3DMaterial>"#,
            r#"<app:ambientIntensity>0.9</app:ambientIntensity>"#,
            r#"<app:diffuseColor>0.7 0.7 0.7</app:diffuseColor>"#,
            r#"<app:specularColor>0.04 0.04 0.04</app:specularColor>"#,
            r#"<app:target>#poly_1</app:target>"#,
            r#"</app:X3DMaterial></app:surfaceDataMember>"#,
            r#"</app:Appearance>"#,
            r#"</app:appearanceMember>"#,
        );
        assert_eq!(xml, expected);
    }

    /// `reserve_link_target` keeps the id a dangling link names off everything
    /// the writer hands out, and a ring is one of those ids. A ring built as
    /// `{polygon}_e` sidestepped that, so a link kept as given could end up
    /// naming an unrelated ring. The texture must then name the ring that was
    /// actually written, not the one the id was derived from.
    #[test]
    fn a_ring_does_not_take_the_id_a_dangling_link_reserved() {
        let surface = GmlSurface {
            id: None,
            exterior: triangle(),
            interiors: vec![],
            material_idx: None,
            texture_idx: Some(0),
            uv_exterior: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
            uv_interiors: vec![],
        };
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: None,
            materials: vec![],
            textures: vec![GmlTexture {
                wrap_mode: None,
                key: "file:///textures/wall.jpg".to_string(),
                uri: "file:///textures/wall.jpg".to_string(),
            }],
        };

        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        // The polygon takes `poly_1`, so its ring would be `poly_1_e`.
        w.reserve_link_target("poly_1_e");
        w.write_city_object(
            &class("bldg:Building"),
            vec![GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: None,
                owner: Default::default(),
                element: GmlElement::MultiSurface {
                    id: None,
                    surfaces: vec![surface],
                },
            }],
            Vec::new(),
            Some("obj-001"),
            Some(&appearance),
        )
        .unwrap();
        w.flush_appearances().unwrap();
        let xml = String::from_utf8(buf).unwrap();

        assert!(
            !xml.contains(r#"gml:id="poly_1_e""#),
            "the ring took the id a dangling link reserved: {xml}"
        );
        assert!(
            xml.contains(r#"<gml:LinearRing gml:id="ring_1">"#),
            "the ring did not fall back to a minted id: {xml}"
        );
        assert!(
            xml.contains(r##"<app:textureCoordinates ring="#ring_1">"##),
            "the texture does not name the ring that was written: {xml}"
        );
    }

    // ParameterizedTexture

    #[test]
    fn test_write_city_object_parameterized_texture() {
        // Surface references texture index 0 with UV coords.
        // Polygon gets gml:id="poly_1", exterior LinearRing gets gml:id="poly_1_e".
        // UV: [[0,0],[1,0],[0.5,1]] → "0 0 1 0 0.5 1"
        let surface = GmlSurface {
            id: None,
            exterior: triangle(),
            interiors: vec![],
            material_idx: None,
            texture_idx: Some(0),
            uv_exterior: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
            uv_interiors: vec![],
        };
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: None,
            materials: vec![],
            textures: vec![GmlTexture {
                wrap_mode: None,
                key: "file:///textures/wall.jpg".to_string(),
                uri: "file:///textures/wall.jpg".to_string(),
            }],
        };

        let xml = write_building(vec![surface], Some(&appearance));

        let expected = concat!(
            r#"<core:cityObjectMember>"#,
            r#"<bldg:Building gml:id="obj-001">"#,
            r#"<bldg:lod2MultiSurface>"#,
            r#"<gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:surfaceMember>"#,
            r#"<gml:Polygon gml:id="poly_1">"#,
            r#"<gml:exterior>"#,
            r#"<gml:LinearRing gml:id="poly_1_e">"#, // ring ID for texture coord reference
            r#"<gml:posList>35 139 0 35 139.1 0 35.1 139 0</gml:posList>"#,
            r#"</gml:LinearRing>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Polygon>"#,
            r#"</gml:surfaceMember>"#,
            r#"</gml:MultiSurface>"#,
            r#"</bldg:lod2MultiSurface>"#,
            r#"</bldg:Building>"#,
            r#"</core:cityObjectMember>"#,
            // Appearance is now a top-level app:appearanceMember
            r#"<app:appearanceMember>"#,
            r#"<app:Appearance>"#,
            r#"<app:theme>rgbTexture</app:theme>"#,
            r#"<app:surfaceDataMember><app:ParameterizedTexture>"#,
            r#"<app:imageURI>file:///textures/wall.jpg</app:imageURI>"#,
            r#"<app:mimeType>image/jpeg</app:mimeType>"#,
            r##"<app:target uri="#poly_1">"##,
            r#"<app:TexCoordList>"#,
            r##"<app:textureCoordinates ring="#poly_1_e">0 0 1 0 0.5 1</app:textureCoordinates>"##,
            r#"</app:TexCoordList>"#,
            r#"</app:target>"#,
            r#"</app:ParameterizedTexture></app:surfaceDataMember>"#,
            r#"</app:Appearance>"#,
            r#"</app:appearanceMember>"#,
        );
        assert_eq!(xml, expected);
    }

    /// A named theme wins over the fallback theme: a wrong `app:theme` breaks
    /// appearance selection for anything reading the output back.
    #[test]
    fn a_named_theme_is_written_instead_of_the_fallback_literal() {
        let surface = GmlSurface {
            id: None,
            exterior: triangle(),
            interiors: vec![],
            material_idx: Some(0),
            texture_idx: None,
            uv_exterior: vec![],
            uv_interiors: vec![],
        };
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: Some("iurTexture".to_string()),
            materials: vec![X3DMaterial::default()],
            textures: vec![],
        };

        let xml = write_building(vec![surface], Some(&appearance));

        assert!(
            xml.contains("<app:theme>iurTexture</app:theme>"),
            "expected the selected theme, got: {xml}"
        );
        assert!(!xml.contains("rgbTexture"), "{xml}");
    }

    /// `app:imageURI` is rewritten by the staging key, which for an in-memory
    /// raster is not a URI at all. The fallback URI is only what a texture that
    /// was never staged keeps.
    #[test]
    fn the_image_uri_is_rewritten_by_the_staging_key() {
        let surface = GmlSurface {
            id: None,
            exterior: triangle(),
            interiors: vec![],
            material_idx: None,
            texture_idx: Some(0),
            uv_exterior: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
            uv_interiors: vec![],
        };
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: Some("rgbTexture".to_string()),
            materials: vec![],
            textures: vec![GmlTexture {
                wrap_mode: None,
                key: "inline:0123456789abcdef".to_string(),
                uri: "0123456789abcdef.png".to_string(),
            }],
        };

        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        w.set_uri_remap(HashMap::from([(
            "inline:0123456789abcdef".to_string(),
            "city_appearance/0123456789abcdef.png".to_string(),
        )]));
        w.write_city_object(
            &class("bldg:Building"),
            vec![GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: None,
                owner: Default::default(),
                element: GmlElement::MultiSurface {
                    id: None,
                    surfaces: vec![surface],
                },
            }],
            Vec::new(),
            Some("obj-001"),
            Some(&appearance),
        )
        .unwrap();
        w.flush_appearances().unwrap();
        let xml = String::from_utf8(buf).unwrap();

        assert!(
            xml.contains(
                "<app:imageURI>city_appearance/0123456789abcdef.png</app:imageURI>\
                 <app:mimeType>image/png</app:mimeType>"
            ),
            "{xml}"
        );
    }

    // Solid shells

    /// A void shell is a second `gml:CompositeSurface` under `gml:interior`,
    /// sibling to the exterior one — the nesting the legacy build could never
    /// emit, because its reader discards interior shells at parse time.
    #[test]
    fn test_write_solid_with_a_void_shell() {
        let entry = GeometryEntry {
            crs: Default::default(),
            lod: 1,
            property: None,
            owner: Default::default(),
            element: GmlElement::Solid(GmlSolid {
                id: Some("solid-1".to_string()),
                exterior: vec![plain_surface(triangle())],
                interiors: vec![vec![plain_surface(offset_triangle())]],
            }),
        };

        let xml = write_entry(entry, None);

        let expected = concat!(
            r#"<core:cityObjectMember>"#,
            r#"<bldg:Building gml:id="obj-001">"#,
            r#"<bldg:lod1Solid>"#,
            r#"<gml:Solid gml:id="solid-1" srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:exterior>"#,
            r#"<gml:CompositeSurface>"#,
            r#"<gml:surfaceMember>"#,
            r#"<gml:Polygon>"#,
            r#"<gml:exterior>"#,
            r#"<gml:LinearRing>"#,
            r#"<gml:posList>35 139 0 35 139.1 0 35.1 139 0</gml:posList>"#,
            r#"</gml:LinearRing>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Polygon>"#,
            r#"</gml:surfaceMember>"#,
            r#"</gml:CompositeSurface>"#,
            r#"</gml:exterior>"#,
            // The void, as its own composite surface.
            r#"<gml:interior>"#,
            r#"<gml:CompositeSurface>"#,
            r#"<gml:surfaceMember>"#,
            r#"<gml:Polygon>"#,
            r#"<gml:exterior>"#,
            r#"<gml:LinearRing>"#,
            r#"<gml:posList>35.01 139.01 1 35.01 139.02 1 35.02 139.01 1</gml:posList>"#,
            r#"</gml:LinearRing>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Polygon>"#,
            r#"</gml:surfaceMember>"#,
            r#"</gml:CompositeSurface>"#,
            r#"</gml:interior>"#,
            r#"</gml:Solid>"#,
            r#"</bldg:lod1Solid>"#,
            r#"</bldg:Building>"#,
            r#"</core:cityObjectMember>"#,
        );
        assert_eq!(xml, expected);
    }

    // MultiSolid

    /// Each solid of a `gml:MultiSolid` is its own `gml:solidMember`, and the
    /// retained source property name is the wrapper verbatim. `veg:PlantCover`
    /// is the CityGML 2.0 class that declares `lodNMultiSolid`.
    #[test]
    fn test_write_multi_solid_of_two_solids() {
        let entry = GeometryEntry {
            crs: Default::default(),
            lod: 2,
            property: Some("lod2MultiSolid".to_string()),
            owner: Default::default(),
            element: GmlElement::MultiSolid {
                id: Some("msolid-1".to_string()),
                solids: vec![
                    GmlSolid {
                        id: Some("solid-a".to_string()),
                        exterior: vec![plain_surface(triangle())],
                        interiors: vec![],
                    },
                    GmlSolid {
                        id: Some("solid-b".to_string()),
                        exterior: vec![plain_surface(offset_triangle())],
                        interiors: vec![],
                    },
                ],
            },
        };

        let (xml, _) = write_as("veg:PlantCover", vec![entry]);

        let expected = concat!(
            r#"<core:cityObjectMember>"#,
            r#"<veg:PlantCover gml:id="obj-001">"#,
            r#"<veg:lod2MultiSolid>"#,
            r#"<gml:MultiSolid gml:id="msolid-1" srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:solidMember>"#,
            r#"<gml:Solid gml:id="solid-a" srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:exterior>"#,
            r#"<gml:CompositeSurface>"#,
            r#"<gml:surfaceMember>"#,
            r#"<gml:Polygon>"#,
            r#"<gml:exterior>"#,
            r#"<gml:LinearRing>"#,
            r#"<gml:posList>35 139 0 35 139.1 0 35.1 139 0</gml:posList>"#,
            r#"</gml:LinearRing>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Polygon>"#,
            r#"</gml:surfaceMember>"#,
            r#"</gml:CompositeSurface>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Solid>"#,
            r#"</gml:solidMember>"#,
            r#"<gml:solidMember>"#,
            r#"<gml:Solid gml:id="solid-b" srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:exterior>"#,
            r#"<gml:CompositeSurface>"#,
            r#"<gml:surfaceMember>"#,
            r#"<gml:Polygon>"#,
            r#"<gml:exterior>"#,
            r#"<gml:LinearRing>"#,
            r#"<gml:posList>35.01 139.01 1 35.01 139.02 1 35.02 139.01 1</gml:posList>"#,
            r#"</gml:LinearRing>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Polygon>"#,
            r#"</gml:surfaceMember>"#,
            r#"</gml:CompositeSurface>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Solid>"#,
            r#"</gml:solidMember>"#,
            r#"</gml:MultiSolid>"#,
            r#"</veg:lod2MultiSolid>"#,
            r#"</veg:PlantCover>"#,
            r#"</core:cityObjectMember>"#,
        );
        assert_eq!(xml, expected);
    }

    /// With no retained property name the wrapper falls back to the LOD and the
    /// GML family, which for a `MultiSolid` has to name `MultiSolid` — not the
    /// `Solid` its members are.
    #[test]
    fn test_multi_solid_property_name_falls_back_to_the_family() {
        let entry = GeometryEntry {
            crs: Default::default(),
            lod: 3,
            property: None,
            owner: Default::default(),
            element: GmlElement::MultiSolid {
                id: None,
                solids: vec![GmlSolid {
                    id: None,
                    exterior: vec![plain_surface(triangle())],
                    interiors: vec![],
                }],
            },
        };

        let (xml, _) = write_as("veg:PlantCover", vec![entry]);

        let expected = concat!(
            r#"<core:cityObjectMember>"#,
            r#"<veg:PlantCover gml:id="obj-001">"#,
            r#"<veg:lod3MultiSolid>"#,
            r#"<gml:MultiSolid srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:solidMember>"#,
            r#"<gml:Solid srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:exterior>"#,
            r#"<gml:CompositeSurface>"#,
            r#"<gml:surfaceMember>"#,
            r#"<gml:Polygon>"#,
            r#"<gml:exterior>"#,
            r#"<gml:LinearRing>"#,
            r#"<gml:posList>35 139 0 35 139.1 0 35.1 139 0</gml:posList>"#,
            r#"</gml:LinearRing>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Polygon>"#,
            r#"</gml:surfaceMember>"#,
            r#"</gml:CompositeSurface>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Solid>"#,
            r#"</gml:solidMember>"#,
            r#"</gml:MultiSolid>"#,
            r#"</veg:lod3MultiSolid>"#,
            r#"</veg:PlantCover>"#,
            r#"</core:cityObjectMember>"#,
        );
        assert_eq!(xml, expected);
    }

    fn lone_solid(lod: u8, property: Option<&str>) -> GeometryEntry {
        GeometryEntry {
            crs: Default::default(),
            lod,
            property: property.map(str::to_string),
            owner: Default::default(),
            element: GmlElement::Solid(GmlSolid {
                id: None,
                exterior: vec![plain_surface(triangle())],
                interiors: vec![],
            }),
        }
    }

    /// A `veg:PlantCover` holding one solid at `lod`, as a multi-solid of one.
    fn plant_cover_with_one_solid(lod: u8) -> String {
        [
            r#"<core:cityObjectMember>"#,
            r#"<veg:PlantCover gml:id="obj-001">"#,
            &format!("<veg:lod{lod}MultiSolid>"),
            r#"<gml:MultiSolid srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:solidMember>"#,
            r#"<gml:Solid srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">"#,
            r#"<gml:exterior>"#,
            r#"<gml:CompositeSurface>"#,
            r#"<gml:surfaceMember>"#,
            r#"<gml:Polygon>"#,
            r#"<gml:exterior>"#,
            r#"<gml:LinearRing>"#,
            r#"<gml:posList>35 139 0 35 139.1 0 35.1 139 0</gml:posList>"#,
            r#"</gml:LinearRing>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Polygon>"#,
            r#"</gml:surfaceMember>"#,
            r#"</gml:CompositeSurface>"#,
            r#"</gml:exterior>"#,
            r#"</gml:Solid>"#,
            r#"</gml:solidMember>"#,
            r#"</gml:MultiSolid>"#,
            &format!("</veg:lod{lod}MultiSolid>"),
            r#"</veg:PlantCover>"#,
            r#"</core:cityObjectMember>"#,
        ]
        .concat()
    }

    /// A source `lod2MultiSolid` with one member arrives as a lone solid. Its
    /// property holds only a `gml:MultiSolid`, so the solid is wrapped rather
    /// than written bare inside it.
    #[test]
    fn test_a_lone_solid_on_a_multi_solid_property_is_wrapped() {
        let (xml, _) = write_as(
            "veg:PlantCover",
            vec![lone_solid(2, Some("lod2MultiSolid"))],
        );

        assert_eq!(xml, plant_cover_with_one_solid(2));
    }

    /// `veg:PlantCover` declares neither `lod3Solid` nor `lod3Geometry`, so a
    /// lone solid with no source name settles on `lod3MultiSolid` instead of
    /// being left out.
    #[test]
    fn test_a_lone_solid_falls_back_to_the_multi_solid_property() {
        let (xml, not_written) = write_as("veg:PlantCover", vec![lone_solid(3, None)]);

        assert_eq!(xml, plant_cover_with_one_solid(3));
        assert_eq!(not_written, 0);
    }

    fn text_prop(prefix: &str, local: &str, text: &str) -> XmlProperty {
        let mut p = XmlProperty::new(prefix, local);
        p.text = Some(text.to_owned());
        p
    }

    fn write_with_properties(entries: Vec<GeometryEntry>, properties: Vec<Placed>) -> String {
        let mut buf = Vec::new();
        {
            let mut writer = CityGmlXmlWriter::new(&mut buf, false, "EPSG:6697".to_string());
            writer
                .write_city_object(
                    &class("bldg:Building"),
                    entries,
                    properties,
                    Some("b1"),
                    None,
                )
                .unwrap();
        }
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn properties_and_geometry_share_one_schema_order() {
        let schema = SchemaSet::core().unwrap();
        let (placed, _) = crate::file::citygml::placement::place(
            schema,
            &Prefixes::citygml2(),
            &class("bldg:Building").element,
            vec![
                text_prop("bldg", "measuredHeight", "10.5"),
                text_prop("gen", "stringAttribute", "x"),
            ],
        );
        let xml = write_with_properties(shell_entries(1), placed);
        let r#gen = xml.find("<gen:stringAttribute").unwrap();
        let height = xml.find("<bldg:measuredHeight").unwrap();
        let solid = xml.find("<bldg:lod1Solid").unwrap();
        assert!(r#gen < height && height < solid, "{xml}");
    }

    #[test]
    fn attributes_text_and_nested_ids_are_written() {
        let mut value = text_prop("gen", "value", "1.5");
        value.attrs.push(("uom".to_owned(), "kWh".to_owned()));
        let mut measure = XmlProperty::new("gen", "measureAttribute");
        measure.attrs.push(("name".to_owned(), "日射量".to_owned()));
        measure.children.push(value);
        let mut address = XmlProperty::new("core", "Address");
        address.attrs.push(("gml:id".to_owned(), "b1".to_owned()));
        let placed = vec![
            Placed {
                slot: 0,
                property: measure,
                link: false,
            },
            Placed {
                slot: 1,
                property: address,
                link: false,
            },
        ];
        let xml = write_with_properties(Vec::new(), placed);
        assert!(
            xml.contains(
                r#"<gen:measureAttribute name="日射量"><gen:value uom="kWh">1.5</gen:value></gen:measureAttribute>"#
            ),
            "{xml}"
        );
        // `b1` is the object's own id, so the nested one is minted afresh.
        assert!(
            xml.contains(r#"<core:Address gml:id="Address_1"/>"#),
            "{xml}"
        );
    }

    #[test]
    fn xal_is_declared_on_its_outermost_element_only() {
        let mut details = XmlProperty::new("xAL", "AddressDetails");
        details
            .children
            .push(text_prop("xAL", "CountryName", "日本"));
        let mut xal = XmlProperty::new("core", "xalAddress");
        xal.children.push(details);
        let xml = write_with_properties(
            Vec::new(),
            vec![Placed {
                slot: 0,
                property: xal,
                link: false,
            }],
        );
        assert_eq!(xml.matches("xmlns:xAL=").count(), 1, "{xml}");
        assert!(
            xml.contains(
                r#"<xAL:AddressDetails xmlns:xAL="urn:oasis:names:tc:ciq:xsdschema:xAL:2.0">"#
            ),
            "{xml}"
        );
    }

    // Object trees

    /// A childless object of the core class `value`, from source 0.
    fn node(value: &str, id: Option<&str>, entries: Vec<GeometryEntry>) -> ObjectNode {
        ObjectNode {
            class: class(value),
            key: id.map(str::to_owned),
            gml_id: id.map(str::to_owned),
            geometries: entries,
            properties: Vec::new(),
            children: Vec::new(),
            source: 0,
        }
    }

    /// Nest `child` in `parent` at the slot the core schema gives it, which
    /// must be the one declaring `property`.
    fn nest(parent: &mut ObjectNode, property: &str, child: ObjectNode) {
        let (slot, declared) = super::super::hierarchy::containment_slot(
            SchemaSet::core().unwrap(),
            &Prefixes::citygml2(),
            &parent.class.element,
            &child.class.element,
        )
        .unwrap();
        assert_eq!(declared.local, property);
        parent.children.push(NestedObject {
            slot,
            property: declared,
            object: child,
        });
    }

    /// One MultiSurface entry under the source property `property`.
    fn surface_entry(lod: u8, property: &str, surfaces: Vec<GmlSurface>) -> GeometryEntry {
        GeometryEntry {
            crs: Default::default(),
            lod,
            property: Some(property.to_owned()),
            owner: Default::default(),
            element: GmlElement::MultiSurface { id: None, surfaces },
        }
    }

    fn wall(id: Option<&str>) -> ObjectNode {
        node(
            "bldg:WallSurface",
            id,
            vec![surface_entry(
                2,
                "lod2MultiSurface",
                vec![plain_surface(triangle())],
            )],
        )
    }

    /// Write `object` as one tree against the core schema, then its
    /// appearances. Returns the XML and the outcome.
    fn write_tree(
        object: ObjectNode,
        appearances: &[Option<&AppearanceBundle>],
    ) -> (String, WriteOutcome) {
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        let outcome = w.write_object_tree(object, appearances).unwrap();
        w.flush_appearances().unwrap();
        (String::from_utf8(buf).unwrap(), outcome)
    }

    /// The text between the start tag of the element whose start tag begins
    /// with `start` and the first `end` tag after it.
    fn inside<'x>(xml: &'x str, start: &str, end: &str) -> &'x str {
        let from = xml.find(start).unwrap_or_else(|| panic!("{start}: {xml}"));
        let body = &xml[from..];
        let open = body.find('>').unwrap() + 1;
        let close = body.find(end).unwrap_or_else(|| panic!("{end}: {xml}"));
        &body[open..close]
    }

    #[test]
    fn a_nested_object_is_written_inside_its_property() {
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        nest(&mut building, "boundedBy", wall(Some("w1")));
        let (xml, _) = write_tree(building, &[None]);
        assert!(
            xml.contains(
                r#"<bldg:boundedBy><bldg:WallSurface gml:id="w1"><bldg:lod2MultiSurface>"#
            ),
            "{xml}"
        );
        assert!(
            xml.contains(
                "</bldg:WallSurface></bldg:boundedBy></bldg:Building></core:cityObjectMember>"
            ),
            "{xml}"
        );
    }

    #[test]
    fn each_nested_object_gets_its_own_wrapper() {
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        nest(&mut building, "boundedBy", wall(Some("w1")));
        nest(&mut building, "boundedBy", wall(Some("w2")));
        let (xml, _) = write_tree(building, &[None]);
        assert_eq!(xml.matches("<bldg:boundedBy>").count(), 2, "{xml}");
        assert_eq!(xml.matches("<bldg:lod2MultiSurface>").count(), 2, "{xml}");
    }

    #[test]
    fn nested_objects_take_schema_order() {
        let schema = SchemaSet::core().unwrap();
        let (placed, _) = crate::file::citygml::placement::place(
            schema,
            &Prefixes::citygml2(),
            &class("bldg:Building").element,
            vec![text_prop("bldg", "measuredHeight", "10.5")],
        );
        // Geometry arrives before the attribute it follows in schema order,
        // and the wall is nested before either.
        let mut building = node(
            "bldg:Building",
            Some("b1"),
            vec![
                surface_entry(3, "lod3MultiSurface", vec![plain_surface(triangle())]),
                GeometryEntry {
                    crs: Default::default(),
                    lod: 2,
                    property: Some("lod2Solid".to_owned()),
                    owner: Default::default(),
                    element: GmlElement::Solid(solid_of(offset_triangle())),
                },
            ],
        );
        nest(&mut building, "boundedBy", wall(Some("w1")));
        building.properties = placed;
        let (xml, _) = write_tree(building, &[None]);

        let height = xml.find("<bldg:measuredHeight").unwrap();
        let solid = xml.find("<bldg:lod2Solid>").unwrap();
        let bounded = xml.find("<bldg:boundedBy>").unwrap();
        let lod3 = xml.find("<bldg:lod3MultiSurface>").unwrap();
        assert!(height < solid && solid < bounded && bounded < lod3, "{xml}");
    }

    #[test]
    fn a_window_is_written_under_its_walls_opening() {
        let mut wall = wall(Some("w1"));
        nest(
            &mut wall,
            "opening",
            node(
                "bldg:Window",
                Some("win1"),
                vec![surface_entry(
                    3,
                    "lod3MultiSurface",
                    vec![plain_surface(offset_triangle())],
                )],
            ),
        );
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        nest(&mut building, "boundedBy", wall);
        let (xml, _) = write_tree(building, &[None]);

        let in_wall = inside(&xml, "<bldg:WallSurface ", "</bldg:WallSurface>");
        assert!(
            in_wall.contains(r#"<bldg:opening><bldg:Window gml:id="win1"><bldg:lod3MultiSurface>"#),
            "{xml}"
        );
        assert!(in_wall.contains("</bldg:Window></bldg:opening>"), "{xml}");
    }

    #[test]
    fn a_nested_object_without_an_id_gets_a_minted_one() {
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        nest(&mut building, "boundedBy", wall(None));
        let (xml, _) = write_tree(building, &[None]);
        assert!(
            xml.contains(r#"<bldg:WallSurface gml:id="wallsurface_1">"#),
            "{xml}"
        );
    }

    #[test]
    fn a_nested_id_already_used_is_replaced() {
        let mut building = node("bldg:Building", Some("x"), Vec::new());
        nest(&mut building, "boundedBy", wall(Some("x")));
        let (xml, _) = write_tree(building, &[None]);
        assert!(xml.contains(r#"<bldg:Building gml:id="x">"#), "{xml}");
        assert!(
            xml.contains(r#"<bldg:WallSurface gml:id="wallsurface_1">"#),
            "{xml}"
        );
    }

    #[test]
    fn nested_geometry_follows_the_declared_property_rules() {
        // Two entries naming one property, so the merge step has work to do.
        let entries = || {
            vec![
                surface_entry(4, "lod4Geometry", vec![plain_surface(triangle())]),
                surface_entry(4, "lod4Geometry", vec![plain_surface(offset_triangle())]),
            ]
        };
        let mut room = node("bldg:Room", Some("r1"), Vec::new());
        nest(
            &mut room,
            "interiorFurniture",
            node("bldg:BuildingFurniture", Some("f1"), entries()),
        );
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        nest(&mut building, "interiorRoom", room);
        let (nested_xml, _) = write_tree(building, &[None]);
        let (top_xml, _) = write_tree(
            node("bldg:BuildingFurniture", Some("f1"), entries()),
            &[None],
        );

        let nested = inside(
            &nested_xml,
            "<bldg:BuildingFurniture ",
            "</bldg:BuildingFurniture>",
        );
        let top = inside(
            &top_xml,
            "<bldg:BuildingFurniture ",
            "</bldg:BuildingFurniture>",
        );
        assert!(
            nested.starts_with("<bldg:lod4Geometry><gml:MultiSurface"),
            "{nested_xml}"
        );
        assert_eq!(
            nested.matches("<bldg:lod4Geometry>").count(),
            1,
            "{nested_xml}"
        );
        assert_eq!(nested, top);
    }

    #[test]
    fn the_lod1_shell_rule_applies_to_a_nested_building_part() {
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        // From a second source, so the drop is counted against the part's
        // own source rather than the building's.
        let mut part = node("bldg:BuildingPart", Some("p1"), shell_entries(1));
        part.source = 1;
        nest(&mut building, "consistsOfBuildingPart", part);
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        let outcome = w.write_object_tree(building, &[None, None]).unwrap();
        assert_eq!(w.dropped_lod1_surfaces(), 1);
        let xml = String::from_utf8(buf).unwrap();

        assert!(!xml.contains("lod1MultiSurface"), "{xml}");
        assert!(
            inside(&xml, "<bldg:BuildingPart ", "</bldg:BuildingPart>")
                .contains("<bldg:lod1Solid>"),
            "{xml}"
        );
        assert_eq!(outcome.lod1_surfaces_dropped, BTreeMap::from([(1, 1)]));
    }

    /// `bldg:BuildingInstallation` declares `lod2Geometry` but no
    /// `lod2MultiSurface`, so a nested installation's guessed name falls back
    /// exactly as it would on a top-level one.
    #[test]
    fn a_nested_installation_falls_back_to_its_class_lod_geometry() {
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        nest(
            &mut building,
            "outerBuildingInstallation",
            node(
                "bldg:BuildingInstallation",
                Some("i1"),
                vec![surfaces_at(2, None, triangle())],
            ),
        );
        let (xml, outcome) = write_tree(building, &[None]);

        let installation = inside(
            &xml,
            "<bldg:BuildingInstallation ",
            "</bldg:BuildingInstallation>",
        );
        assert!(
            installation.starts_with("<bldg:lod2Geometry><gml:MultiSurface"),
            "{xml}"
        );
        assert!(!xml.contains("lod2MultiSurface"), "{xml}");
        assert_eq!(xml.matches("<gml:surfaceMember>").count(), 1, "{xml}");
        assert!(outcome.geometry_not_written.is_empty(), "{outcome:?}");
    }

    /// `_BoundarySurface` starts at LOD2 and has no `lodNGeometry`, so a
    /// nested wall's LOD1 surfaces have nowhere valid to go. They are left out
    /// and counted against the wall's own source, not the building's; the wall
    /// and its LOD2 geometry are still written.
    #[test]
    fn a_nested_objects_undeclared_geometry_is_counted_against_its_source() {
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        let mut wall = wall(Some("w1"));
        wall.geometries
            .push(surfaces_at(1, None, offset_triangle()));
        wall.source = 1;
        nest(&mut building, "boundedBy", wall);
        let (xml, outcome) = write_tree(building, &[None, None]);

        assert!(
            inside(&xml, "<bldg:WallSurface ", "</bldg:WallSurface>")
                .starts_with("<bldg:lod2MultiSurface>"),
            "{xml}"
        );
        assert!(!xml.contains("lod1"), "{xml}");
        assert_eq!(xml.matches("<gml:surfaceMember>").count(), 1, "{xml}");
        assert_eq!(outcome.geometry_not_written, BTreeMap::from([(1, 1)]));
        assert!(outcome.lod1_surfaces_dropped.is_empty(), "{outcome:?}");
    }

    #[test]
    fn a_nested_walls_textures_resolve() {
        let textured = GmlSurface {
            id: None,
            exterior: triangle(),
            interiors: vec![],
            material_idx: None,
            texture_idx: Some(0),
            uv_exterior: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
            uv_interiors: vec![],
        };
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: None,
            materials: vec![],
            textures: vec![GmlTexture {
                wrap_mode: None,
                key: "file:///textures/wall.jpg".to_string(),
                uri: "file:///textures/wall.jpg".to_string(),
            }],
        };
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        nest(
            &mut building,
            "boundedBy",
            node(
                "bldg:WallSurface",
                Some("w1"),
                vec![surface_entry(2, "lod2MultiSurface", vec![textured])],
            ),
        );
        let (xml, _) = write_tree(building, &[Some(&appearance)]);

        assert!(
            inside(&xml, "<bldg:WallSurface ", "</bldg:WallSurface>")
                .contains(r#"<gml:Polygon gml:id="poly_1""#),
            "{xml}"
        );
        assert!(xml.contains(r##"app:target uri="#poly_1""##), "{xml}");
        assert_eq!(xml.matches("<app:appearanceMember>").count(), 1, "{xml}");
    }

    #[test]
    fn objects_from_two_sources_keep_their_own_appearance() {
        let coloured = |surface: Vec<[f64; 3]>| GmlSurface {
            material_idx: Some(0),
            ..plain_surface(surface)
        };
        let bundle = |r: f64, b: f64| {
            let mut material = X3DMaterial::default();
            material.diffuse_color.r = r;
            material.diffuse_color.g = 0.0;
            material.diffuse_color.b = b;
            AppearanceBundle {
                local_targets: Vec::new(),
                theme: None,
                materials: vec![material],
                textures: vec![],
            }
        };
        let red = bundle(1.0, 0.0);
        let blue = bundle(0.0, 1.0);

        let mut building = node(
            "bldg:Building",
            Some("b1"),
            vec![surface_entry(
                2,
                "lod2MultiSurface",
                vec![coloured(triangle())],
            )],
        );
        let mut part = node(
            "bldg:BuildingPart",
            Some("p1"),
            vec![surface_entry(
                2,
                "lod2MultiSurface",
                vec![coloured(offset_triangle())],
            )],
        );
        part.source = 1;
        nest(&mut building, "consistsOfBuildingPart", part);
        let (xml, _) = write_tree(building, &[Some(&red), Some(&blue)]);

        assert_eq!(xml.matches("<app:appearanceMember>").count(), 2, "{xml}");
        let (first, second) = xml.split_once("</app:appearanceMember>").unwrap();
        let first = first.split_once("<app:appearanceMember>").unwrap().1;
        assert!(
            first.contains("<app:diffuseColor>1 0 0</app:diffuseColor>")
                && first.contains("<app:target>#poly_1</app:target>"),
            "{xml}"
        );
        assert!(
            second.contains("<app:diffuseColor>0 0 1</app:diffuseColor>")
                && second.contains("<app:target>#poly_2</app:target>"),
            "{xml}"
        );
    }

    #[test]
    fn a_relief_component_is_written_under_dem_relief_component() {
        let mut relief = node("dem:ReliefFeature", Some("r1"), Vec::new());
        nest(
            &mut relief,
            "reliefComponent",
            node(
                "dem:BreaklineRelief",
                None,
                vec![GeometryEntry {
                    crs: Default::default(),
                    lod: 2,
                    property: Some("breaklines".to_owned()),
                    owner: Default::default(),
                    element: GmlElement::MultiCurve {
                        id: None,
                        curves: vec![triangle()],
                    },
                }],
            ),
        );
        let (xml, _) = write_tree(relief, &[None]);
        assert!(
            xml.contains("<dem:reliefComponent><dem:BreaklineRelief gml:id="),
            "{xml}"
        );
        assert!(
            inside(&xml, "<dem:BreaklineRelief ", "</dem:BreaklineRelief>")
                .contains("<dem:breaklines><gml:MultiCurve"),
            "{xml}"
        );
    }

    /// One closed triangle: three corners and the ring's closing position,
    /// shifted by `shift` so two of them are told apart in the output.
    fn tri(shift: f64) -> GmlSurface {
        plain_surface(vec![
            [shift, 0.0, 0.0],
            [shift + 1.0, 0.0, 0.0],
            [shift, 1.0, 0.0],
            [shift, 0.0, 0.0],
        ])
    }

    /// [`tri`]'s three corners.
    fn corners(shift: f64) -> [[f64; 3]; 3] {
        let ring = tri(shift).exterior;
        [ring[0], ring[1], ring[2]]
    }

    /// One compact triangle per shift, each with positions of its own.
    fn tris(shifts: &[f64]) -> GmlTriangles {
        let mut triangles = GmlTriangles::default();
        for &shift in shifts {
            triangles.push(corners(shift));
        }
        triangles
    }

    fn tin_entry(triangles: GmlTriangles) -> GeometryEntry {
        GeometryEntry {
            crs: Default::default(),
            lod: 1,
            property: Some("tin".to_owned()),
            owner: Default::default(),
            element: GmlElement::TriangulatedSurface { triangles },
        }
    }

    #[test]
    fn a_triangulated_surface_is_written_as_triangle_patches() {
        let (xml, _) = write_tree(
            node(
                "dem:TINRelief",
                Some("t1"),
                vec![tin_entry(tris(&[0.0, 1.0]))],
            ),
            &[None],
        );
        assert!(
            xml.contains(r#"<dem:tin><gml:TriangulatedSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3"><gml:trianglePatches><gml:Triangle><gml:exterior><gml:LinearRing><gml:posList>"#),
            "{xml}"
        );
        assert_eq!(xml.matches("<gml:Triangle>").count(), 2, "{xml}");
        assert_eq!(xml.matches("<gml:LinearRing>").count(), 2, "{xml}");
        assert!(
            xml.contains(
                "</gml:Triangle></gml:trianglePatches></gml:TriangulatedSurface></dem:tin>"
            ),
            "{xml}"
        );
        assert!(!xml.contains("gml:MultiSurface"), "{xml}");
        assert!(!xml.contains("<gml:Triangle gml:id"), "{xml}");
        assert!(!xml.contains("<gml:TriangulatedSurface gml:id"), "{xml}");
    }

    /// A patch has no `gml:id` to link to, so a triangle that carries paint is
    /// written without one and no appearance is recorded against it.
    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_triangles_appearance_is_not_written() {
        let mut painted = tri(0.0);
        painted.material_idx = Some(0);
        painted.id = Some("source-id".to_owned());
        let (xml, _) = write_tree(
            node(
                "dem:TINRelief",
                Some("t1"),
                vec![surface_entry(1, "tin", vec![painted])],
            ),
            &[None],
        );
        assert_eq!(xml.matches("<gml:Triangle>").count(), 1, "{xml}");
        assert!(!xml.contains("source-id"), "{xml}");
        assert!(!xml.contains("<gml:Triangle gml:id"), "{xml}");
        assert!(!xml.contains("app:"), "{xml}");
    }

    /// A caller can hand the writer an open three-corner ring, which
    /// `is_triangle` accepts; the patch still gets its closing position.
    #[cfg(feature = "new-geometry")]
    #[test]
    fn an_open_triangle_is_closed_on_the_way_to_a_patch() {
        let open = plain_surface(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        let mut entries = vec![surface_entry(1, "tin", vec![open, tri(1.0)])];
        triangulate_tin(
            &mut entries,
            &class("dem:TINRelief"),
            SchemaSet::core().unwrap(),
            &Prefixes::citygml2(),
        )
        .unwrap();
        let GmlElement::TriangulatedSurface { triangles } = &entries[0].element else {
            panic!("{:?}", entries[0].element);
        };
        let written: Vec<_> = triangles.corners().collect();
        assert_eq!(
            written,
            [corners(0.0), corners(1.0)],
            "open and closed alike"
        );

        let (xml, _) = write_tree(node("dem:TINRelief", Some("t1"), entries), &[None]);
        let ring = "<gml:posList>0 0 0 1 0 0 0 1 0 0 0 0</gml:posList>";
        assert!(xml.contains(ring), "the open ring is closed: {xml}");
    }

    /// Called around the sink's terrain pass, the writer refuses a quad on a
    /// `dem:tin` rather than writing it cut down to a triangle.
    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_quad_on_a_tin_is_an_error_not_a_cut_down_patch() {
        let quad = plain_surface(vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
        ]);
        let mut buf = Vec::new();
        let mut w = CityGmlXmlWriter::new(&mut buf, false, SRS.to_string());
        let object = node(
            "dem:TINRelief",
            Some("t1"),
            vec![surface_entry(1, "tin", vec![tri(0.0), quad])],
        );
        let error = w.write_object_tree(object, &[None]).unwrap_err();
        assert!(error.to_string().contains("not a triangle"), "{error}");
    }

    #[test]
    fn absorb_concatenates_triangles() {
        let mut held = tin_entry(tris(&[0.0]));
        let rest = absorb(&mut held, tin_entry(tris(&[1.0, 2.0])));
        assert!(rest.is_none());
        let GmlElement::TriangulatedSurface { triangles } = &held.element else {
            panic!("{:?}", held.element);
        };
        assert_eq!(
            triangles.corners().collect::<Vec<_>>(),
            [corners(0.0), corners(1.0), corners(2.0)],
            "the second entry's triangles follow the first's, in order"
        );
    }

    /// The converter keeps a bare mesh compact before it knows the property;
    /// settled on a building it is written as polygons, closed, as before.
    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_compact_mesh_off_a_tin_is_written_as_polygons() {
        let mut entry = tin_entry(tris(&[0.0, 1.0]));
        entry.lod = 2;
        entry.property = Some("lod2MultiSurface".to_owned());
        let (xml, _) = write_tree(node("bldg:Building", Some("b1"), vec![entry]), &[None]);
        assert!(
            xml.contains("<bldg:lod2MultiSurface><gml:MultiSurface"),
            "{xml}"
        );
        assert_eq!(xml.matches("<gml:Polygon").count(), 2, "{xml}");
        assert!(!xml.contains("Triangle"), "{xml}");
        let ring = "<gml:posList>0 0 0 1 0 0 0 1 0 0 0 0</gml:posList>";
        assert!(xml.contains(ring), "{xml}");
    }

    /// A compact mesh and a polygon soup of triangles on one `dem:tin` merge
    /// into the one triangulated surface the property may hold.
    #[cfg(feature = "new-geometry")]
    #[test]
    fn a_compact_mesh_and_a_soup_on_one_tin_merge() {
        let (xml, _) = write_tree(
            node(
                "dem:TINRelief",
                Some("t1"),
                vec![
                    tin_entry(tris(&[0.0])),
                    surface_entry(1, "tin", vec![tri(1.0)]),
                ],
            ),
            &[None],
        );
        assert_eq!(xml.matches("<dem:tin>").count(), 1, "{xml}");
        assert_eq!(xml.matches("<gml:Triangle>").count(), 2, "{xml}");
    }

    #[test]
    fn a_triangulated_surface_does_not_absorb_into_another_family() {
        let mut held = tin_entry(tris(&[0.0]));
        let multi = surface_entry(1, "tin", vec![tri(1.0)]);
        assert!(absorb(&mut held, multi).is_some());
        let mut held = surface_entry(1, "tin", vec![tri(1.0)]);
        assert!(absorb(&mut held, tin_entry(tris(&[0.0]))).is_some());
    }

    #[test]
    fn a_traffic_area_is_written_under_tran_traffic_area() {
        let mut road = node("tran:Road", Some("road1"), Vec::new());
        nest(
            &mut road,
            "trafficArea",
            node(
                "tran:TrafficArea",
                Some("ta1"),
                vec![surface_entry(
                    2,
                    "lod2MultiSurface",
                    vec![plain_surface(triangle())],
                )],
            ),
        );
        let (xml, _) = write_tree(road, &[None]);
        assert!(
            xml.contains(
                r#"<tran:trafficArea><tran:TrafficArea gml:id="ta1"><tran:lod2MultiSurface>"#
            ),
            "{xml}"
        );
    }

    // Shared geometry

    /// One LOD2 building the PLATEAU way: the wall's polygon and the solid's
    /// face are the same surface, so the polygon is written once, under the
    /// boundary surface that names it, and the solid points at it.
    fn plateau_lod2() -> ObjectNode {
        let mut building = node(
            "bldg:Building",
            Some("b1"),
            vec![GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2Solid".to_owned()),
                owner: Default::default(),
                element: GmlElement::Solid(solid_of(triangle())),
            }],
        );
        nest(&mut building, "boundedBy", wall(Some("w1")));
        building
    }

    #[test]
    fn a_solid_face_that_is_also_a_boundary_surface_is_written_once() {
        let (xml, _) = write_tree(plateau_lod2(), &[None]);

        assert_eq!(xml.matches("<gml:Polygon").count(), 1, "{xml}");
        assert!(
            inside(&xml, "<bldg:WallSurface ", "</bldg:WallSurface>")
                .contains(r#"<gml:Polygon gml:id="poly_1">"#),
            "{xml}"
        );
        assert!(
            inside(&xml, "<bldg:lod2Solid>", "</bldg:lod2Solid>")
                .contains(r##"<gml:surfaceMember xlink:href="#poly_1"/>"##),
            "{xml}"
        );
    }

    /// `lod2Solid` is declared ahead of `boundedBy`, so the reference is
    /// written before the polygon it names. A `gml:id` is resolved over the
    /// whole document, which is what lets the polygon stay where it belongs.
    #[test]
    fn a_reference_may_come_before_the_polygon_it_points_at() {
        let (xml, _) = write_tree(plateau_lod2(), &[None]);
        assert!(
            xml.find(r##"xlink:href="#poly_1""##).unwrap()
                < xml.find(r#"<gml:Polygon gml:id="poly_1">"#).unwrap(),
            "{xml}"
        );
    }

    /// A face and its reverse bound different volumes, so they are two
    /// surfaces however equal their coordinates are.
    #[test]
    fn a_reversed_face_is_not_the_same_surface() {
        let mut reversed = triangle();
        reversed.reverse();
        let mut building = node(
            "bldg:Building",
            Some("b1"),
            vec![GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2Solid".to_owned()),
                owner: Default::default(),
                element: GmlElement::Solid(solid_of(reversed)),
            }],
        );
        nest(&mut building, "boundedBy", wall(Some("w1")));
        let (xml, _) = write_tree(building, &[None]);

        assert_eq!(xml.matches("<gml:Polygon").count(), 2, "{xml}");
        assert!(!xml.contains("xlink:href"), "{xml}");
    }

    /// Nothing is shared in a document that repeats no surface, down to the
    /// `gml:id`s it does not mint.
    #[test]
    fn an_unrepeated_surface_is_written_exactly_as_before() {
        let mut building = node(
            "bldg:Building",
            Some("b1"),
            vec![GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2Solid".to_owned()),
                owner: Default::default(),
                element: GmlElement::Solid(solid_of(offset_triangle())),
            }],
        );
        nest(&mut building, "boundedBy", wall(Some("w1")));
        let (xml, _) = write_tree(building, &[None]);

        assert_eq!(xml.matches("<gml:Polygon").count(), 2, "{xml}");
        assert!(!xml.contains("xlink:href"), "{xml}");
        assert!(!xml.contains("gml:id=\"poly"), "{xml}");
    }

    /// A surface painted two different ways is two surfaces. Writing one
    /// polygon leaves one `gml:id` for an `app:surfaceDataMember` to target,
    /// so merging them would have to throw one appearance away — a tunnel
    /// carrying one face at LOD3 and LOD4 under different textures really
    /// does occur, and the merge moved its tiles.
    #[test]
    fn copies_painted_differently_are_not_shared() {
        let painted = |material: u32, exterior: Vec<[f64; 3]>| GmlSurface {
            id: None,
            exterior,
            interiors: vec![],
            material_idx: Some(material),
            texture_idx: None,
            uv_exterior: vec![],
            uv_interiors: vec![],
        };
        let mut building = node(
            "bldg:Building",
            Some("b1"),
            vec![GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2Solid".to_owned()),
                owner: Default::default(),
                element: GmlElement::Solid(GmlSolid {
                    id: None,
                    exterior: vec![painted(1, triangle())],
                    interiors: vec![],
                }),
            }],
        );
        nest(
            &mut building,
            "boundedBy",
            node(
                "bldg:WallSurface",
                Some("w1"),
                vec![surface_entry(
                    2,
                    "lod2MultiSurface",
                    vec![painted(0, triangle())],
                )],
            ),
        );
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: None,
            materials: vec![X3DMaterial::default(), X3DMaterial::default()],
            textures: vec![],
        };
        let (xml, _) = write_tree(building, &[Some(&appearance)]);

        assert_eq!(xml.matches("<gml:Polygon").count(), 2, "{xml}");
        assert!(!xml.contains("xlink:href"), "{xml}");
    }

    /// Two copies painted the same way are one surface, which is the shape a
    /// resolved `xlink:href` in the source arrives in.
    #[test]
    fn copies_painted_alike_are_still_shared() {
        let painted = || GmlSurface {
            id: None,
            exterior: triangle(),
            interiors: vec![],
            material_idx: Some(0),
            texture_idx: None,
            uv_exterior: vec![],
            uv_interiors: vec![],
        };
        let mut building = node(
            "bldg:Building",
            Some("b1"),
            vec![GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2Solid".to_owned()),
                owner: Default::default(),
                element: GmlElement::Solid(GmlSolid {
                    id: None,
                    exterior: vec![painted()],
                    interiors: vec![],
                }),
            }],
        );
        nest(
            &mut building,
            "boundedBy",
            node(
                "bldg:WallSurface",
                Some("w1"),
                vec![surface_entry(2, "lod2MultiSurface", vec![painted()])],
            ),
        );
        let appearance = AppearanceBundle {
            local_targets: Vec::new(),
            theme: None,
            materials: vec![X3DMaterial::default()],
            textures: vec![],
        };
        let (xml, _) = write_tree(building, &[Some(&appearance)]);

        assert_eq!(xml.matches("<gml:Polygon").count(), 1, "{xml}");
        assert!(xml.contains("xlink:href"), "{xml}");
    }

    /// With no appearance anywhere to prefer, the deeper occurrence is still
    /// the one written in full: a window's polygon belongs under the window.
    #[test]
    fn the_deepest_occurrence_carries_the_polygon() {
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        let mut wall = node(
            "bldg:WallSurface",
            Some("w1"),
            vec![surface_entry(
                3,
                "lod3MultiSurface",
                vec![plain_surface(triangle())],
            )],
        );
        nest(
            &mut wall,
            "opening",
            node(
                "bldg:Window",
                Some("win1"),
                vec![surface_entry(
                    3,
                    "lod3MultiSurface",
                    vec![plain_surface(triangle())],
                )],
            ),
        );
        nest(&mut building, "boundedBy", wall);
        let (xml, _) = write_tree(building, &[None]);

        assert_eq!(xml.matches("<gml:Polygon").count(), 1, "{xml}");
        assert!(
            inside(&xml, "<bldg:Window ", "</bldg:Window>")
                .contains(r#"<gml:Polygon gml:id="poly_1">"#),
            "{xml}"
        );
    }

    /// The plan runs over the settled tree, so a geometry the class declares
    /// no property for is gone before sharing looks at it. Planning over what
    /// the converter offered instead would point an `xlink:href` at a polygon
    /// the document never writes: `bldg:Window` has no `lod2MultiSurface`.
    #[test]
    fn geometry_its_class_cannot_hold_is_never_a_reference_target() {
        let mut building = node("bldg:Building", Some("b1"), Vec::new());
        let mut wall = node(
            "bldg:WallSurface",
            Some("w1"),
            vec![surface_entry(
                2,
                "lod2MultiSurface",
                vec![plain_surface(triangle())],
            )],
        );
        nest(
            &mut wall,
            "opening",
            node(
                "bldg:Window",
                Some("win1"),
                vec![surface_entry(
                    2,
                    "lod2MultiSurface",
                    vec![plain_surface(triangle())],
                )],
            ),
        );
        nest(&mut building, "boundedBy", wall);
        let (xml, outcome) = write_tree(building, &[None]);

        assert_eq!(xml.matches("<gml:Polygon").count(), 1, "{xml}");
        assert!(!xml.contains("xlink:href"), "{xml}");
        assert_eq!(outcome.geometry_not_written, BTreeMap::from([(0, 1)]));
    }

    /// A source `gml:id` on the surface is what the reference points at, so a
    /// document read and written back keeps the name its polygons had.
    #[test]
    fn a_source_id_on_the_surface_is_kept() {
        let mut face = plain_surface(triangle());
        face.id = Some("poly-abc".to_owned());
        let mut building = node(
            "bldg:Building",
            Some("b1"),
            vec![GeometryEntry {
                crs: Default::default(),
                lod: 2,
                property: Some("lod2Solid".to_owned()),
                owner: Default::default(),
                element: GmlElement::Solid(GmlSolid {
                    id: None,
                    exterior: vec![face.clone()],
                    interiors: vec![],
                }),
            }],
        );
        nest(
            &mut building,
            "boundedBy",
            node(
                "bldg:WallSurface",
                Some("w1"),
                vec![surface_entry(2, "lod2MultiSurface", vec![face])],
            ),
        );
        let (xml, _) = write_tree(building, &[None]);

        assert!(xml.contains(r#"<gml:Polygon gml:id="poly-abc">"#), "{xml}");
        assert!(
            xml.contains(r##"<gml:surfaceMember xlink:href="#poly-abc"/>"##),
            "{xml}"
        );
    }

    /// A mesh of triangles on `dem:TINRelief` settles on `dem:tin` and is
    /// written as a triangulated surface.
    #[cfg(feature = "new-geometry")]
    mod terrain {
        use super::*;

        fn mesh_at(property: Option<&str>, triangles: Vec<GmlSurface>) -> GeometryEntry {
            GeometryEntry {
                crs: Default::default(),
                lod: 1,
                property: property.map(str::to_owned),
                owner: Default::default(),
                element: GmlElement::MultiSurface {
                    id: None,
                    surfaces: triangles,
                },
            }
        }

        fn write(class_value: &str, entries: Vec<GeometryEntry>) -> (String, WriteOutcome) {
            write_tree(node(class_value, Some("obj-001"), entries), &[None])
        }

        #[test]
        fn triangles_on_a_tin_relief_settle_on_tin_without_a_property_name() {
            let (xml, outcome) = write("dem:TINRelief", vec![mesh_at(None, vec![tri(0.0)])]);
            assert!(xml.contains("<dem:tin><gml:TriangulatedSurface"), "{xml}");
            assert!(!xml.contains("MultiSurface"), "{xml}");
            assert!(outcome.geometry_not_written.is_empty(), "{outcome:?}");
        }

        #[test]
        fn a_source_tin_property_name_settles_the_same_way() {
            let (xml, outcome) = write("dem:TINRelief", vec![mesh_at(Some("tin"), vec![tri(0.0)])]);
            assert!(xml.contains("<dem:tin><gml:TriangulatedSurface"), "{xml}");
            assert!(outcome.geometry_not_written.is_empty(), "{outcome:?}");
        }

        #[test]
        fn two_entries_on_tin_merge_into_one_triangulated_surface() {
            let (xml, outcome) = write(
                "dem:TINRelief",
                vec![
                    mesh_at(None, vec![tri(0.0)]),
                    mesh_at(Some("tin"), vec![tri(1.0), tri(2.0)]),
                ],
            );
            assert_eq!(xml.matches("<dem:tin>").count(), 1, "{xml}");
            assert_eq!(xml.matches("<gml:Triangle>").count(), 3, "{xml}");
            assert!(outcome.geometry_not_written.is_empty(), "{outcome:?}");
        }

        #[test]
        fn triangles_on_a_building_stay_a_multisurface() {
            let (xml, outcome) = write("bldg:Building", vec![mesh_at(None, vec![tri(0.0)])]);
            assert!(
                xml.contains("<bldg:lod1MultiSurface><gml:MultiSurface"),
                "{xml}"
            );
            assert!(!xml.contains("TriangulatedSurface"), "{xml}");
            assert!(outcome.tin_appearance_dropped.is_empty(), "{outcome:?}");
        }

        #[test]
        fn a_textured_triangle_on_tin_is_written_bare_and_counted() {
            let mut painted = tri(0.0);
            painted.material_idx = Some(0);
            painted.texture_idx = Some(0);
            painted.uv_exterior = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [0.0, 0.0]];
            let (xml, outcome) = write("dem:TINRelief", vec![mesh_at(None, vec![painted])]);
            assert!(xml.contains("<dem:tin><gml:TriangulatedSurface"), "{xml}");
            assert!(!xml.contains("app:"), "{xml}");
            assert_eq!(outcome.tin_appearance_dropped, BTreeMap::from([(0, 1)]));
        }

        #[test]
        fn bare_triangles_on_tin_are_not_counted() {
            let (_, outcome) = write("dem:TINRelief", vec![mesh_at(None, vec![tri(0.0)])]);
            assert!(outcome.tin_appearance_dropped.is_empty(), "{outcome:?}");
        }
    }
}
