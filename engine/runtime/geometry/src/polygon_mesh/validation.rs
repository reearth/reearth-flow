use std::collections::BTreeSet;

use super::{PolygonMesh2D, PolygonMesh3D, PolygonMesh3DData};
use crate::coordinate::CoordinateFrame;
use crate::index::IndexBuffer;
use crate::line_string::{LineString2D, LineString3D};
use crate::ops::triangulation::Cache;
use crate::point::Point2D;
use crate::predicates::surface_intersection::{
    FaceConflict2D, face_overlap_conflicts_2d, intersecting_faces_3d,
};
use crate::predicates::view::AreaView;
use crate::predicates::view3d::TriangleSet;
use crate::validation_next::{
    DegenerateThresholds, EdgeOrientation, FaceOrientation, FaceTopology, Validate,
    ValidationParams, ValidationReport, ValidationType, check_chain_simple_2d,
    check_chain_simple_3d, check_degenerate_ring_2d, check_degenerate_ring_3d,
    check_duplicate_points, check_finite_2d, check_finite_3d, check_finite_elevation,
    check_holes_in_exterior_2d, check_holes_in_exterior_3d_with, check_interior_connected_2d,
    check_interior_connected_3d, check_ring_orientation_2d, check_ring_pair_2d, check_ring_pair_3d,
    check_too_few_points_2d, check_too_few_points_3d, check_unclosed_ring_2d,
    check_unclosed_ring_3d, open_ring, tetra_volume_6x,
};
use crate::{Euclidean2DGeometry, Euclidean3DGeometry, Geometry};

use super::faces::{for_each_face_coords, for_each_ring, ring_coords};

/// Report a [`ValidationType::SelfIntersection`] problem for every face whose
/// rings are not simple or cross each other. Shared by the 2D and 3D meshes;
/// `csr` is the mesh's `(face_indices, face_offsets, interior_offsets)`, and
/// `check_ring` / `check_pair` are the dimension-specific detectors.
fn check_mesh_ring_self_intersections<const N: usize>(
    frame: &CoordinateFrame,
    vertices: &[[f64; N]],
    csr: (&IndexBuffer<1>, &IndexBuffer<1>, &IndexBuffer<1>),
    check_ring: impl Fn(&CoordinateFrame, &[[f64; N]], &mut ValidationReport),
    check_pair: impl Fn(&CoordinateFrame, &[[f64; N]], &[[f64; N]], &mut ValidationReport),
    report: &mut ValidationReport,
) {
    for_each_face_coords(vertices, csr.0, csr.1, csr.2, |rings| {
        for ring in rings {
            check_ring(frame, ring, report);
        }
        for i in 0..rings.len() {
            for j in (i + 1)..rings.len() {
                check_pair(frame, &rings[i], &rings[j], report);
            }
        }
    });
}

/// Report a [`ValidationType::TooFewPoints`] problem for every face ring with
/// fewer than four (closed-ring) vertices. Shared by the 2D and 3D meshes;
/// `push` is the dimension-specific leaf check.
fn check_mesh_too_few_points<const N: usize>(
    frame: &CoordinateFrame,
    vertices: &[[f64; N]],
    face_indices: &IndexBuffer<1>,
    face_offsets: &IndexBuffer<1>,
    interior_offsets: &IndexBuffer<1>,
    push: impl Fn(&CoordinateFrame, &[[f64; N]], bool, &mut ValidationReport),
    report: &mut ValidationReport,
) {
    for_each_ring(
        face_indices,
        face_offsets,
        interior_offsets,
        |ring, _, _| {
            if ring.len() < 4 {
                push(frame, &ring_coords(vertices, ring), true, report);
            }
        },
    );
}

/// Report a [`ValidationType::UnclosedRing`] problem for every face ring whose
/// first and last vertices differ. Shared by the 2D and 3D meshes; `push` is the
/// dimension-specific leaf check.
fn check_mesh_unclosed_rings<const N: usize>(
    frame: &CoordinateFrame,
    vertices: &[[f64; N]],
    face_indices: &IndexBuffer<1>,
    face_offsets: &IndexBuffer<1>,
    interior_offsets: &IndexBuffer<1>,
    push: impl Fn(&CoordinateFrame, &[[f64; N]], &mut ValidationReport),
    report: &mut ValidationReport,
) {
    for_each_ring(
        face_indices,
        face_offsets,
        interior_offsets,
        |ring, _, _| {
            // Only materialize the coords when the endpoints actually differ.
            if let (Some(&first), Some(&last)) = (ring.first(), ring.last())
                && vertices[first as usize] != vertices[last as usize]
            {
                push(frame, &ring_coords(vertices, ring), report);
            }
        },
    );
}

impl PolygonMesh3DData {
    /// Report a [`ValidationType::TooFewPoints`] problem for every face ring with
    /// fewer than four (closed-ring) vertices. Shared by the [`PolygonMesh3D`]
    /// leaf and [`Solid`](crate::solid::Solid) shells, which supply the frame.
    pub(crate) fn check_too_few_points(
        &self,
        frame: &CoordinateFrame,
        report: &mut ValidationReport,
    ) {
        check_mesh_too_few_points(
            frame,
            &self.vertices,
            &self.face_indices,
            &self.face_offsets,
            &self.interior_offsets,
            check_too_few_points_3d,
            report,
        );
    }

    /// Report a [`ValidationType::UnclosedRing`] problem for every face ring whose
    /// first and last vertices differ. Shared by the [`PolygonMesh3D`] leaf and
    /// [`Solid`](crate::solid::Solid) shells, which supply the frame.
    pub(crate) fn check_unclosed_rings(
        &self,
        frame: &CoordinateFrame,
        report: &mut ValidationReport,
    ) {
        check_mesh_unclosed_rings(
            frame,
            &self.vertices,
            &self.face_indices,
            &self.face_offsets,
            &self.interior_offsets,
            check_unclosed_ring_3d,
            report,
        );
    }

    /// Report a [`ValidationType::Orientation`] problem for face rings that wind
    /// inconsistently across a shared edge (cross-face) or for a hole that fails to
    /// wind opposite its own face's exterior (per-face). Shared by the
    /// [`PolygonMesh3D`] leaf and [`Solid`](crate::solid::Solid) shells.
    pub(crate) fn check_orientation(&self, frame: &CoordinateFrame, report: &mut ValidationReport) {
        let mut edges = EdgeOrientation::new();
        let mut faces = FaceOrientation::new();
        // The per-face hole check only fires when some face has a hole; skip its
        // per-ring coord materialization and normal entirely otherwise.
        let has_holes = self.interior_offsets.len() != 0;
        for_each_ring(
            &self.face_indices,
            &self.face_offsets,
            &self.interior_offsets,
            |ring, _, is_exterior| {
                edges.check_ring(frame, &self.vertices, ring, report);
                if has_holes {
                    faces.check_ring(
                        frame,
                        &ring_coords(&self.vertices, ring),
                        is_exterior,
                        report,
                    );
                }
            },
        );
    }

    /// Report a [`ValidationType::SelfIntersection`] problem for every face
    /// whose rings are not simple or cross each other. Shared by the
    /// [`PolygonMesh3D`] leaf and [`Solid`](crate::solid::Solid) shells, which
    /// supply the frame.
    pub(crate) fn check_ring_self_intersections(
        &self,
        frame: &CoordinateFrame,
        report: &mut ValidationReport,
    ) {
        check_mesh_ring_self_intersections(
            frame,
            &self.vertices,
            (
                &self.face_indices,
                &self.face_offsets,
                &self.interior_offsets,
            ),
            check_chain_simple_3d,
            check_ring_pair_3d,
            report,
        );
    }

    /// Report an [`ValidationType::InteriorRingContainment`] problem for every
    /// face hole outside its own face's exterior ring. Shared by the
    /// [`PolygonMesh3D`] leaf and [`Solid`](crate::solid::Solid) shells.
    pub(crate) fn check_interior_ring_containment(
        &self,
        frame: &CoordinateFrame,
        report: &mut ValidationReport,
    ) {
        // The frame's orientation frame, resolved at most once for the whole
        // mesh.
        let orientation = std::cell::OnceCell::new();
        for_each_face_coords(
            &self.vertices,
            &self.face_indices,
            &self.face_offsets,
            &self.interior_offsets,
            |rings| {
                if rings.len() > 1 {
                    check_holes_in_exterior_3d_with(
                        frame,
                        &orientation,
                        &rings[0],
                        rings[1..].iter().map(|hole| hole.as_slice()),
                        report,
                    );
                }
            },
        );
    }

    /// Report a [`ValidationType::InteriorConnectivity`] problem for every face
    /// whose rings touch so that its interior falls apart.
    pub(crate) fn check_interior_connectivity(
        &self,
        frame: &CoordinateFrame,
        report: &mut ValidationReport,
    ) {
        for_each_face_coords(
            &self.vertices,
            &self.face_indices,
            &self.face_offsets,
            &self.interior_offsets,
            |rings| {
                if rings.len() > 1 {
                    let rings: Vec<&[[f64; 3]]> = rings.iter().map(Vec::as_slice).collect();
                    check_interior_connected_3d(frame, &rings, report);
                }
            },
        );
    }

    /// Report a [`ValidationType::Degenerate`] problem for every face ring
    /// that is degenerate under `thresholds`. Shared by the [`PolygonMesh3D`]
    /// leaf and [`Solid`](crate::solid::Solid) shells.
    pub(crate) fn check_degenerate_rings(
        &self,
        frame: &CoordinateFrame,
        thresholds: &DegenerateThresholds,
        report: &mut ValidationReport,
    ) {
        for_each_ring(
            &self.face_indices,
            &self.face_offsets,
            &self.interior_offsets,
            |ring, _, _| {
                check_degenerate_ring_3d(
                    frame,
                    &ring_coords(&self.vertices, ring),
                    thresholds,
                    report,
                );
            },
        );
    }

    /// Report a [`ValidationType::SelfIntersection`] problem for every face
    /// that intersects another face of this mesh beyond shared corners and
    /// edges, through the triangulated surface. The position is the offending
    /// face's exterior ring.
    pub(crate) fn check_face_intersections(
        &self,
        frame: &CoordinateFrame,
        report: &mut ValidationReport,
    ) {
        let mut cache = Cache::new();
        let set = TriangleSet::from_polygon_mesh_data(self, &mut cache);
        let conflicts = intersecting_faces_3d(&[&set]);
        let faces: BTreeSet<usize> = conflicts.into_iter().map(|(_, face)| face).collect();
        self.push_face_exteriors(frame, &faces, report);
    }

    /// Push the exterior ring of each listed face (by CSR face order) as a
    /// LineString position.
    pub(crate) fn push_face_exteriors(
        &self,
        frame: &CoordinateFrame,
        faces: &BTreeSet<usize>,
        report: &mut ValidationReport,
    ) {
        if faces.is_empty() {
            return;
        }
        let mut face = usize::MAX;
        for_each_ring(
            &self.face_indices,
            &self.face_offsets,
            &self.interior_offsets,
            |ring, _, is_exterior| {
                if is_exterior {
                    face = face.wrapping_add(1);
                    if faces.contains(&face) {
                        report.push(Geometry::Euclidean3D(Euclidean3DGeometry::LineString(
                            LineString3D::from_coords(
                                frame.clone(),
                                ring.iter().map(|&i| self.vertices[i as usize]),
                            ),
                        )));
                    }
                }
            },
        );
    }

    /// The face-adjacency topology of this mesh, one face per polygon (a face's
    /// hole rings belong to the same face).
    pub(crate) fn topology(&self) -> FaceTopology {
        let mut topology = FaceTopology::new();
        let mut face = usize::MAX;
        for_each_ring(
            &self.face_indices,
            &self.face_offsets,
            &self.interior_offsets,
            |ring, _, is_exterior| {
                if is_exterior {
                    face = face.wrapping_add(1);
                }
                topology.add_ring(face, ring);
            },
        );
        topology
    }

    /// Whether the mesh admits a consistent orientation (see
    /// [`ValidationType::Orientable`]).
    pub(crate) fn is_orientable(&self) -> bool {
        self.topology().is_orientable()
    }

    /// Whether every edge is shared by exactly two faces: a watertight closed
    /// 2-manifold.
    pub(crate) fn is_closed_manifold(&self) -> bool {
        self.topology().is_closed_manifold()
    }

    /// Report the edges that keep this mesh from being a watertight closed
    /// 2-manifold (see [`ValidationType::ShellManifold`]).
    pub(crate) fn report_non_manifold_edges(
        &self,
        frame: &CoordinateFrame,
        report: &mut ValidationReport,
    ) {
        self.topology()
            .report_non_manifold_edges(frame, &self.vertices, report);
    }

    /// Whether the faces form a single connected component through shared edges.
    pub(crate) fn is_connected(&self) -> bool {
        self.topology().is_connected()
    }

    /// The number of groups of faces connected through shared edges.
    pub(crate) fn connected_component_count(&self) -> usize {
        self.topology().connected_component_count()
    }

    /// The signed volume enclosed by this mesh, taken as a closed surface: each
    /// face is fan-triangulated and its tetrahedra summed. Positive = outward
    /// normals. Meaningful only once the mesh is a closed, oriented shell.
    pub(crate) fn signed_volume(&self) -> f64 {
        let mut acc = 0.0;
        self.for_each_tetra_volume_6x([0.0; 3], |_, volume| acc += volume);
        acc / 6.0
    }

    /// Fan-triangulate every face and hand `f` each triangle's face index and
    /// [`tetra_volume_6x`] from `apex`. A hole's triangles belong to its face.
    pub(crate) fn for_each_tetra_volume_6x(&self, apex: [f64; 3], mut f: impl FnMut(usize, f64)) {
        let mut face = usize::MAX;
        for_each_ring(
            &self.face_indices,
            &self.face_offsets,
            &self.interior_offsets,
            |ring, _, is_exterior| {
                if is_exterior {
                    face = face.wrapping_add(1);
                }
                // Drop the closing vertex so the fan uses only distinct corners.
                let ring = open_ring(ring);
                if ring.len() < 3 {
                    return;
                }
                let p0 = self.vertices[ring[0] as usize];
                for k in 1..ring.len() - 1 {
                    let p1 = self.vertices[ring[k] as usize];
                    let p2 = self.vertices[ring[k + 1] as usize];
                    f(face, tetra_volume_6x(apex, p0, p1, p2));
                }
            },
        );
    }
}

/// The checks that apply to a 2D polygon mesh.
const POLYGON_MESH_2D_CHECKS: [ValidationType; 9] = [
    ValidationType::Finite,
    ValidationType::TooFewPoints,
    ValidationType::UnclosedRing,
    ValidationType::SelfIntersection,
    ValidationType::InteriorRingContainment,
    ValidationType::InteriorConnectivity,
    ValidationType::Degenerate,
    ValidationType::DuplicatePoints,
    ValidationType::Orientation,
];

/// The checks that apply to a 3D polygon mesh: the 2D set plus `Orientable`.
const POLYGON_MESH_3D_CHECKS: [ValidationType; 10] = [
    ValidationType::Finite,
    ValidationType::TooFewPoints,
    ValidationType::UnclosedRing,
    ValidationType::SelfIntersection,
    ValidationType::InteriorRingContainment,
    ValidationType::InteriorConnectivity,
    ValidationType::Degenerate,
    ValidationType::DuplicatePoints,
    ValidationType::Orientation,
    ValidationType::Orientable,
];

impl Validate for PolygonMesh2D {
    fn applicable_checks(&self) -> &'static [ValidationType] {
        &POLYGON_MESH_2D_CHECKS
    }

    fn check_finite(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            check_finite_elevation(
                self.z,
                || Geometry::Euclidean2D(Euclidean2DGeometry::PolygonMesh(Box::new(self.clone()))),
                r,
            );
            check_finite_2d(&self.frame, &self.vertices, r);
        })
    }

    fn check_too_few_points(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            check_mesh_too_few_points(
                &self.frame,
                &self.vertices,
                &self.face_indices,
                &self.face_offsets,
                &self.interior_offsets,
                check_too_few_points_2d,
                r,
            );
        })
    }

    fn check_unclosed_ring(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            check_mesh_unclosed_rings(
                &self.frame,
                &self.vertices,
                &self.face_indices,
                &self.face_offsets,
                &self.interior_offsets,
                check_unclosed_ring_2d,
                r,
            );
        })
    }

    fn check_orientation(&self, _params: &ValidationParams) -> ValidationReport {
        // Each face's exterior ring must wind counter-clockwise, its holes
        // clockwise, in canonical orientation (after applying the frame's
        // orientation sign). An undeterminable frame skips the check.
        ValidationReport::ran(|r| {
            let Ok(sign) = self.frame.orientation_sign() else {
                return;
            };
            for_each_ring(
                &self.face_indices,
                &self.face_offsets,
                &self.interior_offsets,
                |ring, _, is_exterior| {
                    let coords = ring_coords(&self.vertices, ring);
                    check_ring_orientation_2d(&self.frame, sign, &coords, is_exterior, r);
                },
            );
        })
    }

    fn check_duplicate_points(&self, params: &ValidationParams) -> ValidationReport {
        // A shared vertex pool should hold no coincident vertices; elevation is
        // not considered.
        ValidationReport::ran(|r| {
            check_duplicate_points(&self.frame, self.vertices.iter().copied(), params, r)
        })
    }

    fn check_self_intersection(&self, _params: &ValidationParams) -> ValidationReport {
        // Per-face ring simplicity plus the global face-vs-face overlap scan.
        ValidationReport::ran(|r| {
            check_mesh_ring_self_intersections(
                &self.frame,
                &self.vertices,
                (
                    &self.face_indices,
                    &self.face_offsets,
                    &self.interior_offsets,
                ),
                check_chain_simple_2d,
                check_ring_pair_2d,
                r,
            );
            let view = AreaView::from_polygon_mesh(self);
            face_overlap_conflicts_2d(&view, |conflict| match conflict {
                FaceConflict2D::Crossing(p) => {
                    r.push(Geometry::Euclidean2D(Euclidean2DGeometry::Point(
                        Point2D::new(self.frame.clone(), p),
                    )));
                }
                FaceConflict2D::Contained { face } => {
                    let coords: Vec<[f64; 2]> = view.face(face).exterior().coords().collect();
                    r.push(Geometry::Euclidean2D(Euclidean2DGeometry::LineString(
                        LineString2D::from_coords(self.frame.clone(), coords),
                    )));
                }
            });
        })
    }

    fn check_interior_ring_containment(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            for_each_face_coords(
                &self.vertices,
                &self.face_indices,
                &self.face_offsets,
                &self.interior_offsets,
                |rings| {
                    if rings.len() > 1 {
                        check_holes_in_exterior_2d(
                            &self.frame,
                            &rings[0],
                            rings[1..].iter().map(|hole| hole.as_slice()),
                            r,
                        );
                    }
                },
            );
        })
    }

    fn check_interior_connectivity(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            for_each_face_coords(
                &self.vertices,
                &self.face_indices,
                &self.face_offsets,
                &self.interior_offsets,
                |rings| {
                    if rings.len() > 1 {
                        let rings: Vec<&[[f64; 2]]> = rings.iter().map(Vec::as_slice).collect();
                        check_interior_connected_2d(&self.frame, &rings, r);
                    }
                },
            );
        })
    }

    fn check_degenerate(&self, params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            for_each_ring(
                &self.face_indices,
                &self.face_offsets,
                &self.interior_offsets,
                |ring, _, _| {
                    check_degenerate_ring_2d(
                        &self.frame,
                        &ring_coords(&self.vertices, ring),
                        &params.degenerate,
                        r,
                    );
                },
            );
        })
    }
}

impl Validate for PolygonMesh3D {
    fn applicable_checks(&self) -> &'static [ValidationType] {
        &POLYGON_MESH_3D_CHECKS
    }

    fn unit_kind(&self) -> crate::coordinate::UnitKind {
        self.frame.unit_kind()
    }

    fn check_finite(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            check_finite_3d(&self.frame, self.data.vertices().iter().copied(), r)
        })
    }

    fn check_too_few_points(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| self.data.check_too_few_points(&self.frame, r))
    }

    fn check_unclosed_ring(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| self.data.check_unclosed_rings(&self.frame, r))
    }

    fn check_orientation(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| self.data.check_orientation(&self.frame, r))
    }

    fn check_orientable(&self, _params: &ValidationParams) -> ValidationReport {
        // A non-orientable mesh has no valid winding; report the whole mesh.
        ValidationReport::ran(|r| {
            if !self.data.is_orientable() {
                r.push(Geometry::Euclidean3D(Euclidean3DGeometry::PolygonMesh(
                    Box::new(self.clone()),
                )));
            }
        })
    }

    fn check_duplicate_points(&self, params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            check_duplicate_points(&self.frame, self.data.vertices().iter().copied(), params, r)
        })
    }

    fn check_self_intersection(&self, _params: &ValidationParams) -> ValidationReport {
        // Per-face ring simplicity (exact, frame-agnostic) plus the global
        // face-vs-face surface scan. The surface scan triangulates each face, and
        // triangulation on angular-unit coordinates is unreliable, so it is
        // skipped there; the ring checks still run.
        ValidationReport::ran(|r| {
            self.data.check_ring_self_intersections(&self.frame, r);
            if self.frame.has_linear_units() {
                self.data.check_face_intersections(&self.frame, r);
            }
        })
    }

    fn check_interior_ring_containment(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| self.data.check_interior_ring_containment(&self.frame, r))
    }

    fn check_interior_connectivity(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| self.data.check_interior_connectivity(&self.frame, r))
    }

    fn check_degenerate(&self, params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            self.data
                .check_degenerate_rings(&self.frame, &params.degenerate, r)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polygon_mesh::{PolygonMesh2D, PolygonMesh3D};
    use crate::validation_next::{ValidationParams, ValidationResult, validate_one};
    use pretty_assertions::assert_eq;

    fn quad_verts() -> Vec<[f64; 3]> {
        vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ]
    }

    fn quad_verts_2d() -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
    }

    // Each helper runs just `check` (and its prerequisites) on the mesh, not the
    // leaf's other, still-unimplemented checks.
    fn is_success<T: Validate>(m: &T, check: ValidationType) -> bool {
        validate_one(m, check, &ValidationParams::default()) == ValidationResult::Success
    }

    fn failure_count<T: Validate>(m: &T, check: ValidationType) -> usize {
        match validate_one(m, check, &ValidationParams::default()) {
            ValidationResult::Failed(positions) => positions.len(),
            other => panic!("expected {check} to fail, got {other:?}"),
        }
    }

    /// A box pierced by a square hole: top and bottom faces carry a hole ring,
    /// and four inner walls line the hole. Builds the mesh from polygons.
    fn pierced_box() -> PolygonMesh3DData {
        use crate::polygon::PolygonBuilder3D;
        let frame = CoordinateFrame::Euclidean;
        let outer = |z: f64| [[0.0, 0.0, z], [4.0, 0.0, z], [4.0, 4.0, z], [0.0, 4.0, z]];
        let inner = |z: f64| [[1.0, 1.0, z], [3.0, 1.0, z], [3.0, 3.0, z], [1.0, 3.0, z]];
        let mut polys = Vec::new();
        for z in [0.0, 1.0] {
            polys.push(
                PolygonBuilder3D::new(frame.clone())
                    .set_exterior(outer(z))
                    .push_interior(inner(z))
                    .build()
                    .unwrap(),
            );
        }
        let wall = |a: [f64; 3], b: [f64; 3]| {
            PolygonBuilder3D::new(frame.clone())
                .set_exterior([a, b, [b[0], b[1], 1.0], [a[0], a[1], 1.0]])
                .build()
                .unwrap()
        };
        for ring in [outer(0.0), inner(0.0)] {
            for i in 0..4 {
                polys.push(wall(ring[i], ring[(i + 1) % 4]));
            }
        }
        PolygonMesh3DData::from_polygons(polys.iter())
    }

    #[test]
    fn pierced_box_is_a_closed_connected_manifold() {
        let mesh = pierced_box();
        assert!(mesh.is_closed_manifold());
        assert!(mesh.is_connected());
        assert_eq!(mesh.connected_component_count(), 1);
    }

    #[test]
    fn faces_meeting_only_at_a_corner_are_separate_components() {
        // Two squares touching at (1, 1, 0) only, and a third sharing an edge
        // with the first.
        let mesh = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [2.0, 1.0, 0.0],
                [2.0, 2.0, 0.0],
                [1.0, 2.0, 0.0],
                [-1.0, 0.0, 0.0],
                [-1.0, 1.0, 0.0],
            ],
            [vec![0u32, 1, 2, 3], vec![2, 4, 5, 6], vec![7, 0, 3, 8]],
        )
        .unwrap();
        assert_eq!(mesh.connected_component_count(), 2);
        assert!(!mesh.data().is_connected());
    }

    #[test]
    fn mesh_without_faces_has_no_component() {
        let mesh = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            Vec::new(),
            Vec::<Vec<u32>>::new(),
        )
        .unwrap();
        assert_eq!(mesh.connected_component_count(), 0);
    }

    #[test]
    fn closed_face_ring_is_valid() {
        // Ring stored closed (last index repeats the first).
        let m = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            quad_verts(),
            [[0u32, 1, 2, 3, 0]],
        )
        .unwrap();
        assert!(is_success(&m, ValidationType::UnclosedRing));
        assert!(is_success(&m, ValidationType::TooFewPoints));
    }

    #[test]
    fn open_face_ring_is_unclosed() {
        let m =
            PolygonMesh3D::from_parts(CoordinateFrame::Euclidean, quad_verts(), [[0u32, 1, 2, 3]])
                .unwrap();
        assert_eq!(failure_count(&m, ValidationType::UnclosedRing), 1);
    }

    #[test]
    fn short_face_ring_is_too_few_points() {
        // A closed but degenerate ring: [0,1,0] is only three stored coords.
        let m = PolygonMesh3D::from_parts(CoordinateFrame::Euclidean, quad_verts(), [[0u32, 1, 0]])
            .unwrap();
        assert_eq!(failure_count(&m, ValidationType::TooFewPoints), 1);
    }

    #[test]
    fn ccw_exterior_ring_is_oriented() {
        let m = PolygonMesh2D::from_parts(
            CoordinateFrame::Euclidean,
            quad_verts_2d(),
            [[0u32, 1, 2, 3, 0]],
        )
        .unwrap();
        assert!(is_success(&m, ValidationType::Orientation));
    }

    #[test]
    fn cw_exterior_ring_is_misoriented() {
        let m = PolygonMesh2D::from_parts(
            CoordinateFrame::Euclidean,
            quad_verts_2d(),
            [[0u32, 3, 2, 1, 0]],
        )
        .unwrap();
        assert_eq!(failure_count(&m, ValidationType::Orientation), 1);
    }

    #[test]
    fn coherent_3d_faces_are_oriented() {
        // Two triangular faces sharing edge 0-2 in opposite directions.
        let m = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            quad_verts(),
            [[0u32, 1, 2, 0], [0, 2, 3, 0]],
        )
        .unwrap();
        assert!(is_success(&m, ValidationType::Orientation));
    }

    #[test]
    fn incoherent_3d_faces_are_misoriented() {
        // Both faces traverse the shared 0-2 edge as 2->0.
        let m = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            quad_verts(),
            [[0u32, 1, 2, 0], [0, 3, 2, 0]],
        )
        .unwrap();
        assert_eq!(failure_count(&m, ValidationType::Orientation), 1);
    }

    /// A one-face mesh: CCW exterior square in z = 0 with one hole.
    fn face_with_hole(hole: Vec<[f64; 3]>) -> PolygonMesh3D {
        let exterior = [
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
            [0.0, 0.0, 0.0],
        ];
        let poly =
            crate::polygon::Polygon3D::from_rings(CoordinateFrame::Euclidean, exterior, vec![hole]);
        PolygonMesh3D::from_polygons(CoordinateFrame::Euclidean, [&poly]).unwrap()
    }

    #[test]
    fn face_hole_opposite_exterior_is_oriented() {
        // CW hole opposes the CCW exterior: valid.
        let m = face_with_hole(vec![
            [1.0, 1.0, 0.0],
            [1.0, 2.0, 0.0],
            [2.0, 2.0, 0.0],
            [2.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ]);
        assert!(is_success(&m, ValidationType::Orientation));
    }

    /// A one-face mesh in EPSG:6668 (lat, lon degrees, z metres): a footprint
    /// about 10 m across draped 1 cm one way, holding a hole draped 1 cm the
    /// other way, so the raw 3D normals follow the tilt rather than the winding.
    fn draped_face_in_degrees(hole_reversed: bool) -> PolygonMesh3D {
        let square = |o: [f64; 2], s: f64, tilt: f64| -> Vec<[f64; 3]> {
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]]
                .into_iter()
                .map(|[u, v]| [o[0] + u * s, o[1] + v * s, tilt * u])
                .collect()
        };
        let (o, s) = ([35.68, 139.76], 0.0001);
        let mut hole = square([o[0] + s / 4.0, o[1] + s / 4.0], s / 2.0, -0.01);
        if hole_reversed {
            hole.reverse();
        }
        let frame = CoordinateFrame::Crs(crate::coordinate::EpsgCode::new(6668));
        let poly =
            crate::polygon::Polygon3D::from_rings(frame.clone(), square(o, s, 0.01), vec![hole]);
        PolygonMesh3D::from_polygons(frame, [&poly]).unwrap()
    }

    #[test]
    fn draped_face_hole_in_degrees_opposite_its_exterior_is_oriented() {
        assert!(is_success(
            &draped_face_in_degrees(true),
            ValidationType::Orientation
        ));
    }

    #[test]
    fn draped_face_hole_in_degrees_winding_like_its_exterior_is_misoriented() {
        assert_eq!(
            failure_count(&draped_face_in_degrees(false), ValidationType::Orientation),
            1
        );
    }

    /// A one-face mesh in EPSG:6668 whose flat exterior about 11 m across at
    /// `(lat, lon)` holds `hole`, given in metres from that corner (north,
    /// east, up).
    fn face_in_degrees(o: (f64, f64), hole: &[[f64; 3]]) -> PolygonMesh3D {
        let (m_lat, m_lon) = (111_320.0, 111_320.0 * o.0.to_radians().cos());
        let at = |[n, e, z]: [f64; 3]| [o.0 + n / m_lat, o.1 + e / m_lon, z];
        let exterior: Vec<[f64; 3]> = [
            [0.0, 0.0, 0.0],
            [11.0, 0.0, 0.0],
            [11.0, 11.0, 0.0],
            [0.0, 11.0, 0.0],
            [0.0, 0.0, 0.0],
        ]
        .into_iter()
        .map(at)
        .collect();
        let hole: Vec<[f64; 3]> = hole.iter().copied().map(at).collect();
        let frame = CoordinateFrame::Crs(crate::coordinate::EpsgCode::new(6668));
        let poly = crate::polygon::Polygon3D::from_rings(frame.clone(), exterior, vec![hole]);
        PolygonMesh3D::from_polygons(frame, [&poly]).unwrap()
    }

    #[test]
    fn face_hole_perpendicular_to_its_exterior_is_misoriented() {
        // An upright hole in a flat face: its winding relative to the face
        // cannot be confirmed, so it is reported either way round.
        let mut upright = vec![
            [1.0, 2.0, 0.5],
            [2.0, 2.0, 0.5],
            [2.0, 2.0, 1.5],
            [1.0, 2.0, 1.5],
            [1.0, 2.0, 0.5],
        ];
        for _ in 0..2 {
            let m = face_with_hole(upright.clone());
            assert!(is_success(&m, ValidationType::Degenerate));
            assert_eq!(failure_count(&m, ValidationType::Orientation), 1);
            upright.reverse();
        }
    }

    #[test]
    fn face_beyond_the_latitude_limit_is_misoriented() {
        // At 89.5 degrees orientation cannot be judged in degrees, so the
        // hole is reported either way round (reproject to judge it).
        let mut hole = vec![
            [2.0, 2.0, 0.0],
            [4.0, 2.0, 0.0],
            [4.0, 4.0, 0.0],
            [2.0, 4.0, 0.0],
            [2.0, 2.0, 0.0],
        ];
        for _ in 0..2 {
            let m = face_in_degrees((89.5, 20.0), &hole);
            assert!(is_success(&m, ValidationType::Degenerate));
            assert_eq!(failure_count(&m, ValidationType::Orientation), 1);
            hole.reverse();
        }
        // The same face at 60 degrees is judged by its winding: this hole
        // winds like its exterior, and reversed it passes.
        assert_eq!(
            failure_count(
                &face_in_degrees((60.0, 20.0), &hole),
                ValidationType::Orientation
            ),
            1
        );
        hole.reverse();
        assert!(is_success(
            &face_in_degrees((60.0, 20.0), &hole),
            ValidationType::Orientation
        ));
    }

    #[test]
    fn face_collinear_hole_in_degrees_is_degenerate_and_orientation_unvalidated() {
        // Collinear in metres, so in stored degrees its Newell sum is noise.
        let collinear = [
            [2.0, 2.0, 0.0],
            [3.0, 4.0, 1.0],
            [5.0, 8.0, 3.0],
            [4.0, 6.0, 2.0],
            [2.0, 2.0, 0.0],
        ];
        let m = face_in_degrees((35.68, 139.76), &collinear);
        assert_eq!(failure_count(&m, ValidationType::Degenerate), 1);
        assert_eq!(
            validate_one(
                &m,
                ValidationType::Orientation,
                &ValidationParams::default()
            ),
            ValidationResult::Unvalidated
        );
    }

    #[test]
    fn face_hole_winding_like_exterior_is_misoriented() {
        // CCW hole winds like the exterior (not opposite): one problem.
        let m = face_with_hole(vec![
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
            [2.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
            [1.0, 1.0, 0.0],
        ]);
        assert_eq!(failure_count(&m, ValidationType::Orientation), 1);
    }

    #[test]
    fn shared_edge_2d_faces_are_not_self_intersecting() {
        let m = PolygonMesh2D::from_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0],
                [1.0, 0.0],
                [1.0, 1.0],
                [0.0, 1.0],
                [2.0, 0.0],
                [2.0, 1.0],
            ],
            [[0u32, 1, 2, 3, 0], [1, 4, 5, 2, 1]],
        )
        .unwrap();
        assert!(is_success(&m, ValidationType::SelfIntersection));
    }

    #[test]
    fn crossing_2d_faces_self_intersect_at_a_point() {
        let m = PolygonMesh2D::from_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0],
                [2.0, 0.0],
                [2.0, 2.0],
                [0.0, 2.0],
                [1.0, 1.0],
                [3.0, 1.0],
                [3.0, 3.0],
                [1.0, 3.0],
            ],
            [[0u32, 1, 2, 3, 0], [4, 5, 6, 7, 4]],
        )
        .unwrap();
        assert!(failure_count(&m, ValidationType::SelfIntersection) >= 1);
    }

    #[test]
    fn face_inside_another_2d_face_self_intersects() {
        let m = PolygonMesh2D::from_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0],
                [4.0, 0.0],
                [4.0, 4.0],
                [0.0, 4.0],
                [1.0, 1.0],
                [2.0, 1.0],
                [2.0, 2.0],
                [1.0, 2.0],
            ],
            [[0u32, 1, 2, 3, 0], [4, 5, 6, 7, 4]],
        )
        .unwrap();
        let positions: Vec<crate::Geometry> = match validate_one(
            &m,
            ValidationType::SelfIntersection,
            &ValidationParams::default(),
        ) {
            ValidationResult::Failed(issues) => issues.into_iter().map(|i| i.position).collect(),
            other => panic!("expected a failure, got {other:?}"),
        };
        // The contained face is reported as its exterior ring.
        assert!(positions.iter().any(|p| matches!(
            p,
            crate::Geometry::Euclidean2D(crate::Euclidean2DGeometry::LineString(_))
        )));
    }

    #[test]
    fn bowtie_2d_face_ring_self_intersects() {
        let m = PolygonMesh2D::from_parts(
            CoordinateFrame::Euclidean,
            vec![[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]],
            [[0u32, 1, 2, 3, 0]],
        )
        .unwrap();
        assert!(failure_count(&m, ValidationType::SelfIntersection) >= 1);
    }

    #[test]
    fn mesh_2d_hole_outside_its_face_is_not_contained() {
        // One face with a hole ring lying outside the exterior.
        let m = PolygonMesh2D::from_raw_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0],
                [4.0, 0.0],
                [4.0, 4.0],
                [0.0, 4.0],
                [5.0, 5.0],
                [6.0, 5.0],
                [6.0, 6.0],
                [5.0, 6.0],
            ],
            vec![0, 1, 2, 3, 0, 4, 5, 6, 7, 4],
            vec![],
            vec![5],
        )
        .unwrap();
        assert_eq!(
            failure_count(&m, ValidationType::InteriorRingContainment),
            1
        );
    }

    #[test]
    fn mesh_2d_hole_inside_its_face_is_contained() {
        let m = PolygonMesh2D::from_raw_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0],
                [4.0, 0.0],
                [4.0, 4.0],
                [0.0, 4.0],
                [1.0, 1.0],
                [2.0, 1.0],
                [2.0, 2.0],
                [1.0, 2.0],
            ],
            vec![0, 1, 2, 3, 0, 4, 7, 6, 5, 4],
            vec![],
            vec![5],
        )
        .unwrap();
        assert!(is_success(&m, ValidationType::InteriorRingContainment));
    }

    #[test]
    fn zero_area_2d_face_ring_is_degenerate() {
        let m = PolygonMesh2D::from_parts(
            CoordinateFrame::Euclidean,
            vec![[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]],
            [[0u32, 1, 2, 0]],
        )
        .unwrap();
        assert_eq!(failure_count(&m, ValidationType::Degenerate), 1);
    }

    #[test]
    fn folded_3d_faces_sharing_an_edge_are_not_self_intersecting() {
        // Two wings folded along the shared 0-1 edge.
        let m = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [0.0, 4.0, 0.0],
                [0.0, -4.0, 4.0],
            ],
            [[0u32, 1, 2, 0], [1, 0, 3, 1]],
        )
        .unwrap();
        assert!(is_success(&m, ValidationType::SelfIntersection));
    }

    #[test]
    fn coplanar_overlapping_3d_faces_self_intersect() {
        // Two coplanar triangles on the same side of their shared edge.
        let m = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [0.0, 4.0, 0.0],
                [2.0, 4.0, 0.0],
            ],
            [[0u32, 1, 2, 0], [0, 1, 3, 0]],
        )
        .unwrap();
        assert_eq!(failure_count(&m, ValidationType::SelfIntersection), 2);
    }

    #[test]
    fn piercing_3d_face_self_intersects() {
        // The second face passes through the first away from any shared vertex.
        let m = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [0.0, 4.0, 0.0],
                [1.0, 1.0, -1.0],
                [1.0, 1.0, 1.0],
                [3.0, 3.0, 1.0],
            ],
            [[0u32, 1, 2, 0], [3, 4, 5, 3]],
        )
        .unwrap();
        assert_eq!(failure_count(&m, ValidationType::SelfIntersection), 2);
    }

    #[test]
    fn vertex_fan_3d_faces_are_not_self_intersecting() {
        // Two triangles sharing only vertex 0, bending apart.
        let m = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [0.0, 4.0, 0.0],
                [-4.0, 0.0, 1.0],
                [0.0, -4.0, 1.0],
            ],
            [[0u32, 1, 2, 0], [0, 3, 4, 0]],
        )
        .unwrap();
        assert!(is_success(&m, ValidationType::SelfIntersection));
    }

    #[test]
    fn mesh_3d_hole_outside_its_face_is_not_contained() {
        let m = face_with_hole(vec![
            [5.0, 5.0, 0.0],
            [5.0, 6.0, 0.0],
            [6.0, 6.0, 0.0],
            [6.0, 5.0, 0.0],
            [5.0, 5.0, 0.0],
        ]);
        assert_eq!(
            failure_count(&m, ValidationType::InteriorRingContainment),
            1
        );
    }

    #[test]
    fn mesh_3d_hole_inside_its_face_is_contained() {
        let m = face_with_hole(vec![
            [1.0, 1.0, 0.0],
            [1.0, 2.0, 0.0],
            [2.0, 2.0, 0.0],
            [2.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ]);
        assert!(is_success(&m, ValidationType::InteriorRingContainment));
    }

    #[test]
    fn zero_area_3d_face_ring_is_degenerate() {
        let m = PolygonMesh3D::from_parts(
            CoordinateFrame::Euclidean,
            vec![[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [2.0, 2.0, 2.0]],
            [[0u32, 1, 2, 0]],
        )
        .unwrap();
        assert_eq!(failure_count(&m, ValidationType::Degenerate), 1);
    }
}
