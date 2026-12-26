// Adapted from Godot Engine (MIT): core/input/input.cpp, core/input/input_event.cpp, core/input/input_map.h. See LICENSES/godot-LICENSE.txt
//! Analog input: the strength of an action past its deadzone, and pairs of actions read as an
//! axis or a 2D vector.

use glam::{vec2, FloatExt, Vec2};

/// How far an action is pressed. With several keys or sticks bound to it, `raw` is the largest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Action {
    /// Travel towards the action's direction: 0 to 1, or negative when pushed the other way.
    pub raw: f32,
    /// Travel (0 to 1) below which the action counts as not pressed.
    pub deadzone: f32,
}

impl Action {
    pub const DEFAULT_DEADZONE: f32 = 0.2;

    /// 0 inside the deadzone, then grows linearly up to 1 at full travel.
    pub fn strength(self) -> f32 {
        if self.raw <= 0.0 || self.raw < self.deadzone {
            0.0
        } else if self.deadzone >= 1.0 {
            1.0
        } else {
            f32::inverse_lerp(self.deadzone, 1.0, self.raw).min(1.0)
        }
    }
}

/// `positive` minus `negative`, from -1 to 1.
pub fn get_axis(negative: Action, positive: Action) -> f32 {
    positive.strength() - negative.strength()
}

/// Direction from four actions, at most 1 long. The deadzone is circular, so diagonals are not
/// cut on each axis separately; `None` averages the deadzones of the actions.
pub fn get_vector(
    negative_x: Action,
    positive_x: Action,
    negative_y: Action,
    positive_y: Action,
    deadzone: Option<f32>,
) -> Vec2 {
    let raw = |action: Action| action.raw.max(0.0);
    let vector = vec2(
        raw(positive_x) - raw(negative_x),
        raw(positive_y) - raw(negative_y),
    );
    let deadzone = deadzone.unwrap_or(
        0.25 * (positive_x.deadzone
            + negative_x.deadzone
            + positive_y.deadzone
            + negative_y.deadzone),
    );
    let length = vector.length();
    if length <= deadzone {
        Vec2::ZERO
    } else if length > 1.0 {
        vector / length
    } else {
        vector * (f32::inverse_lerp(deadzone, 1.0, length) / length)
    }
}
