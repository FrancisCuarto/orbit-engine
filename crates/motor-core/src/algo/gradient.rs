// Adapted from Godot Engine (MIT): scene/resources/gradient.h, scene/resources/gradient.cpp. See LICENSES/godot-LICENSE.txt
//! A colour ramp: colours placed at offsets, blended in between.

use super::interp::cubic_interpolate;
use glam::Vec4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Interpolation {
    #[default]
    Linear,
    /// Each colour holds until the next point.
    Constant,
    /// Smooth through every point; it can go slightly past the colours of the points.
    Cubic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub offset: f32,
    /// Red, green, blue, alpha; blended as they come, without converting the colour space.
    pub color: Vec4,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gradient {
    /// Sorted by offset; points with the same offset keep the order they were added in.
    points: Vec<Point>,
    pub interpolation: Interpolation,
}

/// Black to white.
impl Default for Gradient {
    fn default() -> Self {
        Self::new([(0.0, Vec4::W), (1.0, Vec4::ONE)].map(|(offset, color)| Point { offset, color }))
    }
}

impl Gradient {
    /// A linear gradient through `points`, given in any order.
    pub fn new(points: impl IntoIterator<Item = Point>) -> Self {
        let mut points: Vec<Point> = points.into_iter().collect();
        points.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        Self {
            points,
            interpolation: Interpolation::default(),
        }
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// Adds a point and returns its index.
    pub fn add_point(&mut self, point: Point) -> usize {
        let index = self.points.partition_point(|p| p.offset <= point.offset);
        self.points.insert(index, point);
        index
    }

    /// Removes a point and returns it, or `None` if there is no such point.
    pub fn remove_point(&mut self, index: usize) -> Option<Point> {
        self.points.get(index)?;
        Some(self.points.remove(index))
    }

    /// The colour at `offset`; flat before the first point and after the last, opaque black
    /// without points.
    pub fn sample(&self, offset: f32) -> Vec4 {
        let next = self.points.partition_point(|p| p.offset <= offset);
        let (first, b) = match (next.checked_sub(1), self.points.get(next)) {
            (Some(first), Some(b)) => (first, b),
            (None, Some(only)) => return only.color,
            (Some(last), None) => return self.points[last].color,
            (None, None) => return Vec4::W,
        };
        let a = self.points[first];
        let weight = (offset - a.offset) / (b.offset - a.offset);
        match self.interpolation {
            Interpolation::Constant => a.color,
            Interpolation::Linear => a.color.lerp(b.color, weight),
            Interpolation::Cubic => {
                let pre = self.points[first.saturating_sub(1)].color;
                let post = self.points.get(next + 1).unwrap_or(b).color;
                Vec4::from_array(std::array::from_fn(|i| {
                    cubic_interpolate(a.color[i], b.color[i], pre[i], post[i], weight)
                }))
            }
        }
    }
}
