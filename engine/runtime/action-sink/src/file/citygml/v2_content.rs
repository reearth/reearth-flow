//! Telling CityGML 2.0 content apart, so a 3.0 write can leave it out.
//!
//! The writer does not convert between versions. A name counts as 2.0 content
//! when the bundled 2.0 schemas know it and the 3.0 schemas have no place for it.

use reearth_flow_citygml::schema::{CityGmlVersion, QName, SchemaSet};

use super::classes::{self, CityClass, Prefixes};
use super::model::ObjectNode;
use super::{SinkError, core_schema};

/// One CityGML version's core schemas, without ADEs, and its prefixes.
struct Version {
    schema: &'static SchemaSet,
    prefixes: Prefixes,
}

impl Version {
    fn new(version: CityGmlVersion) -> Result<Self, SinkError> {
        Ok(Self {
            schema: core_schema(version)?,
            prefixes: Prefixes::for_version(version),
        })
    }

    fn class(&self, value: &str) -> Option<CityClass> {
        classes::resolve(value, &self.prefixes, self.schema)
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
}

/// The CityGML 2.0 and 3.0 core schemas side by side.
pub(crate) struct V2Names {
    v2: Version,
    v3: Version,
}

impl V2Names {
    pub(crate) fn new() -> Result<Self, SinkError> {
        Ok(Self {
            v2: Version::new(CityGmlVersion::V2)?,
            v3: Version::new(CityGmlVersion::V3)?,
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
                name.split_once(':').is_some_and(|(prefix, local)| {
                    self.v2.accepts_name(&v2_class, prefix, local)
                        && !self.v3.accepts_name(&v3_class, prefix, local)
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
