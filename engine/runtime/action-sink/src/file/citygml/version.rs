//! The namespaces, schema locations and names that differ between the CityGML
//! versions the writer can produce, one [`Profile`] per version.

use reearth_flow_citygml::schema::CityGmlVersion;

/// What the writer needs to know about one CityGML version.
#[derive(Debug)]
pub(super) struct Profile {
    pub version: CityGmlVersion,
    /// `xmlns:` declarations on `core:CityModel`, in order.
    pub namespaces: &'static [(&'static str, &'static str)],
    pub schema_location: &'static str,
    pub core: &'static str,
    pub gml: &'static str,
    pub generics: &'static str,
    pub relief: &'static str,
    pub group: &'static str,
    pub xal: &'static str,
    /// Local name of the city-object head in `core`.
    pub city_object_head: &'static str,
    /// Local name of the generic fallback class in `generics`.
    pub generic_class: &'static str,
    /// Local name of the implicit-geometry property type in `core`.
    pub implicit_property_type: &'static str,
    pub max_lod: u8,
    /// The element a solid's `gml:exterior` or `gml:interior` holds its faces in.
    pub shell: &'static str,
    /// The element a `gml:TriangulatedSurface` holds its triangles in.
    pub triangle_patches: &'static str,
    /// The `core:CityModel` property each appearance is written in.
    pub appearance_member: &'static str,
    /// The `app:Appearance` property each material or texture is written in.
    pub surface_data_member: &'static str,
}

pub(super) fn profile(version: CityGmlVersion) -> &'static Profile {
    match version {
        CityGmlVersion::V2 => &V2,
        CityGmlVersion::V3 => &V3,
    }
}

static V2: Profile = Profile {
    version: CityGmlVersion::V2,
    namespaces: &[
        ("xmlns:core", "http://www.opengis.net/citygml/2.0"),
        ("xmlns:gml", "http://www.opengis.net/gml"),
        ("xmlns:bldg", "http://www.opengis.net/citygml/building/2.0"),
        (
            "xmlns:tran",
            "http://www.opengis.net/citygml/transportation/2.0",
        ),
        ("xmlns:brid", "http://www.opengis.net/citygml/bridge/2.0"),
        ("xmlns:tun", "http://www.opengis.net/citygml/tunnel/2.0"),
        ("xmlns:wtr", "http://www.opengis.net/citygml/waterbody/2.0"),
        ("xmlns:luse", "http://www.opengis.net/citygml/landuse/2.0"),
        ("xmlns:veg", "http://www.opengis.net/citygml/vegetation/2.0"),
        (
            "xmlns:frn",
            "http://www.opengis.net/citygml/cityfurniture/2.0",
        ),
        ("xmlns:dem", "http://www.opengis.net/citygml/relief/2.0"),
        ("xmlns:gen", "http://www.opengis.net/citygml/generics/2.0"),
        ("xmlns:app", "http://www.opengis.net/citygml/appearance/2.0"),
        ("xmlns:xlink", "http://www.w3.org/1999/xlink"),
        ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
    ],
    // Paired namespace and schema URLs, in the `http://` spelling PLATEAU's own
    // documents use. Lets the `XML Validator` action resolve our output.
    schema_location: concat!(
        "http://www.opengis.net/gml http://schemas.opengis.net/gml/3.1.1/base/gml.xsd ",
        "http://www.opengis.net/citygml/2.0 ",
        "http://schemas.opengis.net/citygml/2.0/cityGMLBase.xsd ",
        "http://www.opengis.net/citygml/building/2.0 ",
        "http://schemas.opengis.net/citygml/building/2.0/building.xsd ",
        "http://www.opengis.net/citygml/transportation/2.0 ",
        "http://schemas.opengis.net/citygml/transportation/2.0/transportation.xsd ",
        "http://www.opengis.net/citygml/bridge/2.0 ",
        "http://schemas.opengis.net/citygml/bridge/2.0/bridge.xsd ",
        "http://www.opengis.net/citygml/tunnel/2.0 ",
        "http://schemas.opengis.net/citygml/tunnel/2.0/tunnel.xsd ",
        "http://www.opengis.net/citygml/waterbody/2.0 ",
        "http://schemas.opengis.net/citygml/waterbody/2.0/waterBody.xsd ",
        "http://www.opengis.net/citygml/landuse/2.0 ",
        "http://schemas.opengis.net/citygml/landuse/2.0/landUse.xsd ",
        "http://www.opengis.net/citygml/vegetation/2.0 ",
        "http://schemas.opengis.net/citygml/vegetation/2.0/vegetation.xsd ",
        "http://www.opengis.net/citygml/cityfurniture/2.0 ",
        "http://schemas.opengis.net/citygml/cityfurniture/2.0/cityFurniture.xsd ",
        "http://www.opengis.net/citygml/relief/2.0 ",
        "http://schemas.opengis.net/citygml/relief/2.0/relief.xsd ",
        "http://www.opengis.net/citygml/generics/2.0 ",
        "http://schemas.opengis.net/citygml/generics/2.0/generics.xsd ",
        "http://www.opengis.net/citygml/appearance/2.0 ",
        "http://schemas.opengis.net/citygml/appearance/2.0/appearance.xsd",
    ),
    core: "http://www.opengis.net/citygml/2.0",
    gml: "http://www.opengis.net/gml",
    generics: "http://www.opengis.net/citygml/generics/2.0",
    relief: "http://www.opengis.net/citygml/relief/2.0",
    group: "http://www.opengis.net/citygml/cityobjectgroup/2.0",
    xal: "urn:oasis:names:tc:ciq:xsdschema:xAL:2.0",
    city_object_head: "_CityObject",
    generic_class: "GenericCityObject",
    implicit_property_type: "ImplicitRepresentationPropertyType",
    max_lod: 4,
    shell: "gml:CompositeSurface",
    triangle_patches: "gml:trianglePatches",
    appearance_member: "app:appearanceMember",
    surface_data_member: "app:surfaceDataMember",
};

static V3: Profile = Profile {
    version: CityGmlVersion::V3,
    namespaces: &[
        ("xmlns:core", "http://www.opengis.net/citygml/3.0"),
        ("xmlns:gml", "http://www.opengis.net/gml/3.2"),
        ("xmlns:bldg", "http://www.opengis.net/citygml/building/3.0"),
        (
            "xmlns:tran",
            "http://www.opengis.net/citygml/transportation/3.0",
        ),
        ("xmlns:brid", "http://www.opengis.net/citygml/bridge/3.0"),
        ("xmlns:tun", "http://www.opengis.net/citygml/tunnel/3.0"),
        ("xmlns:wtr", "http://www.opengis.net/citygml/waterbody/3.0"),
        ("xmlns:luse", "http://www.opengis.net/citygml/landuse/3.0"),
        ("xmlns:veg", "http://www.opengis.net/citygml/vegetation/3.0"),
        (
            "xmlns:frn",
            "http://www.opengis.net/citygml/cityfurniture/3.0",
        ),
        ("xmlns:dem", "http://www.opengis.net/citygml/relief/3.0"),
        ("xmlns:gen", "http://www.opengis.net/citygml/generics/3.0"),
        ("xmlns:app", "http://www.opengis.net/citygml/appearance/3.0"),
        (
            "xmlns:con",
            "http://www.opengis.net/citygml/construction/3.0",
        ),
        (
            "xmlns:grp",
            "http://www.opengis.net/citygml/cityobjectgroup/3.0",
        ),
        ("xmlns:dyn", "http://www.opengis.net/citygml/dynamizer/3.0"),
        (
            "xmlns:vers",
            "http://www.opengis.net/citygml/versioning/3.0",
        ),
        ("xmlns:pcl", "http://www.opengis.net/citygml/pointcloud/3.0"),
        ("xmlns:xlink", "http://www.w3.org/1999/xlink"),
        ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
    ],
    // Dynamizer, versioning and point clouds are bound but not located, as
    // nothing the writer emits uses them.
    schema_location: concat!(
        "http://www.opengis.net/gml/3.2 http://schemas.opengis.net/gml/3.2.1/gml.xsd ",
        "http://www.opengis.net/citygml/3.0 ",
        "http://schemas.opengis.net/citygml/3.0/core.xsd ",
        "http://www.opengis.net/citygml/building/3.0 ",
        "http://schemas.opengis.net/citygml/building/3.0/building.xsd ",
        "http://www.opengis.net/citygml/transportation/3.0 ",
        "http://schemas.opengis.net/citygml/transportation/3.0/transportation.xsd ",
        "http://www.opengis.net/citygml/bridge/3.0 ",
        "http://schemas.opengis.net/citygml/bridge/3.0/bridge.xsd ",
        "http://www.opengis.net/citygml/tunnel/3.0 ",
        "http://schemas.opengis.net/citygml/tunnel/3.0/tunnel.xsd ",
        "http://www.opengis.net/citygml/waterbody/3.0 ",
        "http://schemas.opengis.net/citygml/waterbody/3.0/waterBody.xsd ",
        "http://www.opengis.net/citygml/landuse/3.0 ",
        "http://schemas.opengis.net/citygml/landuse/3.0/landUse.xsd ",
        "http://www.opengis.net/citygml/vegetation/3.0 ",
        "http://schemas.opengis.net/citygml/vegetation/3.0/vegetation.xsd ",
        "http://www.opengis.net/citygml/cityfurniture/3.0 ",
        "http://schemas.opengis.net/citygml/cityfurniture/3.0/cityFurniture.xsd ",
        "http://www.opengis.net/citygml/relief/3.0 ",
        "http://schemas.opengis.net/citygml/relief/3.0/relief.xsd ",
        "http://www.opengis.net/citygml/generics/3.0 ",
        "http://schemas.opengis.net/citygml/generics/3.0/generics.xsd ",
        "http://www.opengis.net/citygml/appearance/3.0 ",
        "http://schemas.opengis.net/citygml/appearance/3.0/appearance.xsd ",
        "http://www.opengis.net/citygml/construction/3.0 ",
        "http://schemas.opengis.net/citygml/construction/3.0/construction.xsd ",
        "http://www.opengis.net/citygml/cityobjectgroup/3.0 ",
        "http://schemas.opengis.net/citygml/cityobjectgroup/3.0/cityObjectGroup.xsd",
    ),
    core: "http://www.opengis.net/citygml/3.0",
    gml: "http://www.opengis.net/gml/3.2",
    generics: "http://www.opengis.net/citygml/generics/3.0",
    relief: "http://www.opengis.net/citygml/relief/3.0",
    group: "http://www.opengis.net/citygml/cityobjectgroup/3.0",
    xal: "urn:oasis:names:tc:ciq:xal:3",
    city_object_head: "AbstractCityObject",
    generic_class: "GenericOccupiedSpace",
    implicit_property_type: "ImplicitGeometryPropertyType",
    max_lod: 3,
    shell: "gml:Shell",
    triangle_patches: "gml:patches",
    appearance_member: "core:appearanceMember",
    surface_data_member: "app:surfaceData",
};

#[cfg(test)]
mod tests {
    use super::*;

    fn bound(profile: &Profile, prefix: &str) -> Option<&'static str> {
        profile
            .namespaces
            .iter()
            .find(|(attribute, _)| attribute.strip_prefix("xmlns:") == Some(prefix))
            .map(|(_, uri)| *uri)
    }

    /// Every location is paired with a namespace the root binds, and each
    /// pair is `namespace location`.
    #[test]
    fn every_schema_location_names_a_bound_namespace() {
        for version in [CityGmlVersion::V2, CityGmlVersion::V3] {
            let profile = profile(version);
            assert_eq!(profile.version, version);
            let tokens: Vec<&str> = profile.schema_location.split(' ').collect();
            assert_eq!(tokens.len() % 2, 0, "{version:?}");
            for pair in tokens.chunks(2) {
                assert!(
                    profile.namespaces.iter().any(|(_, uri)| *uri == pair[0]),
                    "{version:?} locates unbound {}",
                    pair[0]
                );
                assert!(pair[1].ends_with(".xsd"), "{}", pair[1]);
            }
        }
    }

    #[test]
    fn the_named_namespaces_are_the_ones_the_root_binds() {
        for version in [CityGmlVersion::V2, CityGmlVersion::V3] {
            let profile = profile(version);
            assert_eq!(bound(profile, "core"), Some(profile.core));
            assert_eq!(bound(profile, "gml"), Some(profile.gml));
            assert_eq!(bound(profile, "gen"), Some(profile.generics));
            assert_eq!(bound(profile, "dem"), Some(profile.relief));
        }
        assert_eq!(bound(profile(CityGmlVersion::V2), "grp"), None);
        assert_eq!(
            bound(profile(CityGmlVersion::V3), "grp"),
            Some(profile(CityGmlVersion::V3).group)
        );
    }

    #[test]
    fn the_3_0_root_leaves_out_the_modules_nothing_writes() {
        let location = profile(CityGmlVersion::V3).schema_location;
        for module in ["dynamizer", "versioning", "pointcloud"] {
            assert!(!location.contains(module), "{module}");
        }
        assert_eq!(profile(CityGmlVersion::V3).max_lod, 3);
        assert_eq!(profile(CityGmlVersion::V2).max_lod, 4);
    }
}
