//! Resolving the value a feature claims as its class to a CityGML element.
//!
//! Exact qualified-name resolution against the loaded schemas, replacing a
//! substring match onto a fixed list of classes.

use std::collections::HashMap;

use reearth_flow_citygml::schema::{CityGmlVersion, QName, SchemaSet};

use super::version::{Profile, profile};

/// Prefixes that bind infrastructure namespaces, not city-object modules.
const NON_CLASS_PREFIXES: &[&str] = &["gml", "app", "xlink", "xsi", "xAL"];

/// The gml:id prefix of each of the 17 classes the writer has always minted
/// ids for, plus 3.0's `gen:GenericOccupiedSpace`, as `(module prefix, local
/// name, id prefix)`. Keeps existing output byte-identical.
const CORE_ID_PREFIXES: &[(&str, &str, &str)] = &[
    ("bldg", "Building", "bldg"),
    ("bldg", "BuildingPart", "bldg_part"),
    ("tran", "Road", "road"),
    ("tran", "Railway", "rail"),
    ("tran", "Track", "track"),
    ("tran", "Square", "square"),
    ("brid", "Bridge", "brid"),
    ("brid", "BridgePart", "brid_part"),
    ("tun", "Tunnel", "tun"),
    ("tun", "TunnelPart", "tun_part"),
    ("wtr", "WaterBody", "wtr"),
    ("luse", "LandUse", "luse"),
    ("veg", "SolitaryVegetationObject", "veg_sol"),
    ("veg", "PlantCover", "veg_plant"),
    ("frn", "CityFurniture", "frn"),
    ("dem", "ReliefFeature", "dem"),
    ("gen", "GenericCityObject", "gen"),
    ("gen", "GenericOccupiedSpace", "gen"),
];

/// Prefix to namespace, in declaration order: one CityGML version's table,
/// then any ADE entries.
#[derive(Debug, Clone)]
pub struct Prefixes {
    entries: Vec<(String, String)>,
    core_len: usize,
    version: CityGmlVersion,
}

impl Prefixes {
    /// The prefixes the writer declares on its root for `version`, plus `grp`
    /// where the root binds it only in a document that writes a group, and
    /// `xAL`, which is declared where it is used instead.
    pub fn for_version(version: CityGmlVersion) -> Self {
        let profile = profile(version);
        let mut entries: Vec<(String, String)> = profile
            .namespaces
            .iter()
            .map(|(attribute, uri)| {
                let prefix = attribute.strip_prefix("xmlns:").unwrap_or(attribute);
                (prefix.to_string(), uri.to_string())
            })
            .collect();
        if !entries.iter().any(|(prefix, _)| prefix == "grp") {
            entries.push(("grp".to_string(), profile.group.to_string()));
        }
        entries.push(("xAL".to_string(), profile.xal.to_string()));
        let core_len = entries.len();
        Self {
            entries,
            core_len,
            version,
        }
    }

    /// The CityGML 2.0 prefixes.
    pub fn citygml2() -> Self {
        Self::for_version(CityGmlVersion::V2)
    }

    /// `for_version(version)` plus `(prefix, namespace)` pairs the caller has
    /// already checked against the built-in prefixes.
    pub fn with_ade_for(version: CityGmlVersion, entries: &[(String, String)]) -> Self {
        let mut prefixes = Self::for_version(version);
        prefixes.entries.extend(entries.iter().cloned());
        prefixes
    }

    /// The CityGML 2.0 prefixes plus ADE entries.
    pub fn with_ade(entries: &[(String, String)]) -> Self {
        Self::with_ade_for(CityGmlVersion::V2, entries)
    }

    pub fn version(&self) -> CityGmlVersion {
        self.version
    }

    pub(super) fn profile(&self) -> &'static Profile {
        profile(self.version)
    }

    pub fn namespace(&self, prefix: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(p, _)| p == prefix)
            .map(|(_, ns)| ns.as_str())
    }

    pub fn prefix_of(&self, namespace: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(_, ns)| ns == namespace)
            .map(|(p, _)| p.as_str())
    }

    /// Only the ADE entries, in the order given.
    pub fn ade(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries[self.core_len..]
            .iter()
            .map(|(p, ns)| (p.as_str(), ns.as_str()))
    }

    /// The namespaces of the version's city-object modules.
    fn class_namespaces(&self) -> impl Iterator<Item = &str> {
        self.entries[..self.core_len]
            .iter()
            .filter(|(p, _)| !NON_CLASS_PREFIXES.contains(&p.as_str()))
            .map(|(_, ns)| ns.as_str())
    }
}

/// A city-object element the writer can emit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CityClass {
    pub element: QName,
    /// The prefix the element is written with.
    pub prefix: String,
    /// The prefix of the gml:id minted for objects of this class.
    pub id_prefix: String,
}

impl CityClass {
    /// Where an unresolved value ends up: `gen:GenericCityObject` in 2.0,
    /// `gen:GenericOccupiedSpace` in 3.0.
    pub fn generic(version: CityGmlVersion) -> Self {
        let profile = profile(version);
        Self {
            element: QName::new(profile.generics, profile.generic_class),
            prefix: "gen".to_string(),
            id_prefix: "gen".to_string(),
        }
    }

    /// The qualified name as written, `prefix:local`.
    pub fn name(&self) -> String {
        format!("{}:{}", self.prefix, self.element.local)
    }

    /// Whether this is either version's generic class.
    pub fn is_generic(&self) -> bool {
        [CityGmlVersion::V2, CityGmlVersion::V3]
            .into_iter()
            .any(|version| self.element == Self::generic(version).element)
    }
}

/// Resolves the value read through `attributeKeys.featureType`.
///
/// `prefix:Local` is exact and case-sensitive. A bare `Local` matches the
/// non-abstract city objects of the prefixes' CityGML version by local name,
/// ignoring case, and must match exactly one. Anything else is `None`.
pub fn resolve(value: &str, prefixes: &Prefixes, schema: &SchemaSet) -> Option<CityClass> {
    let is_city_object = |element: &QName| is_city_object_class(element, prefixes, schema);

    let (element, prefix) = match value.split_once(':') {
        Some((prefix, local)) => {
            let namespace = prefixes.namespace(prefix)?;
            let element = QName::new(namespace, local);
            if !schema.global_elements().any(|known| *known == element) {
                return None;
            }
            (element, prefix.to_string())
        }
        None => {
            let namespaces: Vec<&str> = prefixes.class_namespaces().collect();
            let mut matches = schema.global_elements().filter(|element| {
                namespaces.contains(&element.namespace.as_str())
                    && element.local.eq_ignore_ascii_case(value)
                    && is_city_object(element)
            });
            let element = matches.next()?;
            if matches.next().is_some() {
                return None;
            }
            let prefix = prefixes.prefix_of(&element.namespace)?;
            (element.clone(), prefix.to_string())
        }
    };
    if !is_city_object(&element) {
        return None;
    }
    let id_prefix = id_prefix_for(prefixes.profile(), &element);
    Some(CityClass {
        element,
        prefix,
        id_prefix,
    })
}

/// The class an element read from a source is written as: a non-abstract
/// global element that substitutes for the version's city-object head, such
/// as `core:_CityObject` in 2.0, with the prefix `prefixes` binds to its
/// namespace. `None` for anything else.
pub fn class_of_element(
    element: &QName,
    prefixes: &Prefixes,
    schema: &SchemaSet,
) -> Option<CityClass> {
    if !schema.global_elements().any(|known| known == element)
        || !is_city_object_class(element, prefixes, schema)
    {
        return None;
    }
    let prefix = prefixes.prefix_of(&element.namespace)?.to_string();
    Some(CityClass {
        element: element.clone(),
        prefix,
        id_prefix: id_prefix_for(prefixes.profile(), element),
    })
}

fn is_city_object_class(element: &QName, prefixes: &Prefixes, schema: &SchemaSet) -> bool {
    let profile = prefixes.profile();
    !schema.is_abstract(element)
        && schema.substitutes_for(element, &QName::new(profile.core, profile.city_object_head))
}

/// Resolves feature-type values to classes, once per distinct value in a write.
pub struct ClassResolver<'a> {
    prefixes: &'a Prefixes,
    schema: &'a SchemaSet,
    resolved: HashMap<String, Option<CityClass>>,
}

impl<'a> ClassResolver<'a> {
    pub fn new(prefixes: &'a Prefixes, schema: &'a SchemaSet) -> Self {
        Self {
            prefixes,
            schema,
            resolved: HashMap::new(),
        }
    }

    /// `None` when `value` names no class.
    pub fn class_of(&mut self, value: &str) -> Option<CityClass> {
        if let Some(class) = self.resolved.get(value) {
            return class.clone();
        }
        let class = resolve(value, self.prefixes, self.schema);
        self.resolved.insert(value.to_string(), class.clone());
        class
    }

    /// The class a value that names none is written as.
    pub fn generic(&self) -> CityClass {
        CityClass::generic(self.prefixes.version())
    }
}

/// The classes in the table keep their entry; any other class uses its
/// local name in lower case. The table is matched against `profile`'s
/// namespaces, so a class keeps its id prefix in every version.
fn id_prefix_for(profile: &Profile, element: &QName) -> String {
    CORE_ID_PREFIXES
        .iter()
        .find(|(module, local, _)| {
            *local == element.local
                && core_namespace(profile, module) == Some(element.namespace.as_str())
        })
        .map(|(_, _, id)| id.to_string())
        .unwrap_or_else(|| element.local.to_lowercase())
}

fn core_namespace(profile: &Profile, prefix: &str) -> Option<&'static str> {
    profile
        .namespaces
        .iter()
        .find(|(attribute, _)| attribute.strip_prefix("xmlns:") == Some(prefix))
        .map(|(_, uri)| *uri)
}

#[cfg(test)]
mod tests {
    use reearth_flow_citygml::schema::CityGmlVersion;

    use super::*;

    fn core() -> &'static SchemaSet {
        SchemaSet::core().unwrap()
    }

    fn iur() -> (SchemaSet, Prefixes) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testing/data/fixtures/plateau-citymodel/15202_nagaoka-shi_city_2024_citygml_1_op/schemas/iur/uro/3.1/urbanObject.xsd");
        let set = SchemaSet::with_ade(&[path]).unwrap();
        let prefixes =
            Prefixes::with_ade(&[("uro".into(), "https://www.geospatial.jp/iur/uro/3.1".into())]);
        (set, prefixes)
    }

    fn names(value: &str, prefixes: &Prefixes, schema: &SchemaSet) -> Option<String> {
        resolve(value, prefixes, schema).map(|c| c.name())
    }

    #[test]
    fn core_classes_resolve_as_before() {
        let p = Prefixes::citygml2();
        for (value, expected) in [
            ("bldg:Building", "bldg:Building"),
            ("Building", "bldg:Building"),
            ("building", "bldg:Building"),
            ("bldg:BuildingPart", "bldg:BuildingPart"),
            ("tran:Road", "tran:Road"),
            ("gen:GenericCityObject", "gen:GenericCityObject"),
            ("bldg:WallSurface", "bldg:WallSurface"),
        ] {
            assert_eq!(
                names(value, &p, core()).as_deref(),
                Some(expected),
                "{value}"
            );
        }
        assert_eq!(
            resolve("bldg:Building", &p, core()).unwrap().id_prefix,
            "bldg"
        );
        assert_eq!(
            resolve("veg:PlantCover", &p, core()).unwrap().id_prefix,
            "veg_plant"
        );
    }

    #[test]
    fn substrings_case_and_abstract_elements_never_resolve() {
        let p = Prefixes::citygml2();
        for value in [
            "my_building_export_v2",
            "bldg:building",
            "bldg:_AbstractBuilding",
            "core:Address",
            "nope:Building",
            "",
        ] {
            assert_eq!(names(value, &p, core()), None, "{value}");
        }
    }

    #[test]
    fn an_element_is_a_class_only_when_it_is_a_concrete_city_object() {
        let p = Prefixes::citygml2();
        let bldg = |local: &str| QName::new("http://www.opengis.net/citygml/building/2.0", local);
        let wall = class_of_element(&bldg("WallSurface"), &p, core()).unwrap();
        assert_eq!(wall.name(), "bldg:WallSurface");
        assert_eq!(wall.id_prefix, "wallsurface");
        assert_eq!(
            class_of_element(&bldg("BuildingPart"), &p, core())
                .unwrap()
                .id_prefix,
            "bldg_part"
        );
        for element in [
            bldg("_BoundarySurface"),
            bldg("boundedBy"),
            QName::new("http://www.opengis.net/citygml/2.0", "Address"),
            bldg("Nope"),
        ] {
            assert_eq!(class_of_element(&element, &p, core()), None, "{element}");
        }
    }

    #[test]
    fn an_unprefixed_name_in_several_modules_is_unresolved() {
        let p = Prefixes::citygml2();
        assert_eq!(names("Door", &p, core()), None);
        assert_eq!(names("WallSurface", &p, core()), None);
    }

    #[test]
    fn an_ade_class_is_unresolved_without_its_schema_and_itself_with_it() {
        assert_eq!(
            names("uro:UndergroundBuilding", &Prefixes::citygml2(), core()),
            None
        );
        let (set, prefixes) = iur();
        let class = resolve("uro:UndergroundBuilding", &prefixes, &set).unwrap();
        assert_eq!(class.name(), "uro:UndergroundBuilding");
        assert_eq!(class.id_prefix, "undergroundbuilding");
    }

    #[test]
    fn all_core_id_prefixes_are_pinned_by_expanded_name() {
        let p = Prefixes::citygml2();
        for (module, local, id) in CORE_ID_PREFIXES
            .iter()
            .filter(|(_, local, _)| *local != "GenericOccupiedSpace")
        {
            let class = resolve(&format!("{module}:{local}"), &p, core()).unwrap();
            assert_eq!(class.id_prefix, *id, "{module}:{local}");
        }
        assert_eq!(CORE_ID_PREFIXES.len(), 18);
    }

    #[test]
    fn prefixes_expose_only_ade_entries_and_look_up_both_ways() {
        let (_, p) = iur();
        assert_eq!(
            p.ade().collect::<Vec<_>>(),
            [("uro", "https://www.geospatial.jp/iur/uro/3.1")]
        );
        assert_eq!(Prefixes::citygml2().ade().count(), 0);
        assert_eq!(
            p.namespace("bldg"),
            Some("http://www.opengis.net/citygml/building/2.0")
        );
        assert_eq!(
            p.prefix_of("http://www.opengis.net/citygml/building/2.0"),
            Some("bldg")
        );
        assert!(CityClass::generic(CityGmlVersion::V2).is_generic());
        assert_eq!(
            CityClass::generic(CityGmlVersion::V2).name(),
            "gen:GenericCityObject"
        );
    }

    #[test]
    fn a_3_0_prefix_binds_to_its_3_0_namespace() {
        let p = Prefixes::for_version(CityGmlVersion::V3);
        assert_eq!(
            p.namespace("bldg"),
            Some("http://www.opengis.net/citygml/building/3.0")
        );
        assert_eq!(
            p.namespace("con"),
            Some("http://www.opengis.net/citygml/construction/3.0")
        );
        assert_eq!(p.namespace("gml"), Some("http://www.opengis.net/gml/3.2"));
        assert_eq!(p.namespace("xAL"), Some("urn:oasis:names:tc:ciq:xal:3"));
        assert_eq!(Prefixes::citygml2().namespace("con"), None);
    }

    #[test]
    fn a_3_0_class_resolves_against_the_3_0_schema_and_keeps_its_id_prefix() {
        let p = Prefixes::for_version(CityGmlVersion::V3);
        let schema = SchemaSet::core_of(CityGmlVersion::V3).unwrap();
        let class = resolve("bldg:Building", &p, schema).unwrap();
        assert_eq!(
            class.element,
            QName::new("http://www.opengis.net/citygml/building/3.0", "Building")
        );
        assert_eq!(class.id_prefix, "bldg");
    }

    #[test]
    fn an_explicit_generic_occupied_space_mints_the_fallback_id_prefix() {
        let p = Prefixes::for_version(CityGmlVersion::V3);
        let schema = SchemaSet::core_of(CityGmlVersion::V3).unwrap();
        let class = resolve("gen:GenericOccupiedSpace", &p, schema).unwrap();
        assert_eq!(class.id_prefix, "gen");
        assert_eq!(class, CityClass::generic(CityGmlVersion::V3));
    }

    #[test]
    fn an_unknown_class_falls_back_to_generic_occupied_space_under_3_0() {
        let generic = CityClass::generic(CityGmlVersion::V3);
        assert_eq!(generic.name(), "gen:GenericOccupiedSpace");
        assert!(generic.is_generic());
        assert_eq!(
            CityClass::generic(CityGmlVersion::V2).name(),
            "gen:GenericCityObject"
        );
    }

    #[test]
    fn the_resolver_falls_back_to_its_own_version_s_generic_class() {
        let p = Prefixes::for_version(CityGmlVersion::V3);
        let mut resolver = ClassResolver::new(&p, SchemaSet::core_of(CityGmlVersion::V3).unwrap());
        assert_eq!(resolver.class_of("nope:Thing"), None);
        assert_eq!(resolver.generic().name(), "gen:GenericOccupiedSpace");
        let p2 = Prefixes::citygml2();
        let resolver = ClassResolver::new(&p2, core());
        assert_eq!(resolver.generic().name(), "gen:GenericCityObject");
    }
}
