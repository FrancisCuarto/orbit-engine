// Adapted from Godot Engine (MIT): scene/resources/curve.h, scene/resources/curve.cpp. See LICENSES/godot-LICENSE.txt
//! A curve `y(x)` drawn through points, with a tangent on each side of every point.

use super::{funcs::CMP_EPSILON, interp::bezier_interpolate};
use glam::{FloatExt, Vec2};

pub const DEFAULT_BAKE_RESOLUTION: usize = 100;

/// The domain and the value range never get narrower than this.
const MIN_RANGE: f32 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tangent {
    /// The slope is the one given.
    #[default]
    Free,
    /// The slope always points at the neighbouring point.
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub position: Vec2,
    /// Slope (dy/dx) on each side; the curve overwrites it when the mode is `Linear`.
    pub left_tangent: f32,
    pub right_tangent: f32,
    pub left_mode: Tangent,
    pub right_mode: Tangent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    /// Sorted by x; points with the same x keep the order they were added in.
    points: Vec<Point>,
    domain: [f32; 2],
    value_range: [f32; 2],
}

impl Default for Curve {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            domain: [0.0, 1.0],
            value_range: [0.0, 1.0],
        }
    }
}

impl Curve {
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Smallest and largest x.
    pub fn domain(&self) -> [f32; 2] {
        self.domain
    }

    /// Smallest and largest y a point can have.
    pub fn value_range(&self) -> [f32; 2] {
        self.value_range
    }

    /// Sets the limits of x, widened if needed so that no point is left out.
    pub fn set_domain(&mut self, min: f32, max: f32) {
        self.domain = self.limits(min, max, |p| p.x);
    }

    /// Sets the limits of y, widened if needed so that no point is left out.
    pub fn set_value_range(&mut self, min: f32, max: f32) {
        self.value_range = self.limits(min, max, |p| p.y);
    }

    fn limits(&self, min: f32, max: f32, axis: fn(Vec2) -> f32) -> [f32; 2] {
        let values = || self.points.iter().map(|p| axis(p.position));
        let min = values().fold(min, f32::min);
        [min, values().fold(max.max(min + MIN_RANGE), f32::max)]
    }

    /// Adds a point, moved inside the limits if needed, and returns its index.
    pub fn add_point(&mut self, point: Point) -> usize {
        let point = self.clamped(point);
        let x = point.position.x;
        let index = self.points.partition_point(|p| p.position.x <= x);
        self.points.insert(index, point);
        self.update_linear_tangents(index);
        self.update_linear_tangents(index + 1);
        index
    }

    /// Replaces a point and returns its new index, or `None` if there is no such point.
    pub fn set_point(&mut self, index: usize, point: Point) -> Option<usize> {
        self.points.get(index)?;
        let point = self.clamped(point);
        let x = point.position.x;
        let after_previous = index == 0 || self.points[index - 1].position.x <= x;
        let before_next = self.points.get(index + 1).is_none_or(|p| x <= p.position.x);
        if !(after_previous && before_next) {
            self.remove_point(index);
            return Some(self.add_point(point));
        }
        self.points[index] = point;
        self.update_linear_tangents(index);
        self.update_linear_tangents(index + 1);
        Some(index)
    }

    /// Removes a point and returns it, or `None` if there is no such point.
    pub fn remove_point(&mut self, index: usize) -> Option<Point> {
        self.points.get(index)?;
        let point = self.points.remove(index);
        self.update_linear_tangents(index);
        Some(point)
    }

    fn clamped(&self, mut point: Point) -> Point {
        let ([min_x, max_x], [min_y, max_y]) = (self.domain, self.value_range);
        point.position = point
            .position
            .clamp(Vec2::new(min_x, min_y), Vec2::new(max_x, max_y));
        point
    }

    /// Recomputes the linear tangents of the segment that ends at point `right`, if any.
    fn update_linear_tangents(&mut self, right: usize) {
        if right == 0 || right >= self.points.len() {
            return;
        }
        let d = self.points[right].position - self.points[right - 1].position;
        if self.points[right - 1].right_mode == Tangent::Linear {
            self.points[right - 1].right_tangent = d.y / d.x;
        }
        if self.points[right].left_mode == Tangent::Linear {
            self.points[right].left_tangent = d.y / d.x;
        }
    }

    /// The y at `offset`; flat before the first point and after the last, 0 without points.
    pub fn sample(&self, offset: f32) -> f32 {
        let next = self.points.partition_point(|p| p.position.x <= offset);
        let (a, b) = match (next.checked_sub(1), self.points.get(next)) {
            (Some(previous), Some(b)) => (self.points[previous], b),
            (None, Some(only)) => return only.position.y,
            (Some(last), None) => return self.points[last].position.y,
            (None, None) => return 0.0,
        };
        let d = b.position.x - a.position.x;
        if d < CMP_EPSILON {
            return b.position.y;
        }
        bezier_interpolate(
            a.position.y,
            a.position.y + d / 3.0 * a.right_tangent,
            b.position.y - d / 3.0 * b.left_tangent,
            b.position.y,
            (offset - a.position.x) / d,
        )
    }

    /// Samples the whole domain at `resolution` (1 to 1000) evenly spaced offsets.
    pub fn bake(&self, resolution: usize) -> BakedCurve {
        let last = resolution.clamp(1, 1000) - 1;
        let [min, max] = self.domain;
        let mut values: Vec<f32> = (0..last)
            .map(|i| self.sample((max - min) * i as f32 / last as f32 + min))
            .collect();
        values.push(self.points.last().map_or(0.0, |p| p.position.y));
        BakedCurve {
            values,
            domain: self.domain,
        }
    }
}

/// A [`Curve`] turned into a table: quicker to sample, slightly less exact.
#[derive(Debug, Clone, PartialEq)]
pub struct BakedCurve {
    /// Never empty.
    values: Vec<f32>,
    domain: [f32; 2],
}

impl BakedCurve {
    /// The y at `offset`, interpolated between baked values; 0 if `offset` isn't finite.
    pub fn sample(&self, offset: f32) -> f32 {
        if !offset.is_finite() {
            return 0.0;
        }
        let [min, max] = self.domain;
        let last = self.values.len() - 1;
        let position = ((offset - min) / (max - min) * last as f32).max(0.0);
        let index = position as usize;
        if index >= last {
            return self.values[last];
        }
        self.values[index].lerp(self.values[index + 1], position - index as f32)
    }
}
