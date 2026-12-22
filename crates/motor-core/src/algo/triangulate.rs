// Adapted from Godot Engine (MIT): core/math/triangulate.h, core/math/triangulate.cpp. See LICENSES/godot-LICENSE.txt
//! Ear-clipping triangulation of simple polygons (no holes, no self-crossings).

use super::{funcs::CMP_EPSILON, geometry2d::polygon_signed_area};
use glam::Vec2;

/// Splits a polygon (either winding) into `n - 2` triangles of vertex indices,
/// counter-clockwise with +y up. `None` with fewer than 3 vertices or when it gets stuck,
/// usually because the polygon crosses itself.
pub fn triangulate(polygon: &[Vec2]) -> Option<Vec<[usize; 3]>> {
    if polygon.len() < 3 {
        return None;
    }
    // Vertices still to clip, counter-clockwise.
    let mut left: Vec<usize> = (0..polygon.len()).collect();
    if polygon_signed_area(polygon) <= 0.0 {
        left.reverse();
    }
    let mut triangles = Vec::with_capacity(polygon.len() - 2);
    let mut relaxed = false;
    let mut tries = 2 * left.len();
    let mut v = left.len() - 1;
    while left.len() > 2 {
        if tries == 0 {
            if relaxed {
                return None;
            }
            // Aligned vertices can block the strict checks: allow flat triangles as a last resort.
            relaxed = true;
            tries = 2 * left.len() + 1;
        }
        tries -= 1;

        let n = left.len();
        let u = if v < n { v } else { 0 };
        v = (u + 1) % n;
        let w = (v + 1) % n;
        if is_ear(polygon, &left, [u, v, w], relaxed) {
            triangles.push([left[u], left[v], left[w]]);
            left.remove(v);
            tries = 2 * left.len();
        }
    }
    Some(triangles)
}

/// Whether the corner `u`,`v`,`w` (positions in `left`) is convex and holds no other vertex.
fn is_ear(polygon: &[Vec2], left: &[usize], corner: [usize; 3], relaxed: bool) -> bool {
    let [a, b, c] = corner.map(|i| polygon[left[i]]);
    let min_cross = if relaxed { -CMP_EPSILON } else { CMP_EPSILON };
    if (b - a).perp_dot(c - a) < min_cross {
        return false;
    }
    !left.iter().enumerate().any(|(i, &vertex)| {
        let p = polygon[vertex];
        let sides = [
            (c - b).perp_dot(p - b),
            (a - c).perp_dot(p - c),
            (b - a).perp_dot(p - a),
        ];
        // A vertex on the edge blocks the ear, except in the relaxed round.
        !corner.contains(&i)
            && sides
                .iter()
                .all(|&s| if relaxed { s > 0.0 } else { s >= 0.0 })
    })
}
