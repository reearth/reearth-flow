//! A minimal software renderer: camera + triangle soup in, a depth `Canvas` or an
//! unlit color image out. Has no knowledge of glTF, 3D Tiles, or any other
//! source format.

pub mod camera;
pub mod input;
pub mod palette;
pub mod rasterizer;
pub mod shade;
