// Adapted from Godot Engine (MIT): scene/resources/curve.h, scene/resources/curve.cpp. See LICENSES/godot-LICENSE.txt
//! A path through 2D points, joined by cubic Bézier segments.

use super::{
    funcs::is_equal_approx,
    geometry2d::closest_point_to_segment,
    interp::{bezier_derivative, bezier_interpolate, cubic_interpolate},
};
use glam::{vec2, Vec2};

pub const DEFAULT_BAKE_INTERVAL: f32 = 5.0;

/// Most times that baking halves each segment.
const BAKE_STAGES: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub position: Vec2,
    /// Control points, relative to `position`, of the segments that arrive here and leave here.
    pub control_in: Vec2,
    pub control_out: Vec2,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Curve2d {
    pub points: Vec<Point>,
}

impl Curve2d {
    /// Position at `t` (0 to 1) of the segment that starts at point `index`; the last point
    /// from there on, zero without points.
    pub fn sample(&self, index: usize, t: f32) -> Vec2 {
        match (self.points.get(index), self.points.get(index + 1)) {
            (Some(a), Some(b)) => Segment::new(a, b).position(t),
            _ => self.points.last().map_or(Vec2::ZERO, |p| p.position),
        }
    }

    /// [`Self::sample`] with the index and `t` in one number: 1.5 is halfway from point 1 to 2.
    pub fn samplef(&self, index: f32) -> Vec2 {
        let index = index.clamp(0.0, self.points.len() as f32);
        self.sample(index as usize, index.fract())
    }

    /// Points along the curve, closer together where it bends: each segment is halved up to
    /// `max_stages + 1` times, keeping the points where it turns more than `tolerance` degrees.
    /// Godot's defaults are 5 and 4. The work doubles with each stage.
    pub fn tessellate(&self, max_stages: u32, tolerance: f32) -> Vec<Vec2> {
        let min_dot = tolerance.to_radians().cos();
        self.walk(|segment, ts| segment.split_bends(0.0, 1.0, max_stages, min_dot, ts))
            .map(|(segment, t)| segment.position(t))
            .collect()
    }

    /// Points along the curve at most `length` apart, unless that takes halving a segment more
    /// than `max_stages` times. Godot's defaults are 5 and 20.
    pub fn tessellate_even_length(&self, max_stages: u32, length: f32) -> Vec<Vec2> {
        self.walk(|segment, ts| segment.split_even(0.0, 1.0, max_stages, length, ts))
            .map(|(segment, t)| segment.position(t))
            .collect()
    }

    /// Measures the curve through points about `interval` apart, to move along it by distance.
    pub fn bake(&self, interval: f32) -> BakedCurve2d {
        let (points, directions): (Vec<_>, Vec<_>) = self
            .walk(|segment, ts| segment.split_even(0.0, 1.0, BAKE_STAGES, interval, ts))
            .map(|(segment, t)| (segment.position(t), segment.direction(t)))
            .unzip();
        let mut length = 0.0;
        let offsets = (0..points.len())
            .map(|i| {
                length += points[i].distance(points[i.saturating_sub(1)]);
                length
            })
            .collect();
        BakedCurve2d {
            points,
            directions,
            offsets,
        }
    }

    /// The start of the curve and then, for each segment, the inner `t`s that `split` adds and
    /// its end.
    fn walk(
        &self,
        split: impl Fn(&Segment, &mut Vec<f32>),
    ) -> impl Iterator<Item = (Segment, f32)> {
        let mut steps = Vec::new();
        if let Some(first) = self.points.first() {
            let second = self.points.get(1).unwrap_or(first);
            steps.push((Segment::new(first, second), 0.0));
        }
        for pair in self.points.windows(2) {
            let segment = Segment::new(&pair[0], &pair[1]);
            let mut ts = Vec::new();
            split(&segment, &mut ts);
            ts.push(1.0);
            steps.extend(ts.into_iter().map(|t| (segment, t)));
        }
        steps.into_iter()
    }
}

#[derive(Clone, Copy)]
struct Segment {
    begin: Vec2,
    control_1: Vec2,
    control_2: Vec2,
    end: Vec2,
}

impl Segment {
    fn new(a: &Point, b: &Point) -> Self {
        Self {
            begin: a.position,
            control_1: a.position + a.control_out,
            control_2: b.position + b.control_in,
            end: b.position,
        }
    }

    /// Applies a scalar Bézier function to each axis.
    fn eval(&self, f: fn(f32, f32, f32, f32, f32) -> f32, t: f32) -> Vec2 {
        let (a, b, c, d) = (self.begin, self.control_1, self.control_2, self.end);
        vec2(f(a.x, b.x, c.x, d.x, t), f(a.y, b.y, c.y, d.y, t))
    }

    fn position(&self, t: f32) -> Vec2 {
        self.eval(bezier_interpolate, t)
    }

    /// Unit vector along the curve at `t`; zero if the segment has no length.
    fn direction(&self, t: f32) -> Vec2 {
        let same = |a: Vec2, b: Vec2| is_equal_approx(a.x, b.x) && is_equal_approx(a.y, b.y);
        let (begin, end) = (self.begin, self.end);
        let (control_1, control_2) = (self.control_1, self.control_2);
        // Where the derivative vanishes, the direction it has right next to that point.
        let along = if t == 0.0 && same(control_1, begin) {
            if same(control_1, control_2) {
                end - begin
            } else {
                control_2 - begin
            }
        } else if t == 1.0 && same(control_2, end) {
            if same(control_1, control_2) {
                end - begin
            } else {
                end - control_1
            }
        } else if same(control_1, end) && same(control_2, begin) {
            end - begin
        } else {
            self.eval(bezier_derivative, t)
        };
        along.normalize_or_zero()
    }

    /// Adds, in order, the midpoints where the curve turns more than `min_dot` (a cosine).
    fn split_bends(&self, begin: f32, end: f32, stages: u32, min_dot: f32, ts: &mut Vec<f32>) {
        let mid = begin + (end - begin) * 0.5;
        let p = self.position(mid);
        let before = (p - self.position(begin)).normalize_or_zero();
        let after = (self.position(end) - p).normalize_or_zero();
        if stages > 0 {
            self.split_bends(begin, mid, stages - 1, min_dot, ts);
        }
        if before.dot(after) < min_dot {
            ts.push(mid);
        }
        if stages > 0 {
            self.split_bends(mid, end, stages - 1, min_dot, ts);
        }
    }

    /// Adds, in order, the midpoints of the pieces longer than `length`.
    fn split_even(&self, begin: f32, end: f32, stages: u32, length: f32, ts: &mut Vec<f32>) {
        if stages > 0 && self.position(begin).distance(self.position(end)) > length {
            let mid = (begin + end) * 0.5;
            self.split_even(begin, mid, stages - 1, length, ts);
            ts.push(mid);
            self.split_even(mid, end, stages - 1, length, ts);
        }
    }
}

/// A [`Curve2d`] measured along its length. Offsets are distances from its start; those outside
/// the curve give its ends, and those that aren't finite give zero.
#[derive(Debug, Clone, PartialEq)]
pub struct BakedCurve2d {
    points: Vec<Vec2>,
    /// Direction and offset of each point.
    directions: Vec<Vec2>,
    offsets: Vec<f32>,
}

impl BakedCurve2d {
    pub fn points(&self) -> &[Vec2] {
        &self.points
    }

    pub fn length(&self) -> f32 {
        self.offsets.last().copied().unwrap_or(0.0)
    }

    /// The baked points around `offset` and how far it is (0 to 1) from the first to the second.
    fn locate(&self, offset: f32) -> Option<(usize, usize, f32)> {
        if self.points.is_empty() || !offset.is_finite() {
            return None;
        }
        let offset = offset.max(0.0).min(self.length());
        let a = self
            .offsets
            .partition_point(|&o| o < offset)
            .saturating_sub(1);
        let b = (a + 1).min(self.points.len() - 1);
        let gap = self.offsets[b] - self.offsets[a];
        let weight = if gap < f32::EPSILON {
            0.5
        } else {
            (offset - self.offsets[a]) / gap
        };
        Some((a, b, weight))
    }

    /// Position at `offset`, in a straight line between baked points.
    pub fn sample(&self, offset: f32) -> Vec2 {
        self.locate(offset).map_or(Vec2::ZERO, |(a, b, weight)| {
            self.points[a].lerp(self.points[b], weight)
        })
    }

    /// Position at `offset`, smoothed between baked points: slower but closer to the curve.
    pub fn sample_cubic(&self, offset: f32) -> Vec2 {
        self.locate(offset).map_or(Vec2::ZERO, |(a, b, weight)| {
            let pre = self.points[a.saturating_sub(1)];
            let post = self.points[(b + 1).min(self.points.len() - 1)];
            let (a, b) = (self.points[a], self.points[b]);
            vec2(
                cubic_interpolate(a.x, b.x, pre.x, post.x, weight),
                cubic_interpolate(a.y, b.y, pre.y, post.y, weight),
            )
        })
    }

    /// Unit vector that points forward along the curve at `offset`; zero if it has no length.
    pub fn direction(&self, offset: f32) -> Vec2 {
        self.locate(offset).map_or(Vec2::ZERO, |(a, b, weight)| {
            let (a, b) = (self.directions[a], self.directions[b]);
            if a == Vec2::ZERO || b == Vec2::ZERO {
                return a.lerp(b, weight).normalize_or_zero();
            }
            let turn = a.perp_dot(b).atan2(a.dot(b));
            Vec2::from_angle(turn * weight)
                .rotate(a)
                .normalize_or_zero()
        })
    }

    /// Offset and position of the point of the curve closest to `to`; zero without points.
    pub fn closest(&self, to: Vec2) -> (f32, Vec2) {
        let mut nearest = (0.0, self.points.first().copied().unwrap_or(Vec2::ZERO));
        for (pair, offset) in self.points.windows(2).zip(&self.offsets) {
            let point = closest_point_to_segment(to, pair[0], pair[1]);
            if point.distance_squared(to) < nearest.1.distance_squared(to) {
                nearest = (offset + pair[0].distance(point), point);
            }
        }
        nearest
    }
}
