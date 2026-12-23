//! Validations/predicates on geometry types.

mod containment;
mod face_orientation;
mod measure;
mod simplicity;

pub(crate) use containment::{
    check_holes_in_exterior_2d, check_holes_in_exterior_3d, check_holes_in_exterior_3d_with,
};
#[cfg(test)]
pub(crate) use face_orientation::unit_normal;
pub(crate) use face_orientation::{
    ExteriorOrientation, HoleWinding, OrientationFrame, UndecidableReason,
};
pub(crate) use measure::{
    check_degenerate_chain_2d, check_degenerate_chain_3d, check_degenerate_ring_2d,
    check_degenerate_ring_3d, check_planarity_3d, newell_vector_3d,
};
pub(crate) use simplicity::{
    check_chain_simple_2d, check_chain_simple_3d, check_interior_connected_2d,
    check_interior_connected_3d, check_ring_pair_2d, check_ring_pair_3d,
};

use std::collections::{HashMap, HashSet};
use std::fmt;

use kiddo::{ImmutableKdTree, SquaredEuclidean};
use reearth_flow_common::union_find::{Parity, UnionFind};
use serde::{Deserialize, Serialize};

use crate::collection::{Collection2D, Collection3D};
use crate::coordinate::{CoordinateFrame, UnitKind};
use crate::csg::{Csg, ThreeDimensional};
use crate::line_string::{LineString2D, LineString3D};
use crate::point::{Point2D, Point3D};
use crate::polygon::signed_area_2d;
use crate::solid::{self, Solid};
use crate::{Euclidean2DGeometry, Euclidean3DGeometry, Geometry};

/// Type of validity check. One variant per row of the
/// [validation matrix](validate#default-validation-per-leaf-type).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum ValidationType {
    /// Whether every coordinate component is finite (non-NaN, non-infinite),
    /// including a 2D leaf's elevation.
    Finite,
    /// Whether a line or ring has fewer points than its type requires (line ≥ 2,
    /// closed ring ≥ 4).
    TooFewPoints,
    /// Whether coordinates coincide anywhere within a geometry.
    DuplicatePoints,
    /// Whether a ring is closed (first vertex == last).
    UnclosedRing,
    /// Whether a ring or boundary crosses itself.
    SelfIntersection,
    /// Whether every interior ring (hole) lies in the face's area: inside its
    /// exterior ring and outside every other hole.
    InteriorRingContainment,
    /// Whether a face's interior is connected: its rings may touch one another
    /// only at points that leave the interior in one piece, so no hole touches
    /// the exterior twice and no chain of touching holes closes on itself.
    InteriorConnectivity,
    /// Whether the geometry has zero or near-zero measure (length, area, or volume).
    Degenerate,
    /// Whether a polygon's ring vertices do all lie in a common plane (within
    /// tolerance).
    Planarity,
    /// Whether the surface admits a consistent orientation, so assignment of face
    /// flips can make every shared edge agree. This is the topological prerequisite
    /// of [`Orientation`](ValidationType::Orientation),
    /// checked regardless of the surface's current winding.
    Orientable,
    /// Whether the surface is consistently oriented. Type-dependent: a 2D face means
    /// ring winding. Flow's orientation convention for 2D geometry is
    /// counter-clockwise (CCW): an exterior ring must wind CCW (positive signed
    /// area) and each interior ring (hole) clockwise. A 3D face has no absolute
    /// winding, so its convention is relative: each hole winds opposite the exterior.
    /// A 3D mesh or solid means coherent winding across shared edges (each shared
    /// edge traversed in opposite directions by its two faces).
    Orientation,
    /// Whether a solid's shell is a closed 2-manifold (watertight: every edge shared
    /// by exactly two faces). Solid only.
    ShellManifold,
    /// Whether a solid's shell is a single connected component. Solid only.
    ShellConnected,
    /// Whether a solid's shell normals face the correct way: the exterior shell must enclose
    /// positive volume (outward normals) and each void shell negative volume
    /// (normals into the void). Defined on a closed, consistently-oriented solid.
    /// Solid only.
    ShellOrientation,
    /// Whether every face of a solid has the
    /// [expected](ValidationParams::expected_face_orientation) orientation. Each face is
    /// judged on its own, by its vertex order as stored: a `gml:OrientableSurface`
    /// with `orientation="-"` is not taken into account. Not judged on a solid that
    /// encloses no volume or whose frame has no determinable orientation sign. Solid
    /// only.
    FaceOrientation,
}

impl ValidationType {
    /// Immediate prerequisite checks. [`validate`] marks a check
    /// [`Unvalidated`](ValidationResult::Unvalidated) while any applicable
    /// prerequisite did not end in [`Success`](ValidationResult::Success).
    /// Tabulated under [check dependencies](validate#check-dependencies).
    pub fn dependencies(&self) -> &'static [ValidationType] {
        use ValidationType::*;
        match self {
            Finite | TooFewPoints | Orientable | ShellManifold | ShellConnected => &[],
            UnclosedRing | DuplicatePoints | Degenerate | Planarity => &[Finite],
            SelfIntersection => &[Finite, TooFewPoints, UnclosedRing],
            InteriorRingContainment | InteriorConnectivity => &[Finite, SelfIntersection],
            Orientation => &[Finite, Orientable, Degenerate],
            // FIXME: Without the `Orientation` dependency this check could judge each face
            // on its own like `FaceOrientation`, and the two could be merged into one.
            ShellOrientation => &[Orientation, ShellManifold],
            FaceOrientation => &[Finite, Orientable, ShellManifold, ShellConnected],
        }
    }

    /// Whether this is an optional, advisory quality check rather than a core
    /// validity check. An optional check's failure is a warning about geometry
    /// quality, not proof that the geometry is invalid.
    pub fn is_optional(&self) -> bool {
        matches!(
            self,
            ValidationType::DuplicatePoints
                | ValidationType::Orientable
                | ValidationType::Orientation
                | ValidationType::ShellOrientation
                | ValidationType::FaceOrientation
        )
    }
}

impl fmt::Display for ValidationType {
    /// The check's variant name, as produced by the derived [`Debug`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

/// Tunable thresholds for the checks that admit them. Which checks *run* is fixed
/// per leaf type ([`applicable_checks`](Validate::applicable_checks)); these only
/// tune *how* a check decides. [`Default`] gives exact-equality duplicate
/// detection, zero-tolerance degeneracy (only exactly zero measures flag), and
/// the standard planarity ratio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ValidationParams {
    /// [`DuplicatePoints`](ValidationType::DuplicatePoints): `None` = exact bit
    /// equality; `Some(t)` = two coordinates coincide when closer than `t`.
    pub duplicate_tolerance: Option<f64>,
    /// [`DuplicatePoints`](ValidationType::DuplicatePoints): what one reported
    /// problem stands for.
    pub duplicate_counting: DuplicateCounting,
    /// [`Planarity`](ValidationType::Planarity): how a face's out-of-plane
    /// deviation is bounded before the face is non-planar. Defaults to the
    /// standard scale-invariant ratio, [`Ratio(0.001)`](PlanarityThreshold::Ratio).
    pub planarity: PlanarityThreshold,
    /// [`Degenerate`](ValidationType::Degenerate): the smallest measure a geometry
    /// may have before it counts as degenerate.
    pub degenerate: DegenerateThresholds,
    /// [`FaceOrientation`](ValidationType::FaceOrientation): the orientation every
    /// face of a solid must have.
    pub expected_face_orientation: solid::FaceOrientation,
    /// Optional (advisory) checks the caller disabled. A disabled optional check
    /// does not run and reports [`Success`](ValidationResult::Success), so it
    /// neither flags problems nor blocks a dependent check. A non-optional check
    /// listed here is ignored: core validity checks always run.
    #[serde(skip)]
    pub disabled_checks: HashSet<ValidationType>,
}

impl Default for ValidationParams {
    fn default() -> Self {
        Self {
            duplicate_tolerance: None,
            duplicate_counting: DuplicateCounting::ExtraPoints,
            planarity: PlanarityThreshold::Ratio(0.001),
            degenerate: DegenerateThresholds::default(),
            expected_face_orientation: solid::FaceOrientation::default(),
            disabled_checks: HashSet::new(),
        }
    }
}

/// What one [`DuplicatePoints`](ValidationType::DuplicatePoints) problem stands
/// for. Both compare every pair of coordinates, adjacent or not; they differ only
/// in how the coincidences are counted. For three mutually coincident points A,
/// B, C, `ExtraPoints` reports 2 and `ClosePairs` reports 3. For A–B and B–C
/// coincident but A–C apart, `ExtraPoints` reports 1 and `ClosePairs` reports 2.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DuplicateCounting {
    /// One problem per coordinate that coincides with an earlier coordinate not
    /// itself reported: the points to drop so that no two coincide.
    #[default]
    ExtraPoints,
    /// One problem per pair of coincident coordinates, positioned at both
    /// coordinates of the pair as a two-point collection.
    ClosePairs,
}

/// How the [`Planarity`](ValidationType::Planarity) check bounds a face's
/// out-of-plane deviation, measured as the minimum height (width) of the face
/// vertices' 3D convex hull.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlanarityThreshold {
    /// A dimensionless ratio of the hull's minimum height to its diameter, so
    /// the verdict is scale-invariant. The standard default is `0.001`.
    Ratio(f64),
    /// An absolute maximum height in the frame's linear unit (metres).
    /// Meaningful only in a linear-unit frame, where
    /// [`Planarity`](ValidationType::Planarity) runs.
    MaxHeight(f64),
}

impl PlanarityThreshold {
    /// The absolute out-of-plane deviation this threshold allows for a hull of
    /// extent `scale`: the ratio scaled by `scale`, or the fixed height.
    pub(crate) fn absolute(self, scale: f64) -> f64 {
        match self {
            PlanarityThreshold::Ratio(t) => t * scale,
            PlanarityThreshold::MaxHeight(h) => h,
        }
    }
}

/// The per-dimension measures below which a geometry is
/// [`Degenerate`](ValidationType::Degenerate). Each applies to the geometries of
/// its dimension: `min_length` to lines, `min_area` to faces, `min_height` to
/// triangular faces, `min_volume` to solids.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DegenerateThresholds {
    /// Minimum length of a 1D geometry (line / ring edge).
    pub min_length: f64,
    /// Minimum area of a 2D geometry (face / ring).
    pub min_area: f64,
    /// Minimum height of a triangle (ring of three vertices): twice its area
    /// over its longest edge.
    pub min_height: f64,
    /// Minimum volume of a 3D geometry (solid).
    pub min_volume: f64,
}

/// Why a check was not run despite being applicable.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// The geometry is in an angular-unit (geographic) frame, so a
    /// unit-sensitive check (planarity, surface self-intersection) would be
    /// unreliable. Reproject to a linear-unit CRS to enable it.
    AngularFrame,
    /// The geometry's CRS could not be classified by PROJ (e.g. an unknown code
    /// or missing PROJ data), so a unit-sensitive check was skipped rather
    /// than run on a frame of unknown units. Distinct from
    /// [`AngularFrame`](SkipReason::AngularFrame): the frame is not known to
    /// be geographic, the classification simply failed.
    UndeterminableFrame,
}

/// Which part of a geometry a flagged position concerns. The face checks that
/// judge rings one by one ([`UnclosedRing`](ValidationType::UnclosedRing) and
/// [`SelfIntersection`](ValidationType::SelfIntersection)) tell the rings apart, and
/// [`FaceOrientation`](ValidationType::FaceOrientation) names the face; every other
/// position is [`Whole`](IssuePart::Whole).
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum IssuePart {
    /// The position concerns the geometry as a whole.
    #[default]
    Whole,
    /// The position lies on one ring: 0 is the exterior, `n` the `n`-th hole.
    Ring(usize),
    /// The position is where two rings meet, numbered as in [`Ring`](IssuePart::Ring).
    RingPair(usize, usize),
    /// The position is one face of a solid, numbered from 0 through the exterior
    /// shell's faces and then each void shell's.
    Face(usize),
}

/// One problem a check found: where it is, and which part of the geometry it
/// concerns.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Issue {
    /// The failing position, typically a point leaf at the offending coordinate.
    pub position: Geometry,
    /// The part of the geometry the position concerns.
    pub part: IssuePart,
}

/// The outcome of one [`ValidationType`] check on a geometry.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub enum ValidationResult {
    /// The check ran and found no problems.
    Success,
    /// The check could not run because a prerequisite check did not succeed. (A
    /// check that is applicable but unimplemented panics instead of reaching this
    /// state.)
    Unvalidated,
    /// The check was deliberately not run for the given [`SkipReason`]; unlike
    /// [`Unvalidated`](ValidationResult::Unvalidated) this is not a prerequisite
    /// failure but an unsuitable input the caller can fix.
    Skipped(SkipReason),
    /// The check ran and found problems; each [`Issue`] pinpoints a failing
    /// position (the failed port).
    Failed(Vec<Issue>),
}

/// Each applicable [`ValidationType`]'s [`ValidationResult`] for one geometry, as
/// returned by [`validate`].
pub type ValidationResults = std::collections::HashMap<ValidationType, ValidationResult>;

/// What running one check produced: the positions it flagged, empty when the
/// geometry passed. Doubles as the mutable buffer a `check_*` helper pushes into
/// and as the check's outcome before dependency gating. Each [`Issue`]
/// pinpoints where a problem was found, typically a point leaf at the offending
/// coordinate.
///
/// This is a two-state value (empty / non-empty); it cannot express
/// [`Unvalidated`](ValidationResult::Unvalidated), which is a gating decision
/// owned by the driver ([`resolve`]), not something a leaf check can report.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct ValidationReport(pub Vec<Issue>);

impl ValidationReport {
    /// Run a `check_*` helper into a fresh report and collect the positions it
    /// flagged.
    pub(crate) fn ran(fill: impl FnOnce(&mut ValidationReport)) -> Self {
        let mut report = ValidationReport::default();
        fill(&mut report);
        report
    }

    /// Whether any problems were recorded.
    #[inline]
    pub fn problem_recorded(&self) -> bool {
        !self.0.is_empty()
    }

    /// Record a problem at a position that concerns the geometry as a whole.
    #[inline]
    pub fn push(&mut self, position: Geometry) {
        self.0.push(Issue {
            position,
            part: IssuePart::Whole,
        });
    }

    /// Run `fill` into this report and attribute every position it records to
    /// `part`.
    pub(crate) fn record_part(&mut self, part: IssuePart, fill: impl FnOnce(&mut Self)) {
        let start = self.0.len();
        fill(self);
        for issue in &mut self.0[start..] {
            issue.part = part;
        }
    }

    /// Reduce to a gated result: no positions →
    /// [`Success`](ValidationResult::Success), otherwise
    /// [`Failed`](ValidationResult::Failed).
    #[inline]
    fn into_result(self) -> ValidationResult {
        if self.problem_recorded() {
            ValidationResult::Failed(self.0)
        } else {
            ValidationResult::Success
        }
    }
}

/// Run each of a leaf's `applicable` checks, honoring
/// [dependencies](ValidationType::dependencies), and collect every check's
/// [`ValidationResult`]. `run_one` executes a single check assuming its
/// prerequisites passed; it is invoked at most once per check.
pub(crate) fn run_checks(
    applicable: &[ValidationType],
    units: &UnitKind,
    disabled: &HashSet<ValidationType>,
    mut run_one: impl FnMut(ValidationType) -> ValidationReport,
) -> ValidationResults {
    let applicable_set: HashSet<ValidationType> = applicable.iter().copied().collect();
    let mut results = ValidationResults::new();
    for &check in applicable {
        resolve(
            check,
            &applicable_set,
            units,
            disabled,
            &mut results,
            &mut run_one,
        );
    }
    results
}

/// Checks that are only meaningful in a linear-unit frame and are
/// [`Skipped`](ValidationResult::Skipped) on an angular-unit one. The surface
/// self-intersection scan is guarded inside the mesh/solid checks (its ring-level
/// part is exact and stays valid), so [`SelfIntersection`](ValidationType::SelfIntersection)
/// is not listed here.
fn requires_linear_units(check: ValidationType) -> bool {
    matches!(check, ValidationType::Planarity)
}

/// Resolve one check, recursing into its applicable prerequisites first. A check
/// is [`Skipped`](ValidationResult::Skipped) when it needs a linear-unit frame and
/// `has_linear_units` is false, or [`Unvalidated`](ValidationResult::Unvalidated) when
/// any applicable prerequisite did not end in
/// [`Success`](ValidationResult::Success).
fn resolve(
    check: ValidationType,
    applicable: &HashSet<ValidationType>,
    units: &UnitKind,
    disabled: &HashSet<ValidationType>,
    results: &mut ValidationResults,
    run_one: &mut impl FnMut(ValidationType) -> ValidationReport,
) -> ValidationResult {
    if let Some(result) = results.get(&check) {
        return result.clone();
    }
    // A disabled optional check does not run and counts as passing, so it
    // neither reports problems nor blocks its dependents. Core checks always
    // run, ignoring the disabled set.
    if check.is_optional() && disabled.contains(&check) {
        results.insert(check, ValidationResult::Success);
        return ValidationResult::Success;
    }
    if requires_linear_units(check) {
        let skip = match units {
            UnitKind::Linear => None,
            UnitKind::Angular => Some(SkipReason::AngularFrame),
            UnitKind::Undeterminable(_) => Some(SkipReason::UndeterminableFrame),
        };
        if let Some(reason) = skip {
            let result = ValidationResult::Skipped(reason);
            results.insert(check, result.clone());
            return result;
        }
    }
    let mut blocked = false;
    for &dep in check.dependencies() {
        if applicable.contains(&dep)
            && resolve(dep, applicable, units, disabled, results, run_one)
                != ValidationResult::Success
        {
            blocked = true;
        }
    }
    let result = if blocked {
        ValidationResult::Unvalidated
    } else {
        run_one(check).into_result()
    };
    results.insert(check, result.clone());
    result
}

/// Fold one member's results into an aggregate's, combining each check: any
/// `Failed` wins (positions concatenated), then any `Unvalidated`, else `Success`.
pub(crate) fn merge_results(acc: &mut ValidationResults, other: ValidationResults) {
    for (check, incoming) in other {
        let combined = match acc.remove(&check) {
            Some(existing) => combine_results(existing, incoming),
            None => incoming,
        };
        acc.insert(check, combined);
    }
}

fn combine_results(a: ValidationResult, b: ValidationResult) -> ValidationResult {
    use ValidationResult::*;
    match (a, b) {
        (Failed(mut xs), Failed(ys)) => {
            xs.extend(ys);
            Failed(xs)
        }
        (Failed(xs), _) | (_, Failed(xs)) => Failed(xs),
        (Unvalidated, _) | (_, Unvalidated) => Unvalidated,
        // A skip is incompleteness, surfaced over a plain success.
        (Skipped(r), _) | (_, Skipped(r)) => Skipped(r),
        (Success, Success) => Success,
    }
}

/// Generate the per-check [`Validate`] trait, its `Box` forwarding impl, and the
/// [`dispatch`] bridge from one `method => ValidationType` table, so the mapping
/// has a single source of truth. Each check method defaults to a
/// `unimplemented!()` panic; a leaf overrides only the ones it supports.
macro_rules! validation_checks {
    ($($(#[$m:meta])* $method:ident => $variant:ident),+ $(,)?) => {
        /// Per-leaf validation: one method per [`ValidationType`], plus
        /// [`applicable_checks`](Validate::applicable_checks): the leaf's row of the
        /// [validation matrix](validate#default-validation-per-leaf-type).
        ///
        /// A leaf overrides `applicable_checks` and the handful of check methods it
        /// implements; every other method falls to the panicking default. The driver
        /// ([`validate`]) only ever calls a method listed in `applicable_checks`, so
        /// an inapplicable check's default body is never observed. This trait is the
        /// dispatched primitive; the free function [`validate`] owns the dependency
        /// gating and aggregate recursion.
        #[enum_dispatch::enum_dispatch]
        pub(crate) trait Validate {
            /// This leaf's row of the matrix: every check that applies to it.
            /// Defaults to none: the aggregates ([`Csg`](crate::csg::Csg), the
            /// collections) validate by recursing into their members, not by direct
            /// checks.
            fn applicable_checks(&self) -> &'static [ValidationType] {
                &[]
            }
            /// How this leaf's coordinate frame classifies for the
            /// [`linear-unit-required`](requires_linear_units) checks. Defaults to
            /// [`Linear`](UnitKind::Linear); a leaf with a possibly-angular
            /// frame overrides it from its own `frame`.
            fn unit_kind(&self) -> crate::coordinate::UnitKind {
                crate::coordinate::UnitKind::Linear
            }
            $(
                $(#[$m])*
                fn $method(&self, params: &ValidationParams) -> ValidationReport {
                    // Reached only when this check is listed in the leaf's
                    // `applicable_checks` but its detection is not yet written:
                    // a genuine `TODO`, made loud rather than silently skipped.
                    let _ = params;
                    unimplemented!(concat!(
                        stringify!($variant),
                        " validation is not implemented for this geometry type"
                    ))
                }
            )+
        }

        // The boxed enum variants (`Box<Polygon2D>`, `Box<Solid>`, …) need the trait
        // on the `Box` itself: `enum_dispatch` forwards by UFCS, not auto-deref.
        impl<T: Validate + ?Sized> Validate for Box<T> {
            fn applicable_checks(&self) -> &'static [ValidationType] {
                (**self).applicable_checks()
            }
            fn unit_kind(&self) -> crate::coordinate::UnitKind {
                (**self).unit_kind()
            }
            $(
                fn $method(&self, params: &ValidationParams) -> ValidationReport {
                    (**self).$method(params)
                }
            )+
        }

        /// Run a single check by routing a runtime [`ValidationType`] to the matching
        /// [`Validate`] method. Works on the enums (via `enum_dispatch`) and on a
        /// bare leaf such as a CSG operand's `&Solid`.
        fn dispatch<T: Validate + ?Sized>(
            leaf: &T,
            check: ValidationType,
            params: &ValidationParams,
        ) -> ValidationReport {
            match check {
                $( ValidationType::$variant => leaf.$method(params), )+
            }
        }
    };
}

validation_checks! {
    /// [`Finite`](ValidationType::Finite).
    check_finite => Finite,
    /// [`TooFewPoints`](ValidationType::TooFewPoints).
    check_too_few_points => TooFewPoints,
    /// [`DuplicatePoints`](ValidationType::DuplicatePoints).
    check_duplicate_points => DuplicatePoints,
    /// [`UnclosedRing`](ValidationType::UnclosedRing).
    check_unclosed_ring => UnclosedRing,
    /// [`SelfIntersection`](ValidationType::SelfIntersection).
    check_self_intersection => SelfIntersection,
    /// [`InteriorRingContainment`](ValidationType::InteriorRingContainment).
    check_interior_ring_containment => InteriorRingContainment,
    /// [`InteriorConnectivity`](ValidationType::InteriorConnectivity).
    check_interior_connectivity => InteriorConnectivity,
    /// [`Degenerate`](ValidationType::Degenerate).
    check_degenerate => Degenerate,
    /// [`Planarity`](ValidationType::Planarity).
    check_planarity => Planarity,
    /// [`Orientable`](ValidationType::Orientable).
    check_orientable => Orientable,
    /// [`Orientation`](ValidationType::Orientation).
    check_orientation => Orientation,
    /// [`ShellManifold`](ValidationType::ShellManifold).
    check_shell_manifold => ShellManifold,
    /// [`ShellConnected`](ValidationType::ShellConnected).
    check_shell_connected => ShellConnected,
    /// [`ShellOrientation`](ValidationType::ShellOrientation).
    check_shell_orientation => ShellOrientation,
    /// [`FaceOrientation`](ValidationType::FaceOrientation).
    check_face_orientation => FaceOrientation,
}

/// Validate a geometry by running every check that
/// [applies to its leaf type](#default-validation-per-leaf-type), honoring
/// [dependencies](#check-dependencies).
///
/// Each applicable check maps to a [`ValidationResult`]; checks whose
/// prerequisites failed are
/// [`Unvalidated`](ValidationResult::Unvalidated). Aggregates (the collections,
/// [`Csg`](crate::csg::Csg), [`GeometryCollection`](crate::GeometryCollection))
/// recurse into their members and merge the per-check results with
/// [`merge_results`].
///
/// # Default validation per leaf type
///
/// Which per-coordinate / per-ring / whole-surface checks run for each leaf type,
/// one row per [`ValidationType`]. `✓` runs, `·` does not (not applicable).
/// Finiteness (the `Finite` row) always runs. Leaf columns fold the 2D/3D pairs:
/// `Point` = Point2D/3D, `LineStr` = LineString2D/3D, `Coll` = Collection2D/3D.
///
/// | Check ╲ Leaf            | Point | LineStr | Poly2D | Poly3D | PolyMesh2D | PolyMesh3D | TriMesh2D | TriMesh3D | Solid | Csg | PtCloud | Coll |
/// |-------------------------|:-----:|:-------:|:------:|:------:|:----------:|:----------:|:---------:|:---------:|:-----:|:---:|:-------:|:----:|
/// | Finite                  |   ✓   |    ✓    |   ✓    |   ✓    |     ✓      |     ✓      |     ✓     |     ✓     |   ✓   |  ✓  |    ✓    |  ✓   |
/// | TooFewPoints            |   ·   |    ✓    |   ✓    |   ✓    |     ✓      |     ✓      |     ·     |     ·     |   ✓   |  ✓  |    ·    |  ✓   |
/// | UnclosedRing            |   ·   |    ·    |   ✓    |   ✓    |     ✓      |     ✓      |     ·     |     ·     |   ✓   |  ✓  |    ·    |  ✓   |
/// | SelfIntersection        |   ·   |    ✓    |   ✓    |   ✓    |     ✓      |     ✓      |     ·     |     ·     |   ✓   |  ✓  |    ·    |  ✓   |
/// | InteriorRingContainment |   ·   |    ·    |   ✓    |   ✓    |     ✓      |     ✓      |     ·     |     ·     |   ·   |  ·  |    ·    |  ✓   |
/// | InteriorConnectivity    |   ·   |    ·    |   ✓    |   ✓    |     ✓      |     ✓      |     ·     |     ·     |   ·   |  ·  |    ·    |  ✓   |
/// | Degenerate              |   ·   |    ✓    |   ✓    |   ✓    |     ✓      |     ✓      |     ✓     |     ✓     |   ✓   |  ✓  |    ·    |  ✓   |
/// | Planarity               |   ·   |    ·    |   ·    |   ✓    |     ·      |     ·      |     ·     |     ·     |   ·   |  ·  |    ·    |  ✓   |
/// | DuplicatePoints         |   ·   |    ✓    |   ✓    |   ✓    |     ✓      |     ✓      |     ✓     |     ✓     |   ✓   |  ✓  |    ✓    |  ✓   |
/// | Orientation             |   ·   |    ·    |   ✓    |   ✓    |     ✓      |     ✓      |     ✓     |     ✓     |   ✓   |  ✓  |    ·    |  ✓   |
/// | Orientable              |   ·   |    ·    |   ·    |   ·    |     ·      |     ✓      |     ·     |     ✓     |   ✓   |  ✓  |    ·    |  ✓   |
/// | ShellManifold           |   ·   |    ·    |   ·    |   ·    |     ·      |     ·      |     ·     |     ·     |   ✓   |  ✓  |    ·    |  ✓   |
/// | ShellConnected          |   ·   |    ·    |   ·    |   ·    |     ·      |     ·      |     ·     |     ·     |   ✓   |  ✓  |    ·    |  ✓   |
/// | ShellOrientation        |   ·   |    ·    |   ·    |   ·    |     ·      |     ·      |     ·     |     ·     |   ✓   |  ✓  |    ·    |  ✓   |
/// | FaceOrientation         |   ·   |    ·    |   ·    |   ·    |     ·      |     ·      |     ·     |     ·     |   ✓   |  ✓  |    ·    |  ✓   |
///
/// # Check dependencies
///
/// A check is only meaningful once the checks it depends on hold, so each
/// [`ValidationType`] lists its immediate prerequisites via
/// [`ValidationType::dependencies`] (transitive-close for the full set). A
/// runner should skip a check while any prerequisite fails. The relation is a
/// DAG (checked in the unit tests). `Orientation` waits for `Degenerate`
/// because a degenerate ring has no winding to judge: a face with one is
/// left unvalidated rather than passed (and so, transitively, is
/// `ShellOrientation`). Dependencies are declared per check, not per leaf
/// type, so this holds wherever both apply, including where orientation is
/// judged by edges rather than rings: a TIN with one zero-area triangle has
/// `Orientation` unvalidated, though its edge-based orientation could have
/// been checked.
///
/// | Check                        | Immediate prerequisites                  |
/// |------------------------------|------------------------------------------|
/// | `Finite` (always on)         | (none) |
/// | `TooFewPoints`               | (none) |
/// | `UnclosedRing`               | `Finite` |
/// | `DuplicatePoints`            | `Finite` |
/// | `Degenerate`                 | `Finite` |
/// | `Planarity`                  | `Finite` |
/// | `SelfIntersection`           | `Finite`, `TooFewPoints`, `UnclosedRing` |
/// | `InteriorRingContainment`    | `Finite`, `SelfIntersection` |
/// | `InteriorConnectivity`       | `Finite`, `SelfIntersection` |
/// | `Orientable`                 | (none) |
/// | `Orientation`                | `Finite`, `Orientable`, `Degenerate` |
/// | `ShellManifold`              | (none) |
/// | `ShellConnected`             | (none) |
/// | `ShellOrientation`           | `Orientation`, `ShellManifold` |
/// | `FaceOrientation`            | `Finite`, `Orientable`, `ShellManifold`, `ShellConnected` |
pub fn validate(geometry: &Geometry) -> ValidationResults {
    validate_with(geometry, &ValidationParams::default())
}

/// Like [`validate`], but with caller-supplied [`ValidationParams`] instead of the
/// defaults.
pub fn validate_with(geometry: &Geometry, params: &ValidationParams) -> ValidationResults {
    match geometry {
        // An absent geometry has nothing to validate.
        Geometry::None => ValidationResults::new(),
        Geometry::Euclidean2D(g) => validate_2d(g, params),
        Geometry::Euclidean3D(g) => validate_3d(g, params),
        Geometry::GeometryCollection(c) => {
            merge_members(c.members().iter().map(|m| validate_with(m, params)))
        }
    }
}

/// Run one leaf's applicable checks under dependency gating. The entry point for a
/// concrete leaf (and the per-leaf unit tests); [`validate`] routes enum variants
/// here after handling aggregates.
pub(crate) fn validate_leaf<T: Validate + ?Sized>(
    leaf: &T,
    params: &ValidationParams,
) -> ValidationResults {
    run_checks(
        leaf.applicable_checks(),
        &leaf.unit_kind(),
        &params.disabled_checks,
        |check| dispatch(leaf, check, params),
    )
}

/// Resolve a single check for a leaf, running only its applicable prerequisites,
/// not the leaf's other checks. Lets the per-check unit tests exercise one check
/// without tripping an unrelated, still-`unimplemented!()` sibling on the same
/// leaf.
#[cfg(test)]
pub(crate) fn validate_one<T: Validate + ?Sized>(
    leaf: &T,
    check: ValidationType,
    params: &ValidationParams,
) -> ValidationResult {
    let applicable: HashSet<ValidationType> = leaf.applicable_checks().iter().copied().collect();
    let mut results = ValidationResults::new();
    resolve(
        check,
        &applicable,
        &leaf.unit_kind(),
        &params.disabled_checks,
        &mut results,
        &mut |c| dispatch(leaf, c, params),
    )
}

fn validate_2d(g: &Euclidean2DGeometry, params: &ValidationParams) -> ValidationResults {
    match g {
        Euclidean2DGeometry::Collection(c) => {
            merge_members(c.members().iter().map(|m| validate_2d(m, params)))
        }
        leaf => validate_leaf(leaf, params),
    }
}

fn validate_3d(g: &Euclidean3DGeometry, params: &ValidationParams) -> ValidationResults {
    match g {
        Euclidean3DGeometry::Collection(c) => {
            merge_members(c.members().iter().map(|m| validate_3d(m, params)))
        }
        Euclidean3DGeometry::Csg(csg) => validate_csg(csg, params),
        leaf => validate_leaf(leaf, params),
    }
}

/// Recurse into a CSG tree, merging both operands' results; a `Csg` carries no
/// coordinates of its own.
fn validate_csg(csg: &Csg, params: &ValidationParams) -> ValidationResults {
    let (left, right) = match csg {
        Csg::Union(a, b) | Csg::Intersection(a, b) | Csg::Difference(a, b) => (a, b),
    };
    merge_members(
        [left, right]
            .into_iter()
            .map(|op| validate_operand(op, params)),
    )
}

fn validate_operand(operand: &ThreeDimensional, params: &ValidationParams) -> ValidationResults {
    match operand {
        ThreeDimensional::Solid(solid) => validate_leaf(solid.as_ref(), params),
        ThreeDimensional::Csg(csg) => validate_csg(csg, params),
    }
}

/// Merge a sequence of per-member results into one aggregate map.
fn merge_members(members: impl IntoIterator<Item = ValidationResults>) -> ValidationResults {
    let mut acc = ValidationResults::new();
    for member in members {
        merge_results(&mut acc, member);
    }
    acc
}

/// Why checks that depend on a geometry's frame were skipped, gathered across all
/// its leaves: the unit-sensitive ones (planarity, 3D surface self-intersection)
/// and the ones that need the frame's orientation sign. A leaf
/// without a unit-sensitive check (a 2D leaf, or any 3D leaf other than a
/// polygon, polygon mesh, or solid) never contributes.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct FrameSkips {
    /// At least one unit-sensitive leaf is in a known angular-unit (geographic)
    /// frame; reprojecting to a linear-unit CRS would enable those checks.
    pub angular: bool,
    /// PROJ could not classify at least one unit-sensitive leaf's CRS; the
    /// distinct failure messages, to surface rather than silently treat the
    /// frame as angular.
    pub undeterminable: Vec<String>,
    /// The orientation sign of at least one solid's frame could not be determined,
    /// so the shell and face orientation checks judged nothing; the distinct failure
    /// messages.
    pub unoriented_solids: Vec<String>,
}

impl FrameSkips {
    /// Whether any check was skipped.
    pub fn any(&self) -> bool {
        self.angular || !self.undeterminable.is_empty() || !self.unoriented_solids.is_empty()
    }

    /// Fold one solid's frame in: its units and its orientation sign.
    fn record_solid(&mut self, solid: &Solid) {
        self.record(solid.unit_kind());
        if let Err(error) = solid.frame().orientation_sign() {
            let message = error.to_string();
            if !self.unoriented_solids.contains(&message) {
                self.unoriented_solids.push(message);
            }
        }
    }

    /// Fold one leaf's frame classification in, deduplicating repeated PROJ
    /// failure messages.
    fn record(&mut self, kind: UnitKind) {
        match kind {
            UnitKind::Linear => {}
            UnitKind::Angular => self.angular = true,
            UnitKind::Undeterminable(message) => {
                if !self.undeterminable.contains(&message) {
                    self.undeterminable.push(message);
                }
            }
        }
    }
}

/// Gather why `geometry`'s unit-sensitive checks were skipped, across every
/// leaf, so a caller can warn that reprojecting to a linear-unit CRS would enable
/// planarity and 3D surface self-intersection, and can surface a CRS that PROJ
/// could not classify. A geometry with no unit-sensitive leaf yields an empty
/// (no-skip) report.
pub fn frame_skips(geometry: &Geometry) -> FrameSkips {
    let mut skips = FrameSkips::default();
    collect_frame_skips(geometry, &mut skips);
    skips
}

fn collect_frame_skips(geometry: &Geometry, skips: &mut FrameSkips) {
    match geometry {
        Geometry::None | Geometry::Euclidean2D(_) => {}
        Geometry::Euclidean3D(g) => collect_frame_skips_3d(g, skips),
        Geometry::GeometryCollection(c) => c
            .members()
            .iter()
            .for_each(|m| collect_frame_skips(m, skips)),
    }
}

fn collect_frame_skips_3d(g: &Euclidean3DGeometry, skips: &mut FrameSkips) {
    match g {
        Euclidean3DGeometry::Collection(c) => c
            .members()
            .iter()
            .for_each(|m| collect_frame_skips_3d(m, skips)),
        Euclidean3DGeometry::Csg(csg) => collect_frame_skips_csg(csg, skips),
        Euclidean3DGeometry::Solid(solid) => skips.record_solid(solid),
        // Of the rest, only Polygon3D / PolygonMesh3D override `unit_kind`; every
        // other leaf reports the `Linear` default, so it never contributes.
        leaf => skips.record(leaf.unit_kind()),
    }
}

fn collect_frame_skips_csg(csg: &Csg, skips: &mut FrameSkips) {
    let (left, right) = match csg {
        Csg::Union(a, b) | Csg::Intersection(a, b) | Csg::Difference(a, b) => (a, b),
    };
    collect_frame_skips_operand(left, skips);
    collect_frame_skips_operand(right, skips);
}

fn collect_frame_skips_operand(operand: &ThreeDimensional, skips: &mut FrameSkips) {
    match operand {
        ThreeDimensional::Solid(solid) => skips.record_solid(solid),
        ThreeDimensional::Csg(csg) => collect_frame_skips_csg(csg, skips),
    }
}

/// A ring stored closed (first == last) with its trailing closing vertex
/// dropped, so the mandatory closure is not treated as a real element (e.g. a
/// duplicate point or an extra fan corner). Open rings (and anything too short
/// to be closed) pass through unchanged.
pub fn open_ring<T: PartialEq>(ring: &[T]) -> &[T] {
    match ring.split_last() {
        Some((last, head)) if !head.is_empty() && ring.first() == Some(last) => head,
        _ => ring,
    }
}

/// Scan a 2D coordinate buffer for non-finite values, pushing one
/// [`ValidationType::Finite`] problem per offending coordinate into `report`,
/// positioned at a 2D point leaf in `frame`.
///
/// The leaf's elevation is not scanned here; see [`check_finite_elevation`].
pub(crate) fn check_finite_2d(
    frame: &CoordinateFrame,
    coords: &[[f64; 2]],
    report: &mut ValidationReport,
) {
    for c in coords.iter() {
        if !c[0].is_finite() || !c[1].is_finite() {
            report.push(Geometry::Euclidean2D(Euclidean2DGeometry::Point(
                Point2D::new(frame.clone(), *c),
            )));
        }
    }
}

/// Check a 2D leaf's single elevation for a non-finite value, pushing one
/// [`ValidationType::Finite`] problem into `report` positioned at the whole leaf
/// that `position` builds. `position` is called only on failure.
pub(crate) fn check_finite_elevation(
    z: Option<f64>,
    position: impl FnOnce() -> Geometry,
    report: &mut ValidationReport,
) {
    if z.is_some_and(|v| !v.is_finite()) {
        report.push(position());
    }
}

/// Scan 3D coordinates for non-finite values, pushing one
/// [`ValidationType::Finite`] problem per offending coordinate into `report`,
/// positioned at a 3D point leaf in `frame`. Takes an iterator so streamed
/// sources (e.g. a point cloud's decoded positions) need not be materialized.
pub(crate) fn check_finite_3d(
    frame: &CoordinateFrame,
    coords: impl IntoIterator<Item = [f64; 3]>,
    report: &mut ValidationReport,
) {
    for c in coords {
        if !c[0].is_finite() || !c[1].is_finite() || !c[2].is_finite() {
            report.push(Geometry::Euclidean3D(Euclidean3DGeometry::Point(
                Point3D::new(frame.clone(), c),
            )));
        }
    }
}

/// Report a [`ValidationType::TooFewPoints`] problem when a line (`is_ring =
/// false`, needs ≥ 2) or closed ring (`is_ring = true`, needs ≥ 4) has too few
/// coordinates, positioned at the offending line / ring as a 2D `LineString`.
pub(crate) fn check_too_few_points_2d(
    frame: &CoordinateFrame,
    coords: &[[f64; 2]],
    is_ring: bool,
    report: &mut ValidationReport,
) {
    if coords.len() < if is_ring { 4 } else { 2 } {
        report.push(Geometry::Euclidean2D(Euclidean2DGeometry::LineString(
            LineString2D::from_coords(frame.clone(), coords.iter().copied()),
        )));
    }
}

/// Report a [`ValidationType::TooFewPoints`] problem when a line (`is_ring =
/// false`, needs ≥ 2) or closed ring (`is_ring = true`, needs ≥ 4) has too few
/// coordinates, positioned at the offending line / ring as a 3D `LineString`.
pub(crate) fn check_too_few_points_3d(
    frame: &CoordinateFrame,
    coords: &[[f64; 3]],
    is_ring: bool,
    report: &mut ValidationReport,
) {
    if coords.len() < if is_ring { 4 } else { 2 } {
        report.push(Geometry::Euclidean3D(Euclidean3DGeometry::LineString(
            LineString3D::from_coords(frame.clone(), coords.iter().copied()),
        )));
    }
}

/// Report a [`ValidationType::UnclosedRing`] problem when a ring's first and last
/// coordinates differ, positioned at the offending ring as a 2D `LineString`. An
/// empty ring has nothing to close.
pub(crate) fn check_unclosed_ring_2d(
    frame: &CoordinateFrame,
    ring: &[[f64; 2]],
    report: &mut ValidationReport,
) {
    if ring.first().is_some_and(|first| Some(first) != ring.last()) {
        report.push(Geometry::Euclidean2D(Euclidean2DGeometry::LineString(
            LineString2D::from_coords(frame.clone(), ring.iter().copied()),
        )));
    }
}

/// Report a [`ValidationType::UnclosedRing`] problem when a ring's first and last
/// coordinates differ, positioned at the offending ring as a 3D `LineString`. An
/// empty ring has nothing to close.
pub(crate) fn check_unclosed_ring_3d(
    frame: &CoordinateFrame,
    ring: &[[f64; 3]],
    report: &mut ValidationReport,
) {
    if ring.first().is_some_and(|first| Some(first) != ring.last()) {
        report.push(Geometry::Euclidean3D(Euclidean3DGeometry::LineString(
            LineString3D::from_coords(frame.clone(), ring.iter().copied()),
        )));
    }
}

/// The bit pattern of a coordinate component, normalizing `-0.0` to `+0.0` so the
/// two hash and compare equal as an exact map key.
#[inline]
pub fn norm_bits(x: f64) -> u64 {
    (x + 0.0).to_bits()
}

/// A coordinate whose dimension selects the point-leaf `Geometry` that reports
/// it, letting [`check_duplicate_points`] stay generic over 2D/3D while still
/// pinpointing each failure at points of the matching dimension.
pub(crate) trait DuplicateCoord: Copy {
    /// This coordinate as a point-leaf `Geometry` in `frame`.
    fn into_point(self, frame: &CoordinateFrame) -> Geometry;

    /// This coordinate and `other` as a two-point collection in `frame`.
    fn pair_into_points(self, other: Self, frame: &CoordinateFrame) -> Geometry;
}

impl DuplicateCoord for [f64; 2] {
    fn into_point(self, frame: &CoordinateFrame) -> Geometry {
        Geometry::Euclidean2D(Euclidean2DGeometry::Point(Point2D::new(
            frame.clone(),
            self,
        )))
    }

    fn pair_into_points(self, other: Self, frame: &CoordinateFrame) -> Geometry {
        Geometry::Euclidean2D(Euclidean2DGeometry::Collection(Collection2D::new(
            [self, other].map(|c| Euclidean2DGeometry::Point(Point2D::new(frame.clone(), c))),
        )))
    }
}

impl DuplicateCoord for [f64; 3] {
    fn into_point(self, frame: &CoordinateFrame) -> Geometry {
        Geometry::Euclidean3D(Euclidean3DGeometry::Point(Point3D::new(
            frame.clone(),
            self,
        )))
    }

    fn pair_into_points(self, other: Self, frame: &CoordinateFrame) -> Geometry {
        Geometry::Euclidean3D(Euclidean3DGeometry::Collection(Collection3D::new(
            [self, other].map(|c| Euclidean3DGeometry::Point(Point3D::new(frame.clone(), c))),
        )))
    }
}

/// Report [`ValidationType::DuplicatePoints`] problems among `coords`.
/// [`duplicate_tolerance`](ValidationParams::duplicate_tolerance) decides when two
/// coordinates coincide: exact bit-equality when `None`, otherwise closer than
/// that distance. [`duplicate_counting`](ValidationParams::duplicate_counting)
/// decides what one problem stands for and where it is positioned: the offending
/// coordinate as a point, or both coordinates of a close pair as a two-point
/// collection.
///
/// The tolerant path indexes the coordinates in a k-d tree; see
/// [`duplicates_within`] and [`close_pairs_within`].
///
/// A tolerance that is not a positive finite number carries no usable radius and
/// is treated as exact equality.
///
/// # Precondition
///
/// Every coordinate must be finite. `DuplicatePoints` depends on
/// [`Finite`](ValidationType::Finite) (see
/// [`dependencies`](ValidationType::dependencies)), so the gated driver never
/// reaches this check until finiteness has passed, and this routine relies on
/// that rather than re-checking. A non-finite coordinate would corrupt detection:
/// [`norm_bits`] collides distinct NaNs into a false duplicate, and a NaN poisons
/// the k-d tree, so any caller outside the gated driver must uphold it.
pub(crate) fn check_duplicate_points<const N: usize>(
    frame: &CoordinateFrame,
    coords: impl IntoIterator<Item = [f64; N]>,
    params: &ValidationParams,
    report: &mut ValidationReport,
) where
    [f64; N]: DuplicateCoord,
{
    let tolerance = params
        .duplicate_tolerance
        .filter(|t| t.is_finite() && *t > 0.0);
    match (tolerance, params.duplicate_counting) {
        (None, counting) => {
            let mut earlier: HashMap<[u64; N], usize> = HashMap::new();
            for c in coords {
                let count = earlier.entry(c.map(norm_bits)).or_insert(0);
                match counting {
                    DuplicateCounting::ExtraPoints if *count > 0 => {
                        report.push(c.into_point(frame));
                    }
                    DuplicateCounting::ExtraPoints => {}
                    DuplicateCounting::ClosePairs => {
                        for _ in 0..*count {
                            report.push(c.pair_into_points(c, frame));
                        }
                    }
                }
                *count += 1;
            }
        }
        (Some(t), DuplicateCounting::ExtraPoints) => {
            let coords: Vec<[f64; N]> = coords.into_iter().collect();
            for (c, duplicate) in coords.iter().zip(duplicates_within(&coords, t)) {
                if duplicate {
                    report.push(c.into_point(frame));
                }
            }
        }
        (Some(t), DuplicateCounting::ClosePairs) => {
            let coords: Vec<[f64; N]> = coords.into_iter().collect();
            for (i, j) in close_pairs_within(&coords, t) {
                report.push(coords[i].pair_into_points(coords[j], frame));
            }
        }
    }
}

/// Index `coords` for radius queries. The mutable KdTree panics on degenerate
/// point distributions; ImmutableKdTree does not.
fn coordinate_tree<const N: usize>(coords: &[[f64; N]]) -> ImmutableKdTree<f64, N> {
    ImmutableKdTree::new_from_slice(coords).expect("coordinate count fits in u32")
}

/// Which of `coords` coincide with an earlier coordinate, closer than `tolerance`.
///
/// Scanning in index order, a coordinate that is not already flagged claims every
/// later coordinate closer than `tolerance` to it, so a cluster of coincident
/// coordinates is reported against its first member alone.
///
/// # Precondition
///
/// Every coordinate must be finite; a NaN poisons the k-d tree.
fn duplicates_within<const N: usize>(coords: &[[f64; N]], tolerance: f64) -> Vec<bool> {
    let mut duplicate = vec![false; coords.len()];
    if coords.len() < 2 {
        return duplicate;
    }
    let tree = coordinate_tree(coords);
    let radius = tolerance * tolerance;
    for i in 0..coords.len() {
        if duplicate[i] {
            continue;
        }
        for neighbour in tree
            .query(&coords[i])
            .within::<SquaredEuclidean<f64>>(radius)
            .exclusive_boundaries()
            .unsorted()
            .execute()
        {
            let j = neighbour.item as usize;
            if j > i {
                duplicate[j] = true;
            }
        }
    }
    duplicate
}

/// Every pair of `coords` closer than `tolerance`, as index pairs `(i, j)` with
/// `i < j`, ordered by `j` and then `i`.
///
/// # Precondition
///
/// Every coordinate must be finite; a NaN poisons the k-d tree.
fn close_pairs_within<const N: usize>(coords: &[[f64; N]], tolerance: f64) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    if coords.len() < 2 {
        return pairs;
    }
    let tree = coordinate_tree(coords);
    let radius = tolerance * tolerance;
    for (i, c) in coords.iter().enumerate() {
        for neighbour in tree
            .query(c)
            .within::<SquaredEuclidean<f64>>(radius)
            .exclusive_boundaries()
            .unsorted()
            .execute()
        {
            let j = neighbour.item as usize;
            if j > i {
                pairs.push((i, j));
            }
        }
    }
    pairs.sort_unstable_by_key(|&(i, j)| (j, i));
    pairs
}

/// Report a [`ValidationType::Orientation`] problem when a 2D ring winds the
/// wrong way. Flow's convention is counter-clockwise in canonical orientation: an
/// exterior ring must be counter-clockwise, a hole clockwise, after the stored
/// signed area is multiplied by the frame's orientation sign (see
/// [`crate::coordinate`]). `sign` is that orientation sign, computed once for the
/// whole geometry by the caller. A zero-area (degenerate / collinear) ring has no
/// meaningful winding and is left to the degeneracy check. The position is the
/// offending ring.
pub(crate) fn check_ring_orientation_2d(
    frame: &CoordinateFrame,
    sign: i8,
    ring: &[[f64; 2]],
    is_exterior: bool,
    report: &mut ValidationReport,
) {
    let area = signed_area_2d(ring) * sign as f64;
    let wrong = if is_exterior { area < 0.0 } else { area > 0.0 };
    if wrong {
        report.push(Geometry::Euclidean2D(Euclidean2DGeometry::LineString(
            LineString2D::from_coords(frame.clone(), ring.iter().copied()),
        )));
    }
}

/// Report `hole` unless it decidably winds opposite its face's exterior
/// (see [`ExteriorOrientation::hole_winding`]), `exterior` being that
/// exterior's orientation or why it has none.
///
/// A same-wound hole is misoriented. An undecidable one is reported too
/// (fail closed): its orientation cannot be confirmed, and passing it would
/// claim it had been. That covers a hole not in its face's plane
/// ([`UndecidableReason::NotCoplanar`]) and, in a geographic frame, a face
/// too close to a pole, crossing the antimeridian or circling a pole
/// ([`UndecidableReason::BeyondLimits`]; reprojecting it to a projected CRS
/// lets it be judged). A degenerate ring
/// ([`UndecidableReason::Degenerate`]) is the one exception: the
/// [`Degenerate`](ValidationType::Degenerate) check of every leaf whose
/// orientation compares holes (a polygon, a polygon mesh, and a solid's
/// polygon shells) runs the same test over every ring, and
/// [`Orientation`](ValidationType::Orientation) depends on that check, so a
/// validation run reaches here with one only if that coverage is broken. A
/// caller using this check on its own (ungated, as the buffer does) gets no
/// report for it, since a ring with no winding is a degeneracy problem
/// rather than an orientation one.
fn report_misoriented_hole(
    frame: &CoordinateFrame,
    exterior: Result<&ExteriorOrientation, UndecidableReason>,
    hole: &[[f64; 3]],
    report: &mut ValidationReport,
) {
    let winding = match exterior {
        Ok(ext) => ext.hole_winding(hole),
        Err(why) => HoleWinding::Undecidable(why),
    };
    let misoriented = match winding {
        HoleWinding::Opposite => false,
        HoleWinding::Same => true,
        HoleWinding::Undecidable(UndecidableReason::Degenerate) => false,
        HoleWinding::Undecidable(
            UndecidableReason::NotCoplanar | UndecidableReason::BeyondLimits,
        ) => true,
    };
    if misoriented {
        report.push(Geometry::Euclidean3D(Euclidean3DGeometry::LineString(
            LineString3D::from_coords(frame.clone(), hole.iter().copied()),
        )));
    }
}

/// Report a [`ValidationType::Orientation`] problem for each hole of a planar 3D
/// face that does not decidably wind opposite its exterior. A 3D face has no
/// absolute winding, so orientation is relative: a valid hole's right-hand
/// normal opposes the exterior's. The comparison is made by
/// [`face_orientation`], so a frame in degrees judges flat, sloped and
/// vertical faces alike. A hole whose winding is undecidable (near
/// perpendicular to its face, or in a geographic face too close to a pole,
/// crossing the antimeridian or circling a pole) is reported as well, as is
/// every hole of an exterior beyond those limits;
/// only a degenerate ring is not, being the degeneracy check's to report
/// (see [`report_misoriented_hole`]). The position is the offending hole
/// ring, attributed to the hole as [`IssuePart::Ring`].
pub(crate) fn check_face_orientation_3d<'a>(
    frame: &CoordinateFrame,
    exterior: &[[f64; 3]],
    interiors: impl IntoIterator<Item = &'a [[f64; 3]]>,
    report: &mut ValidationReport,
) {
    let mut holes = interiors.into_iter().peekable();
    // A hole-less face skips the PROJ lookup.
    if holes.peek().is_none() {
        return;
    }
    let ext = ExteriorOrientation::new(OrientationFrame::of(frame), exterior);
    for (i, hole) in holes.enumerate() {
        report.record_part(IssuePart::Ring(i + 1), |r| {
            report_misoriented_hole(frame, ext.as_ref().map_err(|why| *why), hole, r)
        });
    }
}

/// Checks each hole of a 3D face winds opposite its exterior, fed each ring in
/// face order (exterior first, then that face's holes) so a mesh can stream its
/// rings one at a time. Holes are judged as by [`check_face_orientation_3d`].
pub(crate) struct FaceOrientation {
    /// The current face's exterior orientation, or why it has none; `None`
    /// before the first exterior.
    exterior: Option<Result<ExteriorOrientation, UndecidableReason>>,
    /// The frame's orientation frame, resolved on the first ring.
    orientation: Option<OrientationFrame>,
}

impl FaceOrientation {
    pub(crate) fn new() -> Self {
        Self {
            exterior: None,
            orientation: None,
        }
    }

    pub(crate) fn check_ring(
        &mut self,
        frame: &CoordinateFrame,
        coords: &[[f64; 3]],
        is_exterior: bool,
        report: &mut ValidationReport,
    ) {
        let orientation = *self
            .orientation
            .get_or_insert_with(|| OrientationFrame::of(frame));
        if is_exterior {
            self.exterior = Some(ExteriorOrientation::new(orientation, coords));
        } else if let Some(ext) = &self.exterior {
            report_misoriented_hole(frame, ext.as_ref().map_err(|why| *why), coords, report);
        }
    }
}

/// Report a [`ValidationType::Orientation`] problem for each 3D face ring whose
/// winding disagrees with a neighbour: on a consistently-oriented surface every
/// shared edge is traversed in opposite directions by its two faces, so a
/// directed edge `(a, b)` seen from two faces means they wind the same way
/// across it. `rings` yields each face's vertex indices (closure optional; the
/// last vertex wraps to the first). The position is the offending ring.
pub(crate) fn check_edge_orientation_3d<R: AsRef<[u32]>>(
    frame: &CoordinateFrame,
    vertices: &[[f64; 3]],
    rings: impl IntoIterator<Item = R>,
    report: &mut ValidationReport,
) {
    let mut checker = EdgeOrientation::new();
    for ring in rings {
        checker.check_ring(frame, vertices, ring.as_ref(), report);
    }
}

/// The directed edges seen so far while checking that a set of face rings winds
/// coherently: a running accumulator so rings can be fed one at a time (e.g.
/// streamed from a decoder into a reused buffer) without collecting them all.
pub(crate) struct EdgeOrientation {
    /// Directed edges `(from, to)` already traversed by an earlier ring.
    seen: HashSet<(u32, u32)>,
}

impl EdgeOrientation {
    pub(crate) fn new() -> Self {
        Self {
            seen: HashSet::new(),
        }
    }

    /// Fold one face ring into the accumulator, reporting it when it traverses a
    /// shared edge in the same direction as an earlier ring (an orientation
    /// conflict). Self-loop edges (`a == b`) are ignored.
    pub(crate) fn check_ring(
        &mut self,
        frame: &CoordinateFrame,
        vertices: &[[f64; 3]],
        ring: &[u32],
        report: &mut ValidationReport,
    ) {
        let n = ring.len();
        if n < 2 {
            return;
        }
        let mut conflict = false;
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if a == b {
                continue;
            }
            if !self.seen.insert((a, b)) {
                conflict = true;
            }
        }
        if conflict {
            let coords: Vec<[f64; 3]> = ring.iter().map(|&i| vertices[i as usize]).collect();
            report.push(Geometry::Euclidean3D(Euclidean3DGeometry::LineString(
                LineString3D::from_coords(frame.clone(), coords),
            )));
        }
    }
}

/// Six times the signed volume of the tetrahedron from `apex` to triangle
/// `(a, b, c)`: the scalar triple product `a · (b × c)` relative to `apex`. Summed
/// over a closed surface's triangles and divided by six it gives the enclosed signed
/// volume, whose sign follows the surface's orientation. The sum does not depend on
/// `apex`, but an apex near the surface loses less precision to cancellation.
pub(crate) fn tetra_volume_6x(apex: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let [a, b, c] = [a, b, c].map(|p| [p[0] - apex[0], p[1] - apex[1], p[2] - apex[2]]);
    let cross = [
        b[1] * c[2] - b[2] * c[1],
        b[2] * c[0] - b[0] * c[2],
        b[0] * c[1] - b[1] * c[0],
    ];
    a[0] * cross[0] + a[1] * cross[1] + a[2] * cross[2]
}

/// Face-adjacency topology of a surface: which faces meet at each undirected edge
/// and in which direction, plus the face count. Built from the faces' vertex-index
/// rings and shared by the mesh modules' `pub(crate)` connectivity, `Orientable`,
/// and `ShellManifold` helpers.
pub(crate) struct FaceTopology {
    n_faces: usize,
    /// Undirected edge `(min, max)` → its incident faces, each flagged `true`
    /// when that face traverses the edge low → high.
    edges: HashMap<(u32, u32), Vec<(usize, bool)>>,
}

impl FaceTopology {
    /// An empty topology, to be populated with [`add_face`](Self::add_face).
    pub(crate) fn new() -> Self {
        Self {
            n_faces: 0,
            edges: HashMap::new(),
        }
    }

    /// Add one face from its vertex-index ring (closure optional; the last vertex
    /// wraps to the first). Self-loop edges (`a == b`) are skipped. Lets faces be
    /// fed one at a time (e.g. streamed from a decoder into a reused buffer).
    pub(crate) fn add_face(&mut self, ring: &[u32]) {
        self.add_ring(self.n_faces, ring);
    }

    /// Add one ring of face `face` (closure optional; the last vertex wraps to the
    /// first). A face with holes feeds its exterior and every hole ring under the
    /// same `face`, so they count as one face for connectivity and orientability.
    /// Self-loop edges (`a == b`) are skipped.
    pub(crate) fn add_ring(&mut self, face: usize, ring: &[u32]) {
        let f = face;
        self.n_faces = self.n_faces.max(face + 1);
        let n = ring.len();
        if n < 2 {
            return;
        }
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if a == b {
                continue;
            }
            let (key, forward) = if a < b {
                ((a, b), true)
            } else {
                ((b, a), false)
            };
            self.edges.entry(key).or_default().push((f, forward));
        }
    }

    /// Build from one vertex-index ring per face (closure optional; the last
    /// vertex wraps to the first). Self-loop edges (`a == b`) are skipped.
    pub(crate) fn from_faces<R: AsRef<[u32]>>(faces: impl IntoIterator<Item = R>) -> Self {
        let mut topology = Self::new();
        for ring in faces {
            topology.add_face(ring.as_ref());
        }
        topology
    }

    /// Whether every edge is shared by exactly two faces: a closed 2-manifold
    /// boundary (watertight: no boundary edges, no non-manifold edges).
    pub(crate) fn is_closed_manifold(&self) -> bool {
        !self.edges.is_empty() && self.edges.values().all(|inc| inc.len() == 2)
    }

    /// Report every edge that breaks [`is_closed_manifold`](Self::is_closed_manifold)
    /// as the segment between its two vertices: the boundary edges of a torn
    /// surface and the edges where more than two faces meet. Reported in vertex-index
    /// order so the output does not depend on the hash iteration order.
    pub(crate) fn report_non_manifold_edges(
        &self,
        frame: &CoordinateFrame,
        vertices: &[[f64; 3]],
        report: &mut ValidationReport,
    ) {
        let mut offending: Vec<(u32, u32)> = self
            .edges
            .iter()
            .filter(|(_, inc)| inc.len() != 2)
            .map(|(&key, _)| key)
            .collect();
        offending.sort_unstable();
        for (a, b) in offending {
            report.push(Geometry::Euclidean3D(Euclidean3DGeometry::LineString(
                LineString3D::from_coords(
                    frame.clone(),
                    [vertices[a as usize], vertices[b as usize]],
                ),
            )));
        }
    }

    /// Whether the faces form a single connected component through shared edges.
    pub(crate) fn is_connected(&self) -> bool {
        self.connected_component_count() == 1
    }

    /// The number of groups the faces fall into when faces sharing an edge are
    /// joined; 0 when there are no faces.
    pub(crate) fn connected_component_count(&self) -> usize {
        let mut uf: UnionFind = UnionFind::new(self.n_faces);
        for inc in self.edges.values() {
            for w in inc.windows(2) {
                uf.merge(w[0].0, w[1].0);
            }
        }
        (0..self.n_faces).filter(|&f| uf.root(f) == f).count()
    }

    /// Whether a consistent orientation exists: no edge is shared by more than two
    /// faces, and the per-face flip constraints have no contradiction.
    pub(crate) fn is_orientable(&self) -> bool {
        self.face_windings().is_some()
    }

    /// How each face winds relative to the others it is connected to, in face order.
    /// `None` when no consistent orientation exists.
    pub(crate) fn face_windings(&self) -> Option<Vec<FaceWinding>> {
        let mut uf: UnionFind<Parity> = UnionFind::new(self.n_faces);
        for inc in self.edges.values() {
            if inc.len() > 2 {
                return None;
            }
            if inc.len() == 2 {
                let (f1, forward1) = inc[0];
                let (f2, forward2) = inc[1];
                // Two faces that traverse a shared edge the same way disagree
                // on which side is out.
                let relation = if forward1 == forward2 {
                    Parity::Opposite
                } else {
                    Parity::Same
                };
                if !uf.union(f1, f2, relation) {
                    return None;
                }
            }
        }
        let winding = |face| {
            let (component, relation) = uf.find(face);
            FaceWinding {
                component,
                relation,
            }
        };
        Some((0..self.n_faces).map(winding).collect())
    }
}

/// How one face winds within its connected component (see
/// [`FaceTopology::face_windings`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaceWinding {
    /// The face representing the component.
    pub(crate) component: usize,
    /// Whether the face winds coherently with the representative.
    pub(crate) relation: Parity,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinate::CoordinateFrame;
    use crate::line_string::LineString3D;
    use crate::point::Point3D;
    use crate::{Euclidean3DGeometry, Geometry};

    /// Default thresholds for the tests that don't care about tuning.
    fn params() -> ValidationParams {
        ValidationParams::default()
    }

    /// The `[x, y, z]` of the 3D point leaf a failing position points at.
    fn offending_point(position: &Geometry) -> [f64; 3] {
        match position {
            Geometry::Euclidean3D(Euclidean3DGeometry::Point(p)) => p.position(),
            other => panic!("expected a 3D point position, got {other:?}"),
        }
    }

    /// The failing positions recorded for `check`, or a panic if it did not fail.
    fn failures(results: &ValidationResults, check: ValidationType) -> Vec<Geometry> {
        match results.get(&check) {
            Some(ValidationResult::Failed(issues)) => {
                issues.iter().map(|i| i.position.clone()).collect()
            }
            other => panic!("expected {check} to fail, got {other:?}"),
        }
    }

    /// The failing positions of a single [`validate_one`] result, or a panic if it
    /// did not fail.
    fn one_failure(result: ValidationResult) -> Vec<Geometry> {
        match result {
            ValidationResult::Failed(issues) => issues.into_iter().map(|i| i.position).collect(),
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    #[test]
    fn finite_point_is_valid() {
        let p = Point3D::new(CoordinateFrame::Euclidean, [1.0, 2.0, 3.0]);
        assert_eq!(
            validate_leaf(&p, &params())[&ValidationType::Finite],
            ValidationResult::Success
        );
    }

    #[test]
    fn non_finite_point_reports_not_finite() {
        let p = Point3D::new(CoordinateFrame::Euclidean, [1.0, f64::NAN, 3.0]);
        let positions = failures(&validate_leaf(&p, &params()), ValidationType::Finite);
        assert_eq!(positions.len(), 1);
        assert!(matches!(
            positions[0],
            Geometry::Euclidean3D(Euclidean3DGeometry::Point(_))
        ));
    }

    #[test]
    fn linestring_reports_each_non_finite_coordinate() {
        let ls = LineString3D::from_coords(
            CoordinateFrame::Euclidean,
            [
                [0.0, 0.0, 0.0],
                [f64::INFINITY, 1.0, 0.0],
                [2.0, f64::NAN, 0.0],
            ],
        );
        let positions = failures(&validate_leaf(&ls, &params()), ValidationType::Finite);
        assert_eq!(positions.len(), 2);
        // Each position is a 3D point leaf holding the offending coordinate.
        let first = offending_point(&positions[0]);
        assert!(first[0].is_infinite());
        assert_eq!(first[1], 1.0);
        let second = offending_point(&positions[1]);
        assert!(second[1].is_nan());
        assert_eq!(second[0], 2.0);
    }

    #[test]
    fn non_finite_elevation_reports_the_leaf_once() {
        let ls = LineString2D::from_coords_at_elevation(
            CoordinateFrame::Euclidean,
            [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]],
            f64::NAN,
        );
        let positions = failures(&validate_leaf(&ls, &params()), ValidationType::Finite);
        assert_eq!(positions.len(), 1);
        assert!(matches!(
            positions[0],
            Geometry::Euclidean2D(Euclidean2DGeometry::LineString(_))
        ));
    }

    #[test]
    fn non_finite_elevation_is_reported_without_coordinates() {
        let ls = LineString2D::from_coords_at_elevation(
            CoordinateFrame::Euclidean,
            Vec::<[f64; 2]>::new(),
            f64::INFINITY,
        );
        let positions = failures(&validate_leaf(&ls, &params()), ValidationType::Finite);
        assert_eq!(positions.len(), 1);
    }

    #[test]
    fn finite_elevation_passes() {
        let ls = LineString2D::from_coords_at_elevation(
            CoordinateFrame::Euclidean,
            [[0.0, 0.0], [1.0, 0.0]],
            10.0,
        );
        assert_eq!(
            validate_leaf(&ls, &params())[&ValidationType::Finite],
            ValidationResult::Success
        );
    }

    #[test]
    fn too_few_points_flags_single_point_line() {
        let ls = LineString3D::from_coords(CoordinateFrame::Euclidean, [[0.0, 0.0, 0.0]]);
        let positions = one_failure(validate_one(&ls, ValidationType::TooFewPoints, &params()));
        assert_eq!(positions.len(), 1);
        // The position is the offending line, not a single coordinate.
        assert!(matches!(
            positions[0],
            Geometry::Euclidean3D(Euclidean3DGeometry::LineString(_))
        ));
    }

    #[test]
    fn two_point_line_has_enough_points() {
        let ls = LineString3D::from_coords(
            CoordinateFrame::Euclidean,
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
        );
        assert_eq!(
            validate_one(&ls, ValidationType::TooFewPoints, &params()),
            ValidationResult::Success
        );
    }

    #[test]
    fn duplicate_points_exact_flags_repeated_coordinate() {
        let ls = LineString3D::from_coords(
            CoordinateFrame::Euclidean,
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
            ],
        );
        let positions = one_failure(validate_one(
            &ls,
            ValidationType::DuplicatePoints,
            &params(),
        ));
        assert_eq!(positions.len(), 1);
        assert_eq!(offending_point(&positions[0]), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn duplicate_tolerance_flags_near_coincident_points() {
        // Two vertices 0.001 apart. With the default (exact) params they are
        // distinct; a `duplicate_tolerance` of 0.01 makes them coincide.
        let ls = LineString3D::from_coords(
            CoordinateFrame::Euclidean,
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.001, 0.0, 0.0]],
        );
        assert_eq!(
            validate_one(&ls, ValidationType::DuplicatePoints, &params()),
            ValidationResult::Success
        );
        let lenient = ValidationParams {
            duplicate_tolerance: Some(0.01),
            ..Default::default()
        };
        let positions = one_failure(validate_one(&ls, ValidationType::DuplicatePoints, &lenient));
        assert_eq!(positions.len(), 1);
        assert_eq!(offending_point(&positions[0]), [0.001, 0.0, 0.0]);
    }

    #[test]
    fn duplicate_tolerance_handles_many_coordinates_on_one_axis_value() {
        // Hundreds of vertices sharing an axis value, spaced wider than the
        // tolerance: none coincide.
        let coords: Vec<[f64; 3]> = (0..500).map(|i| [0.0, i as f64, 0.0]).collect();
        let ls = LineString3D::from_coords(CoordinateFrame::Euclidean, coords);
        let lenient = ValidationParams {
            duplicate_tolerance: Some(0.01),
            ..Default::default()
        };
        assert_eq!(
            validate_one(&ls, ValidationType::DuplicatePoints, &lenient),
            ValidationResult::Success
        );
    }

    #[test]
    fn duplicate_tolerance_flags_many_coordinates_on_one_position() {
        // The line stops at one position 500 times on its way: every stop past
        // the first is a duplicate.
        let coords: Vec<[f64; 3]> = std::iter::once([0.0, 0.0, 0.0])
            .chain(std::iter::repeat_n([1.0, 0.0, 0.0], 500))
            .chain(std::iter::once([2.0, 0.0, 0.0]))
            .collect();
        let ls = LineString3D::from_coords(CoordinateFrame::Euclidean, coords);
        let lenient = ValidationParams {
            duplicate_tolerance: Some(0.01),
            ..Default::default()
        };
        let positions = one_failure(validate_one(&ls, ValidationType::DuplicatePoints, &lenient));
        assert_eq!(positions.len(), 499);
    }

    #[test]
    fn duplicate_tolerance_flags_a_non_adjacent_pair() {
        // The coincident pair is 0.0002 apart but not adjacent in the list.
        let ls = LineString3D::from_coords(
            CoordinateFrame::Euclidean,
            [[0.9999, 0.0, 0.0], [5.0, 0.0, 0.0], [1.0001, 0.0, 0.0]],
        );
        let lenient = ValidationParams {
            duplicate_tolerance: Some(0.001),
            ..Default::default()
        };
        let positions = one_failure(validate_one(&ls, ValidationType::DuplicatePoints, &lenient));
        assert_eq!(positions.len(), 1);
        assert_eq!(offending_point(&positions[0]), [1.0001, 0.0, 0.0]);
    }

    /// The points of each position `DuplicatePoints` reports on `coords` under
    /// `tolerance` and `counting`: one point for `ExtraPoints`, the two points of
    /// the pair for `ClosePairs`.
    fn duplicates_counted(
        coords: Vec<[f64; 3]>,
        tolerance: Option<f64>,
        counting: DuplicateCounting,
    ) -> Vec<Vec<[f64; 3]>> {
        let ls = LineString3D::from_coords(CoordinateFrame::Euclidean, coords);
        let params = ValidationParams {
            duplicate_tolerance: tolerance,
            duplicate_counting: counting,
            ..Default::default()
        };
        let points = |position: &Geometry| match position {
            Geometry::Euclidean3D(Euclidean3DGeometry::Collection(c)) => c
                .members()
                .iter()
                .map(|m| match m {
                    Euclidean3DGeometry::Point(p) => p.position(),
                    other => panic!("expected a point member, got {other:?}"),
                })
                .collect(),
            other => vec![offending_point(other)],
        };
        match validate_one(&ls, ValidationType::DuplicatePoints, &params) {
            ValidationResult::Success => Vec::new(),
            result => one_failure(result).iter().map(points).collect(),
        }
    }

    #[test]
    fn duplicate_counting_differs_on_a_mutually_close_cluster() {
        // Every pair of the first three coordinates is within 0.01.
        let (a, b, c) = ([0.0, 0.0, 0.0], [0.005, 0.0, 0.0], [0.008, 0.0, 0.0]);
        let coords = vec![a, b, c, [5.0, 0.0, 0.0]];
        assert_eq!(
            duplicates_counted(coords.clone(), Some(0.01), DuplicateCounting::ExtraPoints),
            vec![vec![b], vec![c]]
        );
        assert_eq!(
            duplicates_counted(coords, Some(0.01), DuplicateCounting::ClosePairs),
            vec![vec![a, b], vec![a, c], vec![b, c]]
        );
    }

    #[test]
    fn duplicate_counting_differs_on_a_chain() {
        // A-B and B-C are within 0.01, A-C is not: `ExtraPoints` drops B alone,
        // which leaves no coincidence, while `ClosePairs` counts both pairs.
        let (a, b, c) = ([0.0, 0.0, 0.0], [0.006, 0.0, 0.0], [0.012, 0.0, 0.0]);
        assert_eq!(
            duplicates_counted(vec![a, b, c], Some(0.01), DuplicateCounting::ExtraPoints),
            vec![vec![b]]
        );
        assert_eq!(
            duplicates_counted(vec![a, b, c], Some(0.01), DuplicateCounting::ClosePairs),
            vec![vec![a, b], vec![b, c]]
        );
    }

    #[test]
    fn duplicate_counting_applies_to_exact_equality() {
        // The line stops at `p` three times on its way.
        let p = [1.0, 0.0, 0.0];
        let coords = vec![[0.0, 0.0, 0.0], p, p, p, [2.0, 0.0, 0.0]];
        assert_eq!(
            duplicates_counted(coords.clone(), None, DuplicateCounting::ExtraPoints),
            vec![vec![p], vec![p]]
        );
        assert_eq!(
            duplicates_counted(coords, None, DuplicateCounting::ClosePairs),
            vec![vec![p, p]; 3]
        );
    }

    #[test]
    fn coordinates_exactly_the_tolerance_apart_are_not_close() {
        // 0.5 is exact in binary, so the distance equals the tolerance exactly.
        let coords = vec![[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [5.0, 0.0, 0.0]];
        for counting in [
            DuplicateCounting::ExtraPoints,
            DuplicateCounting::ClosePairs,
        ] {
            assert!(duplicates_counted(coords.clone(), Some(0.5), counting).is_empty());
        }
    }

    #[test]
    fn dispatch_reaches_leaf_through_geometry() {
        let g = Geometry::Euclidean3D(Euclidean3DGeometry::Point(Point3D::new(
            CoordinateFrame::Euclidean,
            [f64::NAN, 0.0, 0.0],
        )));
        assert_eq!(failures(&validate(&g), ValidationType::Finite).len(), 1);
    }

    #[test]
    fn none_geometry_yields_no_checks() {
        assert!(validate(&Geometry::None).is_empty());
    }

    #[test]
    fn a_leaf_runs_exactly_its_applicable_checks() {
        // A point's only applicable check is finiteness.
        let keys: Vec<_> = validate_leaf(
            &Point3D::new(CoordinateFrame::Euclidean, [0.0; 3]),
            &params(),
        )
        .into_keys()
        .collect();
        assert_eq!(keys, [ValidationType::Finite]);
    }

    #[test]
    #[should_panic(expected = "SelfIntersection validation is not implemented")]
    fn applicable_but_unimplemented_check_panics() {
        // A leaf listing a check it does not implement must panic loudly when
        // the check is reached, rather than report `Unvalidated`. No shipped
        // leaf is in that state anymore, so a stub stands in.
        struct Stub;
        impl Validate for Stub {
            fn applicable_checks(&self) -> &'static [ValidationType] {
                &[ValidationType::SelfIntersection]
            }
        }
        let _ = validate_one(&Stub, ValidationType::SelfIntersection, &params());
    }

    #[test]
    fn failed_prerequisite_leaves_dependents_unvalidated() {
        // A non-finite coordinate fails `Finite`, so `DuplicatePoints` (which
        // depends on it) cannot run.
        let ls = LineString3D::from_coords(
            CoordinateFrame::Euclidean,
            [[0.0, 0.0, 0.0], [f64::NAN, 0.0, 0.0]],
        );
        let results = validate_leaf(&ls, &params());
        assert!(matches!(
            results[&ValidationType::Finite],
            ValidationResult::Failed(_)
        ));
        assert_eq!(
            results[&ValidationType::DuplicatePoints],
            ValidationResult::Unvalidated
        );
    }

    #[test]
    fn disabling_an_optional_check_forces_success_without_running() {
        // A repeated coordinate fails the (optional) DuplicatePoints check.
        let ls = LineString3D::from_coords(
            CoordinateFrame::Euclidean,
            [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
            ],
        );
        assert!(matches!(
            validate_one(&ls, ValidationType::DuplicatePoints, &params()),
            ValidationResult::Failed(_)
        ));
        // Disabled: the check is not run and reports success.
        let mut disabled = params();
        disabled
            .disabled_checks
            .insert(ValidationType::DuplicatePoints);
        assert_eq!(
            validate_one(&ls, ValidationType::DuplicatePoints, &disabled),
            ValidationResult::Success
        );
    }

    #[test]
    fn disabling_a_core_check_is_ignored() {
        // TooFewPoints is a core check, so the disabled set does not apply to it.
        let ls = LineString3D::from_coords(CoordinateFrame::Euclidean, [[0.0, 0.0, 0.0]]);
        let mut disabled = params();
        disabled
            .disabled_checks
            .insert(ValidationType::TooFewPoints);
        assert!(matches!(
            validate_one(&ls, ValidationType::TooFewPoints, &disabled),
            ValidationResult::Failed(_)
        ));
    }

    #[test]
    fn optional_checks_are_flagged_optional() {
        // The optional, advisory checks.
        for optional in [
            ValidationType::DuplicatePoints,
            ValidationType::Orientable,
            ValidationType::Orientation,
            ValidationType::ShellOrientation,
            ValidationType::FaceOrientation,
        ] {
            assert!(optional.is_optional(), "{optional:?} should be optional");
        }
    }

    #[test]
    fn core_checks_are_not_optional() {
        // The core validity checks, including the degenerate check.
        for core in [
            ValidationType::Finite,
            ValidationType::TooFewPoints,
            ValidationType::UnclosedRing,
            ValidationType::SelfIntersection,
            ValidationType::InteriorRingContainment,
            ValidationType::Degenerate,
            ValidationType::ShellManifold,
            ValidationType::ShellConnected,
        ] {
            assert!(!core.is_optional(), "{core:?} should be core");
        }
    }

    /// Every `ValidationType` variant, so the dependency graph can be walked in
    /// full.
    const ALL_TYPES: [ValidationType; 14] = [
        ValidationType::Finite,
        ValidationType::TooFewPoints,
        ValidationType::DuplicatePoints,
        ValidationType::UnclosedRing,
        ValidationType::SelfIntersection,
        ValidationType::InteriorRingContainment,
        ValidationType::Degenerate,
        ValidationType::Planarity,
        ValidationType::Orientable,
        ValidationType::Orientation,
        ValidationType::ShellManifold,
        ValidationType::ShellConnected,
        ValidationType::ShellOrientation,
        ValidationType::FaceOrientation,
    ];

    #[test]
    fn documented_dependencies_hold() {
        assert_eq!(
            ValidationType::Orientation.dependencies(),
            &[
                ValidationType::Finite,
                ValidationType::Orientable,
                ValidationType::Degenerate
            ]
        );
        assert_eq!(
            ValidationType::ShellOrientation.dependencies(),
            &[ValidationType::Orientation, ValidationType::ShellManifold]
        );
        // Neither orientation check: they fail on the very faces this one reports.
        assert_eq!(
            ValidationType::FaceOrientation.dependencies(),
            &[
                ValidationType::Finite,
                ValidationType::Orientable,
                ValidationType::ShellManifold,
                ValidationType::ShellConnected
            ]
        );
        assert_eq!(
            ValidationType::InteriorRingContainment.dependencies(),
            &[ValidationType::Finite, ValidationType::SelfIntersection]
        );
        assert!(ValidationType::Finite.dependencies().is_empty());
    }

    #[test]
    fn shell_orientation_waits_for_the_degeneracy_check_through_orientation() {
        // Not an immediate prerequisite, but a transitive one: a shell with a
        // degenerate face ring leaves its shell orientation unvalidated too.
        fn reaches(from: &ValidationType, target: &ValidationType) -> bool {
            from.dependencies()
                .iter()
                .any(|dep| dep == target || reaches(dep, target))
        }
        let shell = ValidationType::ShellOrientation;
        assert!(!shell.dependencies().contains(&ValidationType::Degenerate));
        assert!(reaches(&shell, &ValidationType::Degenerate));
    }

    #[test]
    fn dependency_graph_is_acyclic() {
        // Depth-first cycle detection over the full dependency relation.
        fn reaches(from: &ValidationType, target: &ValidationType) -> bool {
            from.dependencies()
                .iter()
                .any(|dep| dep == target || reaches(dep, target))
        }
        for kind in &ALL_TYPES {
            assert!(!reaches(kind, kind), "{kind:?} depends on itself");
        }
    }
}
