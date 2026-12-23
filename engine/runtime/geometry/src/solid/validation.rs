use std::cmp::Ordering;
use std::collections::BTreeSet;

use reearth_flow_common::union_find::Parity;
use serde::{Deserialize, Serialize};

use super::{Shell, Solid};
use crate::coordinate::CoordinateFrame;
use crate::line_string::LineString3D;
use crate::ops::triangulation::Cache;
use crate::polygon_mesh::PolygonMesh3D;
use crate::predicates::surface_intersection::intersecting_faces_3d;
use crate::predicates::view3d::TriangleSet;
use crate::triangular_mesh::TriangularMesh3D;
use crate::validation_next::{
    FaceTopology, IssuePart, Validate, ValidationParams, ValidationReport, ValidationType,
    check_degenerate_ring_3d, check_duplicate_points, check_edge_orientation_3d, check_finite_3d,
};
use crate::{Euclidean3DGeometry, Geometry};

impl Shell {
    /// Whether this shell admits a consistent orientation.
    fn is_orientable(&self) -> bool {
        match self {
            Shell::PolygonMesh(data) => data.is_orientable(),
            Shell::TriangularMesh(data) => data.is_orientable(),
        }
    }

    /// Report each face ring that winds inconsistently with a neighbour across a
    /// shared edge.
    fn check_orientation(&self, frame: &CoordinateFrame, report: &mut ValidationReport) {
        match self {
            Shell::PolygonMesh(data) => data.check_orientation(frame, report),
            Shell::TriangularMesh(data) => {
                check_edge_orientation_3d(frame, data.vertices(), data.triangles(), report)
            }
        }
    }

    /// Whether this shell is a watertight closed 2-manifold (every edge shared by
    /// exactly two faces).
    fn is_closed_manifold(&self) -> bool {
        match self {
            Shell::PolygonMesh(data) => data.is_closed_manifold(),
            Shell::TriangularMesh(data) => data.is_closed_manifold(),
        }
    }

    /// Report each edge that keeps this shell from being watertight: an edge with
    /// only one face beside it (a tear) or with more than two (a non-manifold seam).
    fn report_non_manifold_edges(&self, frame: &CoordinateFrame, report: &mut ValidationReport) {
        match self {
            Shell::PolygonMesh(data) => data.report_non_manifold_edges(frame, report),
            Shell::TriangularMesh(data) => data.report_non_manifold_edges(frame, report),
        }
    }

    /// Whether this shell is a single connected component through shared edges.
    fn is_connected(&self) -> bool {
        match self {
            Shell::PolygonMesh(data) => data.is_connected(),
            Shell::TriangularMesh(data) => data.is_connected(),
        }
    }

    /// The signed volume the shell encloses, taken as a closed surface; its sign
    /// follows the shell's orientation (positive = outward normals).
    fn signed_volume(&self) -> f64 {
        match self {
            Shell::PolygonMesh(data) => data.signed_volume(),
            Shell::TriangularMesh(data) => data.signed_volume(),
        }
    }

    /// The face-adjacency topology of the shell, one face per boundary face.
    fn topology(&self) -> FaceTopology {
        match self {
            Shell::PolygonMesh(data) => data.topology(),
            Shell::TriangularMesh(data) => data.topology(),
        }
    }

    /// Hand `f` the face index and the [`tetra_volume_6x`] from `apex` of each
    /// triangle of the shell's faces.
    ///
    /// [`tetra_volume_6x`]: crate::validation_next::tetra_volume_6x
    fn for_each_tetra_volume_6x(&self, apex: [f64; 3], f: impl FnMut(usize, f64)) {
        match self {
            Shell::PolygonMesh(data) => data.for_each_tetra_volume_6x(apex, f),
            Shell::TriangularMesh(data) => data.for_each_tetra_volume_6x(apex, f),
        }
    }

    /// The orientation of each face relative to the volume this shell encloses, in
    /// face order, in a frame of orientation `sign`. `None` when the shell is not one
    /// closed orientable surface or encloses no volume.
    ///
    /// Shared edges tell which faces wind alike, and the volume the shell encloses
    /// once they all do tells which way that is. No face normal is involved, so a
    /// face without area is judged like any other.
    fn face_orientations(&self, sign: f64) -> Option<Vec<FaceOrientation>> {
        let topology = self.topology();
        if !topology.is_closed_manifold() {
            return None;
        }
        let windings = topology.face_windings()?;
        let representative = windings.first()?.component;
        if windings.iter().any(|w| w.component != representative) {
            return None;
        }
        let apex = *self.vertices().first()?;
        let mut volume = 0.0;
        self.for_each_tetra_volume_6x(apex, |face, v| match windings[face].relation {
            Parity::Same => volume += v,
            Parity::Opposite => volume -= v,
        });
        let orientation = match (volume * sign).partial_cmp(&0.0)? {
            Ordering::Greater => FaceOrientation::Outward,
            Ordering::Less => FaceOrientation::Inward,
            Ordering::Equal => return None,
        };
        let orientations = windings.iter().map(|w| match w.relation {
            Parity::Same => orientation,
            Parity::Opposite => orientation.opposite(),
        });
        Some(orientations.collect())
    }

    /// The shell as a standalone geometry, for use as a problem position.
    fn to_geometry(&self, frame: &CoordinateFrame) -> Geometry {
        match self {
            Shell::PolygonMesh(data) => Geometry::Euclidean3D(Euclidean3DGeometry::PolygonMesh(
                Box::new(PolygonMesh3D::new(frame.clone(), data.clone())),
            )),
            Shell::TriangularMesh(data) => {
                Geometry::Euclidean3D(Euclidean3DGeometry::TriangularMesh(Box::new(
                    TriangularMesh3D::new(frame.clone(), data.clone()),
                )))
            }
        }
    }
}

/// The checks that apply to a solid. `InteriorRingContainment` does not apply: a
/// solid's interiors are void *shells*, not interior rings. `Orientable` and
/// `Orientation` are checked per shell; they are also the prerequisites that make
/// `ShellOrientation`'s signed-volume test meaningful.
const SOLID_CHECKS: [ValidationType; 12] = [
    ValidationType::Finite,
    ValidationType::TooFewPoints,
    ValidationType::UnclosedRing,
    ValidationType::SelfIntersection,
    ValidationType::Degenerate,
    ValidationType::DuplicatePoints,
    ValidationType::Orientation,
    ValidationType::Orientable,
    ValidationType::ShellManifold,
    ValidationType::ShellConnected,
    ValidationType::ShellOrientation,
    ValidationType::FaceOrientation,
];

/// The orientation of a face relative to the solid it bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FaceOrientation {
    /// Away from the solid's material. A face of a void shell faces outward when it
    /// is turned into the void.
    #[default]
    Outward,
    /// Into the solid's material.
    Inward,
}

impl FaceOrientation {
    fn opposite(self) -> Self {
        match self {
            FaceOrientation::Outward => FaceOrientation::Inward,
            FaceOrientation::Inward => FaceOrientation::Outward,
        }
    }
}

impl Solid {
    /// Each shell (exterior, then voids) of the solid.
    fn shells(&self) -> impl Iterator<Item = &Shell> {
        std::iter::once(self.exterior()).chain(self.interiors())
    }

    /// The orientation of each face, by its vertex order as stored, indexed as in
    /// [`IssuePart::Face`]. `None` when it cannot be told: a shell is not one closed
    /// orientable surface or encloses no volume, or the frame has no determinable
    /// orientation sign.
    fn face_orientations(&self) -> Option<Vec<FaceOrientation>> {
        let sign = f64::from(self.frame.orientation_sign().ok()?);
        let mut orientations = self.exterior().face_orientations(sign)?;
        for void in self.interiors() {
            // The solid's material lies outside a void shell.
            orientations.extend(
                void.face_orientations(sign)?
                    .into_iter()
                    .map(FaceOrientation::opposite),
            );
        }
        Some(orientations)
    }
}

// A solid validates by its shells' vertex pools. The indices refer into these
// vertices, so scanning each shell's pool covers the whole boundary.
impl Validate for Solid {
    fn applicable_checks(&self) -> &'static [ValidationType] {
        &SOLID_CHECKS
    }

    fn unit_kind(&self) -> crate::coordinate::UnitKind {
        self.frame.unit_kind()
    }

    fn check_finite(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                check_finite_3d(&self.frame, shell.vertices().iter().copied(), r);
            }
        })
    }

    fn check_too_few_points(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                // A triangle shell's faces always have three corners; only a
                // polygon shell can carry a degenerate ring.
                if let Shell::PolygonMesh(data) = shell {
                    data.check_too_few_points(&self.frame, r);
                }
            }
        })
    }

    fn check_unclosed_ring(&self, _params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                // A triangle shell's faces are implicitly closed; only a polygon
                // shell stores an explicit closing vertex.
                if let Shell::PolygonMesh(data) = shell {
                    data.check_unclosed_rings(&self.frame, r);
                }
            }
        })
    }

    fn check_duplicate_points(&self, params: &ValidationParams) -> ValidationReport {
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                check_duplicate_points(&self.frame, shell.vertices().iter().copied(), params, r);
            }
        })
    }

    fn check_orientation(&self, _params: &ValidationParams) -> ValidationReport {
        // Each shell must be consistently wound across its shared edges.
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                shell.check_orientation(&self.frame, r);
            }
        })
    }

    fn check_orientable(&self, _params: &ValidationParams) -> ValidationReport {
        // Each shell must admit a consistent orientation.
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                if !shell.is_orientable() {
                    r.push(shell.to_geometry(&self.frame));
                }
            }
        })
    }

    fn check_shell_manifold(&self, _params: &ValidationParams) -> ValidationReport {
        // Each shell must be a watertight closed 2-manifold. The positions are the
        // offending edges, which is what a repair has to act on.
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                if shell.is_closed_manifold() {
                    continue;
                }
                let before = r.0.len();
                shell.report_non_manifold_edges(&self.frame, r);
                if r.0.len() == before {
                    // A shell with no edges at all has none to point at, so the
                    // shell itself is the only position available.
                    r.push(shell.to_geometry(&self.frame));
                }
            }
        })
    }

    fn check_shell_connected(&self, _params: &ValidationParams) -> ValidationReport {
        // Each shell must be a single connected component.
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                if !shell.is_connected() {
                    r.push(shell.to_geometry(&self.frame));
                }
            }
        })
    }

    fn check_self_intersection(&self, _params: &ValidationParams) -> ValidationReport {
        // Per-face ring checks for polygon shells (a proper triangle face is
        // trivially simple), then one global face-vs-face scan across all
        // shells' triangulated surfaces, so cross-shell pairs are covered. The
        // surface scan triangulates each shell, and triangulation on
        // angular-unit coordinates is unreliable, so it is skipped there; the
        // ring checks still run.
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                if let Shell::PolygonMesh(data) = shell {
                    data.check_ring_self_intersections(&self.frame, r);
                }
            }
            if !self.frame.has_linear_units() {
                return;
            }
            let mut cache = Cache::new();
            let sets: Vec<TriangleSet> = self
                .shells()
                .map(|shell| TriangleSet::from_shell(shell, &mut cache))
                .collect();
            let refs: Vec<&TriangleSet> = sets.iter().collect();
            let mut per_shell: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); sets.len()];
            for (shell, face) in intersecting_faces_3d(&refs) {
                per_shell[shell].insert(face);
            }
            for (shell, faces) in self.shells().zip(per_shell) {
                if faces.is_empty() {
                    continue;
                }
                match shell {
                    Shell::PolygonMesh(data) => {
                        data.push_face_exteriors(&self.frame, &faces, r);
                    }
                    Shell::TriangularMesh(data) => {
                        let vertices = data.vertices();
                        for (t, tri) in data.triangles().enumerate() {
                            if faces.contains(&t) {
                                r.push(Geometry::Euclidean3D(Euclidean3DGeometry::LineString(
                                    LineString3D::from_coords(
                                        self.frame.clone(),
                                        tri.map(|i| vertices[i as usize]),
                                    ),
                                )));
                            }
                        }
                    }
                }
            }
        })
    }

    fn check_degenerate(&self, params: &ValidationParams) -> ValidationReport {
        // A shell enclosing at most `min_volume` is degenerate; the position
        // is the shell itself. Each face ring of a polygon shell, and each
        // triangle of a triangle shell, is also judged as on its own mesh
        // (position: the ring), so a degenerate ring with no winding leaves
        // the orientation checks, which depend on this one, unvalidated.
        ValidationReport::ran(|r| {
            for shell in self.shells() {
                if shell.signed_volume().abs() <= params.degenerate.min_volume {
                    r.push(shell.to_geometry(&self.frame));
                }
                match shell {
                    Shell::PolygonMesh(data) => {
                        data.check_degenerate_rings(&self.frame, &params.degenerate, r)
                    }
                    Shell::TriangularMesh(data) => {
                        let vertices = data.vertices();
                        for tri in data.triangles() {
                            check_degenerate_ring_3d(
                                &self.frame,
                                &tri.map(|i| vertices[i as usize]),
                                &params.degenerate,
                                r,
                            );
                        }
                    }
                }
            }
        })
    }

    fn check_shell_orientation(&self, _params: &ValidationParams) -> ValidationReport {
        // In canonical orientation the exterior shell must enclose positive volume
        // (outward normals) and each void shell negative volume (normals into the
        // void); a signed volume in a reflected frame carries the opposite sign, so
        // it is judged after applying the frame's orientation sign (see
        // [`crate::coordinate`]). An undeterminable frame skips the check.
        ValidationReport::ran(|r| {
            let Ok(sign) = self.frame.orientation_sign() else {
                return;
            };
            let sign = sign as f64;
            if self.exterior().signed_volume() * sign <= 0.0 {
                r.push(self.exterior().to_geometry(&self.frame));
            }
            for void in self.interiors() {
                if void.signed_volume() * sign >= 0.0 {
                    r.push(void.to_geometry(&self.frame));
                }
            }
        })
    }

    fn check_face_orientation(&self, params: &ValidationParams) -> ValidationReport {
        // The position is the face itself, holes included.
        ValidationReport::ran(|r| {
            let expected = params.expected_face_orientation;
            let orientations = self.face_orientations().unwrap_or_default();
            if orientations
                .iter()
                .all(|&orientation| orientation == expected)
            {
                return;
            }
            let mut face = 0;
            self.for_each_boundary_face(|polygon| {
                if orientations[face] != expected {
                    r.record_part(IssuePart::Face(face), |r| {
                        r.push(Geometry::Euclidean3D(Euclidean3DGeometry::Polygon(
                            Box::new(polygon),
                        )))
                    });
                }
                face += 1;
            });
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate::EpsgCode;
    use crate::polygon::Polygon3D;
    use crate::polygon_mesh::PolygonMesh3DData;
    use crate::triangular_mesh::TriangularMesh3DData;
    use crate::validation_next::open_ring;
    use crate::validation_next::{ValidationParams, ValidationResult, validate_one};

    fn tetra_verts() -> Vec<[f64; 3]> {
        vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ]
    }

    /// A closed tetrahedron shell with outward-facing (positive-volume) winding.
    fn tetra_outward() -> TriangularMesh3DData {
        TriangularMesh3DData::from_parts(tetra_verts(), [1u32, 2, 3, 0, 3, 2, 0, 1, 3, 0, 2, 1])
            .unwrap()
    }

    /// The same tetrahedron with every face reversed: inward-facing (negative
    /// volume).
    fn tetra_inward() -> TriangularMesh3DData {
        TriangularMesh3DData::from_parts(tetra_verts(), [1u32, 3, 2, 0, 2, 3, 0, 3, 1, 0, 1, 2])
            .unwrap()
    }

    // Each helper runs just `check` (and its prerequisites) on the solid, not the
    // solid's other, still-unimplemented checks.
    fn is_success(s: &Solid, check: ValidationType) -> bool {
        validate_one(s, check, &ValidationParams::default()) == ValidationResult::Success
    }

    fn failure_positions(s: &Solid, check: ValidationType) -> Vec<Geometry> {
        match validate_one(s, check, &ValidationParams::default()) {
            ValidationResult::Failed(issues) => issues.into_iter().map(|i| i.position).collect(),
            other => panic!("expected {check} to fail, got {other:?}"),
        }
    }

    fn failure_count(s: &Solid, check: ValidationType) -> usize {
        failure_positions(s, check).len()
    }

    /// A closed, outward-wound 4 m cube as a polygon shell whose top face
    /// holds `top_holes`.
    fn cube_with_top_holes(top_holes: Vec<Vec<[f64; 3]>>) -> Solid {
        let face = |ring: [[f64; 3]; 4], holes: Vec<Vec<[f64; 3]>>| {
            let mut closed = ring.to_vec();
            closed.push(ring[0]);
            Polygon3D::from_rings(CoordinateFrame::Euclidean, closed, holes)
        };
        let (a, b) = (0.0, 4.0);
        let faces = [
            face([[a, a, a], [a, b, a], [b, b, a], [b, a, a]], vec![]),
            face([[a, a, b], [b, a, b], [b, b, b], [a, b, b]], top_holes),
            face([[a, a, a], [b, a, a], [b, a, b], [a, a, b]], vec![]),
            face([[b, a, a], [b, b, a], [b, b, b], [b, a, b]], vec![]),
            face([[b, b, a], [a, b, a], [a, b, b], [b, b, b]], vec![]),
            face([[a, b, a], [a, a, a], [a, a, b], [a, b, b]], vec![]),
        ];
        Solid::from_exterior(
            CoordinateFrame::Euclidean,
            PolygonMesh3DData::from_polygons(faces.iter()),
        )
    }

    #[test]
    fn a_cube_is_oriented() {
        let s = cube_with_top_holes(vec![]);
        assert!(is_success(&s, ValidationType::Degenerate));
        assert!(is_success(&s, ValidationType::Orientation));
        assert!(is_success(&s, ValidationType::ShellOrientation));
    }

    #[test]
    fn a_collinear_ring_in_a_shell_is_degenerate_and_leaves_orientation_unvalidated() {
        // The shell has volume, but one of its face rings has no area and so
        // no winding: both orientation checks wait on the degeneracy check.
        let s = cube_with_top_holes(vec![vec![
            [1.0, 1.0, 4.0],
            [2.0, 2.0, 4.0],
            [3.0, 3.0, 4.0],
            [1.0, 1.0, 4.0],
        ]]);
        assert_eq!(failure_count(&s, ValidationType::Degenerate), 1);
        for check in [
            ValidationType::Orientation,
            ValidationType::ShellOrientation,
        ] {
            assert_eq!(
                validate_one(&s, check, &ValidationParams::default()),
                ValidationResult::Unvalidated,
                "{check}"
            );
        }
    }

    #[test]
    fn a_zero_area_triangle_in_a_shell_is_degenerate() {
        // The tetrahedron plus a sliver whose corners are collinear.
        let mut verts = tetra_verts();
        verts.push([0.5, 0.0, 0.0]);
        let shell = TriangularMesh3DData::from_parts(
            verts,
            [1u32, 2, 3, 0, 3, 2, 0, 1, 3, 0, 2, 1, 0, 4, 1],
        )
        .unwrap();
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, shell);
        assert_eq!(failure_count(&s, ValidationType::Degenerate), 1);
        assert_eq!(
            validate_one(
                &s,
                ValidationType::Orientation,
                &ValidationParams::default()
            ),
            ValidationResult::Unvalidated
        );
    }

    #[test]
    fn closed_tetra_is_a_shell_manifold() {
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, tetra_outward());
        assert!(is_success(&s, ValidationType::ShellManifold));
    }

    #[test]
    fn open_shell_is_not_a_manifold() {
        // A single triangle has boundary edges, so it is not watertight. Its three
        // edges are the reported positions.
        let open = TriangularMesh3DData::from_parts(tetra_verts(), [0u32, 1, 2]).unwrap();
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, open);
        assert_eq!(failure_count(&s, ValidationType::ShellManifold), 3);
    }

    #[test]
    fn non_manifold_positions_are_the_unshared_edges() {
        // Drop one face of the tetrahedron: the hole's three edges are left with a
        // single face each, and they are what the check points at.
        let torn = TriangularMesh3DData::from_parts(tetra_verts(), [1u32, 2, 3, 0, 3, 2, 0, 1, 3])
            .unwrap();
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, torn);
        let positions = failure_positions(&s, ValidationType::ShellManifold);
        let edges: Vec<[[f64; 3]; 2]> = positions
            .iter()
            .map(|position| match position {
                Geometry::Euclidean3D(Euclidean3DGeometry::LineString(line)) => {
                    let coords = line.coords();
                    assert_eq!(coords.len(), 2, "an edge is a two-point segment");
                    [coords[0], coords[1]]
                }
                other => panic!("expected a 3D line-string position, got {other:?}"),
            })
            .collect();
        let verts = tetra_verts();
        assert_eq!(
            edges,
            vec![
                [verts[0], verts[1]],
                [verts[0], verts[2]],
                [verts[1], verts[2]],
            ]
        );
    }

    #[test]
    fn closed_tetra_is_a_connected_shell() {
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, tetra_outward());
        assert!(is_success(&s, ValidationType::ShellConnected));
    }

    #[test]
    fn two_disjoint_tetras_are_closed_but_not_connected() {
        let mut verts = tetra_verts();
        verts.extend(tetra_verts().into_iter().map(|[x, y, z]| [x + 10.0, y, z]));
        let shell = TriangularMesh3DData::from_parts(
            verts,
            [
                1u32, 2, 3, 0, 3, 2, 0, 1, 3, 0, 2, 1, 5, 6, 7, 4, 7, 6, 4, 5, 7, 4, 6, 5,
            ],
        )
        .unwrap();
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, shell);
        assert!(is_success(&s, ValidationType::ShellManifold));
        assert_eq!(failure_count(&s, ValidationType::ShellConnected), 1);
    }

    #[test]
    fn tetra_shell_is_orientable() {
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, tetra_outward());
        assert!(is_success(&s, ValidationType::Orientable));
    }

    #[test]
    fn outward_exterior_passes_shell_orientation() {
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, tetra_outward());
        assert!(is_success(&s, ValidationType::ShellOrientation));
    }

    #[test]
    fn inward_exterior_fails_shell_orientation() {
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, tetra_inward());
        assert_eq!(failure_count(&s, ValidationType::ShellOrientation), 1);
    }

    #[test]
    fn void_must_be_inward_for_shell_orientation() {
        // Exterior outward + void inward = correct.
        let ok = Solid::new(
            CoordinateFrame::Euclidean,
            tetra_outward(),
            vec![tetra_inward().into()],
        );
        assert!(is_success(&ok, ValidationType::ShellOrientation));
        // A void wound outward (positive volume) is misoriented.
        let bad = Solid::new(
            CoordinateFrame::Euclidean,
            tetra_outward(),
            vec![tetra_outward().into()],
        );
        assert_eq!(failure_count(&bad, ValidationType::ShellOrientation), 1);
    }

    #[test]
    fn tetra_is_not_self_intersecting() {
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, tetra_outward());
        assert!(is_success(&s, ValidationType::SelfIntersection));
    }

    #[test]
    fn self_crossing_shell_is_flagged() {
        // Two triangles of one shell piercing each other.
        let crossing = TriangularMesh3DData::from_parts(
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [0.0, 4.0, 0.0],
                [1.0, 1.0, -1.0],
                [1.0, 1.0, 1.0],
                [3.0, 3.0, 1.0],
            ],
            [0u32, 1, 2, 3, 4, 5],
        )
        .unwrap();
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, crossing);
        assert_eq!(failure_count(&s, ValidationType::SelfIntersection), 2);
    }

    /// The outward tetra scaled by 4, roomy enough to host voids.
    fn big_tetra_outward() -> TriangularMesh3DData {
        let verts: Vec<[f64; 3]> = tetra_verts()
            .into_iter()
            .map(|p| p.map(|c| c * 4.0))
            .collect();
        TriangularMesh3DData::from_parts(verts, [1u32, 2, 3, 0, 3, 2, 0, 1, 3, 0, 2, 1]).unwrap()
    }

    /// An inward-wound tetra over the given vertices.
    fn inward_tetra(verts: Vec<[f64; 3]>) -> TriangularMesh3DData {
        TriangularMesh3DData::from_parts(verts, [1u32, 3, 2, 0, 2, 3, 0, 3, 1, 0, 1, 2]).unwrap()
    }

    #[test]
    fn void_strictly_inside_does_not_self_intersect() {
        let void = inward_tetra(vec![
            [1.0, 1.0, 1.0],
            [1.5, 1.0, 1.0],
            [1.0, 1.5, 1.0],
            [1.0, 1.0, 1.5],
        ]);
        let s = Solid::new(
            CoordinateFrame::Euclidean,
            big_tetra_outward(),
            vec![void.into()],
        );
        assert!(is_success(&s, ValidationType::SelfIntersection));
    }

    #[test]
    fn void_crossing_the_exterior_shell_is_flagged() {
        // The void's apex pokes through the exterior's bottom face (z = 0).
        let void = inward_tetra(vec![
            [1.0, 1.0, -1.0],
            [1.5, 1.0, 1.0],
            [1.0, 1.5, 1.0],
            [1.0, 1.0, 1.5],
        ]);
        let s = Solid::new(
            CoordinateFrame::Euclidean,
            big_tetra_outward(),
            vec![void.into()],
        );
        assert!(failure_count(&s, ValidationType::SelfIntersection) >= 2);
    }

    #[test]
    fn shells_touching_at_a_corner_coordinate_are_allowed() {
        // The void's apex coincides with the exterior's corner; the pools are
        // separate, so the contact matches by coordinate only.
        let void = inward_tetra(vec![
            [0.0, 0.0, 0.0],
            [1.5, 1.0, 1.0],
            [1.0, 1.5, 1.0],
            [1.0, 1.0, 1.5],
        ]);
        let s = Solid::new(
            CoordinateFrame::Euclidean,
            big_tetra_outward(),
            vec![void.into()],
        );
        assert!(is_success(&s, ValidationType::SelfIntersection));
    }

    #[test]
    fn healthy_tetra_is_not_degenerate() {
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, tetra_outward());
        assert!(is_success(&s, ValidationType::Degenerate));
    }

    #[test]
    fn flat_shell_is_degenerate() {
        // A doubled triangle encloses no volume.
        let flat = TriangularMesh3DData::from_parts(
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            [0u32, 1, 2, 0, 2, 1],
        )
        .unwrap();
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, flat);
        let positions: Vec<Geometry> =
            match validate_one(&s, ValidationType::Degenerate, &ValidationParams::default()) {
                ValidationResult::Failed(issues) => {
                    issues.into_iter().map(|i| i.position).collect()
                }
                other => panic!("expected a failure, got {other:?}"),
            };
        assert_eq!(positions.len(), 1);
        assert!(matches!(
            positions[0],
            Geometry::Euclidean3D(Euclidean3DGeometry::TriangularMesh(_))
        ));
    }

    #[test]
    fn min_volume_threshold_is_inclusive() {
        // The unit tetra encloses exactly 1/6.
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, tetra_outward());
        let at_volume = ValidationParams {
            degenerate: crate::validation_next::DegenerateThresholds {
                min_volume: 1.0 / 6.0,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(matches!(
            validate_one(&s, ValidationType::Degenerate, &at_volume),
            ValidationResult::Failed(_)
        ));
    }

    // --- FaceOrientation ---

    type Ring = Vec<[f64; 3]>;

    /// One face as its rings, exterior first.
    #[derive(Clone)]
    struct Face(Vec<Ring>);

    impl Face {
        /// Every ring traversed the other way, still starting at its own first vertex.
        fn flipped(&self) -> Self {
            Face(
                self.0
                    .iter()
                    .map(|ring| ring.iter().rev().copied().collect())
                    .collect(),
            )
        }
    }

    /// The outward-wound faces of the prism over the counter-clockwise `base` between
    /// heights `z0` and `z1`: bottom, top, then one side per base edge.
    fn prism(base: &[[f64; 2]], z0: f64, z1: f64) -> Vec<Face> {
        let at = |z: f64| move |p: &[f64; 2]| [p[0], p[1], z];
        let mut faces = vec![
            Face(vec![base.iter().rev().map(at(z0)).collect()]),
            Face(vec![base.iter().map(at(z1)).collect()]),
        ];
        for (i, a) in base.iter().enumerate() {
            let b = &base[(i + 1) % base.len()];
            faces.push(Face(vec![vec![at(z0)(a), at(z0)(b), at(z1)(b), at(z1)(a)]]));
        }
        faces
    }

    const UNIT_SQUARE: [[f64; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    const L_SHAPE: [[f64; 2]; 6] = [
        [0.0, 0.0],
        [3.0, 0.0],
        [3.0, 1.0],
        [1.0, 1.0],
        [1.0, 3.0],
        [0.0, 3.0],
    ];

    fn cube() -> Vec<Face> {
        prism(&UNIT_SQUARE, 0.0, 1.0)
    }

    fn flip_all(faces: &[Face]) -> Vec<Face> {
        faces.iter().map(Face::flipped).collect()
    }

    fn flip(mut faces: Vec<Face>, face: usize) -> Vec<Face> {
        faces[face] = faces[face].flipped();
        faces
    }

    /// The coordinates of `ring` with its first vertex repeated at the end, whether or
    /// not `ring` stores that closing vertex.
    fn closed_ring(ring: &[[f64; 3]]) -> impl Iterator<Item = [f64; 3]> + '_ {
        let open = open_ring(ring);
        open.iter().chain(open.first()).copied()
    }

    fn shell(faces: &[Face]) -> PolygonMesh3DData {
        let polygons: Vec<Polygon3D> = faces
            .iter()
            .map(|Face(rings)| {
                let mut closed = rings.iter().map(|ring| closed_ring(ring));
                Polygon3D::from_rings(CoordinateFrame::Euclidean, closed.next().unwrap(), closed)
            })
            .collect();
        PolygonMesh3DData::from_polygons(polygons.iter())
    }

    fn solid(faces: &[Face]) -> Solid {
        solid_in(CoordinateFrame::Euclidean, faces)
    }

    fn solid_in(frame: CoordinateFrame, faces: &[Face]) -> Solid {
        Solid::from_exterior(frame, shell(faces))
    }

    fn orientations(s: &Solid) -> Vec<FaceOrientation> {
        s.face_orientations().expect("the solid is judged")
    }

    /// `n` faces of the same `orientation`, except the listed ones.
    fn all_but(n: usize, orientation: FaceOrientation, except: &[usize]) -> Vec<FaceOrientation> {
        (0..n)
            .map(|i| {
                if except.contains(&i) {
                    orientation.opposite()
                } else {
                    orientation
                }
            })
            .collect()
    }

    fn face_check(s: &Solid, expected: FaceOrientation) -> ValidationResult {
        let params = ValidationParams {
            expected_face_orientation: expected,
            ..Default::default()
        };
        validate_one(s, ValidationType::FaceOrientation, &params)
    }

    fn misoriented_faces(s: &Solid, expected: FaceOrientation) -> Vec<usize> {
        match face_check(s, expected) {
            ValidationResult::Success => vec![],
            ValidationResult::Failed(issues) => issues
                .into_iter()
                .map(|i| match i.part {
                    IssuePart::Face(face) => face,
                    other => panic!("expected a face, got {other:?}"),
                })
                .collect(),
            other => panic!("expected the check to run, got {other:?}"),
        }
    }

    #[test]
    fn a_uniform_shell_has_one_orientation() {
        for base in [&UNIT_SQUARE[..], &L_SHAPE[..]] {
            let outward = prism(base, 0.0, 1.0);
            let n = outward.len();
            let s = solid(&outward);
            assert_eq!(orientations(&s), all_but(n, FaceOrientation::Outward, &[]));
            assert_eq!(
                face_check(&s, FaceOrientation::Outward),
                ValidationResult::Success
            );
            assert_eq!(misoriented_faces(&s, FaceOrientation::Inward).len(), n);

            let s = solid(&flip_all(&outward));
            assert_eq!(orientations(&s), all_but(n, FaceOrientation::Inward, &[]));
            assert_eq!(
                face_check(&s, FaceOrientation::Inward),
                ValidationResult::Success
            );
        }
    }

    #[test]
    fn exactly_the_flipped_face_is_reported() {
        for base in [&UNIT_SQUARE[..], &L_SHAPE[..]] {
            let outward = prism(base, 0.0, 1.0);
            for face in 0..outward.len() {
                let s = solid(&flip(outward.clone(), face));
                assert_eq!(misoriented_faces(&s, FaceOrientation::Outward), vec![face]);
                let s = solid(&flip(flip_all(&outward), face));
                assert_eq!(misoriented_faces(&s, FaceOrientation::Inward), vec![face]);
            }
        }
    }

    #[test]
    fn outward_is_expected_by_default() {
        let s = solid(&flip(cube(), 3));
        assert_eq!(
            validate_one(
                &s,
                ValidationType::FaceOrientation,
                &ValidationParams::default()
            ),
            face_check(&s, FaceOrientation::Outward)
        );
    }

    /// A cube with a square shaft through it, so its bottom and top have a hole.
    fn cube_with_shaft() -> Vec<Face> {
        let outer = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
        let inner = [[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]];
        let mut faces = prism(&outer, 0.0, 4.0);
        let mut shaft = flip_all(&prism(&inner, 0.0, 4.0)).into_iter();
        for cap in &mut faces[..2] {
            cap.0.extend(shaft.next().unwrap().0);
        }
        faces.extend(shaft);
        faces
    }

    #[test]
    fn a_face_is_reported_with_its_holes() {
        let faces = cube_with_shaft();
        assert_eq!(
            orientations(&solid(&faces)),
            all_but(faces.len(), FaceOrientation::Outward, &[])
        );
        let s = solid(&flip(faces, 1));
        assert_eq!(misoriented_faces(&s, FaceOrientation::Outward), vec![1]);
        let ValidationResult::Failed(issues) = face_check(&s, FaceOrientation::Outward) else {
            panic!("the flipped face fails");
        };
        let Geometry::Euclidean3D(Euclidean3DGeometry::Polygon(polygon)) = &issues[0].position
        else {
            panic!("the position is the face");
        };
        assert_eq!(polygon.exterior().len(), 5);
        assert_eq!(polygon.interiors().count(), 1);
    }

    #[test]
    fn a_face_without_area_is_judged_too() {
        // Split the bottom-front edge at its midpoint on the front side only, and
        // fill the resulting slit with a triangle collapsed onto that edge.
        let mut faces = cube();
        let (a, m, b) = ([0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [1.0, 0.0, 0.0]);
        faces[2] = Face(vec![vec![a, m, b, [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]]);
        faces.push(Face(vec![vec![a, b, m]]));
        let sliver = faces.len() - 1;
        assert_eq!(
            orientations(&solid(&faces)),
            all_but(faces.len(), FaceOrientation::Outward, &[])
        );
        assert_eq!(
            misoriented_faces(&solid(&flip(faces, sliver)), FaceOrientation::Outward),
            vec![sliver]
        );
    }

    /// The check does not run on a shell the volume argument does not hold for.
    fn assert_unvalidated(s: &Solid, because_of: ValidationType) {
        assert!(failure_count(s, because_of) > 0, "{because_of} fails");
        for expected in [FaceOrientation::Outward, FaceOrientation::Inward] {
            assert_eq!(face_check(s, expected), ValidationResult::Unvalidated);
        }
        assert_eq!(s.face_orientations(), None);
    }

    #[test]
    fn a_shell_that_is_not_closed_is_not_judged() {
        let mut open = cube();
        open.pop();
        assert_unvalidated(&solid(&open), ValidationType::ShellManifold);

        // One corner of one face a hair off no longer shares its edges.
        let mut shifted = cube();
        shifted[1].0[0][0][2] += 1e-9;
        assert_unvalidated(&solid(&shifted), ValidationType::ShellManifold);
    }

    #[test]
    fn a_shell_with_an_overshared_edge_is_not_judged() {
        // Two cubes touching along a vertical edge, which four faces then share.
        let mut faces = cube();
        let diagonal = UNIT_SQUARE.map(|[x, y]| [x + 1.0, y + 1.0]);
        faces.extend(prism(&diagonal, 0.0, 1.0));
        assert_unvalidated(&solid(&faces), ValidationType::ShellManifold);
    }

    #[test]
    fn a_shell_in_two_pieces_is_not_judged() {
        let mut faces = cube();
        let apart = UNIT_SQUARE.map(|[x, y]| [x + 10.0, y]);
        faces.extend(prism(&apart, 0.0, 1.0));
        assert_unvalidated(&solid(&faces), ValidationType::ShellConnected);
    }

    #[test]
    fn a_shell_that_cannot_be_oriented_is_not_judged() {
        // The six-vertex projective plane: closed and connected, but one-sided.
        let vertices = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 1.0, 0.0],
            [1.0, 0.0, 1.0],
        ];
        let triangles = [
            0u32, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5, 1, 1, 2, 4, 2, 3, 5, 3, 4, 1, 4, 5, 2, 5,
            1, 3,
        ];
        let shell = TriangularMesh3DData::from_parts(vertices, triangles).unwrap();
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, shell);
        assert!(is_success(&s, ValidationType::ShellManifold));
        assert!(is_success(&s, ValidationType::ShellConnected));
        assert_unvalidated(&s, ValidationType::Orientable);
    }

    #[test]
    fn an_open_void_leaves_the_whole_solid_unjudged() {
        let mut open = prism(&UNIT_SQUARE, 0.0, 1.0);
        open.pop();
        let s = Solid::new(
            CoordinateFrame::Euclidean,
            shell(&prism(&UNIT_SQUARE.map(|p| p.map(|c| c * 4.0)), -1.0, 3.0)),
            vec![shell(&open).into()],
        );
        assert_unvalidated(&s, ValidationType::ShellManifold);
    }

    #[test]
    fn a_shell_without_volume_is_left_to_the_degeneracy_check() {
        let square: Ring = UNIT_SQUARE.map(|[x, y]| [x, y, 0.0]).to_vec();
        let face = Face(vec![square]);
        let s = solid(&[face.clone(), face.flipped()]);
        assert_eq!(s.face_orientations(), None);
        assert_eq!(
            face_check(&s, FaceOrientation::Outward),
            ValidationResult::Success
        );
        assert_eq!(
            face_check(&s, FaceOrientation::Inward),
            ValidationResult::Success
        );
        assert_eq!(failure_count(&s, ValidationType::Degenerate), 1);
    }

    #[test]
    fn face_orientations_are_judged_in_canonical_orientation() {
        // EPSG:6677 is north-first (orientation sign -1): faces wound outward in raw
        // coordinates are turned inward on the ground.
        let reflected = CoordinateFrame::Crs(EpsgCode::new(6677));
        let s = solid_in(reflected.clone(), &cube());
        assert_eq!(orientations(&s), all_but(6, FaceOrientation::Inward, &[]));
        let s = solid_in(reflected, &flip(flip_all(&cube()), 4));
        assert_eq!(misoriented_faces(&s, FaceOrientation::Outward), vec![4]);
    }

    #[test]
    fn an_undeterminable_frame_is_not_judged() {
        let s = solid_in(CoordinateFrame::Crs(EpsgCode::new(1)), &cube());
        assert_eq!(s.face_orientations(), None);
        assert_eq!(
            face_check(&s, FaceOrientation::Inward),
            ValidationResult::Success
        );
        let geometry = Geometry::Euclidean3D(Euclidean3DGeometry::Solid(Box::new(s)));
        let skips = crate::validation_next::frame_skips(&geometry);
        assert_eq!(skips.unoriented_solids.len(), 1);
    }

    #[test]
    fn a_small_solid_far_from_the_origin_is_judged() {
        // A 1 cm cube at projected magnitudes.
        let base = UNIT_SQUARE.map(|[x, y]| [-35_000.0 + x * 0.01, -78_000.0 + y * 0.01]);
        let faces = prism(&base, 30.0, 30.01);
        assert_eq!(
            orientations(&solid(&faces)),
            all_but(6, FaceOrientation::Outward, &[])
        );
        assert_eq!(
            misoriented_faces(&solid(&flip(faces, 5)), FaceOrientation::Outward),
            vec![5]
        );
    }

    #[test]
    fn a_void_face_turned_into_the_void_faces_outward() {
        let outer = prism(&UNIT_SQUARE.map(|p| p.map(|c| c * 4.0)), -1.0, 3.0);
        let with_void = |void: &[Face]| {
            Solid::new(
                CoordinateFrame::Euclidean,
                shell(&outer),
                vec![shell(void).into()],
            )
        };
        let void = flip_all(&prism(&[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0]], 0.0, 1.0));
        let n = outer.len() + void.len();
        assert_eq!(
            orientations(&with_void(&void)),
            all_but(n, FaceOrientation::Outward, &[])
        );
        // Void faces are numbered on from the exterior shell's.
        assert_eq!(
            misoriented_faces(&with_void(&flip(void, 2)), FaceOrientation::Outward),
            vec![outer.len() + 2]
        );
    }

    #[test]
    fn a_triangular_shell_is_judged_and_reported_as_closed_polygons() {
        let flipped = TriangularMesh3DData::from_parts(
            tetra_verts(),
            [1u32, 2, 3, 0, 2, 3, 0, 1, 3, 0, 2, 1],
        )
        .unwrap();
        let s = Solid::from_exterior(CoordinateFrame::Euclidean, flipped);
        assert_eq!(misoriented_faces(&s, FaceOrientation::Outward), vec![1]);
        let ValidationResult::Failed(issues) = face_check(&s, FaceOrientation::Outward) else {
            panic!("the flipped face fails");
        };
        let v = tetra_verts();
        assert_eq!(
            issues[0].position,
            Geometry::Euclidean3D(Euclidean3DGeometry::Polygon(Box::new(
                Polygon3D::from_rings(
                    CoordinateFrame::Euclidean,
                    [v[0], v[2], v[3], v[0]],
                    Vec::<Ring>::new()
                )
            )))
        );
    }

    #[test]
    fn reflected_frame_inverts_shell_orientation() {
        // EPSG:6697 is lat-first (orientation sign -1), so a shell's signed volume
        // carries the opposite sign there: the raw-outward tetra encloses negative
        // volume and is canonically inward (misoriented as an exterior), while the
        // raw-inward tetra is canonically outward and valid.
        let reflected = CoordinateFrame::Crs(EpsgCode::new(6697));
        let outward = Solid::from_exterior(reflected.clone(), tetra_outward());
        assert_eq!(failure_count(&outward, ValidationType::ShellOrientation), 1);
        let inward = Solid::from_exterior(reflected, tetra_inward());
        assert!(is_success(&inward, ValidationType::ShellOrientation));
    }
}
