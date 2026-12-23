//! Pass-1 geometry extraction for the CityGML reader.
//!
//! Parses geometry out of a feature's attribute tree while streaming: each
//! `lod<N>…` / `tin` property is converted into a [`GeomNode`] and replaced, in
//! its own child slot, by a [`RawChild::Geometry`] node, so coordinate text is
//! never carried into the feature's attributes but the geometry stays exactly
//! where it was found. Fully-inline geometry is parsed to [`Euclidean3DGeometry`]
//! here; containers are left as [`Unresolved`] nodes and any `xlink:href` as a
//! [`GeomNode::Ref`], both assembled in pass 2. See `GEOMETRY_MAPPING.md` for the
//! type mapping.

use std::sync::Arc;

use reearth_flow_geometry::Euclidean3DGeometry;
use reearth_flow_geometry::collection::Collection3D;
use reearth_flow_geometry::coordinate::CoordinateFrame;
use reearth_flow_geometry::line_string::LineString3D;
use reearth_flow_geometry::point::Point3D;
use reearth_flow_geometry::point_cloud::PointCloud;
use reearth_flow_geometry::polygon::Polygon3D;
use reearth_flow_geometry::triangular_mesh::TriangularMesh3D;

use super::coordinate_handling::CoordinateHandling;
use super::malformation::{Malformation, MalformationKind};
use super::parser::{Parser, RawChild, RawNode, raw_gml_id};
use super::resolver::{FaceIds, GeomNode, GmlGeometryType, LeafIds, Role, Unresolved};
use super::srsname::parse_point_file_epsg;
use super::utils::{
    CITYGML_NS_30_ID, GML_NS_311_ID, GML_NS_ID, GeomMeta, frame_for, local_name, resolve_uri,
};

impl Parser {
    /// Strip every geometry property from `node`, replacing each in place with a
    /// [`RawChild::Geometry`] holding its parsed content. Geometries carrying a
    /// `gml:id` are registered as `xlink` reference targets.
    pub(super) fn split_geometry(&mut self, node: &Arc<RawNode>) -> Arc<RawNode> {
        self.strip(node)
    }

    /// Recursively rebuild `node`, replacing each geometry property with the
    /// [`GeomNode`] parsed from it, in the same child slot.
    fn strip(&mut self, node: &Arc<RawNode>) -> Arc<RawNode> {
        let real_id = gml_id_ref(node).map(str::to_string);
        let needs_synthetic_id = real_id.is_none()
            && (self.extract_tags.contains(&node.name.0)
                || self.extract_tags.contains(local_name(&node.name.0)));
        let synthetic_id = needs_synthetic_id.then(|| {
            self.synthetic_gml_id_seq += 1;
            format!("_synid{}", self.synthetic_gml_id_seq)
        });
        let mut new_children: Option<Vec<RawChild>> = None;

        for (i, child) in node.children.iter().enumerate() {
            let RawChild::Element(e) = child else {
                if let Some(ref mut nc) = new_children {
                    nc.push(child.clone());
                }
                continue;
            };

            if let Some((kept, cloud)) = self.point_cloud_property(e) {
                let nc = new_children.get_or_insert_with(|| node.children[..i].to_vec());
                nc.push(RawChild::Element(kept));
                if let Some(cloud) = cloud {
                    let meta = GeomMeta {
                        lod: None,
                        property: local_name(&e.name.0).to_string(),
                        gml_type: Some("PointCloud".to_string()),
                    };
                    nc.push(RawChild::Geometry(meta, Arc::new(cloud)));
                }
                continue;
            }

            let ln = local_name(&e.name.0);
            let lod = if ln == "tin" {
                Some(None)
            } else {
                extract_lod(ln).map(Some)
            };
            // A name match alone is not enough: keep an element that merely shares
            // the `lod<N>…` / `tin` naming but wraps no geometry, rather than
            // stripping it.
            let lod = lod.filter(|_| is_geometry_property(e));

            if let Some(lod) = lod {
                let nc = new_children.get_or_insert_with(|| node.children[..i].to_vec());
                if let Some((gnode, gml_type)) = self.property_geometry(e) {
                    let meta = GeomMeta {
                        lod,
                        property: ln.to_string(),
                        gml_type,
                    };
                    nc.push(RawChild::Geometry(meta, Arc::new(gnode)));
                }
            } else {
                let stripped_child = self.strip(e);
                match new_children {
                    None => {
                        if !Arc::ptr_eq(&stripped_child, e) {
                            let mut nc = node.children[..i].to_vec();
                            nc.push(RawChild::Element(stripped_child));
                            new_children = Some(nc);
                        }
                    }
                    Some(ref mut nc) => nc.push(RawChild::Element(stripped_child)),
                }
            }
        }

        let node = match new_children {
            None => Arc::clone(node),
            Some(children) => Arc::new(RawNode {
                name: node.name.clone(),
                attrs: node.attrs.clone(),
                children,
                source_url: Arc::clone(&node.source_url),
            }),
        };
        match synthetic_id {
            None => node,
            Some(sid) => {
                let mut attrs = node.attrs.clone();
                attrs.push((("gml:id".to_string(), GML_NS_ID), sid));
                Arc::new(RawNode {
                    name: node.name.clone(),
                    attrs,
                    children: node.children.clone(),
                    source_url: Arc::clone(&node.source_url),
                })
            }
        }
    }

    /// Parse the single geometry element (or `xlink:href`) inside a `lod<N>…` /
    /// `tin` property into a [`GeomNode`].
    fn property_geometry(&mut self, prop: &RawNode) -> Option<(GeomNode, Option<String>)> {
        for child in &prop.children {
            match child {
                RawChild::Ref(key) => return Some((GeomNode::Ref(key.clone()), None)),
                RawChild::Element(e) => {
                    // Read the type name here rather than off the returned node:
                    // `geometry_node` registers a gml:id-bearing geometry and hands
                    // back a `Ref` in its place, which no longer names its type.
                    let ty = local_name(&e.name.0).to_string();
                    return self.geometry_node(e).map(|node| (node, Some(ty)));
                }
                RawChild::Text(_) | RawChild::Geometry(..) => {}
            }
        }
        None
    }

    /// Convert a geometry element into a [`GeomNode`]: an inline leaf is parsed to a
    /// concrete geometry, tagged with its source file's frame; a container is left
    /// [`Unresolved`]. A node with a `gml:id` is registered and replaced by a
    /// [`GeomNode::Ref`].
    fn geometry_node(&mut self, node: &RawNode) -> Option<GeomNode> {
        let Some(ty) = geometry_type(local_name(&node.name.0)) else {
            tracing::warn!(
                element = local_name(&node.name.0),
                "citygml geometry: unrecognized element, skipped"
            );
            return None;
        };
        let id = raw_gml_id(node);
        let file = node.source_url.as_str().to_string();
        let geom = if ty.is_inline() {
            let frame = self.frame(node);
            // Pass-1 leaves push bare (file/location empty) Malformations when
            // they hit invalid coordinate content; backfill this node's own
            // file and gml:id here, at the owning Parser method, since deeper
            // functions only see text and have neither. Backfilling runs
            // before the `?` below so it still applies when the malformed
            // content leaves the leaf with no coordinates at all (`None`).
            let before = self.malformations.len();
            let result = build_leaf(
                node,
                &ty,
                &frame,
                self.coordinate_handling,
                &mut self.malformations,
            );
            for m in &mut self.malformations[before..] {
                if m.file.is_empty() {
                    m.file = file.clone();
                }
                if m.location.is_empty()
                    && let Some(rid) = &id
                {
                    m.location = rid.clone();
                }
            }
            let (geometry, faces) = result?;
            GeomNode::Resolved(geometry, LeafIds { file, faces })
        } else {
            GeomNode::Unresolved(Unresolved {
                ty,
                id: id.clone(),
                file,
                members: self.collect_members(node),
            })
        };
        Some(self.register(node, id, geom))
    }

    /// Register a geometry as an `xlink` target if it has a `gml:id`, returning a
    /// [`GeomNode::Ref`] in its place; otherwise return it unchanged.
    fn register(&mut self, node: &RawNode, id: Option<String>, geom: GeomNode) -> GeomNode {
        match id {
            Some(id) => {
                let key = (node.source_url.as_str().to_string(), id);
                self.geom_registry.insert(key.clone(), geom);
                GeomNode::Ref(key)
            }
            None => geom,
        }
    }

    /// Collect a container's members, tagging each with the role of the property
    /// that owns it.
    fn collect_members(&mut self, node: &RawNode) -> Vec<(Role, GeomNode)> {
        let mut members = Vec::new();
        for prop in element_children(node) {
            let role = property_role(local_name(&prop.name.0));
            for child in &prop.children {
                match child {
                    RawChild::Ref(key) => members.push((role, GeomNode::Ref(key.clone()))),
                    RawChild::Element(inner) => {
                        if let Some(g) = self.geometry_node(inner) {
                            members.push((role, g));
                        }
                    }
                    RawChild::Text(_) | RawChild::Geometry(..) => {}
                }
            }
        }
        members
    }

    /// Read a `core:pointCloud` property holding a `pcl:PointCloud`. Returns the
    /// property to keep as attributes, without any inline `pcl:points`, and the
    /// point cloud as a geometry when it could be read; `None` for any other
    /// element.
    ///
    /// A `pcl:pointFile` becomes a file-backed point cloud: the file is not
    /// opened, its path is resolved against the document, and its frame is
    /// `pcl:pointFileSrsName` or, without one, the document's CRS. Inline
    /// `pcl:points` become an in-memory point cloud in the document's CRS.
    ///
    /// TODO: resolve `xlink:href` references. A property referencing a point
    /// cloud and points referenced from `pcl:points` are reported and skipped.
    fn point_cloud_property(
        &mut self,
        prop: &Arc<RawNode>,
    ) -> Option<(Arc<RawNode>, Option<GeomNode>)> {
        if prop.name.1 != CITYGML_NS_30_ID || local_name(&prop.name.0) != "pointCloud" {
            return None;
        }
        if let Some(RawChild::Ref(key)) = prop.children.first() {
            let mut m = Malformation::new(MalformationKind::PointCloudReference(key.1.clone()));
            m.file = prop.source_url.as_str().to_string();
            m.location = prop.name.0.clone();
            self.malformations.push(m);
            return Some((Arc::clone(prop), None));
        }
        let pcl = self.ns_registry.get(PCL_NS_30)?;
        let is_pcl =
            |node: &RawNode, name: &str| node.name.1 == pcl && local_name(&node.name.0) == name;
        let cloud = element_children(prop).find(|c| is_pcl(c, "PointCloud"))?;
        let pcl_child = |name: &str| element_children(cloud).find(|c| is_pcl(c, name));

        let file = prop.source_url.as_str().to_string();
        let location = raw_gml_id(cloud).unwrap_or_else(|| cloud.name.0.clone());
        let before = self.malformations.len();
        let geometry = if let Some(points) = pcl_child("points") {
            let refs = count_refs(points);
            if refs > 0 {
                self.malformations.push(Malformation::new(
                    MalformationKind::PointCloudPointReferences(refs),
                ));
            }
            let positions = gather_coords(points, &mut self.malformations);
            Some(PointCloud::from_positions(self.frame(cloud), positions))
        } else if let Some(point_file) = pcl_child("pointFile") {
            self.point_file(cloud, point_file, &pcl_child)
        } else {
            self.malformations
                .push(Malformation::new(MalformationKind::PointCloudWithoutPoints));
            None
        };
        for m in &mut self.malformations[before..] {
            if m.file.is_empty() {
                m.file = file.clone();
            }
            if m.location.is_empty() {
                m.location = location.clone();
            }
        }

        let kept = match pcl_child("points") {
            None => Arc::clone(prop),
            Some(_) => without_inline_points(prop, &is_pcl),
        };
        let geometry = geometry.map(|pc| {
            GeomNode::Resolved(
                Euclidean3DGeometry::PointCloud(Box::new(pc)),
                LeafIds {
                    file,
                    faces: Vec::new(),
                },
            )
        });
        Some((kept, geometry))
    }

    /// The file-backed point cloud `pcl:pointFile` names, or `None` after
    /// recording why it cannot be read.
    fn point_file<'a>(
        &mut self,
        cloud: &RawNode,
        point_file: &RawNode,
        pcl_child: &impl Fn(&str) -> Option<&'a RawNode>,
    ) -> Option<PointCloud> {
        if let Some(mime) = pcl_child("mimeType") {
            let mime = text_content(mime).trim();
            if !LAS_MIME_TYPES.contains(&mime) {
                self.malformations.push(Malformation::new(
                    MalformationKind::UnsupportedPointFileType(mime.to_string()),
                ));
                return None;
            }
        }
        let frame = match pcl_child("pointFileSrsName") {
            Some(srs) => {
                let srs = text_content(srs).trim();
                match parse_point_file_epsg(srs) {
                    Some(epsg) => CoordinateFrame::Crs(epsg),
                    None => {
                        self.malformations.push(Malformation::new(
                            MalformationKind::InvalidPointFileSrsName(srs.to_string()),
                        ));
                        return None;
                    }
                }
            }
            None => self.frame(cloud),
        };
        let path = text_content(point_file).trim();
        let Some(uri) = resolve_uri(&cloud.source_url, path) else {
            self.malformations
                .push(Malformation::new(MalformationKind::InvalidPointFile(
                    path.to_string(),
                )));
            return None;
        };
        Some(PointCloud::from_las_file(frame, uri))
    }

    /// The coordinate frame geometry from `node` is expressed in: the CRS of the
    /// file the node was parsed from, or `Euclidean` when that file declared none.
    fn frame(&self, node: &RawNode) -> CoordinateFrame {
        frame_for(node.source_url.as_str(), &self.srs_by_file)
    }
}

/// The CityGML 3.0 point cloud module.
const PCL_NS_30: &str = "http://www.opengis.net/citygml/pointcloud/3.0";

/// The `pcl:mimeType` values of a LAS or LAZ file.
const LAS_MIME_TYPES: [&str; 2] = ["application/vnd.las", "application/vnd.laszip"];

/// `prop` with every `pcl:points` under its `pcl:PointCloud` removed.
fn without_inline_points(prop: &RawNode, is_pcl: &impl Fn(&RawNode, &str) -> bool) -> Arc<RawNode> {
    let children = prop
        .children
        .iter()
        .map(|child| match child {
            RawChild::Element(cloud) if is_pcl(cloud, "PointCloud") => {
                RawChild::Element(Arc::new(RawNode {
                    name: cloud.name.clone(),
                    attrs: cloud.attrs.clone(),
                    children: cloud
                        .children
                        .iter()
                        .filter(|c| !matches!(c, RawChild::Element(e) if is_pcl(e, "points")))
                        .cloned()
                        .collect(),
                    source_url: Arc::clone(&cloud.source_url),
                }))
            }
            other => other.clone(),
        })
        .collect();
    Arc::new(RawNode {
        name: prop.name.clone(),
        attrs: prop.attrs.clone(),
        children,
        source_url: Arc::clone(&prop.source_url),
    })
}

/// Borrow a node's `gml:id`, if any.
fn gml_id_ref(node: &RawNode) -> Option<&str> {
    node.attrs
        .iter()
        .find(|((q, ns), _)| local_name(q) == "id" && (*ns == GML_NS_ID || *ns == GML_NS_311_ID))
        .map(|(_, v)| v.as_str())
}

/// Whether a `lod<N>…` / `tin`-named element actually wraps a geometry: its first
/// non-text child is a recognized GML geometry element or an `xlink:href`
/// reference. Mirrors [`Parser::property_geometry`]'s child selection.
fn is_geometry_property(prop: &RawNode) -> bool {
    for child in &prop.children {
        match child {
            RawChild::Ref(_) => return true,
            RawChild::Element(e) => return geometry_type(local_name(&e.name.0)).is_some(),
            RawChild::Text(_) | RawChild::Geometry(..) => {}
        }
    }
    false
}

/// Parse an inline geometry leaf into a concrete geometry and the per-face gml:ids
/// captured alongside it, dispatching on its type. Container types and unsupported
/// leaves yield `None`.
fn build_leaf(
    node: &RawNode,
    ty: &GmlGeometryType,
    frame: &CoordinateFrame,
    coordinate_handling: CoordinateHandling,
    malformations: &mut Vec<Malformation>,
) -> Option<(Euclidean3DGeometry, Vec<FaceIds>)> {
    match ty {
        GmlGeometryType::Point => build_point(node, frame, malformations),
        GmlGeometryType::LineString => build_line_string(node, frame, malformations),
        GmlGeometryType::Curve => build_curve(node, frame, malformations),
        GmlGeometryType::LinearRing => build_ring_polygon(node, frame, malformations),
        GmlGeometryType::Polygon => build_polygon(node, frame, malformations),
        GmlGeometryType::TriangulatedSurface | GmlGeometryType::Tin => match coordinate_handling {
            CoordinateHandling::Normalize => build_triangulated(node, frame, malformations),
            CoordinateHandling::Preserve => {
                build_triangulated_preserved(node, frame, malformations)
            }
        },
        _ => None,
    }
}

/// Build a `Point` from the element's first coordinate; `None` if it carries none.
/// A point has no faces, so no gml:ids are captured.
fn build_point(
    node: &RawNode,
    frame: &CoordinateFrame,
    malformations: &mut Vec<Malformation>,
) -> Option<(Euclidean3DGeometry, Vec<FaceIds>)> {
    let coords = gather_coords(node, malformations);
    coords.first().map(|&c| {
        (
            Euclidean3DGeometry::Point(Point3D::new(frame.clone(), c)),
            Vec::new(),
        )
    })
}

/// Build a `LineString` from the element's coordinates; `None` if it carries none.
/// A line has no faces, so no gml:ids are captured.
fn build_line_string(
    node: &RawNode,
    frame: &CoordinateFrame,
    malformations: &mut Vec<Malformation>,
) -> Option<(Euclidean3DGeometry, Vec<FaceIds>)> {
    let coords = gather_coords(node, malformations);
    if coords.is_empty() {
        return None;
    }
    let line = Euclidean3DGeometry::LineString(LineString3D::from_coords(frame.clone(), coords));
    Some((line, Vec::new()))
}

/// Build a `LineString` from a `gml:Curve` whose segments are all
/// `gml:LineStringSegment`, joining them end to start. Any other segment type (an
/// arc or spline) is not a straight chain, so such a curve yields `None`.
fn build_curve(
    node: &RawNode,
    frame: &CoordinateFrame,
    malformations: &mut Vec<Malformation>,
) -> Option<(Euclidean3DGeometry, Vec<FaceIds>)> {
    let mut coords: Vec<[f64; 3]> = Vec::new();
    for segments in element_children(node).filter(|c| local_name(&c.name.0) == "segments") {
        for segment in element_children(segments) {
            if local_name(&segment.name.0) != "LineStringSegment" {
                tracing::warn!(
                    "citygml geometry: gml:Curve segment {} is not supported, skipped",
                    local_name(&segment.name.0)
                );
                return None;
            }
            let points = gather_coords(segment, malformations);
            // a segment starts where the previous one ends
            let skip = usize::from(!points.is_empty() && coords.last() == points.first());
            coords.extend(points.into_iter().skip(skip));
        }
    }
    if coords.is_empty() {
        return None;
    }
    let line = Euclidean3DGeometry::LineString(LineString3D::from_coords(frame.clone(), coords));
    Some((line, Vec::new()))
}

/// Build a single-ring `Polygon` from a `LinearRing`'s coordinates; `None` if it
/// carries none. The one face's sole ring id is the `LinearRing`'s own gml:id.
fn build_ring_polygon(
    node: &RawNode,
    frame: &CoordinateFrame,
    malformations: &mut Vec<Malformation>,
) -> Option<(Euclidean3DGeometry, Vec<FaceIds>)> {
    let exterior = gather_coords(node, malformations);
    if exterior.is_empty() {
        return None;
    }
    let polygon = Polygon3D::from_rings(frame.clone(), exterior, Vec::<Vec<[f64; 3]>>::new());
    let face = FaceIds {
        surface: None,
        rings: vec![raw_gml_id(node)],
    };
    Some((Euclidean3DGeometry::Polygon(Box::new(polygon)), vec![face]))
}

/// Build a `Polygon` from an element's exterior and interior ring properties.
fn build_polygon(
    node: &RawNode,
    frame: &CoordinateFrame,
    malformations: &mut Vec<Malformation>,
) -> Option<(Euclidean3DGeometry, Vec<FaceIds>)> {
    let (polygon, face) = polygon_from_rings(node, frame, malformations)?;
    Some((Euclidean3DGeometry::Polygon(Box::new(polygon)), vec![face]))
}

/// Build a `TriangularMesh` from a `TriangulatedSurface`/`Tin`'s triangle patches,
/// taking the first three coordinates of each; `None` if it has no patches. One
/// `FaceIds` per triangle, in triangle order: each face's surface id the whole
/// surface's own gml:id (a texture drapes the surface, not a single triangle) and
/// its sole ring id the triangle's exterior `LinearRing` gml:id.
fn build_triangulated(
    node: &RawNode,
    frame: &CoordinateFrame,
    malformations: &mut Vec<Malformation>,
) -> Option<(Euclidean3DGeometry, Vec<FaceIds>)> {
    let surface = raw_gml_id(node);
    let mut soup: Vec<[f64; 3]> = Vec::new();
    let mut face_ids: Vec<FaceIds> = Vec::new();
    for prop in element_children(node) {
        if matches!(local_name(&prop.name.0), "trianglePatches" | "patches") {
            for triangle in element_children(prop) {
                let ring = gather_coords(triangle, malformations);
                if ring.len() >= 3 {
                    soup.extend_from_slice(&ring[..3]);
                    face_ids.push(FaceIds {
                        surface: surface.clone(),
                        rings: vec![triangle_ring_id(triangle)],
                    });
                }
            }
        }
    }
    if soup.is_empty() {
        return None;
    }
    let mesh = Euclidean3DGeometry::TriangularMesh(Box::new(TriangularMesh3D::from_soup(
        frame.clone(),
        soup,
    )));
    Some((mesh, face_ids))
}

/// Preserving counterpart of [`build_triangulated`]: a `Collection` of one `Polygon`
/// per triangle patch, each ring kept exactly as written.
fn build_triangulated_preserved(
    node: &RawNode,
    frame: &CoordinateFrame,
    malformations: &mut Vec<Malformation>,
) -> Option<(Euclidean3DGeometry, Vec<FaceIds>)> {
    let surface = raw_gml_id(node);
    let mut polygons: Vec<Euclidean3DGeometry> = Vec::new();
    let mut face_ids: Vec<FaceIds> = Vec::new();
    for prop in element_children(node) {
        if matches!(local_name(&prop.name.0), "trianglePatches" | "patches") {
            for triangle in element_children(prop) {
                let ring = gather_coords(triangle, malformations);
                if ring.is_empty() {
                    continue;
                }
                let polygon =
                    Polygon3D::from_rings(frame.clone(), ring, Vec::<Vec<[f64; 3]>>::new());
                polygons.push(Euclidean3DGeometry::Polygon(Box::new(polygon)));
                face_ids.push(FaceIds {
                    surface: surface.clone(),
                    rings: vec![triangle_ring_id(triangle)],
                });
            }
        }
    }
    if polygons.is_empty() {
        return None;
    }
    let collection = Euclidean3DGeometry::Collection(Collection3D::new(polygons));
    Some((collection, face_ids))
}

/// The gml:id of a triangle patch's exterior `LinearRing`, if any.
fn triangle_ring_id(triangle: &RawNode) -> Option<String> {
    element_children(triangle)
        .find(|e| local_name(&e.name.0) == "exterior")
        .and_then(|ext| element_children(ext).find(|e| local_name(&e.name.0) == "LinearRing"))
        .and_then(raw_gml_id)
}

/// Build a polygon from an element's `exterior` / `interior` ring properties,
/// capturing the element's own gml:id as the face's surface id and each
/// `LinearRing`'s gml:id in exterior-first, holes-next order.
fn polygon_from_rings(
    node: &RawNode,
    frame: &CoordinateFrame,
    malformations: &mut Vec<Malformation>,
) -> Option<(Polygon3D, FaceIds)> {
    let mut exterior: Option<Ring> = None;
    let mut interiors: Vec<Ring> = Vec::new();
    for prop in element_children(node) {
        match local_name(&prop.name.0) {
            "exterior" => {
                let ring = read_ring(prop, malformations);
                if !ring.coords.is_empty() {
                    exterior = Some(ring);
                }
            }
            "interior" => {
                let ring = read_ring(prop, malformations);
                if !ring.coords.is_empty() {
                    interiors.push(ring);
                }
            }
            _ => {}
        }
    }
    let exterior = exterior?;
    let mut rings = Vec::with_capacity(1 + interiors.len());
    rings.push(exterior.id);
    let interior_coords: Vec<Vec<[f64; 3]>> = interiors
        .into_iter()
        .map(|ring| {
            rings.push(ring.id);
            ring.coords
        })
        .collect();
    let polygon = Polygon3D::from_rings(frame.clone(), exterior.coords, interior_coords);
    let face = FaceIds {
        surface: raw_gml_id(node),
        rings,
    };
    Some((polygon, face))
}

/// A single ring's coordinates and the enclosing `LinearRing`'s gml:id.
struct Ring {
    id: Option<String>,
    coords: Vec<[f64; 3]>,
}

/// Read a `exterior` / `interior` ring property: its coordinates and the enclosing
/// `LinearRing`'s gml:id.
fn read_ring(prop: &RawNode, malformations: &mut Vec<Malformation>) -> Ring {
    let id = element_children(prop)
        .find(|e| local_name(&e.name.0) == "LinearRing")
        .and_then(raw_gml_id);
    Ring {
        id,
        coords: gather_coords(prop, malformations),
    }
}

/// Collect every coordinate under `node`, descending through property and ring
/// wrappers to the `posList` / `pos` leaves.
fn gather_coords(node: &RawNode, malformations: &mut Vec<Malformation>) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    gather_coords_into(node, &mut out, malformations);
    out
}

/// How many `xlink:href` references `node` holds at any depth.
fn count_refs(node: &RawNode) -> usize {
    node.children
        .iter()
        .map(|c| match c {
            RawChild::Ref(_) => 1,
            RawChild::Element(e) => count_refs(e),
            _ => 0,
        })
        .sum()
}

/// Collect every coordinate under `node` into `out`, descending through wrappers
/// to the `posList` / `pos` leaves.
fn gather_coords_into(
    node: &RawNode,
    out: &mut Vec<[f64; 3]>,
    malformations: &mut Vec<Malformation>,
) {
    for child in element_children(node) {
        match local_name(&child.name.0) {
            "posList" => out.extend(parse_pos_list(text_content(child), malformations)),
            "pos" => out.extend(parse_pos(text_content(child), malformations)),
            _ => gather_coords_into(child, out, malformations),
        }
    }
}

/// Parse whitespace-separated ordinates, returning `None` if any token is not a
/// valid number.
fn parse_ordinates(text: &str) -> Option<Vec<f64>> {
    text.split_whitespace()
        .map(|s| s.parse::<f64>().ok())
        .collect()
}

/// Parse a `gml:posList` into ordinate triples, in the source's own axis order.
/// A list with any unparseable token, or whose ordinate count is not a multiple
/// of 3, is skipped whole rather than producing misaligned coordinates. Present
/// but malformed input, so a strict caller can fail the read on it (Action
/// Standard §4.3); pushed here with `file`/`location` empty since only the raw
/// text reaches this deep — `geometry_node` backfills both from the enclosing
/// node once this returns.
fn parse_pos_list(text: &str, malformations: &mut Vec<Malformation>) -> Vec<[f64; 3]> {
    let Some(values) = parse_ordinates(text) else {
        tracing::warn!("citygml geometry: invalid gml:posList content, skipped");
        malformations.push(Malformation::new(MalformationKind::InvalidPosList));
        return Vec::new();
    };
    if !values.len().is_multiple_of(3) {
        tracing::warn!("citygml geometry: gml:posList length not a multiple of 3, skipped");
        malformations.push(Malformation::new(
            MalformationKind::PosListLengthNotMultipleOfThree,
        ));
        return Vec::new();
    }
    values
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| [c[0], c[1], c[2]])
        .collect()
}

/// Parse a single `gml:pos` into one ordinate triple, in the source's own axis
/// order. See [`parse_pos_list`] on why `file`/`location` are left empty here.
fn parse_pos(text: &str, malformations: &mut Vec<Malformation>) -> Option<[f64; 3]> {
    let Some(values) = parse_ordinates(text) else {
        tracing::warn!("citygml geometry: invalid gml:pos content, skipped");
        malformations.push(Malformation::new(MalformationKind::InvalidPos));
        return None;
    };
    if values.len() != 3 {
        // Deliberately no new tracing warning macro call here: the allowlist
        // pins this file's per-site count, and this branch was previously
        // silent. Collect only.
        malformations.push(Malformation::new(
            MalformationKind::PosOrdinateCountNotThree,
        ));
        return None;
    }
    Some([values[0], values[1], values[2]])
}

/// Extract the LOD digit from a `lod<N>…` property name.
fn extract_lod(local: &str) -> Option<u8> {
    if local.len() >= 4 && local.starts_with("lod") {
        local.chars().nth(3)?.to_digit(10).map(|d| d as u8)
    } else {
        None
    }
}

/// The GML property a member fills within its parent.
fn property_role(local: &str) -> Role {
    match local {
        "exterior" => Role::Exterior,
        "interior" => Role::Interior,
        _ => Role::Member,
    }
}

/// Map a geometry element's local name to its type.
fn geometry_type(local: &str) -> Option<GmlGeometryType> {
    Some(match local {
        "Point" => GmlGeometryType::Point,
        "LineString" => GmlGeometryType::LineString,
        "Curve" => GmlGeometryType::Curve,
        "LinearRing" => GmlGeometryType::LinearRing,
        // A surface patch is a polygon: welded into its enclosing surface mesh.
        "Polygon" | "PolygonPatch" | "Rectangle" | "Triangle" => GmlGeometryType::Polygon,
        "Surface" => GmlGeometryType::Surface,
        "PolyhedralSurface" => GmlGeometryType::PolyhedralSurface,
        "TriangulatedSurface" => GmlGeometryType::TriangulatedSurface,
        "Tin" => GmlGeometryType::Tin,
        "MultiPoint" => GmlGeometryType::MultiPoint,
        "OrientableCurve" => GmlGeometryType::OrientableCurve,
        "CompositeCurve" => GmlGeometryType::CompositeCurve,
        "MultiCurve" => GmlGeometryType::MultiCurve,
        "Ring" => GmlGeometryType::Ring,
        "OrientableSurface" => GmlGeometryType::OrientableSurface,
        "CompositeSurface" => GmlGeometryType::CompositeSurface,
        "MultiSurface" => GmlGeometryType::MultiSurface,
        "Shell" => GmlGeometryType::Shell,
        "Solid" => GmlGeometryType::Solid,
        "CompositeSolid" => GmlGeometryType::CompositeSolid,
        "MultiSolid" => GmlGeometryType::MultiSolid,
        "MultiGeometry" => GmlGeometryType::MultiGeometry,
        "GeometricComplex" => GmlGeometryType::GeometricComplex,
        // TODO: ImplicitGeometry support is deferred. Placing it correctly needs
        // its transformationMatrix/referencePoint applied to the relativeGeometry
        // prototype; emitting the untransformed prototype puts geometry at the
        // wrong position, so it is dropped rather than mis-placed for now.
        _ => return None,
    })
}

/// Iterate a node's element children.
fn element_children(node: &RawNode) -> impl Iterator<Item = &RawNode> {
    node.children.iter().filter_map(|c| match c {
        RawChild::Element(e) => Some(e.as_ref()),
        _ => None,
    })
}

/// The first text child of a node, or the empty string.
fn text_content(node: &RawNode) -> &str {
    node.children
        .iter()
        .find_map(|c| match c {
            RawChild::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::malformation::MalformationDetail;
    use crate::parser::{CityGmlVersion, Parser, ParserOutput};
    use crate::resolver::{GeomRegistry, resolve_root_bare};
    use url::Url;

    /// A geometry found embedded in a parsed tree, in the same shape the old
    /// `PendingGeom` list exposed to tests.
    struct FoundGeom {
        lod: Option<u8>,
        property: String,
        gml_type: Option<String>,
        node: Arc<GeomNode>,
    }

    fn collect_geoms(node: &RawNode, out: &mut Vec<FoundGeom>) {
        for child in &node.children {
            match child {
                RawChild::Geometry(meta, g) => out.push(FoundGeom {
                    lod: meta.lod,
                    property: meta.property.clone(),
                    gml_type: meta.gml_type.clone(),
                    node: Arc::clone(g),
                }),
                RawChild::Element(e) => collect_geoms(e, out),
                RawChild::Text(_) | RawChild::Ref(_) => {}
            }
        }
    }

    /// Parse one CityGML feature wrapping `inner`, returning its stripped attribute
    /// tree, the geometries embedded in it, and the geometry registry.
    fn parse_one_feature(inner: &str) -> (Arc<RawNode>, Vec<FoundGeom>, GeomRegistry) {
        parse_one_feature_with(Parser::new(CityGmlVersion::V3), inner)
    }

    /// [`parse_one_feature`] with a caller-configured `parser`.
    fn parse_one_feature_with(
        mut parser: Parser,
        inner: &str,
    ) -> (Arc<RawNode>, Vec<FoundGeom>, GeomRegistry) {
        let xml = format!(
            r#"<core:CityModel
                 xmlns:core="http://www.opengis.net/citygml/3.0"
                 xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
                 xmlns:con="http://www.opengis.net/citygml/construction/3.0"
                 xmlns:dem="http://www.opengis.net/citygml/relief/3.0"
                 xmlns:urc="https://www.geospatial.jp/iur/urc/4.0"
                 xmlns:gml="http://www.opengis.net/gml/3.2"
                 xmlns:xlink="http://www.w3.org/1999/xlink">
               <core:cityObjectMember><bldg:Building gml:id="b1">{inner}</bldg:Building></core:cityObjectMember>
             </core:CityModel>"#
        );
        let url = Url::parse("file:///test.gml").unwrap();
        parser.parse(xml.as_bytes(), &url).unwrap();
        let ParserOutput {
            pending,
            geom_registry,
            ..
        } = parser.finish();
        let root = pending.into_iter().next().expect("one feature");
        let mut geoms = Vec::new();
        collect_geoms(&root, &mut geoms);
        (root, geoms, geom_registry)
    }

    /// Parse one CityGML feature wrapping `inner`, returning the geometries
    /// embedded in it and the geometry registry.
    fn parse_one(inner: &str) -> (Vec<FoundGeom>, GeomRegistry) {
        let (_root, geoms, registry) = parse_one_feature(inner);
        (geoms, registry)
    }

    const POLYGON: &str = r#"<gml:Polygon><gml:exterior><gml:LinearRing>
        <gml:posList>0 0 0 1 0 0 0 1 0 0 0 0</gml:posList>
      </gml:LinearRing></gml:exterior></gml:Polygon>"#;

    fn collection_len(geometry: &Euclidean3DGeometry) -> usize {
        match geometry {
            Euclidean3DGeometry::Collection(c) => c.len(),
            other => panic!("expected a collection, got {other:?}"),
        }
    }

    /// The sole member of a one-member collection.
    fn only_member(geometry: &Euclidean3DGeometry) -> &Euclidean3DGeometry {
        match geometry {
            Euclidean3DGeometry::Collection(c) => {
                assert_eq!(c.len(), 1, "expected exactly one member");
                &c.members()[0]
            }
            other => panic!("expected a collection, got {other:?}"),
        }
    }

    #[test]
    fn inline_multisurface_resolves_to_collection() {
        let (geoms, registry) = parse_one(&format!(
            "<bldg:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember>{POLYGON}</gml:surfaceMember></gml:MultiSurface></bldg:lod2MultiSurface>"
        ));
        assert_eq!(geoms.len(), 1);
        assert_eq!(geoms[0].lod, Some(2));
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        assert_eq!(collection_len(&geometry), 1);
    }

    #[test]
    fn carved_geometry_records_its_property_and_gml_type() {
        // The two names tell apart what the resolved geometry cannot: `lod2Solid`
        // from any other LOD 2 property, and a `Solid` from the other GML types.
        let (geoms, _registry) = parse_one(&format!(
            "<bldg:lod2Solid><gml:Solid><gml:exterior><gml:Shell><gml:surfaceMember>{POLYGON}</gml:surfaceMember></gml:Shell></gml:exterior></gml:Solid></bldg:lod2Solid>"
        ));
        assert_eq!(geoms[0].property, "lod2Solid");
        assert_eq!(geoms[0].gml_type.as_deref(), Some("Solid"));
    }

    #[test]
    fn gml_type_survives_registration_of_an_identified_geometry() {
        // A geometry carrying a gml:id is registered and the property is left
        // holding a `Ref`, which no longer names its own type.
        let (geoms, _registry) = parse_one(&format!(
            "<bldg:lod2MultiSurface><gml:MultiSurface gml:id=\"ms1\"><gml:surfaceMember>{POLYGON}</gml:surfaceMember></gml:MultiSurface></bldg:lod2MultiSurface>"
        ));
        assert!(matches!(*geoms[0].node, GeomNode::Ref(_)));
        assert_eq!(geoms[0].property, "lod2MultiSurface");
        assert_eq!(geoms[0].gml_type.as_deref(), Some("MultiSurface"));
    }

    #[test]
    fn same_lod_properties_are_told_apart_by_property_name() {
        // Both resolve to a Collection, so only the property and type names
        // separate a lod1MultiSurface from a lod1Geometry holding a MultiSurface.
        let (geoms, _registry) = parse_one(&format!(
            "<bldg:lod1MultiSurface><gml:MultiSurface><gml:surfaceMember>{POLYGON}</gml:surfaceMember></gml:MultiSurface></bldg:lod1MultiSurface>
             <uro:lod1Geometry><gml:MultiSurface><gml:surfaceMember>{POLYGON}</gml:surfaceMember></gml:MultiSurface></uro:lod1Geometry>"
        ));
        assert_eq!(geoms.len(), 2);
        assert_eq!(geoms[0].lod, geoms[1].lod);
        assert_eq!(geoms[0].property, "lod1MultiSurface");
        assert_eq!(geoms[1].property, "lod1Geometry");
        for g in &geoms {
            assert_eq!(g.gml_type.as_deref(), Some("MultiSurface"));
        }
    }

    #[test]
    fn tin_records_its_property_name() {
        let (geoms, _registry) = parse_one(
            r#"<dem:tin><gml:TriangulatedSurface><gml:patches>
                 <gml:Triangle><gml:exterior><gml:LinearRing><gml:posList>1 2 0 3 2 0 1 4 5 1 2 0</gml:posList></gml:LinearRing></gml:exterior></gml:Triangle>
               </gml:patches></gml:TriangulatedSurface></dem:tin>"#,
        );
        assert_eq!(geoms[0].lod, None);
        assert_eq!(geoms[0].property, "tin");
        assert_eq!(geoms[0].gml_type.as_deref(), Some("TriangulatedSurface"));
    }

    #[test]
    fn inline_solid_resolves_to_solid() {
        let (geoms, registry) = parse_one(&format!(
            "<bldg:lod2Solid><gml:Solid><gml:exterior><gml:Shell><gml:surfaceMember>{POLYGON}</gml:surfaceMember></gml:Shell></gml:exterior></gml:Solid></bldg:lod2Solid>"
        ));
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        assert!(matches!(geometry, Euclidean3DGeometry::Solid(_)));
    }

    #[test]
    fn triangulated_surface_resolves_to_triangular_mesh() {
        let (geoms, registry) = parse_one(
            r#"<bldg:lod1MultiSurface><gml:TriangulatedSurface><gml:trianglePatches>
                 <gml:Triangle><gml:exterior><gml:LinearRing>
                   <gml:posList>0 0 0 1 0 0 0 1 0 0 0 0</gml:posList>
                 </gml:LinearRing></gml:exterior></gml:Triangle>
               </gml:trianglePatches></gml:TriangulatedSurface></bldg:lod1MultiSurface>"#,
        );
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        assert!(matches!(geometry, Euclidean3DGeometry::TriangularMesh(_)));
    }

    /// The exterior ring of every triangle, read with coordinates preserved.
    fn preserved_triangle_rings(patches: &str) -> Vec<Vec<[f64; 3]>> {
        let (_root, geoms, registry) = parse_one_feature_with(
            Parser::new(CityGmlVersion::V3).coordinate_handling(CoordinateHandling::Preserve),
            &format!(
                "<dem:tin><gml:TriangulatedSurface><gml:patches>{patches}</gml:patches></gml:TriangulatedSurface></dem:tin>"
            ),
        );
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        let Euclidean3DGeometry::Collection(collection) = geometry else {
            panic!("expected a collection, got {geometry:?}");
        };
        collection
            .members()
            .iter()
            .map(|member| match member {
                Euclidean3DGeometry::Polygon(polygon) => polygon.exterior().to_vec(),
                other => panic!("expected a polygon, got {other:?}"),
            })
            .collect()
    }

    fn triangle(pos_list: &str) -> String {
        format!(
            "<gml:Triangle><gml:exterior><gml:LinearRing><gml:posList>{pos_list}</gml:posList></gml:LinearRing></gml:exterior></gml:Triangle>"
        )
    }

    #[test]
    fn preserved_triangle_rings_keep_every_position_as_written() {
        let rings = preserved_triangle_rings(&format!(
            "{}{}",
            triangle("0 0 0  1 0 0  0 1 0  0 0 0"),
            triangle("0 0 0  1 0 0  1 1 0  0 1 0  0 0 0"),
        ));
        assert_eq!(
            rings,
            vec![
                vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 0.]],
                vec![
                    [0., 0., 0.],
                    [1., 0., 0.],
                    [1., 1., 0.],
                    [0., 1., 0.],
                    [0., 0., 0.]
                ],
            ]
        );
    }

    #[test]
    fn preserved_triangle_rings_leave_an_open_ring_open() {
        let rings = preserved_triangle_rings(&triangle("0 0 0  1 0 0  0 1 0  0 0 1"));
        assert_eq!(
            rings,
            vec![vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]]
        );
    }

    #[test]
    fn preserved_triangle_rings_keep_a_triangle_of_fewer_than_three_positions() {
        let rings = preserved_triangle_rings(&format!(
            "{}{}",
            triangle("0 0 0  1 0 0"),
            triangle("0 0 0  1 0 0  0 1 0  0 0 0"),
        ));
        assert_eq!(rings.len(), 2);
        assert_eq!(rings[0], vec![[0., 0., 0.], [1., 0., 0.]]);
    }

    /// A triangle whose coordinates could not be read has nothing to keep; it is
    /// dropped here and reported as a malformation instead.
    #[test]
    fn preserved_triangle_rings_drop_a_triangle_with_unreadable_coordinates() {
        let rings = preserved_triangle_rings(&format!(
            "{}{}",
            triangle("0 0 0  1 0 0  0 1"),
            triangle("0 0 0  1 0 0  0 1 0  0 0 0"),
        ));
        assert_eq!(rings.len(), 1);
    }

    /// A malformation found inside a city object names that city object, so a
    /// check can put it on the city object's result row.
    #[test]
    fn a_malformation_names_the_top_level_city_object() {
        let xml = r#"<core:CityModel
                 xmlns:core="http://www.opengis.net/citygml/3.0"
                 xmlns:dem="http://www.opengis.net/citygml/relief/3.0"
                 xmlns:gml="http://www.opengis.net/gml/3.2">
               <core:cityObjectMember><dem:ReliefFeature gml:id="relief1">
                 <dem:reliefComponent><dem:TINRelief gml:id="tin1"><dem:tin>
                   <gml:TriangulatedSurface gml:id="surface1"><gml:patches>
                     <gml:Triangle><gml:exterior><gml:LinearRing>
                       <gml:posList>0 0 0  1 0 0  0 1</gml:posList>
                     </gml:LinearRing></gml:exterior></gml:Triangle>
                   </gml:patches></gml:TriangulatedSurface>
                 </dem:tin></dem:TINRelief></dem:reliefComponent>
               </dem:ReliefFeature></core:cityObjectMember>
             </core:CityModel>"#;
        let url = Url::parse("file:///test.gml").unwrap();
        let mut parser =
            Parser::new(CityGmlVersion::V3).coordinate_handling(CoordinateHandling::Preserve);
        parser.parse(xml.as_bytes(), &url).unwrap();
        let ParserOutput { malformations, .. } = parser.finish();
        assert_eq!(
            malformations,
            vec![Malformation {
                file: "file:///test.gml".to_string(),
                location: "surface1".to_string(),
                kind: MalformationKind::PosListLengthNotMultipleOfThree,
                detail: MalformationDetail {
                    city_object_id: "relief1".to_string(),
                    city_object_type: "dem:ReliefFeature".to_string(),
                },
            }]
        );
    }

    #[test]
    fn geometry_replaces_property_on_its_own_node() {
        // The geometry is nested inside `wall1`; it must end up as a child of
        // `wall1` itself, not hoisted onto the wrapping `b1` feature.
        let (root, geoms, _) = parse_one_feature(&format!(
            r#"<core:boundary><con:WallSurface gml:id="wall1">
                 <core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember>{POLYGON}</gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface>
               </con:WallSurface></core:boundary>"#
        ));
        assert_eq!(geoms.len(), 1);
        let boundary = element_children(&root)
            .find(|e| local_name(&e.name.0) == "boundary")
            .expect("boundary property");
        let wall = element_children(boundary)
            .find(|e| local_name(&e.name.0) == "WallSurface")
            .expect("WallSurface element");
        assert_eq!(gml_id_ref(wall), Some("wall1"));
        assert!(
            wall.children
                .iter()
                .any(|c| matches!(c, RawChild::Geometry(..))),
            "geometry should be a direct child of wall1"
        );
    }

    #[test]
    fn gml_id_geometry_registers_and_xlink_resolves() {
        let inline = POLYGON.replacen("<gml:Polygon>", r#"<gml:Polygon gml:id="p1">"#, 1);
        let (geoms, registry) = parse_one(&format!(
            r##"<bldg:lod2MultiSurface><gml:MultiSurface>
                 <gml:surfaceMember>{inline}</gml:surfaceMember>
                 <gml:surfaceMember xlink:href="#p1"/>
               </gml:MultiSurface></bldg:lod2MultiSurface>"##
        ));
        assert!(registry.contains_key(&("file:///test.gml".to_string(), "p1".to_string())));
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        assert_eq!(collection_len(&geometry), 2);
    }

    // Single-geometry cases resolved via resolve_root. The two-face meshes are
    // built from TA and TB, two triangles sharing edge B–C.

    /// Two triangles sharing edge B–C.
    const TA: &str = "<gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>1 2 0 3 2 0 1 4 5 1 2 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon>";
    const TB: &str = "<gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>3 2 0 3 4 5 1 4 5 3 2 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon>";

    #[test]
    fn case01_multicurve_linestring() {
        let (geoms, registry) = parse_one(
            r#"<core:lod0MultiCurve><gml:MultiCurve><gml:curveMember><gml:LineString>
                 <gml:posList>0 1 0 2 3 0 4 5 0</gml:posList>
               </gml:LineString></gml:curveMember></gml:MultiCurve></core:lod0MultiCurve>"#,
        );
        assert_eq!(geoms.len(), 1);
        assert_eq!(geoms[0].lod, Some(0));
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        match only_member(&geometry) {
            Euclidean3DGeometry::LineString(ls) => {
                assert_eq!(ls.coords().len(), 3);
                assert_eq!(ls.coords()[0], [0.0, 1.0, 0.0]);
            }
            other => panic!("expected LineString, got {other:?}"),
        }
    }

    #[test]
    fn case02_multisurface_polygon() {
        let (geoms, registry) = parse_one(&format!(
            "<core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember>{TA}</gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface>"
        ));
        assert_eq!(geoms.len(), 1);
        assert_eq!(geoms[0].lod, Some(2));
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        match only_member(&geometry) {
            Euclidean3DGeometry::Polygon(p) => {
                assert_eq!(p.exterior().len(), 4);
                assert_eq!(p.exterior()[0], [1.0, 2.0, 0.0]);
                assert_eq!(p.interiors().count(), 0);
            }
            other => panic!("expected Polygon, got {other:?}"),
        }
    }

    #[test]
    fn case03_polygon_with_hole() {
        let (geoms, registry) = parse_one(
            r#"<core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember>
                 <gml:Polygon>
                   <gml:exterior><gml:LinearRing><gml:posList>0 0 0 4 0 0 4 4 0 0 4 0 0 0 0</gml:posList></gml:LinearRing></gml:exterior>
                   <gml:interior><gml:LinearRing><gml:posList>1 1 0 3 1 0 3 3 0 1 1 0</gml:posList></gml:LinearRing></gml:interior>
                 </gml:Polygon>
               </gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface>"#,
        );
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        match only_member(&geometry) {
            Euclidean3DGeometry::Polygon(p) => {
                assert_eq!(p.exterior().len(), 5);
                let holes: Vec<_> = p.interiors().collect();
                assert_eq!(holes.len(), 1);
                assert_eq!(holes[0].len(), 4);
            }
            other => panic!("expected Polygon, got {other:?}"),
        }
    }

    #[test]
    fn case04_multisurface_compositesurface_xlink() {
        let (geoms, registry) = parse_one(&format!(
            r##"<core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember>
                  <gml:CompositeSurface>
                    <gml:surfaceMember xlink:href="#cp1"/>
                    <gml:surfaceMember xlink:href="#cp2"/>
                  </gml:CompositeSurface>
                </gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface>
                <core:lod2MultiSurface><gml:MultiSurface>
                  <gml:surfaceMember>{cp1}</gml:surfaceMember>
                  <gml:surfaceMember>{cp2}</gml:surfaceMember>
                </gml:MultiSurface></core:lod2MultiSurface>"##,
            cp1 = TA.replacen("<gml:Polygon>", r#"<gml:Polygon gml:id="cp1">"#, 1),
            cp2 = TB.replacen("<gml:Polygon>", r#"<gml:Polygon gml:id="cp2">"#, 1),
        ));
        assert_eq!(geoms.len(), 2);
        // geoms[0] is the CompositeSurface-in-MultiSurface: the two xlinked polygons
        // resolved and welded into one two-face mesh.
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        match only_member(&geometry) {
            Euclidean3DGeometry::PolygonMesh(m) => assert_eq!(m.num_faces(), 2),
            other => panic!("expected PolygonMesh, got {other:?}"),
        }
    }

    #[test]
    fn case05_multisurface_surfacemember_xlink() {
        let (geoms, registry) = parse_one(&format!(
            r##"<core:lod2MultiSurface><gml:MultiSurface>
                  <gml:surfaceMember xlink:href="#tp1"/>
                </gml:MultiSurface></core:lod2MultiSurface>
                <core:lod2MultiSurface><gml:MultiSurface>
                  <gml:surfaceMember>{tp1}</gml:surfaceMember>
                </gml:MultiSurface></core:lod2MultiSurface>"##,
            tp1 = TA.replacen("<gml:Polygon>", r#"<gml:Polygon gml:id="tp1">"#, 1),
        ));
        assert_eq!(geoms.len(), 2);
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        match only_member(&geometry) {
            Euclidean3DGeometry::Polygon(p) => assert_eq!(p.exterior().len(), 4),
            other => panic!("expected Polygon (xlink resolved), got {other:?}"),
        }
    }

    #[test]
    fn case06_solid_shell_polygons() {
        let (geoms, registry) = parse_one(&format!(
            "<core:lod1Solid><gml:Solid><gml:exterior><gml:Shell>
               <gml:surfaceMember>{TA}</gml:surfaceMember>
               <gml:surfaceMember>{TB}</gml:surfaceMember>
             </gml:Shell></gml:exterior></gml:Solid></core:lod1Solid>"
        ));
        assert_eq!(geoms.len(), 1);
        assert_eq!(geoms[0].lod, Some(1));
        match resolve_root_bare(&geoms[0].node, &registry).unwrap() {
            Euclidean3DGeometry::Solid(s) => {
                assert_eq!(s.exterior().num_faces(), 2);
                assert!(s.interiors().is_empty());
            }
            other => panic!("expected Solid, got {other:?}"),
        }
    }

    #[test]
    fn case07_solid_shell_compositesurface() {
        let (geoms, registry) = parse_one(&format!(
            "<core:lod2Solid><gml:Solid><gml:exterior><gml:Shell><gml:surfaceMember>
               <gml:CompositeSurface>
                 <gml:surfaceMember>{TA}</gml:surfaceMember>
                 <gml:surfaceMember>{TB}</gml:surfaceMember>
               </gml:CompositeSurface>
             </gml:surfaceMember></gml:Shell></gml:exterior></gml:Solid></core:lod2Solid>"
        ));
        assert_eq!(geoms[0].lod, Some(2));
        // The CompositeSurface shell body welds its two polygons into the solid's
        // one exterior shell.
        match resolve_root_bare(&geoms[0].node, &registry).unwrap() {
            Euclidean3DGeometry::Solid(s) => assert_eq!(s.exterior().num_faces(), 2),
            other => panic!("expected Solid, got {other:?}"),
        }
    }

    #[test]
    fn case08_triangulated_surface() {
        let (geoms, registry) = parse_one(
            r#"<dem:tin><gml:TriangulatedSurface><gml:patches>
                 <gml:Triangle><gml:exterior><gml:LinearRing><gml:posList>1 2 0 3 2 0 1 4 5 1 2 0</gml:posList></gml:LinearRing></gml:exterior></gml:Triangle>
                 <gml:Triangle><gml:exterior><gml:LinearRing><gml:posList>3 2 0 3 4 5 1 4 5 3 2 0</gml:posList></gml:LinearRing></gml:exterior></gml:Triangle>
               </gml:patches></gml:TriangulatedSurface></dem:tin>"#,
        );
        assert_eq!(geoms.len(), 1);
        assert_eq!(geoms[0].lod, None);
        match resolve_root_bare(&geoms[0].node, &registry).unwrap() {
            Euclidean3DGeometry::TriangularMesh(m) => {
                assert_eq!(m.num_triangles(), 2);
                // Edge B–C is shared, so the two triangles dedup to four vertices.
                assert_eq!(m.vertices().len(), 4);
            }
            other => panic!("expected TriangularMesh, got {other:?}"),
        }
    }

    #[test]
    fn case09_point() {
        let (geoms, registry) = parse_one(
            r#"<urc:lod0Geometry><gml:Point><gml:pos>1 2 5</gml:pos></gml:Point></urc:lod0Geometry>"#,
        );
        assert_eq!(geoms.len(), 1);
        assert_eq!(geoms[0].lod, Some(0));
        match resolve_root_bare(&geoms[0].node, &registry).unwrap() {
            Euclidean3DGeometry::Point(p) => assert_eq!(p.position(), [1.0, 2.0, 5.0]),
            other => panic!("expected Point, got {other:?}"),
        }
    }

    #[test]
    fn poslist_with_invalid_token_is_dropped_whole_not_shifted() {
        // A malformed ordinate must reject its whole ring rather than dropping the
        // token and misaligning every following coordinate. The valid member
        // survives; the one with a bad token is dropped entirely.
        let (geoms, registry) = parse_one(&format!(
            "<bldg:lod2MultiSurface><gml:MultiSurface>\
               <gml:surfaceMember>{POLYGON}</gml:surfaceMember>\
               <gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing>\
                 <gml:posList>0 0 0 1 0 0 0 1 bad 0 0 0</gml:posList>\
               </gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember>\
             </gml:MultiSurface></bldg:lod2MultiSurface>"
        ));
        assert_eq!(
            collection_len(&resolve_root_bare(&geoms[0].node, &registry).unwrap()),
            1
        );
    }

    /// Action Standard §4.3: the same malformed `gml:posList` above must also
    /// be collected as a [`Malformation`], not just warned about, so a strict
    /// caller can fail the read naming the offending location. The leaf that
    /// actually sees the bad text (`parse_pos_list`) has neither the file nor
    /// a `gml:id` in scope, so `geometry_node` backfills both from the
    /// enclosing node it was invoked for — here the `Polygon`, since that's
    /// the element `build_polygon` (and so `geometry_node`) was called with.
    #[test]
    fn poslist_with_invalid_token_is_collected_as_a_malformation_naming_the_polygon() {
        let xml = r#"<core:CityModel
                 xmlns:core="http://www.opengis.net/citygml/3.0"
                 xmlns:bldg="http://www.opengis.net/citygml/building/3.0"
                 xmlns:gml="http://www.opengis.net/gml/3.2"
                 xmlns:xlink="http://www.w3.org/1999/xlink">
               <core:cityObjectMember><bldg:Building gml:id="b1">
                 <bldg:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember>
                   <gml:Polygon gml:id="poly_bad"><gml:exterior><gml:LinearRing>
                     <gml:posList>0 0 0 1 0 0 0 1 bad 0 0 0</gml:posList>
                   </gml:LinearRing></gml:exterior></gml:Polygon>
                 </gml:surfaceMember></gml:MultiSurface></bldg:lod2MultiSurface>
               </bldg:Building></core:cityObjectMember>
             </core:CityModel>"#;
        let url = Url::parse("file:///test.gml").unwrap();
        let mut parser = Parser::new(CityGmlVersion::V3);
        parser.parse(xml.as_bytes(), &url).unwrap();
        let ParserOutput { malformations, .. } = parser.finish();
        assert_eq!(
            malformations,
            vec![Malformation {
                file: "file:///test.gml".to_string(),
                location: "poly_bad".to_string(),
                kind: MalformationKind::InvalidPosList,
                detail: MalformationDetail {
                    city_object_id: "b1".to_string(),
                    city_object_type: "bldg:Building".to_string(),
                },
            }]
        );
    }

    #[test]
    fn poslist_length_not_multiple_of_three_is_dropped_whole() {
        // An 8-ordinate list (e.g. a 2D posList, or a data error) is not a multiple
        // of 3; it must drop the whole ring rather than truncate into misaligned
        // coordinates. The valid member survives; the malformed one is dropped.
        let (geoms, registry) = parse_one(&format!(
            "<bldg:lod2MultiSurface><gml:MultiSurface>\
               <gml:surfaceMember>{POLYGON}</gml:surfaceMember>\
               <gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing>\
                 <gml:posList>0 0 1 0 1 1 0 0</gml:posList>\
               </gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember>\
             </gml:MultiSurface></bldg:lod2MultiSurface>"
        ));
        assert_eq!(
            collection_len(&resolve_root_bare(&geoms[0].node, &registry).unwrap()),
            1
        );
    }

    #[test]
    fn pos_with_invalid_token_is_skipped() {
        // The bad pos yields no coordinate, so the Point is dropped at parse time
        // and no geometry is carved from the feature.
        let (geoms, _registry) = parse_one(
            r#"<urc:lod0Geometry><gml:Point><gml:pos>1 x 5</gml:pos></gml:Point></urc:lod0Geometry>"#,
        );
        assert!(geoms.is_empty());
    }

    #[test]
    fn lod_named_non_geometry_element_is_kept_as_attribute() {
        // An element whose name matches the lod<N> pattern but wraps no geometry
        // must stay in the attribute tree, not be stripped and silently lost.
        let (root, geoms, _registry) = parse_one_feature("<bldg:lod1Note>keep me</bldg:lod1Note>");
        assert!(geoms.is_empty(), "no geometry should be carved");
        assert!(
            root.children.iter().any(|c| matches!(
                c,
                RawChild::Element(e) if local_name(&e.name.0) == "lod1Note"
            )),
            "the lod-named non-geometry element should be preserved"
        );
    }

    #[test]
    fn linear_ring_gml_ids_are_captured() {
        // A Polygon surface with a gml:id whose exterior and interior LinearRings
        // each carry a gml:id: the surface id and both ring ids are captured, in
        // exterior-first, holes-next order. The polygon is registered under its own
        // gml:id, so its captured ids live on the registry entry.
        let (_geoms, registry) = parse_one(
            r#"<bldg:lod0FootPrint><gml:Polygon gml:id="surf1">
                 <gml:exterior><gml:LinearRing gml:id="ring_ext"><gml:posList>0 0 0 4 0 0 4 4 0 0 4 0 0 0 0</gml:posList></gml:LinearRing></gml:exterior>
                 <gml:interior><gml:LinearRing gml:id="ring_int"><gml:posList>1 1 0 3 1 0 3 3 0 1 1 0</gml:posList></gml:LinearRing></gml:interior>
               </gml:Polygon></bldg:lod0FootPrint>"#,
        );
        let node = registry
            .get(&("file:///test.gml".to_string(), "surf1".to_string()))
            .expect("polygon registered under its gml:id");
        let GeomNode::Resolved(_, ids) = node else {
            panic!("expected a resolved leaf");
        };
        assert_eq!(ids.faces.len(), 1);
        assert_eq!(ids.faces[0].surface.as_deref(), Some("surf1"));
        assert_eq!(
            ids.faces[0].rings,
            vec![Some("ring_ext".to_string()), Some("ring_int".to_string())]
        );
    }

    #[test]
    fn gml31_namespace_ids_are_captured() {
        // CityGML 2.0 uses the GML 3.1 namespace (`http://www.opengis.net/gml`);
        // gml:id capture must not be limited to GML 3.2.
        let xml = r#"<core:CityModel
             xmlns:core="http://www.opengis.net/citygml/2.0"
             xmlns:bldg="http://www.opengis.net/citygml/building/2.0"
             xmlns:gml="http://www.opengis.net/gml"
             xmlns:xlink="http://www.w3.org/1999/xlink">
           <core:cityObjectMember><bldg:Building gml:id="b1">
             <bldg:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember>
               <gml:Polygon gml:id="poly1"><gml:exterior><gml:LinearRing gml:id="ring1">
                 <gml:posList>0 0 0 1 0 0 0 1 0 0 0 0</gml:posList>
               </gml:LinearRing></gml:exterior></gml:Polygon>
             </gml:surfaceMember></gml:MultiSurface></bldg:lod2MultiSurface>
           </bldg:Building></core:cityObjectMember>
         </core:CityModel>"#;
        let mut parser = Parser::new(CityGmlVersion::V2);
        parser
            .parse(xml.as_bytes(), &Url::parse("file:///test.gml").unwrap())
            .unwrap();
        let ParserOutput { geom_registry, .. } = parser.finish();
        let node = geom_registry
            .get(&("file:///test.gml".to_string(), "poly1".to_string()))
            .expect("polygon registered under its GML 3.1 gml:id");
        let GeomNode::Resolved(_, ids) = node else {
            panic!("expected a resolved leaf");
        };
        assert_eq!(ids.faces[0].surface.as_deref(), Some("poly1"));
        assert_eq!(ids.faces[0].rings, vec![Some("ring1".to_string())]);
    }

    #[test]
    fn ring_gml_ids_captured_on_multisurface_member() {
        // The common PLATEAU shape: a surfaceMember Polygon with no gml:id of its
        // own, whose exterior LinearRing carries one. The member leaf keeps the ring
        // id with no surface id.
        let (geoms, _registry) = parse_one(
            r#"<bldg:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember>
                 <gml:Polygon><gml:exterior><gml:LinearRing gml:id="ring1">
                   <gml:posList>0 0 0 1 0 0 0 1 0 0 0 0</gml:posList>
                 </gml:LinearRing></gml:exterior></gml:Polygon>
               </gml:surfaceMember></gml:MultiSurface></bldg:lod2MultiSurface>"#,
        );
        let GeomNode::Unresolved(container) = geoms[0].node.as_ref() else {
            panic!("expected an unresolved container");
        };
        let GeomNode::Resolved(_, ids) = &container.members[0].1 else {
            panic!("expected a resolved member leaf");
        };
        assert_eq!(ids.faces.len(), 1);
        assert_eq!(ids.faces[0].surface, None);
        assert_eq!(ids.faces[0].rings, vec![Some("ring1".to_string())]);
    }

    #[test]
    fn curve_line_string_segments_join_into_line_string() {
        let (geoms, registry) = parse_one(
            r#"<core:lod0MultiCurve><gml:MultiCurve><gml:curveMember>
                 <gml:Curve><gml:segments>
                   <gml:LineStringSegment><gml:posList>0 0 0 1 0 0</gml:posList></gml:LineStringSegment>
                   <gml:LineStringSegment><gml:posList>1 0 0 1 1 0</gml:posList></gml:LineStringSegment>
                 </gml:segments></gml:Curve>
               </gml:curveMember></gml:MultiCurve></core:lod0MultiCurve>"#,
        );
        let geometry = resolve_root_bare(&geoms[0].node, &registry).unwrap();
        match only_member(&geometry) {
            Euclidean3DGeometry::LineString(ls) => assert_eq!(
                ls.coords(),
                &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]]
            ),
            other => panic!("expected LineString, got {other:?}"),
        }
    }

    #[test]
    fn curve_with_arc_segment_is_skipped() {
        let (geoms, registry) = parse_one(
            r#"<core:lod0MultiCurve><gml:MultiCurve><gml:curveMember>
                 <gml:Curve><gml:segments>
                   <gml:LineStringSegment><gml:posList>0 0 0 1 0 0</gml:posList></gml:LineStringSegment>
                   <gml:Arc><gml:posList>1 0 0 2 1 0 3 0 0</gml:posList></gml:Arc>
                 </gml:segments></gml:Curve>
               </gml:curveMember></gml:MultiCurve></core:lod0MultiCurve>"#,
        );
        // The MultiCurve survives but its sole Curve member is dropped.
        assert_eq!(
            collection_len(&resolve_root_bare(&geoms[0].node, &registry).unwrap()),
            0
        );
    }
}
