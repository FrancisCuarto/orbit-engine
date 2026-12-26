// Adapted from Godot Engine (MIT): scene/gui/control.h, scene/gui/control.cpp. See LICENSES/godot-LICENSE.txt
//! Where a UI box goes inside its parent: anchors, offsets, presets and a minimum size.

use glam::{vec2, Vec2};

/// `min` is the left/top edge and `max` the right/bottom one; y grows downwards.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Layout {
    /// The point of the parent each edge follows: 0 is its left/top, 1 its right/bottom.
    pub anchor_min: Vec2,
    pub anchor_max: Vec2,
    /// Distance from the anchor to the edge.
    pub offset_min: Vec2,
    pub offset_max: Vec2,
    /// A box smaller than this grows up to it.
    pub min_size: Vec2,
    /// Share of that growth that goes left/up: 0 grows right/down, 0.5 both ways, 1 left/up.
    pub grow: Vec2,
}

/// "Wide" presets fill the parent along one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    CenterLeft,
    CenterTop,
    CenterRight,
    CenterBottom,
    Center,
    LeftWide,
    TopWide,
    RightWide,
    BottomWide,
    /// Full height, centred horizontally.
    VCenterWide,
    /// Full width, centred vertically.
    HCenterWide,
    FullRect,
}

impl Preset {
    /// `(anchor_min, anchor_max)`
    fn anchors(self) -> (Vec2, Vec2) {
        let point = |x, y| (vec2(x, y), vec2(x, y));
        match self {
            Preset::TopLeft => point(0.0, 0.0),
            Preset::TopRight => point(1.0, 0.0),
            Preset::BottomLeft => point(0.0, 1.0),
            Preset::BottomRight => point(1.0, 1.0),
            Preset::CenterLeft => point(0.0, 0.5),
            Preset::CenterTop => point(0.5, 0.0),
            Preset::CenterRight => point(1.0, 0.5),
            Preset::CenterBottom => point(0.5, 1.0),
            Preset::Center => point(0.5, 0.5),
            Preset::LeftWide => (vec2(0.0, 0.0), vec2(0.0, 1.0)),
            Preset::TopWide => (vec2(0.0, 0.0), vec2(1.0, 0.0)),
            Preset::RightWide => (vec2(1.0, 0.0), vec2(1.0, 1.0)),
            Preset::BottomWide => (vec2(0.0, 1.0), vec2(1.0, 1.0)),
            Preset::VCenterWide => (vec2(0.5, 0.0), vec2(0.5, 1.0)),
            Preset::HCenterWide => (vec2(0.0, 0.5), vec2(1.0, 0.5)),
            Preset::FullRect => (vec2(0.0, 0.0), vec2(1.0, 1.0)),
        }
    }
}

impl Layout {
    /// A box of `size`, `margin` away from the parent's edges it touches. It grows away from
    /// those edges, or both ways when it is centred or fills the parent.
    pub fn preset(preset: Preset, size: Vec2, margin: f32) -> Self {
        let (anchor_min, anchor_max) = preset.anchors();
        // On each axis: the offsets that go with the anchors.
        let offsets = |min: f32, max: f32, size: f32| {
            if min != max {
                (margin, -margin)
            } else if min == 0.0 {
                (margin, margin + size)
            } else if min == 1.0 {
                (-margin - size, -margin)
            } else {
                (-size / 2.0, size / 2.0)
            }
        };
        let (left, right) = offsets(anchor_min.x, anchor_max.x, size.x);
        let (top, bottom) = offsets(anchor_min.y, anchor_max.y, size.y);
        Layout {
            anchor_min,
            anchor_max,
            offset_min: vec2(left, top),
            offset_max: vec2(right, bottom),
            min_size: Vec2::ZERO,
            grow: (anchor_min + anchor_max) / 2.0,
        }
    }

    /// `(position, size)` inside a parent of size `parent`.
    pub fn rect(&self, parent: Vec2) -> (Vec2, Vec2) {
        let pos = self.anchor_min * parent + self.offset_min;
        let fitted = self.anchor_max * parent + self.offset_max - pos;
        let size = fitted.max(self.min_size);
        (pos - (size - fitted) * self.grow, size)
    }
}
