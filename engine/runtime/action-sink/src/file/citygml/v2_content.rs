//! Telling CityGML 2.0 content apart, so a 3.0 write can leave it out. A
//! name counts when the bundled 2.0 schemas know it and the 3.0 schemas have no
//! place for it; the writer does not convert between versions.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use reearth_flow_citygml::schema::{CityGmlVersion, ClassModel, QName, SchemaSet};

use super::classes::{self, CityClass, Prefixes};
use super::hierarchy::ContainmentProperties;
use super::model::ObjectNode;
use super::placement::is_city_object;
use super::properties::XmlProperty;
use super::{SinkError, core_schema};

/// One CityGML version's core schemas, without ADEs, and its prefixes.
struct Version {
    schema: &'static SchemaSet,
    prefixes: Prefixes,
    /// Each class value resolved so far.
    classes: RefCell<HashMap<String, Option<CityClass>>>,
    /// Every global element of `schema`.
    globals: HashSet<&'static QName>,
}

impl Version {
    fn new(version: CityGmlVersion) -> Result<Self, SinkError> {
        let schema = core_schema(version)?;
        Ok(Self {
            schema,
            prefixes: Prefixes::for_version(version),
            classes: RefCell::new(HashMap::new()),
            globals: schema.global_elements().collect(),
        })
    }

    /// The content model of `class`, or of the generic fallback class when
    /// `class` is `None` or does not resolve.
    fn model(&self, class: Option<&str>) -> Option<&'static ClassModel> {
        let element = match class.and_then(|value| self.class(value)) {
            Some(class) => class.element,
            None => CityClass::generic(self.prefixes.version()).element,
        };
        self.schema.class_for_element(&element)
    }

    /// `key` as a qualified name, when its prefix is bound in this version.
    fn qname(&self, key: &str) -> Option<QName> {
        let (prefix, local) = key.split_once(':')?;
        Some(QName::new(self.prefixes.namespace(prefix)?, local))
    }

    /// The content model of the value of `property` in `model`: the type of a
    /// global element, else the type `model` declares `property` with.
    fn child(
        &self,
        model: Option<&'static ClassModel>,
        property: &QName,
    ) -> Option<&'static ClassModel> {
        if self.globals.contains(property) {
            return self.schema.class_for_element(property);
        }
        let slot = model?
            .slots()
            .iter()
            .find(|slot| slot.declared.as_ref() == Some(property))?;
        self.schema.class_for_type(slot.property_type.as_ref()?)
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
    /// The 2.0 `AbstractCityObjectType` model, which stands in for a city object
    /// only 3.0 has.
    city_object_2_0: &'static ClassModel,
    /// Each `(class, property name)` verdict of [`Self::names_only_in_2_0`].
    name_verdicts: Verdicts,
    /// Each `(class, bare geometry property)` verdict of
    /// [`Self::geometry_property_only_in_2_0`].
    geometry_verdicts: Verdicts,
    /// Whether the 3.0 core schemas declare `core:<name>` anywhere, by bare
    /// geometry property name.
    core_geometry_verdicts: RefCell<HashMap<String, bool>>,
    /// Each nested key's verdict on its own, by key.
    global_verdicts: RefCell<HashMap<String, bool>>,
    /// Each nested key's step through a pair of content models, by the pair's
    /// addresses, then the key.
    steps: RefCell<StepCache>,
    /// Each top-level key's [`Context`], by class value, then the key. A missing
    /// class is stored as `""`, which resolves to the same fallback class.
    contexts: RefCell<HashMap<String, HashMap<String, Context>>>,
    /// Which 2.0 properties nest a city object in which 2.0 classes.
    containment: RefCell<ContainmentProperties>,
}

/// The content models a nested value is read against: the 2.0 one, then the
/// 3.0 one, each `None` where that version has no model for the value.
type Context = (Option<&'static ClassModel>, Option<&'static ClassModel>);

/// What one key means inside a [`Context`].
#[derive(Clone, Copy)]
struct Step {
    /// Whether the key is 2.0 content here.
    only_in_2_0: bool,
    /// The context of the key's value.
    next: Context,
}

/// A key's cached [`Step`], by content-model pair addresses, then key; `None` for a key the walk skips.
type StepCache = HashMap<(usize, usize), HashMap<String, Option<Step>>>;

impl V2Names {
    pub(crate) fn new() -> Result<Self, SinkError> {
        let v2 = Version::new(CityGmlVersion::V2)?;
        let city_object_2_0 = v2
            .schema
            .class_for_type(&QName::new(
                v2.prefixes.profile().core,
                "AbstractCityObjectType",
            ))
            .ok_or_else(|| {
                SinkError::CityGmlWriter(
                    "the CityGML 2.0 schemas have no AbstractCityObjectType".to_string(),
                )
            })?;
        Ok(Self {
            v2,
            v3: Version::new(CityGmlVersion::V3)?,
            city_object_2_0,
            name_verdicts: Verdicts::default(),
            geometry_verdicts: Verdicts::default(),
            core_geometry_verdicts: RefCell::new(HashMap::new()),
            global_verdicts: RefCell::new(HashMap::new()),
            steps: RefCell::new(HashMap::new()),
            contexts: RefCell::new(HashMap::new()),
            containment: RefCell::new(ContainmentProperties::default()),
        })
    }

    /// Whether `key` is a property in which a 2.0 object of `class` nests a
    /// city object, so that a blank `key` is the wrapper a reader leaves for an
    /// extracted object rather than an empty value.
    pub(crate) fn nests_objects_in_2_0(&self, class: Option<&str>, key: &str) -> bool {
        let Some(property) = self.v2.qname(key) else {
            return false;
        };
        let element = match class.and_then(|value| self.v2.class(value)) {
            Some(class) => class.element,
            None => CityClass::generic(CityGmlVersion::V2).element,
        };
        self.containment.borrow_mut().holds_objects(
            self.v2.schema,
            &self.v2.prefixes,
            &element,
            &property,
        )
    }

    /// The names among `class` and `properties` that only CityGML 2.0 has, in
    /// input order. A class only 2.0 has is returned alone; a property counts
    /// when the 2.0 class accepts it and the 3.0 class does not, a city object
    /// only 3.0 has standing in as a 2.0 city object.
    pub(crate) fn names_only_in_2_0<'a>(
        &self,
        class: Option<&str>,
        properties: impl IntoIterator<Item = &'a str>,
    ) -> Vec<String> {
        let Some(value) = class else {
            return Vec::new();
        };
        let v2_class = self.v2.class(value);
        let Some(v3_class) = self.v3.class(value) else {
            return match v2_class {
                Some(_) => vec![value.to_string()],
                None => Vec::new(),
            };
        };
        let v2_model = match v2_class {
            Some(v2_class) => self.v2.schema.class_for_element(&v2_class.element),
            None if is_city_object(self.v3.schema, &self.v3.prefixes, &v3_class.element) => {
                Some(self.city_object_2_0)
            }
            None => return Vec::new(),
        };
        properties
            .into_iter()
            .filter(|name| {
                self.name_verdicts.get(value, name, || {
                    name.split_once(':').is_some_and(|(prefix, local)| {
                        self.v2.prefixes.namespace(prefix).is_some_and(|namespace| {
                            v2_model.is_some_and(|model| {
                                model.slot_index(&QName::new(namespace, local)).is_some()
                            })
                        }) && !self.v3.accepts_name(&v3_class, prefix, local)
                    })
                })
            })
            .map(str::to_string)
            .collect()
    }

    /// Whether the bare geometry property name `property`, such as
    /// `lod0RoofEdge`, has a place on `class` in 2.0 and 3.0 core declares no
    /// `core:<property>` on any class. A 3.0 name with no slot on `class` is
    /// left to geometry placement.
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
                && !self.declared_in_3_0_core(property)
        })
    }

    /// Whether some class in the 3.0 core schemas declares `core:<property>`.
    fn declared_in_3_0_core(&self, property: &str) -> bool {
        if let Some(&verdict) = self.core_geometry_verdicts.borrow().get(property) {
            return verdict;
        }
        let core = self.v3.prefixes.profile().core;
        let verdict = self
            .v3
            .schema
            .declares_property(&QName::new(core, property));
        self.core_geometry_verdicts
            .borrow_mut()
            .insert(property.to_string(), verdict);
        verdict
    }

    /// Whether an element nested in `property`, a property of an object of
    /// `class` as the writer would write it, is a 2.0 global element with no 3.0
    /// global of its name, unless the enclosing 3.0 content model names it. It
    /// also is when the enclosing 2.0 and 3.0 models are both known and only the
    /// 2.0 one names it; GML names and prefixes bound in neither version never count.
    pub(crate) fn property_holds_2_0_content(
        &self,
        class: Option<&str>,
        property: &XmlProperty,
    ) -> bool {
        if property.children.is_empty() {
            return false;
        }
        let key = format!("{}:{}", property.prefix, property.local);
        let key = key.as_str();
        let class = class.unwrap_or_default();
        let cached = self
            .contexts
            .borrow()
            .get(class)
            .and_then(|contexts| contexts.get(key).copied());
        let context = cached.unwrap_or_else(|| {
            let value_model = |version: &Version| {
                let owner = version.model(Some(class));
                version
                    .qname(key)
                    .and_then(|name| version.child(owner, &name))
            };
            let context = (value_model(&self.v2), value_model(&self.v3));
            self.contexts
                .borrow_mut()
                .entry(class.to_string())
                .or_default()
                .insert(key.to_string(), context);
            context
        });
        self.holds_2_0_content_in(context, &property.children)
    }

    /// Whether one of `children`, or an element nested in one, is 2.0 content
    /// read against `context`.
    fn holds_2_0_content_in(&self, context: Context, children: &[XmlProperty]) -> bool {
        children.iter().any(|child| {
            let key = format!("{}:{}", child.prefix, child.local);
            self.step(context, &key).is_some_and(|step| {
                step.only_in_2_0 || self.holds_2_0_content_in(step.next, &child.children)
            })
        })
    }

    /// What `key` means inside `context`; `None` for a key the walk skips: an
    /// XML attribute, an unprefixed key or a GML name.
    fn step(&self, context: Context, key: &str) -> Option<Step> {
        if key.contains('@') {
            return None;
        }
        let (prefix, _) = key.split_once(':')?;
        let address = |model: Option<&'static ClassModel>| {
            model.map_or(0, |model| model as *const _ as usize)
        };
        let (m2, m3) = context;
        let pair = (address(m2), address(m3));
        if let Some(step) = self
            .steps
            .borrow()
            .get(&pair)
            .and_then(|steps| steps.get(key))
        {
            return *step;
        }
        let is_gml = |version: &Version| {
            version.prefixes.namespace(prefix) == Some(version.prefixes.profile().gml)
        };
        if is_gml(&self.v2) || is_gml(&self.v3) {
            self.steps
                .borrow_mut()
                .entry(pair)
                .or_default()
                .insert(key.to_string(), None);
            return None;
        }
        let (q2, q3) = (self.v2.qname(key), self.v3.qname(key));
        let names = |model: &ClassModel, name: &Option<QName>| {
            name.as_ref().is_some_and(|name| {
                model
                    .slots()
                    .iter()
                    .any(|slot| slot.accepts.elements.contains(name))
            })
        };
        let city_object_in_3_0 = q3
            .as_ref()
            .is_some_and(|q3| is_city_object(self.v3.schema, &self.v3.prefixes, q3));
        let named_in_3_0 = m3.is_some_and(|m3| names(m3, &q3));
        let global_only_in_2_0 = self.is_global_only_in_2_0(key, &q2, &q3);
        // A 3.0 city object here is one the reader inlined from a reference,
        // such as a `grp:parent` or `core:generalizesTo` target, so it is 3.0 content.
        let named_only_in_2_0 =
            m3.is_some() && !city_object_in_3_0 && m2.is_some_and(|m2| names(m2, &q2));
        let only_in_2_0 = (global_only_in_2_0 || named_only_in_2_0) && !named_in_3_0;
        let mut next = (
            q2.as_ref().and_then(|q2| self.v2.child(m2, q2)),
            q3.as_ref().and_then(|q3| self.v3.child(m3, q3)),
        );
        // A city object only 3.0 has is read as a 2.0 city object, so 2.0
        // content below it is still found.
        if next.0.is_none() && next.1.is_some() && city_object_in_3_0 {
            next.0 = Some(self.city_object_2_0);
        }
        let step = Step { only_in_2_0, next };
        self.steps
            .borrow_mut()
            .entry(pair)
            .or_default()
            .insert(key.to_string(), Some(step));
        Some(step)
    }

    /// Whether `key`, bound to `q2` in 2.0 and `q3` in 3.0, is a 2.0 global
    /// element with no 3.0 global element of its name.
    fn is_global_only_in_2_0(&self, key: &str, q2: &Option<QName>, q3: &Option<QName>) -> bool {
        if let Some(&verdict) = self.global_verdicts.borrow().get(key) {
            return verdict;
        }
        let verdict = q2.as_ref().is_some_and(|q2| self.v2.globals.contains(q2))
            && !q3.as_ref().is_some_and(|q3| self.v3.globals.contains(q3));
        self.global_verdicts
            .borrow_mut()
            .insert(key.to_string(), verdict);
        verdict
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
    use pretty_assertions::assert_eq;
    use reearth_flow_types::AttributeValue;

    use super::super::properties::from_attributes;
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

    /// Whether `key` holding `value`, converted as the CityGML 3 Writer converts
    /// a feature's attributes, holds 2.0 content on an object of `class`.
    fn holds(names: &V2Names, class: Option<&str>, key: &str, value: &AttributeValue) -> bool {
        let AttributeValue::Map(attributes) =
            AttributeValue::from(serde_json::json!({ key: value }))
        else {
            unreachable!("a JSON object converts to a map");
        };
        let prefixes = Prefixes::for_version(CityGmlVersion::V3);
        from_attributes(&attributes, &HashSet::new(), &prefixes, &|_, _| false)
            .properties
            .iter()
            .any(|property| names.property_holds_2_0_content(class, property))
    }

    const BUILDING: Option<&str> = Some("bldg:Building");

    #[test]
    fn a_2_0_external_reference_or_address_is_2_0_content() {
        let names = names();
        let reference = value(serde_json::json!({
            "core:informationSystem": "http://example.org/",
            "core:externalObject": { "core:name": "abc" }
        }));
        let repeated = AttributeValue::Array(vec![reference.clone()]);
        let address = value(serde_json::json!({
            "core:Address": { "core:xalAddress": { "xAL:AddressDetails": {
                "xAL:Country": { "xAL:CountryName": "日本" }
            } } }
        }));
        for class in [BUILDING, None] {
            assert!(holds(&names, class, "core:externalReference", &reference));
            assert!(holds(&names, class, "core:externalReference", &repeated));
            assert!(holds(&names, class, "bldg:address", &address));
        }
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
        assert!(!holds(
            &names,
            BUILDING,
            "core:externalReference",
            &reference
        ));

        let address = value(serde_json::json!({
            "core:Address": { "core:xalAddress": { "xAL:Address": {
                "xAL:Country": { "xAL:NameElement": "日本" }
            } } }
        }));
        assert!(!holds(&names, BUILDING, "bldg:address", &address));
        assert!(!holds(
            &names,
            BUILDING,
            "bldg:class",
            &value(serde_json::json!("1000"))
        ));
    }

    #[test]
    fn a_3_0_address_with_a_locality_is_not_2_0_content() {
        let names = names();
        let address = value(serde_json::json!({
            "core:Address": { "core:xalAddress": { "xAL:Address": {
                "xAL:FreeTextAddress": { "xAL:AddressLine": "東京都千代田区1-1" },
                "xAL:Country": { "xAL:NameElement": "日本" },
                "xAL:AdministrativeArea": { "xAL:NameElement": "東京都" },
                "xAL:Locality": { "xAL:NameElement": "千代田区" },
                "xAL:Thoroughfare": { "xAL:NameElement": "大通り" },
                "xAL:PostOffice": { "xAL:NameElement": "千代田郵便局" }
            } } }
        }));
        for class in [BUILDING, None] {
            assert!(!holds(&names, class, "bldg:address", &address));
        }
    }

    #[test]
    fn a_2_0_class_nested_under_a_3_0_property_is_2_0_content() {
        let boundary = value(serde_json::json!({
            "bldg:WallSurface": { "gml:name": "w" }
        }));
        assert!(holds(&names(), BUILDING, "core:boundary", &boundary));
    }

    /// A room carrying a 2.0 external reference.
    fn room_2_0() -> serde_json::Value {
        serde_json::json!({
            "bldg:BuildingRoom": {
                "gml:name": "r",
                "core:externalReference": {
                    "core:informationSystem": "http://example.org/",
                    "core:externalObject": { "core:name": "abc" }
                }
            }
        })
    }

    #[test]
    fn a_2_0_local_under_a_3_0_only_object_is_2_0_content() {
        assert!(holds(
            &names(),
            BUILDING,
            "bldg:buildingRoom",
            &value(room_2_0())
        ));
    }

    #[test]
    fn a_2_0_local_in_a_room_of_a_part_is_2_0_content() {
        let part = value(serde_json::json!({
            "bldg:BuildingPart": { "bldg:buildingRoom": room_2_0() }
        }));
        assert!(holds(&names(), BUILDING, "bldg:buildingPart", &part));
    }

    #[test]
    fn a_3_0_room_is_not_2_0_content() {
        let room = value(serde_json::json!({
            "bldg:BuildingRoom": {
                "gml:name": "r",
                "core:externalReference": {
                    "core:ExternalReference": {
                        "core:targetResource": "http://example.org/abc",
                        "core:informationSystem": "http://example.org/"
                    }
                },
                "core:boundary": [
                    { "con:InteriorWallSurface": { "gml:name": "w" } },
                    { "con:FloorSurface": { "gml:name": "f" } }
                ]
            }
        }));
        assert!(!holds(&names(), BUILDING, "bldg:buildingRoom", &room));
    }

    /// The sibling building `core:generalizesTo` points at, as the reader
    /// inlines it.
    fn generalization_target() -> serde_json::Value {
        serde_json::json!({
            "bldg:Building": {
                "gml:name": "g2",
                "core:creationDate": "2020-01-01",
                "bldg:function": "office"
            }
        })
    }

    #[test]
    fn a_referenced_building_in_a_room_is_not_2_0_content() {
        let room = value(serde_json::json!({
            "bldg:BuildingRoom": {
                "gml:name": "r",
                "core:generalizesTo": generalization_target()
            }
        }));
        assert!(!holds(&names(), BUILDING, "bldg:buildingRoom", &room));
    }

    #[test]
    fn a_referenced_building_on_a_building_is_not_2_0_content() {
        assert!(!holds(
            &names(),
            BUILDING,
            "core:generalizesTo",
            &value(generalization_target())
        ));
    }

    #[test]
    fn a_3_0_address_in_a_unit_is_not_2_0_content() {
        let unit = value(serde_json::json!({
            "bldg:BuildingUnit": { "bldg:address": { "core:Address": { "core:xalAddress": {
                "xAL:Address": {
                    "xAL:Locality": { "xAL:NameElement": "千代田区" },
                    "xAL:Thoroughfare": { "xAL:NameElement": "大通り" }
                }
            } } } }
        }));
        assert!(!holds(
            &names(),
            BUILDING,
            "bldg:buildingSubdivision",
            &unit
        ));
    }

    #[test]
    fn a_2_0_generic_attribute_nested_in_a_3_0_set_is_2_0_content() {
        let set = value(serde_json::json!({
            "gen:GenericAttributeSet": {
                "gen:name": "s",
                "gen:value": { "gen:stringAttribute": { "gen:value": "x" } }
            }
        }));
        assert!(holds(&names(), BUILDING, "core:genericAttribute", &set));
    }

    #[test]
    fn a_3_0_generic_attribute_is_not_2_0_content() {
        let names = names();
        for attribute in [
            serde_json::json!({
                "gen:StringAttribute": { "gen:name": "a", "gen:value": "x" }
            }),
            serde_json::json!({
                "gen:MeasureAttribute": {
                    "gen:name": "h",
                    "gen:value": 1.5,
                    "gen:value@uom": "m"
                }
            }),
            serde_json::json!({
                "gen:GenericAttributeSet": {
                    "gen:name": "s",
                    "gen:codeSpace": "http://example.org/codes",
                    "gen:genericAttribute": {
                        "gen:IntAttribute": { "gen:name": "n", "gen:value": 3 }
                    }
                }
            }),
        ] {
            assert!(
                !holds(
                    &names,
                    BUILDING,
                    "core:genericAttribute",
                    &value(attribute.clone())
                ),
                "{attribute}"
            );
        }
    }

    #[test]
    fn a_3_0_height_is_not_2_0_content() {
        let height = value(serde_json::json!({
            "con:Height": {
                "con:highReference": "highestRoofEdge",
                "con:lowReference": "lowestGroundPoint",
                "con:status": "measured",
                "con:value": 10.5,
                "con:value@uom": "m"
            }
        }));
        assert!(!holds(&names(), BUILDING, "con:height", &height));
    }

    #[test]
    fn a_gml_name_is_never_2_0_content() {
        // `gml:version` binds to a GML 3.1.1 global element that GML 3.2 lacks.
        let reference = value(serde_json::json!({
            "core:ExternalReference": {
                "core:targetResource": "http://example.org/abc",
                "gml:version": "1",
                "gml:metaDataProperty": { "gml:version": "1", "foo:bar": "x" }
            }
        }));
        assert!(!holds(
            &names(),
            BUILDING,
            "core:externalReference",
            &reference
        ));
    }

    #[test]
    fn an_unprefixed_key_is_never_2_0_content() {
        let flow_data = value(serde_json::json!({
            "gen:stringAttribute": { "gen:value": "x" }
        }));
        assert!(!holds(&names(), BUILDING, "flowData", &flow_data));
    }

    #[test]
    fn content_the_writer_cannot_bind_is_never_2_0_content() {
        let names = names();
        let flow_data = value(serde_json::json!({
            "gen:stringAttribute": { "gen:value": "x" }
        }));
        assert!(!holds(&names, BUILDING, "foo:data", &flow_data));
        let reference = value(serde_json::json!({
            "core:ExternalReference": {
                "core:targetResource": "http://example.org/abc",
                "foo:data": { "xAL:AddressDetails": { "xAL:Country": "x" } }
            }
        }));
        assert!(!holds(
            &names,
            BUILDING,
            "core:externalReference",
            &reference
        ));
    }

    #[test]
    fn a_value_with_nothing_to_write_is_never_2_0_content() {
        let names = names();
        for absent in [
            serde_json::json!({ "gen:stringAttribute": null }),
            serde_json::json!({ "gen:stringAttribute": { "gen:value": "" } }),
            serde_json::json!({ "gen:stringAttribute": [null, { "gen:value": null }] }),
        ] {
            assert!(
                !holds(
                    &names,
                    BUILDING,
                    "core:genericAttribute",
                    &value(absent.clone())
                ),
                "{absent}"
            );
        }
        let reference = value(serde_json::json!({
            "core:informationSystem": null,
            "core:externalObject": { "core:name": null }
        }));
        assert!(!holds(
            &names,
            BUILDING,
            "core:externalReference",
            &reference
        ));
    }

    #[test]
    fn only_a_2_0_property_that_nests_an_object_is_a_wrapper() {
        let names = names();
        assert!(names.nests_objects_in_2_0(BUILDING, "bldg:boundedBy"));
        assert!(names.nests_objects_in_2_0(BUILDING, "bldg:consistsOfBuildingPart"));
        assert!(!names.nests_objects_in_2_0(BUILDING, "bldg:measuredHeight"));
        assert!(!names.nests_objects_in_2_0(BUILDING, "gen:stringAttribute"));
        assert!(!names.nests_objects_in_2_0(BUILDING, "foo:data"));
    }

    #[test]
    fn an_unclassed_feature_is_checked_inside_values_only() {
        let names = names();
        assert!(
            names
                .names_only_in_2_0(None, ["gen:stringAttribute"])
                .is_empty()
        );
        let reference = value(serde_json::json!({
            "core:informationSystem": "http://example.org/",
            "core:externalObject": { "core:name": "abc" }
        }));
        assert!(holds(&names, None, "core:externalReference", &reference));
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
    fn a_3_0_geometry_name_with_no_slot_on_the_class_is_not_2_0_content() {
        let water_body = classes::resolve(
            "wtr:WaterBody",
            &Prefixes::for_version(CityGmlVersion::V2),
            SchemaSet::core_of(CityGmlVersion::V2).unwrap(),
        )
        .unwrap();
        assert!(!names().geometry_property_only_in_2_0(&water_body, "lod1MultiSurface"));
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
