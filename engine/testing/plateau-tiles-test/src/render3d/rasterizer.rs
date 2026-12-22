use crate::rasterize::Canvas;
use glam::{Mat4, Vec3, Vec4};

/// The nearest surface at one pixel.
#[derive(Debug, Clone, Copy)]
pub struct Fragment {
    /// Euclidean distance from the camera.
    pub depth: f32,
    /// Index into the rendered triangles.
    pub triangle: usize,
    /// Perspective-correct weights of the triangle's three vertices.
    pub bary: [f32; 3],
}

/// Renders the nearest fragment of camera-relative `triangles` at each pixel, row
/// major; background pixels are `None`.
///
/// Backface-culls CCW-front triangles (glTF convention) and clips them at the
/// near plane, as a GPU does.
pub fn render_fragments(
    triangles: &[[Vec3; 3]],
    view_proj: Mat4,
    width: usize,
    height: usize,
) -> Vec<Option<Fragment>> {
    render_fragments_by(triangles, view_proj, width, height, |depth, old| {
        depth < old.depth
    })
}

/// Draws each triangle in its flat color from `colors`, with CesiumJS's `LESS_OR_EQUAL`
/// depth test: of two surfaces at exactly the same depth, the later one is shown.
pub fn render_colors(
    triangles: &[[Vec3; 3]],
    colors: &[[u8; 3]],
    background: [u8; 3],
    view_proj: Mat4,
    width: usize,
    height: usize,
) -> image::RgbImage {
    let fragments = render_fragments_by(triangles, view_proj, width, height, |depth, old| {
        depth <= old.depth
    });
    image::RgbImage::from_fn(width as u32, height as u32, |x, y| {
        let color =
            fragments[y as usize * width + x as usize].map_or(background, |f| colors[f.triangle]);
        image::Rgb(color)
    })
}

/// `wins(depth, stored)` decides whether a new fragment replaces the stored one.
fn render_fragments_by(
    triangles: &[[Vec3; 3]],
    view_proj: Mat4,
    width: usize,
    height: usize,
    wins: impl Fn(f32, &Fragment) -> bool,
) -> Vec<Option<Fragment>> {
    let mut fragments = vec![None; width * height];
    for (index, tri) in triangles.iter().enumerate() {
        for screen in project_triangle(tri, view_proj, width, height) {
            rasterize_triangle(index, &screen, &mut fragments, width, height, &wins);
        }
    }
    fragments
}

/// Renders a depth buffer of camera-relative `triangles` as a `Canvas`. Pixel
/// values are the Euclidean distance from the camera to the nearest surface;
/// background pixels are `f32::INFINITY`.
pub fn render_depth(
    triangles: &[[Vec3; 3]],
    view_proj: Mat4,
    width: usize,
    height: usize,
) -> Canvas {
    Canvas {
        data: render_fragments(triangles, view_proj, width, height)
            .iter()
            .map(|f| f.map_or(f32::INFINITY, |f| f.depth))
            .collect(),
        width,
        height,
    }
}

#[derive(Clone, Copy)]
struct ScreenVert {
    x: f32,
    y: f32,
    /// 1/clip.w, for perspective-correct interpolation of `pos_over_w`.
    inv_w: f32,
    /// Camera-relative position of this vertex, divided by clip.w.
    pos_over_w: Vec3,
    /// This vertex as weights of the source triangle's vertices.
    source: [f32; 3],
}

/// A vertex in clip space, tracked with its position and source-triangle weights.
#[derive(Clone, Copy)]
struct ClipVert {
    clip: Vec4,
    position: Vec3,
    source: [f32; 3],
}

impl ClipVert {
    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            clip: self.clip.lerp(other.clip, t),
            position: self.position.lerp(other.position, t),
            source: std::array::from_fn(|i| {
                self.source[i] + (other.source[i] - self.source[i]) * t
            }),
        }
    }
}

/// Projects a world-space (camera-relative) triangle to screen space, clipped at
/// the near plane (clip z >= 0, the DirectX depth range). Returns a fan of up to
/// two triangles with the source triangle's winding.
fn project_triangle(
    tri: &[Vec3; 3],
    view_proj: Mat4,
    width: usize,
    height: usize,
) -> Vec<[ScreenVert; 3]> {
    let input: [ClipVert; 3] = std::array::from_fn(|i| {
        let mut source = [0.0; 3];
        source[i] = 1.0;
        ClipVert {
            clip: view_proj * tri[i].extend(1.0),
            position: tri[i],
            source,
        }
    });
    // Sutherland-Hodgman against the single plane z = 0.
    let mut polygon: Vec<ClipVert> = Vec::with_capacity(4);
    for i in 0..3 {
        let (a, b) = (input[i], input[(i + 1) % 3]);
        let (da, db) = (a.clip.z, b.clip.z);
        if da >= 0.0 {
            polygon.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            polygon.push(a.lerp(b, da / (da - db)));
        }
    }
    let to_screen = |v: &ClipVert| -> Option<ScreenVert> {
        if v.clip.w <= 0.0 {
            return None;
        }
        let inv_w = 1.0 / v.clip.w;
        Some(ScreenVert {
            x: (v.clip.x * inv_w * 0.5 + 0.5) * width as f32,
            y: (1.0 - (v.clip.y * inv_w * 0.5 + 0.5)) * height as f32,
            inv_w,
            pos_over_w: v.position * inv_w,
            source: v.source,
        })
    };
    let Some(screen) = polygon.iter().map(to_screen).collect::<Option<Vec<_>>>() else {
        return Vec::new();
    };
    (1..screen.len().saturating_sub(1))
        .map(|i| [screen[0], screen[i], screen[i + 1]])
        .collect()
}

fn edge(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

/// Edge-function rasterization over the triangle's screen-space bounding box.
fn rasterize_triangle(
    triangle: usize,
    v: &[ScreenVert; 3],
    fragments: &mut [Option<Fragment>],
    width: usize,
    height: usize,
    wins: &impl Fn(f32, &Fragment) -> bool,
) {
    let (p0, p1, p2) = ((v[0].x, v[0].y), (v[1].x, v[1].y), (v[2].x, v[2].y));
    let area = edge(p0, p1, p2);
    // CCW-front (glTF) becomes negative-area in screen space, since the NDC->screen
    // y-flip reverses winding sense. area >= 0 is degenerate or backfacing.
    if area >= 0.0 {
        return;
    }

    let min_x_f = p0.0.min(p1.0).min(p2.0).floor();
    let max_x_f = p0.0.max(p1.0).max(p2.0).ceil();
    let min_y_f = p0.1.min(p1.1).min(p2.1).floor();
    let max_y_f = p0.1.max(p1.1).max(p2.1).ceil();

    if max_x_f < 0.0 || max_y_f < 0.0 || min_x_f >= width as f32 || min_y_f >= height as f32 {
        return;
    }

    let min_x = min_x_f.max(0.0) as usize;
    let min_y = min_y_f.max(0.0) as usize;
    let max_x = (max_x_f.min(width as f32 - 1.0)) as usize;
    let max_y = (max_y_f.min(height as f32 - 1.0)) as usize;

    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let p = (px as f32 + 0.5, py as f32 + 0.5);
            let w0 = edge(p1, p2, p);
            let w1 = edge(p2, p0, p);
            let w2 = edge(p0, p1, p);
            if w0 > 0.0 || w1 > 0.0 || w2 > 0.0 {
                continue;
            }
            // Perspective-correct interpolation: 1/w and (attr/w) are affine in
            // screen space, so interpolate those, then recover the attribute.
            let inv_w = (w0 * v[0].inv_w + w1 * v[1].inv_w + w2 * v[2].inv_w) / area;
            let pos_over_w =
                (w0 * v[0].pos_over_w + w1 * v[1].pos_over_w + w2 * v[2].pos_over_w) / area;
            let depth = (pos_over_w / inv_w).length();
            let idx = py * width + px;
            if depth.is_finite() && fragments[idx].as_ref().is_none_or(|old| wins(depth, old)) {
                let s = 1.0 / (area * inv_w);
                let local = [
                    w0 * v[0].inv_w * s,
                    w1 * v[1].inv_w * s,
                    w2 * v[2].inv_w * s,
                ];
                fragments[idx] = Some(Fragment {
                    depth,
                    triangle,
                    bary: std::array::from_fn(|j| (0..3).map(|k| local[k] * v[k].source[j]).sum()),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::{proj::directx, view::look_at_mat4};

    #[test]
    fn test_render_depth_single_triangle_covers_expected_pixels() {
        let width = 64;
        let height = 64;
        let view_proj = directx::orthographic(-1.0, 1.0, -1.0, 1.0, 0.1, 10.0);
        let triangles = vec![[
            Vec3::new(-0.5, -0.5, -1.0),
            Vec3::new(0.5, -0.5, -1.0),
            Vec3::new(0.0, 0.5, -1.0),
        ]];

        let canvas = render_depth(&triangles, view_proj, width, height);

        let center_idx = (height / 2) * width + width / 2;
        assert!(
            canvas.data[center_idx].is_finite(),
            "center pixel should be covered by the triangle, got {}",
            canvas.data[center_idx]
        );

        let corner_idx = 0;
        assert_eq!(
            canvas.data[corner_idx],
            f32::INFINITY,
            "corner pixel should be background"
        );
    }

    #[test]
    fn test_render_depth_nearer_triangle_wins_zbuffer() {
        let width = 16;
        let height = 16;
        let view_proj = directx::orthographic(-1.0, 1.0, -1.0, 1.0, 0.1, 10.0);

        let far_tri = [
            Vec3::new(-1.0, -1.0, -5.0),
            Vec3::new(1.0, -1.0, -5.0),
            Vec3::new(0.0, 1.0, -5.0),
        ];
        let near_tri = [
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(0.0, 1.0, -1.0),
        ];

        let far_first = render_depth(&[far_tri, near_tri], view_proj, width, height);
        let near_first = render_depth(&[near_tri, far_tri], view_proj, width, height);

        let center_idx = (height / 2) * width + width / 2;
        assert!(
            (far_first.data[center_idx] - near_first.data[center_idx]).abs() < 1e-6,
            "z-buffer result should not depend on draw order: {} vs {}",
            far_first.data[center_idx],
            near_first.data[center_idx]
        );
    }

    #[test]
    fn test_render_depth_triangle_behind_camera_is_dropped() {
        let width = 8;
        let height = 8;
        let view_proj = directx::perspective(90.0_f32.to_radians(), 1.0, 1.0, 100.0)
            * look_at_mat4(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), Vec3::Y);
        // Entirely behind the camera (positive z, looking down -z).
        let triangles = vec![[
            Vec3::new(-1.0, -1.0, 5.0),
            Vec3::new(1.0, -1.0, 5.0),
            Vec3::new(0.0, 1.0, 5.0),
        ]];

        let canvas = render_depth(&triangles, view_proj, width, height);
        assert!(
            canvas.data.iter().all(|&d| d == f32::INFINITY),
            "no pixel should be covered"
        );
    }

    #[test]
    fn test_colors_tie_shows_later_triangle() {
        let view_proj = directx::orthographic(-1.0, 1.0, -1.0, 1.0, 0.1, 10.0);
        let tri = [
            Vec3::new(-1.0, -1.0, -2.0),
            Vec3::new(1.0, -1.0, -2.0),
            Vec3::new(0.0, 1.0, -2.0),
        ];
        let colors = [[255, 0, 0], [0, 255, 0]];
        let image = render_colors(&[tri, tri], &colors, [0; 3], view_proj, 16, 16);
        assert_eq!(image.get_pixel(8, 8).0, colors[1]);
    }

    #[test]
    fn test_colors_nearer_surface_still_wins() {
        let view_proj = directx::orthographic(-1.0, 1.0, -1.0, 1.0, 0.1, 10.0);
        let far = [
            Vec3::new(-1.0, -1.0, -5.0),
            Vec3::new(1.0, -1.0, -5.0),
            Vec3::new(0.0, 1.0, -5.0),
        ];
        let near = [
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(0.0, 1.0, -1.0),
        ];
        let colors = [[255, 0, 0], [0, 255, 0]];
        let image = render_colors(&[near, far], &colors, [0; 3], view_proj, 16, 16);
        assert_eq!(image.get_pixel(8, 8).0, colors[0]);
    }

    #[test]
    fn test_large_near_triangle_hides_small_far_one() {
        // The near triangle's corners are farther from the camera than the far one's.
        let view_proj = directx::perspective(std::f32::consts::FRAC_PI_2, 1.0, 1.0, 100.0);
        let near = [
            Vec3::new(-10.0, -10.0, -2.0),
            Vec3::new(10.0, -10.0, -2.0),
            Vec3::new(0.0, 10.0, -2.0),
        ];
        let far = [
            Vec3::new(-1.0, -1.0, -3.0),
            Vec3::new(1.0, -1.0, -3.0),
            Vec3::new(0.0, 1.0, -3.0),
        ];
        let colors = [[255, 0, 0], [0, 255, 0]];
        let image = render_colors(&[near, far], &colors, [0; 3], view_proj, 16, 16);
        assert_eq!(image.get_pixel(8, 8).0, colors[0]);
    }

    #[test]
    fn test_triangle_crossing_near_plane_is_clipped_not_dropped() {
        let view_proj = directx::perspective(90.0_f32.to_radians(), 1.0, 1.0, 100.0)
            * look_at_mat4(Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0), Vec3::Y);
        // A floor under the camera running from behind it to far ahead.
        let floor = [
            Vec3::new(-10.0, -1.0, 5.0),
            Vec3::new(10.0, -1.0, 5.0),
            Vec3::new(0.0, -1.0, -50.0),
        ];
        let fragments = render_fragments(&[floor], view_proj, 16, 16);
        let below_center = fragments[12 * 16 + 8].expect("floor should cover the lower half");
        let bary_sum: f32 = below_center.bary.iter().sum();
        assert!(
            (bary_sum - 1.0).abs() < 1e-4,
            "bary should refer to the source triangle"
        );
        assert!(fragments[2 * 16 + 8].is_none(), "nothing above the horizon");
    }

    #[test]
    fn test_render_depth_culls_backfacing_triangle() {
        let width = 32;
        let height = 32;
        let view_proj = directx::orthographic(-1.0, 1.0, -1.0, 1.0, 0.1, 10.0);
        // CCW (front-facing): visible.
        let front = [
            Vec3::new(-0.5, -0.5, -1.0),
            Vec3::new(0.5, -0.5, -1.0),
            Vec3::new(0.0, 0.5, -1.0),
        ];
        // Reversed winding: backfacing, culled.
        let back = [front[0], front[2], front[1]];

        let front_canvas = render_depth(&[front], view_proj, width, height);
        let back_canvas = render_depth(&[back], view_proj, width, height);

        let center_idx = (height / 2) * width + width / 2;
        assert!(
            front_canvas.data[center_idx].is_finite(),
            "front-facing triangle should be visible"
        );
        assert!(
            back_canvas.data.iter().all(|&d| d == f32::INFINITY),
            "backfacing triangle should be culled"
        );
    }
}
