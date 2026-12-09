//! Telling CityGML 2.0 content apart, so a 3.0 write can leave it out. A
//! name counts when the bundled 2.0 schemas know it and the 3.0 schemas have no
//! place for it; the writer does not convert between versions.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use reearth_flow_citygml::schema::{CityGmlVersion, QName, SchemaSet};
use reearth_flow_types::AttributeValue;

use super::classes::{self, CityClass, Prefixes};
use super::model::ObjectNode;
use super::{SinkError, core_schema};

/// One CityGML version's core schemas, without ADEs, and its prefixes.
struct Version {
    schema: &'static SchemaSet,
    prefixes: Prefixes,
    /// Each class value resolved so far.
    classes: RefCell<HashMap<String, Option<CityClass>>>,
}

impl Version {
    fn new(version: CityGmlVersion) -> Result<Self, SinkError> {
        Ok(Self {
            schema: core_schema(version)?,
            prefixes: Prefixes::for_version(version),
            classes: RefCell::new(HashMap::new()),
        })
    }

    fn class(&self, value: &str) -> Option<CityClass> {
        if let Some(class) = self.classes.borrow().get(value) {
            return class.clone();
        }
        let class = classes::resolve(value, &self.prefixes, self.schema);
        self.classes
            .borrow_mut()
            .insert(value.to_string(), class.clone());
        class
    }

    /// Whether `class`'s content model has a place for `property`.
    fn accepts(&self, class: &CityClass, property: &QName) -> bool {
        self.schema
            .class_for_element(&class.element)
            .is_some_and(|model| model.slot_index(property).is_some())
    }

    /// Whether `class` accepts `prefix:local`, `prefix` bound by this version.
    fn accepts_name(&self, class: &CityClass, prefix: &str, local: &str) -> bool {
        self.prefixes
            .namespace(prefix)
            .is_some_and(|namespace| self.accepts(class, &QName::new(namespace, local)))
    }

    /// The local names of the global elements in `namespace`.
    fn global_locals(&self, namespace: &str) -> HashSet<String> {
        self.schema
            .global_elements()
            .filter(|element| element.namespace == namespace)
            .map(|element| element.local.clone())
            .collect()
    }

    /// Whether `key` is `prefix:local` with `prefix` bound to `namespace`.
    fn is(&self, key: &str, namespace: &str, local: &str) -> bool {
        key.split_once(':').is_some_and(|(prefix, name)| {
            name == local && self.prefixes.namespace(prefix) == Some(namespace)
        })
    }
}

/// Verdicts by `(class, property)`, each computed once.
#[derive(Default)]
struct Verdicts(RefCell<HashMap<(String, String), bool>>);

impl Verdicts {
    fn get(&self, class: &str, property: &str, decide: impl FnOnce() -> bool) -> bool {
        let key = (class.to_string(), property.to_string());
        if let Some(&verdict) = self.0.borrow().get(&key) {
            return verdict;
        }
        let verdict = decide();
        self.0.borrow_mut().insert(key, verdict);
        verdict
    }
}

/// The CityGML 2.0 and 3.0 core schemas side by side.
pub(crate) struct V2Names {
    v2: Version,
    v3: Version,
    /// The xAL 2.0 elements that can root an address, which xAL 3 does not
    /// have, such as `AddressDetails`.
    xal_2_0_roots: HashSet<String>,
    /// Each `(class, property name)` verdict of [`Self::names_only_in_2_0`].
    name_verdicts: Verdicts,
    /// Each `(class, bare geometry property)` verdict of
    /// [`Self::geometry_property_only_in_2_0`].
    geometry_verdicts: Verdicts,
}

impl V2Names {
    pub(crate) fn new() -> Result<Self, SinkError> {
        let v2 = Version::new(CityGmlVersion::V2)?;
        let v3 = Version::new(CityGmlVersion::V3)?;
        let xal_3_roots = v3.global_locals(v3.prefixes.profile().xal);
        let xal_2_0_roots = v2
            .global_locals(v2.prefixes.profile().xal)
            .into_iter()
            .filter(|local| !xal_3_roots.contains(local))
            .collect();
        Ok(Self {
            v2,
            v3,
            xal_2_0_roots,
            name_verdicts: Verdicts::default(),
            geometry_verdicts: Verdicts::default(),
        })
    }

    /// The names among `class` and `properties` that only CityGML 2.0 has, in
    /// input order. A class only 2.0 has is returned alone; a property counts
    /// when the 2.0 class accepts it and the 3.0 class does not.
    pub(crate) fn names_only_in_2_0<'a>(
        &self,
        class: Option<&str>,
        properties: impl IntoIterator<Item = &'a str>,
    ) -> Vec<String> {
        let Some(value) = class else {
            return Vec::new();
        };
        let Some(v2_class) = self.v2.class(value) else {
            return Vec::new();
        };
        let Some(v3_class) = self.v3.class(value) else {
            return vec![value.to_string()];
        };
        properties
            .into_iter()
            .filter(|name| {
                self.name_verdicts.get(value, name, || {
                    name.split_once(':').is_some_and(|(prefix, local)| {
                        self.v2.accepts_name(&v2_class, prefix, local)
                            && !self.v3.accepts_name(&v3_class, prefix, local)
                    })
                })
            })
            .map(str::to_string)
            .collect()
    }

    /// Whether the bare geometry property name `property`, such as
    /// `lod0RoofEdge`, has a place on `class` in 2.0 and none in 3.0, either
    /// in the class's own module or in core.
    pub(crate) fn geometry_property_only_in_2_0(&self, class: &CityClass, property: &str) -> bool {
        let value = class.name();
        self.geometry_verdicts.get(&value, property, || {
            let (Some(v2_class), Some(v3_class)) = (self.v2.class(&value), self.v3.class(&value))
            else {
                return false;
            };
            let core = self.v3.prefixes.profile().core;
            self.v2.accepts(
                &v2_class,
                &QName::new(&v2_class.element.namespace, property),
            ) && !self.v3.accepts(
                &v3_class,
                &QName::new(&v3_class.element.namespace, property),
            ) && !self.v3.accepts(&v3_class, &QName::new(core, property))
        })
    }

    /// Whether the property `key` holding `value`, or any property nested in
    /// it, is a 2.0 `core:externalReference`, one without the 3.0
    /// `core:ExternalReference` wrapper, or an address holding xAL 2.0 content.
    /// No other 2.0 content nested in values is looked for.
    pub(crate) fn value_holds_2_0_content(&self, key: &str, value: &AttributeValue) -> bool {
        let core = self.v3.prefixes.profile().core;
        let xal = self.v3.prefixes.profile().xal;
        let maps = || -> Vec<&reearth_flow_types::Attributes> {
            match value {
                AttributeValue::Map(map) => vec![map],
                AttributeValue::Array(items) => items
                    .iter()
                    .filter_map(|item| match item {
                        AttributeValue::Map(map) => Some(map),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            }
        };
        let shaped_as_2_0 = if self.v3.is(key, core, "externalReference") {
            maps().iter().any(|map| {
                map.keys().any(|child| {
                    self.v3.is(child.as_str(), core, "informationSystem")
                        || self.v3.is(child.as_str(), core, "externalObject")
                })
            })
        } else if self.v3.is(key, core, "xalAddress") {
            maps().iter().any(|map| {
                map.keys().any(|child| {
                    child
                        .as_str()
                        .split_once(':')
                        .is_some_and(|(prefix, local)| {
                            self.v3.prefixes.namespace(prefix) == Some(xal)
                                && self.xal_2_0_roots.contains(local)
                        })
                })
            })
        } else {
            false
        };
        shaped_as_2_0
            || maps().iter().any(|map| {
                map.iter()
                    .any(|(child, value)| self.value_holds_2_0_content(child.as_str(), value))
            })
    }

    /// Whether `object`, or any object nested in it, is `marked` or has a
    /// geometry property only CityGML 2.0 has.
    pub(crate) fn tree_holds_2_0_content(&self, object: &ObjectNode, marked: &[bool]) -> bool {
        marked[object.source]
            || object.geometries.iter().any(|entry| {
                entry.property.as_deref().is_some_and(|property| {
                    self.geometry_property_only_in_2_0(&object.class, property)
                })
            })
            || object
                .children
                .iter()
                .any(|child| self.tree_holds_2_0_content(&child.object, marked))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> V2Names {
        V2Names::new().unwrap()
    }

    fn building_class_2_0() -> CityClass {
        classes::resolve(
            "bldg:Building",
            &Prefixes::for_version(CityGmlVersion::V2),
            SchemaSet::core_of(CityGmlVersion::V2).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn a_class_that_exists_only_in_2_0_is_2_0_content() {
        assert_eq!(
            names().names_only_in_2_0(Some("bldg:WallSurface"), []),
            ["bldg:WallSurface"]
        );
    }

    #[test]
    fn properties_without_a_3_0_place_are_2_0_content() {
        let found = names().names_only_in_2_0(
            Some("bldg:Building"),
            [
                "bldg:class",
                "bldg:measuredHeight",
                "bldg:boundedBy",
                "gen:stringAttribute",
                "core:creationDate",
            ],
        );
        assert_eq!(
            found,
            [
                "bldg:measuredHeight",
                "bldg:boundedBy",
                "gen:stringAttribute"
            ]
        );
    }

    #[test]
    fn names_in_neither_version_and_missing_classes_are_not_2_0_content() {
        assert!(
            names()
                .names_only_in_2_0(Some("foo:Thing"), ["foo:bar", "height"])
                .is_empty()
        );
        assert!(names().names_only_in_2_0(None, ["height"]).is_empty());
    }

    fn value(json: serde_json::Value) -> AttributeValue {
        AttributeValue::from(json)
    }

    #[test]
    fn a_2_0_external_reference_or_address_is_2_0_content() {
        let names = names();
        let reference = value(serde_json::json!({
            "core:informationSystem": "http://example.org/",
            "core:externalObject": { "core:name": "abc" }
        }));
        assert!(names.value_holds_2_0_content("core:externalReference", &reference));
        let repeated = AttributeValue::Array(vec![reference]);
        assert!(names.value_holds_2_0_content("core:externalReference", &repeated));

        let address = value(serde_json::json!({
            "core:Address": { "core:xalAddress": { "xAL:AddressDetails": {
                "xAL:Country": { "xAL:CountryName": "日本" }
            } } }
        }));
        assert!(names.value_holds_2_0_content("bldg:address", &address));
    }

    #[test]
    fn a_3_0_external_reference_or_address_is_not_2_0_content() {
        let names = names();
        let reference = value(serde_json::json!({
            "core:ExternalReference": {
                "core:targetResource": "http://example.org/abc",
                "core:informationSystem": "http://example.org/"
            }
        }));
        assert!(!names.value_holds_2_0_content("core:externalReference", &reference));

        let address = value(serde_json::json!({
            "core:Address": { "core:xalAddress": { "xAL:Address": {
                "xAL:Country": { "xAL:NameElement": "日本" }
            } } }
        }));
        assert!(!names.value_holds_2_0_content("bldg:address", &address));
        assert!(!names.value_holds_2_0_content("bldg:class", &value(serde_json::json!("1000"))));
    }

    #[test]
    fn an_unprefixed_name_does_not_hide_a_2_0_geometry_property() {
        let names = names();
        assert!(
            names
                .names_only_in_2_0(Some("bldg:Building"), ["lod0RoofEdge"])
                .is_empty()
        );
        assert!(names.geometry_property_only_in_2_0(&building_class_2_0(), "lod0RoofEdge"));
    }

    #[test]
    fn geometry_property_names_from_2_0_are_2_0_content() {
        let building = building_class_2_0();
        for property in [
            "lod0RoofEdge",
            "lod0FootPrint",
            "lod4Solid",
            "lod4MultiSurface",
        ] {
            assert!(
                names().geometry_property_only_in_2_0(&building, property),
                "{property}"
            );
        }
        for property in ["lod1Solid", "lod2Solid", "lod2MultiSurface"] {
            assert!(
                !names().geometry_property_only_in_2_0(&building, property),
                "{property}"
            );
        }
    }
}
