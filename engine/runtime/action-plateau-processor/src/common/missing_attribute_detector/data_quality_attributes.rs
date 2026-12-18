//! C07 (品質属性の漏れ) and C08 (公共測量品質属性の漏れ): whether the data
//! quality attributes tell the source of the geometry of each LOD.

use std::collections::{BTreeSet, HashSet};

use fastxml::transform::{EditableNode, EditableNodeRef};
use once_cell::sync::Lazy;
use regex::Regex;

use crate::common::PlateauProfile;

/// A data quality attribute that describes the source of geometries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum QualityAttribute {
    /// Describes both the exterior (屋外) and the interior (屋内) model
    Common,
    /// i-UR 4.0 only
    Exterior,
    /// i-UR 4.0 only
    Interior,
}

impl QualityAttribute {
    const ALL: [Self; 3] = [Self::Common, Self::Exterior, Self::Interior];

    /// Local name of the element.
    fn name(self) -> &'static str {
        match self {
            Self::Common => "DataQualityAttribute",
            Self::Exterior => "ExteriorDataQualityAttribute",
            Self::Interior => "InteriorDataQualityAttribute",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|attribute| attribute.name() == name)
    }
}

/// The model that a geometry belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Model {
    Exterior,
    Interior,
    Both,
    /// Either one, but the data does not tell which
    Undetermined,
}

impl Model {
    /// The model of the geometries in `node`, a CityGML 3.0 element in a
    /// feature of the model `parent`.
    fn of(node: &EditableNodeRef, parent: Self) -> Self {
        match node.name().as_str() {
            // Spaces inside, their subdivisions and the furniture (設備).
            "Storey" | "BuildingUnit" | "BuildingRoom" | "BridgeRoom" | "HollowSpace"
            | "BuildingFurniture" | "BridgeFurniture" | "TunnelFurniture" => Self::Interior,
            // Constructive elements (部材): even a `bldg:Storey` may hold outer walls.
            "BuildingConstructiveElement"
            | "BridgeConstructiveElement"
            | "TunnelConstructiveElement" => Self::Undetermined,
            // Installations (付属物) tell the model themselves.
            "BuildingInstallation" | "BridgeInstallation" | "TunnelInstallation" => {
                let relation = node
                    .children()
                    .iter()
                    .find(|child| child.name() == "relationToConstruction")
                    .and_then(|child| child.get_content());
                match relation.as_deref().map(str::trim) {
                    Some("inside") => Self::Interior,
                    Some("outside") => Self::Exterior,
                    Some("bothInsideAndOutside") => Self::Both,
                    _ => parent,
                }
            }
            _ => parent,
        }
    }
}

/// Index of a part (e.g. `bldg:BuildingPart`) in the feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PartIndex(usize);

/// A geometry that needs a source description.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Geometry {
    lod: usize,
    model: Model,
    /// The part that has the geometry, or `None` for the feature itself
    part: Option<PartIndex>,
}

/// A `geometrySrcDescLod{N}`: the kind of the source (原典資料) of an LOD.
#[derive(Debug)]
struct SourceDescription {
    attribute: QualityAttribute,
    lod: usize,
    code: String,
    /// The part that has the attribute, or `None` for the feature itself
    part: Option<PartIndex>,
}

impl SourceDescription {
    /// Whether it may describe the geometry, the model aside. A part uses its
    /// own attribute or that of the feature. The feature leaves the attribute to
    /// its parts when they differ in quality, so it may use theirs.
    fn covers(&self, geometry: &Geometry) -> bool {
        self.lod == geometry.lod
            && (self.part.is_none() || geometry.part.is_none() || self.part == geometry.part)
    }
}

/// A C07 or C08 error of a feature.
pub(super) struct DataQualityError {
    pub(super) lod: usize,
    /// Path of what the LOD lacks
    pub(super) missing: String,
}

/// The geometries and the data quality attributes of a feature.
#[derive(Debug, Default)]
pub(super) struct DataQualityAttributes {
    feature_type: String,
    attributes: HashSet<QualityAttribute>,
    source_descriptions: Vec<SourceDescription>,
    /// Local names of the elements of `PublicSurveyDataQualityAttribute`
    public_survey_names: HashSet<String>,
    /// LODs of the geometries that the feature has directly
    own_lods: BTreeSet<usize>,
    /// The geometries that C07 checks: in CityGML 3.0, those nested in the
    /// feature as well, since it may leave its geometry to what it consists of
    geometries: BTreeSet<Geometry>,
    part_count: usize,
}

impl DataQualityAttributes {
    pub(super) fn collect(root: &EditableNode, package: &str, profile: &PlateauProfile) -> Self {
        let own_lods = own_lods(root, package);
        let mut collected = Self {
            feature_type: root.qname(),
            geometries: own_lods
                .iter()
                .map(|&lod| Geometry {
                    lod,
                    model: Model::Exterior,
                    part: None,
                })
                .collect(),
            own_lods,
            ..Default::default()
        };
        for child in root.children() {
            collected.add(&child, Model::Exterior, None, profile);
        }
        collected
    }

    /// Adds `node`, which `parent` and `part` hold, and its descendants.
    fn add(
        &mut self,
        node: &EditableNodeRef,
        parent: Model,
        part: Option<PartIndex>,
        profile: &PlateauProfile,
    ) {
        let name = node.name();
        let model = Model::of(node, parent);
        let part = match name.as_str() {
            "BuildingPart" | "BridgePart" | "TunnelPart" => {
                self.part_count += 1;
                Some(PartIndex(self.part_count - 1))
            }
            _ => part,
        };

        if let Some(attribute) = QualityAttribute::from_name(&name) {
            self.attributes.insert(attribute);
            self.source_descriptions
                .extend(node.children().iter().filter_map(|child| {
                    Some(SourceDescription {
                        attribute,
                        lod: child
                            .name()
                            .strip_prefix("geometrySrcDescLod")?
                            .parse()
                            .ok()?,
                        code: child.get_content().unwrap_or_default(),
                        part,
                    })
                }));
        } else if name == "PublicSurveyDataQualityAttribute" {
            self.public_survey_names
                .extend(node.children().iter().map(|child| child.name()));
        } else if profile.is_citygml3()
            && let Some(lod) = geometry_lod(&name)
        {
            self.geometries.insert(Geometry { lod, model, part });
        }

        for child in node.children() {
            self.add(&child, model, part, profile);
        }
    }

    /// C07 (missing data quality attribute): an LOD with a geometry needs a
    /// `geometrySrcDescLod{N}` in the attribute of the model of the geometry.
    /// One error for each pair of a feature and an LOD.
    pub(super) fn check_c07(&self, profile: &PlateauProfile) -> Vec<DataQualityError> {
        let is_checked = if profile.is_citygml3() {
            profile.requires_dataquality_attribute(&self.feature_type)
        } else {
            self.attributes.contains(&QualityAttribute::Common)
        };
        if !is_checked {
            return Vec::new();
        }

        // Pairs of an LOD and an attribute, in the order of the output.
        let missing: BTreeSet<(usize, QualityAttribute)> = self
            .geometries
            .iter()
            .flat_map(|geometry| {
                self.missing_attributes(geometry)
                    .into_iter()
                    .map(|attribute| (geometry.lod, attribute))
            })
            .collect();
        let lods: BTreeSet<usize> = missing.iter().map(|(lod, _)| *lod).collect();
        let prefix = profile.dataquality_prefix();
        lods.into_iter()
            .map(|lod| DataQualityError {
                lod,
                missing: missing
                    .iter()
                    .filter(|(missing_lod, _)| *missing_lod == lod)
                    .map(|(_, attribute)| {
                        format!(
                            "{prefix}:{}/{prefix}:geometrySrcDescLod{lod}",
                            attribute.name()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            })
            .collect()
    }

    /// The attributes that should describe the geometry but do not.
    fn missing_attributes(&self, geometry: &Geometry) -> Vec<QualityAttribute> {
        let is_described_by = |attribute| {
            self.source_descriptions.iter().any(|description| {
                description.attribute == attribute && description.covers(geometry)
            })
        };
        if is_described_by(QualityAttribute::Common) {
            return Vec::new();
        }
        let exterior =
            (!is_described_by(QualityAttribute::Exterior)).then_some(QualityAttribute::Exterior);
        let interior =
            (!is_described_by(QualityAttribute::Interior)).then_some(QualityAttribute::Interior);
        let missing: Vec<QualityAttribute> = match geometry.model {
            Model::Exterior => exterior.into_iter().collect(),
            Model::Interior => interior.into_iter().collect(),
            Model::Both => exterior.into_iter().chain(interior).collect(),
            // Either attribute is enough.
            Model::Undetermined => exterior
                .zip(interior)
                .map(|(exterior, interior)| vec![exterior, interior])
                .unwrap_or_default(),
        };
        if missing.is_empty() || self.uses_attribute_of_each_model() {
            missing
        } else {
            vec![QualityAttribute::Common]
        }
    }

    /// Whether the feature has an attribute for each model, not a common one.
    fn uses_attribute_of_each_model(&self) -> bool {
        !self.attributes.is_empty() && !self.attributes.contains(&QualityAttribute::Common)
    }

    /// C08 (missing public survey data quality attribute): an LOD made from
    /// public survey results needs the scale and the kind of the results.
    pub(super) fn check_c08(&self, profile: &PlateauProfile) -> Vec<DataQualityError> {
        /// Code of `geometrySrcDescLod{N}` for public survey results (公共測量成果)
        const PUBLIC_SURVEY: &str = "000";

        let prefix = profile.dataquality_prefix();
        let mut errors = Vec::new();
        for &lod in &self.own_lods {
            let descriptions: Vec<&SourceDescription> = self
                .source_descriptions
                .iter()
                .filter(|description| description.lod == lod)
                .collect();
            let [description] = descriptions[..] else {
                continue;
            };
            if description.code.trim() != PUBLIC_SURVEY {
                continue;
            }
            for name in [
                format!("srcScaleLod{lod}"),
                format!("publicSurveySrcDescLod{lod}"),
            ] {
                if !self.public_survey_names.contains(&name) {
                    errors.push(DataQualityError {
                        lod,
                        missing: format!(
                            "{prefix}:PublicSurveyDataQualityAttribute/{prefix}:{name}"
                        ),
                    });
                }
            }
        }
        errors
    }
}

/// LODs of the geometries that the feature has directly. `dem:ReliefFeature`
/// has none and tells its LOD in `dem:lod`.
fn own_lods(root: &EditableNode, package: &str) -> BTreeSet<usize> {
    static LOD_PATTERN: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"lod([0-4])").expect("Failed to compile LOD pattern"));

    let children = root.children();
    if package == "dem" {
        children
            .iter()
            .filter(|child| child.qname() == "dem:lod")
            .filter_map(|child| child.get_content()?.trim().parse().ok())
            .filter(|lod| *lod <= 4)
            .collect()
    } else {
        children
            .iter()
            .filter_map(|child| LOD_PATTERN.captures(&child.name())?[1].parse().ok())
            .collect()
    }
}

/// LOD of a CityGML 3.0 geometry property (e.g. `lod2Solid`), or `None` for
/// another element.
fn geometry_lod(local_name: &str) -> Option<usize> {
    static GEOMETRY_PATTERN: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"^lod([0-3])(Point|MultiCurve|MultiSurface|Solid|ImplicitRepresentation)$")
            .expect("Failed to compile geometry pattern")
    });
    GEOMETRY_PATTERN.captures(local_name)?[1].parse().ok()
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use reearth_flow_runtime::errors::BoxedError;

    use super::super::FeatureFragment;
    use super::super::tests::{TEST_PROFILE, TEST_PROFILE_CITYGML3};
    use super::*;

    /// The `missing` of the C07 and C08 errors.
    struct MissingPaths {
        c07: Vec<String>,
        c08: Vec<String>,
    }

    fn data_quality_errors(
        xml: &str,
        profile: &PlateauProfile,
    ) -> Result<MissingPaths, BoxedError> {
        let attributes = FeatureFragment::read(xml, "bldg", profile)?.data_quality_attributes;
        let missing = |errors: Vec<DataQualityError>| -> Vec<String> {
            errors.into_iter().map(|error| error.missing).collect()
        };
        Ok(MissingPaths {
            c07: missing(attributes.check_c07(profile)),
            c08: missing(attributes.check_c08(profile)),
        })
    }

    /// The C07 and C08 errors of a CityGML 3.0 feature.
    fn citygml3_data_quality_errors(root: &str, content: &str) -> Result<MissingPaths, BoxedError> {
        let xml = format!(
            r#"<{root} gml:id="id1" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:brid="http://www.opengis.net/citygml/bridge/3.0" xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:tran="http://www.opengis.net/citygml/transportation/3.0" xmlns:tun="http://www.opengis.net/citygml/tunnel/3.0" xmlns:urc="https://www.geospatial.jp/iur/urc/4.0" xmlns:wtr="http://www.opengis.net/citygml/waterbody/3.0">{content}</{root}>"#
        );
        data_quality_errors(&xml, &TEST_PROFILE_CITYGML3)
    }

    /// A data quality attribute with a `geometrySrcDescLod{N}` for each LOD.
    fn quality(name: &str, lods: &[usize]) -> String {
        let descs: String = lods
            .iter()
            .map(|n| format!("<urc:geometrySrcDescLod{n}>999</urc:geometrySrcDescLod{n}>"))
            .collect();
        format!(
            "<core:adeOfAbstractCityObject><urc:{name}>{descs}</urc:{name}></core:adeOfAbstractCityObject>"
        )
    }

    const LOD1_ROOM: &str = r#"<bldg:buildingRoom><bldg:BuildingRoom gml:id="room1"><core:lod1Solid/></bldg:BuildingRoom></bldg:buildingRoom>"#;

    #[test]
    // The geometry of the building itself needs the exterior attribute.
    fn test_c07_citygml3_exterior_geometry() -> Result<(), BoxedError> {
        let geometries = "<core:lod1Solid/><core:lod2Solid/>";
        let exterior = |lods: &[usize]| quality("ExteriorDataQualityAttribute", lods);
        let interior = quality("InteriorDataQualityAttribute", &[1, 2]);
        let missing = |lod| format!("urc:ExteriorDataQualityAttribute/urc:geometrySrcDescLod{lod}");
        let part = format!(
            r#"<bldg:buildingPart><bldg:BuildingPart gml:id="part1">{}</bldg:BuildingPart></bldg:buildingPart>"#,
            exterior(&[1, 2])
        );
        for (attributes, expected) in [
            (exterior(&[1, 2]), vec![]),
            (exterior(&[1]), vec![missing(2)]),
            (format!("{}{interior}", exterior(&[1])), vec![missing(2)]),
            (interior.clone(), vec![missing(1), missing(2)]),
            (quality("DataQualityAttribute", &[1, 2]), vec![]),
            // The attribute of a part describes the building as well.
            (part, vec![]),
        ] {
            let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                "bldg:Building",
                &format!("{attributes}{geometries}"),
            )?;
            assert_eq!(c07, expected, "{attributes}");
        }
        Ok(())
    }

    #[test]
    // The geometry of a room needs the interior attribute.
    fn test_c07_citygml3_interior_geometry() -> Result<(), BoxedError> {
        let exterior = quality("ExteriorDataQualityAttribute", &[1, 2]);
        let interior = |lods: &[usize]| quality("InteriorDataQualityAttribute", lods);
        let missing = "urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod1".to_string();
        for (attributes, expected) in [
            (format!("{exterior}{}", interior(&[1])), vec![]),
            (
                format!("{exterior}{}", interior(&[2])),
                vec![missing.clone()],
            ),
            (exterior.clone(), vec![missing]),
            (quality("DataQualityAttribute", &[1, 2]), vec![]),
        ] {
            let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                "bldg:Building",
                &format!("{attributes}<core:lod2Solid/>{LOD1_ROOM}"),
            )?;
            assert_eq!(c07, expected, "{attributes}");
        }
        Ok(())
    }

    #[test]
    // One error for an LOD that both attributes lack.
    fn test_c07_citygml3_both_sides() -> Result<(), BoxedError> {
        let MissingPaths { c07, .. } = citygml3_data_quality_errors(
            "bldg:Building",
            &format!(
                "{}{}<core:lod1Solid/>{LOD1_ROOM}",
                quality("ExteriorDataQualityAttribute", &[2]),
                quality("InteriorDataQualityAttribute", &[2]),
            ),
        )?;
        assert_eq!(
            c07,
            vec![
                "urc:ExteriorDataQualityAttribute/urc:geometrySrcDescLod1,urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod1"
            ]
        );
        Ok(())
    }

    #[test]
    // Each side needs only the LODs of its own geometry.
    fn test_c07_citygml3_different_lods() -> Result<(), BoxedError> {
        let geometries = format!("<core:lod2Solid/>{LOD1_ROOM}");
        let MissingPaths { c07, .. } = citygml3_data_quality_errors(
            "bldg:Building",
            &format!(
                "{}{}{geometries}",
                quality("ExteriorDataQualityAttribute", &[2]),
                quality("InteriorDataQualityAttribute", &[1]),
            ),
        )?;
        assert!(c07.is_empty(), "{c07:?}");

        // The attributes of the two sides swapped.
        let MissingPaths { c07, .. } = citygml3_data_quality_errors(
            "bldg:Building",
            &format!(
                "{}{}{geometries}",
                quality("ExteriorDataQualityAttribute", &[1]),
                quality("InteriorDataQualityAttribute", &[2]),
            ),
        )?;
        assert_eq!(
            c07,
            vec![
                "urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod1",
                "urc:ExteriorDataQualityAttribute/urc:geometrySrcDescLod2",
            ]
        );
        Ok(())
    }

    #[test]
    // Without the attribute of either side, both lack `DataQualityAttribute`.
    fn test_c07_citygml3_both_sides_unsplit() -> Result<(), BoxedError> {
        for attributes in [String::new(), quality("DataQualityAttribute", &[2])] {
            let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                "bldg:Building",
                &format!("{attributes}<core:lod1Solid/>{LOD1_ROOM}"),
            )?;
            assert_eq!(
                c07,
                vec!["urc:DataQualityAttribute/urc:geometrySrcDescLod1"],
                "{attributes}"
            );
        }
        Ok(())
    }

    #[test]
    fn test_c07_citygml3_interior_spaces() -> Result<(), BoxedError> {
        let exterior = quality("ExteriorDataQualityAttribute", &[1]);
        for (root, space) in [
            (
                "brid:Bridge",
                "<brid:bridgeRoom><brid:BridgeRoom><core:lod1Solid/></brid:BridgeRoom></brid:bridgeRoom>",
            ),
            (
                "tun:Tunnel",
                "<tun:hollowSpace><tun:HollowSpace><core:lod1Solid/></tun:HollowSpace></tun:hollowSpace>",
            ),
            // Only the boundary surface of the room has a geometry.
            (
                "bldg:Building",
                "<bldg:buildingRoom><bldg:BuildingRoom><core:boundary><con:FloorSurface><core:lod1MultiSurface/></con:FloorSurface></core:boundary></bldg:BuildingRoom></bldg:buildingRoom>",
            ),
        ] {
            let MissingPaths { c07, .. } =
                citygml3_data_quality_errors(root, &format!("{exterior}{space}"))?;
            assert_eq!(
                c07,
                vec!["urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod1"],
                "{root}"
            );
        }
        Ok(())
    }

    #[test]
    // Furniture outside a room needs the interior attribute.
    fn test_c07_citygml3_furniture_outside_room() -> Result<(), BoxedError> {
        for (root, furniture) in [
            (
                "bldg:Building",
                "<bldg:buildingSubdivision><bldg:Storey><bldg:buildingFurniture><bldg:BuildingFurniture><core:lod2MultiSurface/></bldg:BuildingFurniture></bldg:buildingFurniture></bldg:Storey></bldg:buildingSubdivision>",
            ),
            (
                "brid:Bridge",
                "<brid:bridgeFurniture><brid:BridgeFurniture><core:lod2MultiSurface/></brid:BridgeFurniture></brid:bridgeFurniture>",
            ),
            (
                "tun:Tunnel",
                "<tun:tunnelFurniture><tun:TunnelFurniture><core:lod2MultiSurface/></tun:TunnelFurniture></tun:tunnelFurniture>",
            ),
        ] {
            for (exterior, interior, expected) in [
                (&[1][..], &[2][..], vec![]),
                (
                    &[1, 2][..],
                    &[1][..],
                    vec!["urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod2"],
                ),
            ] {
                let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                    root,
                    &format!(
                        "{}{}<core:lod1Solid/>{furniture}",
                        quality("ExteriorDataQualityAttribute", exterior),
                        quality("InteriorDataQualityAttribute", interior),
                    ),
                )?;
                assert_eq!(c07, expected, "{root}");
            }
        }
        Ok(())
    }

    #[test]
    // `con:relationToConstruction` tells the attribute an installation needs.
    fn test_c07_citygml3_installation() -> Result<(), BoxedError> {
        let exterior = "urc:ExteriorDataQualityAttribute/urc:geometrySrcDescLod2";
        let interior = "urc:InteriorDataQualityAttribute/urc:geometrySrcDescLod2";
        let both = format!("{exterior},{interior}");
        for (root, property, installation) in [
            (
                "bldg:Building",
                "bldg:buildingInstallation",
                "bldg:BuildingInstallation",
            ),
            (
                "brid:Bridge",
                "brid:bridgeInstallation",
                "brid:BridgeInstallation",
            ),
            (
                "tun:Tunnel",
                "tun:tunnelInstallation",
                "tun:TunnelInstallation",
            ),
        ] {
            for (relation, expected) in [
                (Some("inside"), interior),
                (Some("outside"), exterior),
                (Some("bothInsideAndOutside"), both.as_str()),
                (None, exterior),
            ] {
                let relation = relation
                    .map(|value| {
                        format!("<con:relationToConstruction>{value}</con:relationToConstruction>")
                    })
                    .unwrap_or_default();
                let content = format!(
                    "<core:lod1Solid/><{property}><{installation}>{relation}<core:lod2MultiSurface/></{installation}></{property}>"
                );
                let MissingPaths { c07, .. } = citygml3_data_quality_errors(
                    root,
                    &format!(
                        "{}{}{content}",
                        quality("ExteriorDataQualityAttribute", &[1]),
                        quality("InteriorDataQualityAttribute", &[1]),
                    ),
                )?;
                assert_eq!(c07, vec![expected], "{content}");
            }
        }
        Ok(())
    }

    #[test]
    // Without the property, an installation of a room is inside.
    fn test_c07_citygml3_installation_in_room() -> Result<(), BoxedError> {
        let MissingPaths { c07, .. } = citygml3_data_quality_errors(
            "bldg:Building",
            &format!(
                "{}{}<core:lod1Solid/><bldg:buildingRoom><bldg:BuildingRoom><bldg:buildingInstallation><bldg:BuildingInstallation><core:lod2MultiSurface/></bldg:BuildingInstallation></bldg:buildingInstallation></bldg:BuildingRoom></bldg:buildingRoom>",
                quality("ExteriorDataQualityAttribute", &[1]),
                quality("InteriorDataQualityAttribute", &[2]),
            ),
        )?;
        assert!(c07.is_empty(), "{c07:?}");
        Ok(())
    }

    #[test]
    // A part needs its own attribute or that of the building, which has the error.
    fn test_c07_citygml3_building_part() -> Result<(), BoxedError> {
        let geometries = "<core:lod1Solid/><core:lod2Solid/>";
        let described = quality("ExteriorDataQualityAttribute", &[1, 2]);
        let part = |attributes: &str| {
            format!(
                "<bldg:buildingPart><bldg:BuildingPart>{attributes}{geometries}</bldg:BuildingPart></bldg:buildingPart>"
            )
        };
        let missing = |lod| format!("urc:ExteriorDataQualityAttribute/urc:geometrySrcDescLod{lod}");
        for (root, content, expected) in [
            (
                "bldg:BuildingPart",
                format!(
                    "{}{geometries}",
                    quality("ExteriorDataQualityAttribute", &[1])
                ),
                vec![],
            ),
            (
                "bldg:Building",
                format!("{}{}", part(&described), part("")),
                vec![missing(1), missing(2)],
            ),
        ] {
            let MissingPaths { c07, .. } = citygml3_data_quality_errors(root, &content)?;
            assert_eq!(c07, expected, "{content}");
        }
        Ok(())
    }

    #[test]
    // Either attribute is enough for a constructive element.
    fn test_c07_citygml3_constructive_element() -> Result<(), BoxedError> {
        let MissingPaths { c07, .. } = citygml3_data_quality_errors(
            "bldg:Building",
            &format!(
                "{}{}<core:lod1Solid/><bldg:buildingSubdivision><bldg:Storey><bldg:buildingConstructiveElement><bldg:BuildingConstructiveElement><core:lod3MultiSurface/></bldg:BuildingConstructiveElement></bldg:buildingConstructiveElement></bldg:Storey></bldg:buildingSubdivision>",
                quality("ExteriorDataQualityAttribute", &[1]),
                quality("InteriorDataQualityAttribute", &[3]),
            ),
        )?;
        assert!(c07.is_empty(), "{c07:?}");
        Ok(())
    }

    #[test]
    // Only a part of the feature has a geometry.
    fn test_c07_citygml3_nested_geometry() -> Result<(), BoxedError> {
        for (root, part) in [
            (
                "tran:Road",
                "<tran:trafficSpace><tran:TrafficSpace><core:boundary><tran:TrafficArea><core:lod1MultiSurface/></tran:TrafficArea></core:boundary></tran:TrafficSpace></tran:trafficSpace>",
            ),
            (
                "wtr:WaterBody",
                "<core:boundary><wtr:WaterSurface><core:lod1MultiSurface/></wtr:WaterSurface></core:boundary>",
            ),
        ] {
            for (attributes, expected) in [
                (
                    String::new(),
                    vec!["urc:DataQualityAttribute/urc:geometrySrcDescLod1"],
                ),
                (quality("DataQualityAttribute", &[1]), vec![]),
            ] {
                let MissingPaths { c07, .. } =
                    citygml3_data_quality_errors(root, &format!("{attributes}{part}"))?;
                assert_eq!(c07, expected, "{root} {attributes}");
            }
        }
        Ok(())
    }

    #[test]
    fn test_c08_citygml3_exterior() -> Result<(), BoxedError> {
        let MissingPaths { c07, c08 } = citygml3_data_quality_errors(
            "bldg:Building",
            "<core:adeOfAbstractCityObject><urc:ExteriorDataQualityAttribute><urc:geometrySrcDescLod1>000</urc:geometrySrcDescLod1></urc:ExteriorDataQualityAttribute></core:adeOfAbstractCityObject><core:lod1Solid/>",
        )?;
        assert!(c07.is_empty());
        assert_eq!(
            c08,
            vec![
                "urc:PublicSurveyDataQualityAttribute/urc:srcScaleLod1",
                "urc:PublicSurveyDataQualityAttribute/urc:publicSurveySrcDescLod1",
            ]
        );
        Ok(())
    }

    #[test]
    fn test_c07_citygml3_without_data_quality_attribute() -> Result<(), BoxedError> {
        let MissingPaths { c07, c08 } = citygml3_data_quality_errors(
            "bldg:Building",
            "<core:lod0MultiSurface/><core:lod1Solid/>",
        )?;
        assert_eq!(
            c07,
            vec![
                "urc:DataQualityAttribute/urc:geometrySrcDescLod0",
                "urc:DataQualityAttribute/urc:geometrySrcDescLod1",
            ]
        );
        assert!(c08.is_empty());
        // No geometry, nothing to describe the source of.
        let MissingPaths { c07, .. } =
            citygml3_data_quality_errors("bldg:Building", "<bldg:class>1</bldg:class>")?;
        assert!(c07.is_empty());
        // A surface is not a top level feature.
        let MissingPaths { c07, .. } =
            citygml3_data_quality_errors("con:RoofSurface", "<core:lod2MultiSurface/>")?;
        assert!(c07.is_empty());
        Ok(())
    }

    #[test]
    fn test_c07_citygml2_without_data_quality_attribute() -> Result<(), BoxedError> {
        let xml = r#"<bldg:Building gml:id="id1" xmlns:bldg="http://www.opengis.net/citygml/building/2.0" xmlns:gml="http://www.opengis.net/gml"><bldg:lod1Solid/></bldg:Building>"#;
        let MissingPaths { c07, .. } = data_quality_errors(xml, &TEST_PROFILE)?;
        assert!(c07.is_empty(), "{c07:?}");
        Ok(())
    }

    #[test]
    // CityGML 2.0 checks the geometry of the feature itself only.
    fn test_c07_citygml2_nested_geometry() -> Result<(), BoxedError> {
        let xml = r#"<bldg:Building gml:id="id1" xmlns:bldg="http://www.opengis.net/citygml/building/2.0" xmlns:gml="http://www.opengis.net/gml" xmlns:uro="https://www.geospatial.jp/iur/uro/3.1"><bldg:lod1Solid/><bldg:boundedBy><bldg:RoofSurface><bldg:lod2MultiSurface/></bldg:RoofSurface></bldg:boundedBy><uro:bldgDataQualityAttribute><uro:DataQualityAttribute><uro:geometrySrcDescLod1>999</uro:geometrySrcDescLod1></uro:DataQualityAttribute></uro:bldgDataQualityAttribute></bldg:Building>"#;
        let MissingPaths { c07, .. } = data_quality_errors(xml, &TEST_PROFILE)?;
        assert!(c07.is_empty(), "{c07:?}");
        Ok(())
    }
}
