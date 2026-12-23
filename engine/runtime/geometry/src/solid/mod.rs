//! Solid leaf.
//!
//! A `Solid` is bounded by one exterior `Shell` and any number of interior
//! `Shell`s (hollow voids). Each `Shell` is either a `PolygonMesh` or a
//! `TriangularMesh`, so a boundary that arrives as a TIN stays a triangle mesh
//! and a general one stays a polygon mesh, without forcing a single mesh kind on
//! every shell. (`Shell` rather than `Surface`, to avoid colliding with the
//! CityGML `Surface` name.) Solids are 3D only; their shells are coordless
//! raw meshes and the one frame lives on the `Solid`.

use serde::{Deserialize, Serialize};

use crate::appearance::Appearance;
use crate::coordinate::CoordinateFrame;
use crate::polygon_mesh::{FaceVisit, PolygonMesh3DData};
use crate::triangular_mesh::TriangularMesh3DData;

mod constructor;
mod ops;
#[cfg(feature = "new-geometry")]
mod predicates;
#[cfg(feature = "new-geometry")]
mod validation;
#[cfg(feature = "new-geometry")]
pub use validation::FaceOrientation;

/// One closed boundary of a [`Solid`]: a general polygon mesh or a triangle
/// mesh, stored as coordinate-free mesh data so the boundary cannot carry a
/// frame of its own — its frame is the `Solid`'s.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "schema", schemars(title = "Boundary shell"))]
pub enum Shell {
    PolygonMesh(PolygonMesh3DData),
    TriangularMesh(TriangularMesh3DData),
}

impl Shell {
    /// The shell's vertex pool, regardless of mesh kind.
    #[inline]
    pub fn vertices(&self) -> &[[f64; 3]] {
        match self {
            Shell::PolygonMesh(d) => d.vertices(),
            Shell::TriangularMesh(d) => d.vertices(),
        }
    }

    /// The number of boundary faces, regardless of mesh kind.
    #[inline]
    pub fn num_faces(&self) -> usize {
        match self {
            Shell::PolygonMesh(d) => d.num_faces(),
            Shell::TriangularMesh(d) => d.num_triangles(),
        }
    }

    /// A solid's appearance lives on its shells, one per boundary, not on the solid.
    #[inline]
    pub fn appearance(&self) -> &Option<Appearance> {
        match self {
            Shell::PolygonMesh(d) => d.appearance(),
            Shell::TriangularMesh(d) => d.appearance(),
        }
    }

    /// Invoke `f` once per boundary face; see [`PolygonMesh3DData::for_each_face`].
    #[inline]
    pub fn for_each_face(&self, f: impl FnMut(FaceVisit<'_>)) {
        match self {
            Shell::PolygonMesh(d) => d.for_each_face(f),
            Shell::TriangularMesh(d) => d.for_each_face(f),
        }
    }
}

/// A volumetric solid bounded by an exterior shell and any number of interior
/// (void) shells. Appearance lives on each shell's mesh.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "schema", schemars(title = "Solid"))]
pub struct Solid {
    /// Coordinate frame this solid's shells are expressed in; the shells
    /// themselves are coordless raw meshes.
    #[cfg_attr(feature = "schema", schemars(title = "Coordinate frame"))]
    frame: CoordinateFrame,
    #[cfg_attr(feature = "schema", schemars(title = "Exterior shell"))]
    exterior: Shell,
    /// Hollow voids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(title = "Interior shells (voids)"))]
    interiors: Vec<Shell>,
}

impl Solid {
    /// The coordinate frame this solid's shells are expressed in.
    #[inline]
    pub fn frame(&self) -> &CoordinateFrame {
        &self.frame
    }

    /// The exterior boundary shell.
    #[inline]
    pub fn exterior(&self) -> &Shell {
        &self.exterior
    }

    /// The interior (void) boundary shells.
    #[inline]
    pub fn interiors(&self) -> &[Shell] {
        &self.interiors
    }
}

// A solid is one logical volume, not a multi-part container.
crate::unsupported!(Solid: Split);
#[cfg(feature = "new-geometry")]
crate::unsupported!(Solid: DecomposeIntoEdgeConnectedParts, DecomposeIntoManifolds);

#[cfg(feature = "new-geometry")]
crate::unsupported!(Solid: Extrude);
