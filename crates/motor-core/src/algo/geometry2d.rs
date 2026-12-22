// Adapted from Godot Engine (MIT): core/math/geometry_2d.h, core/math/geometry_2d.cpp. See LICENSES/godot-LICENSE.txt
//! 2D queries on points, segments, circles and polygons. Polygons are open vertex lists
//! (the last vertex joins the first); orientation assumes +y up.

use super::funcs::{is_equal_approx, CMP_EPSILON};
use glam::Vec2;

/// Closest points `(on p1-q1, on p2-q2)` between two segments; their distance is `c1.distance(c2)`.
pub fn closest_points_between_segments(p1: Vec2, q1: Vec2, p2: Vec2, q2: Vec2) -> (Vec2, Vec2) {
    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);
    if a <= CMP_EPSILON && e <= CMP_EPSILON {
        return (p1, p2); // both are points
    }
    let (s, t) = if a <= CMP_EPSILON {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= CMP_EPSILON {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            // Parallel segments: any s works, take 0.
            let s = if denom != 0.0 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let t = (b * s + f) / e;
            if t < 0.0 {
                ((-c / a).clamp(0.0, 1.0), 0.0)
            } else if t > 1.0 {
                (((b - c) / a).clamp(0.0, 1.0), 1.0)
            } else {
                (s, t)
            }
        }
    };
    (p1 + d1 * s, p2 + d2 * t)
}

/// Closest point to `point` on segment `a`-`b`.
pub fn closest_point_to_segment(point: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let n = b - a;
    let l2 = n.length_squared();
    if l2 < 1e-20 {
        return a; // degenerate segment
    }
    let d = n.dot(point - a) / l2;
    if d <= 0.0 {
        a
    } else if d >= 1.0 {
        b
    } else {
        a + n * d
    }
}

/// Closest point to `point` on the infinite line through `a` and `b`.
pub fn closest_point_to_segment_uncapped(point: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let n = b - a;
    let l2 = n.length_squared();
    if l2 < 1e-20 {
        return a;
    }
    a + n * (n.dot(point - a) / l2)
}

/// Strictly inside triangle `a`,`b`,`c` (either winding); points on an edge are outside.
pub fn is_point_in_triangle(point: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
    let (an, bn, cn) = (a - point, b - point, c - point);
    let orientation = an.perp_dot(bn) > 0.0;
    (bn.perp_dot(cn) > 0.0) == orientation && (cn.perp_dot(an) > 0.0) == orientation
}

/// Where the line `from_a + t*dir_a` crosses `from_b + u*dir_b`; `None` when parallel.
pub fn line_intersects_line(from_a: Vec2, dir_a: Vec2, from_b: Vec2, dir_b: Vec2) -> Option<Vec2> {
    let denom = dir_b.y * dir_a.x - dir_b.x * dir_a.y;
    if denom.abs() < CMP_EPSILON {
        return None;
    }
    let v = from_a - from_b;
    let t = (dir_b.x * v.y - dir_b.y * v.x) / denom;
    Some(from_a + t * dir_a)
}

/// Crossing point of segments `from_a`-`to_a` and `from_b`-`to_b`. Touching ends count;
/// parallel and collinear segments never intersect.
pub fn segment_intersects_segment(
    from_a: Vec2,
    to_a: Vec2,
    from_b: Vec2,
    to_b: Vec2,
) -> Option<Vec2> {
    let b = to_a - from_a;
    let ab_len = b.dot(b);
    if ab_len <= 0.0 {
        return None;
    }
    // Rotate and scale so that segment A runs from (0,0) to (1,0).
    let bn = b / ab_len;
    let to_frame = |p: Vec2| Vec2::new(p.x * bn.x + p.y * bn.y, p.y * bn.x - p.x * bn.y);
    let c = to_frame(from_b - from_a);
    let d = to_frame(to_b - from_a);
    // Both ends of B on the same side of A's line.
    if (c.y < -CMP_EPSILON && d.y < -CMP_EPSILON) || (c.y > CMP_EPSILON && d.y > CMP_EPSILON) {
        return None;
    }
    if is_equal_approx(c.y, d.y) {
        return None; // parallel or collinear
    }
    let ab_pos = d.x + (c.x - d.x) * d.y / (d.y - c.y);
    if !(0.0..=1.0).contains(&ab_pos) {
        return None;
    }
    Some(from_a + b * ab_pos)
}

/// Inside or on the circle.
pub fn is_point_in_circle(point: Vec2, center: Vec2, radius: f32) -> bool {
    point.distance_squared(center) <= radius * radius
}

/// First `t` in `[0, 1]` where `from + t*(to - from)` touches the circle's edge; `None`
/// when the segment stays fully inside or fully outside.
pub fn segment_intersects_circle(from: Vec2, to: Vec2, center: Vec2, radius: f32) -> Option<f32> {
    let line = to - from;
    let to_line = from - center;
    let a = line.dot(line);
    let b = 2.0 * to_line.dot(line);
    let c = to_line.dot(to_line) - radius * radius;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    [(-b - sq) / (2.0 * a), (-b + sq) / (2.0 * a)]
        .into_iter()
        .find(|t| (0.0..=1.0).contains(t))
}

/// Signed shoelace area: positive counter-clockwise (+y up). Fewer than 3 vertices: 0.
pub fn polygon_signed_area(polygon: &[Vec2]) -> f32 {
    if polygon.len() < 3 {
        return 0.0;
    }
    // Godot's clockwise sum, which is -2 × the signed area.
    let sum: f32 = edges(polygon)
        .map(|(v1, v2)| (v2.x - v1.x) * (v2.y + v1.y))
        .sum();
    -0.5 * sum
}

/// Clockwise with +y up (counter-clockwise on screen, where +y is down).
pub fn is_polygon_clockwise(polygon: &[Vec2]) -> bool {
    polygon_signed_area(polygon) < 0.0
}

/// Inside or on the edge of the polygon (even-odd rule).
pub fn is_point_in_polygon(point: Vec2, polygon: &[Vec2]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let (lo, hi) = polygon
        .iter()
        .fold((Vec2::splat(1e20), Vec2::splat(-1e20)), |(lo, hi), &p| {
            (lo.min(p), hi.max(p))
        });
    // A far point at an odd angle, so the ray avoids passing exactly through vertices.
    let far = hi + (hi - lo) * Vec2::new(1.221313, 1.512312);
    let mut intersections = 0;
    for (v1, v2) in edges(polygon) {
        if let Some(res) = segment_intersects_segment(v1, v2, point, far) {
            intersections += 1;
            if is_equal_approx(res.x, point.x) && is_equal_approx(res.y, point.y) {
                return true; // on an edge
            }
        }
    }
    intersections % 2 == 1
}

/// Whether segment `from`-`to` crosses or touches any edge of the polygon.
pub fn is_segment_intersecting_polygon(from: Vec2, to: Vec2, polygon: &[Vec2]) -> bool {
    edges(polygon).any(|(v1, v2)| segment_intersects_segment(from, to, v1, v2).is_some())
}

fn edges(polygon: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(&a, &b)| (a, b))
}
