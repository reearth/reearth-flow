//! A fixed sequence of maximally distinct colors for categorical renders.

use std::sync::OnceLock;

/// The color of pixels no surface covers.
pub const BACKGROUND: [u8; 3] = [0, 0, 0];

/// Most colors [`color`] hands out; past this, neighbors in the sequence get too similar.
pub const MAX_COLORS: usize = 128;

/// The `n`th palette color. Each is the sRGB grid color farthest in CIELAB from the
/// background and every earlier color, ties going to the first in grid order, so the
/// sequence never changes.
pub fn color(n: usize) -> Option<[u8; 3]> {
    static PALETTE: OnceLock<Vec<[u8; 3]>> = OnceLock::new();
    PALETTE.get_or_init(build).get(n).copied()
}

/// The `n` for which [`color`] returns `c`.
pub fn index(c: [u8; 3]) -> Option<usize> {
    (0..MAX_COLORS).find(|&n| color(n) == Some(c))
}

fn build() -> Vec<[u8; 3]> {
    const LEVELS: [u8; 8] = [0, 36, 73, 109, 146, 182, 219, 255];
    let candidates: Vec<[u8; 3]> = LEVELS
        .iter()
        .flat_map(|&r| {
            LEVELS
                .iter()
                .flat_map(move |&g| LEVELS.iter().map(move |&b| [r, g, b]))
        })
        .collect();
    let labs: Vec<[f64; 3]> = candidates.iter().map(|&c| lab(c)).collect();
    // Squared distance from each candidate to the nearest color picked so far.
    let background = lab(BACKGROUND);
    let mut nearest: Vec<f64> = labs.iter().map(|l| dist2(l, &background)).collect();
    let mut out = Vec::with_capacity(MAX_COLORS);
    while out.len() < MAX_COLORS {
        let (best, _) =
            nearest.iter().enumerate().fold(
                (0, -1.0),
                |acc, (i, &d)| if d > acc.1 { (i, d) } else { acc },
            );
        out.push(candidates[best]);
        for (d, l) in nearest.iter_mut().zip(&labs) {
            *d = d.min(dist2(l, &labs[best]));
        }
    }
    out
}

fn dist2(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// sRGB to CIELAB (D65).
fn lab(c: [u8; 3]) -> [f64; 3] {
    let lin = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_distinct_and_not_background() {
        let colors: Vec<_> = (0..MAX_COLORS).map(|n| color(n).unwrap()).collect();
        let unique: std::collections::HashSet<_> = colors.iter().collect();
        assert_eq!(unique.len(), MAX_COLORS);
        assert!(!colors.contains(&BACKGROUND));
        assert_eq!(color(MAX_COLORS), None);
    }
}
