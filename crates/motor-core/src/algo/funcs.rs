// Adapted from Godot Engine (MIT): core/math/math_funcs.h, core/math/math_funcs.cpp. See LICENSES/godot-LICENSE.txt
//! Scalar helpers glam lacks. For `lerp`, `inverse_lerp` and `remap` use `glam::FloatExt`.

use std::f32::consts::TAU;

pub(crate) const CMP_EPSILON: f32 = 0.00001;

pub(crate) fn is_equal_approx(a: f32, b: f32) -> bool {
    // Exact check first so infinities compare equal.
    a == b || (a - b).abs() < (CMP_EPSILON * a.abs()).max(CMP_EPSILON)
}

/// Shortest signed angle (radians) from `from` to `to`, in `[-PI, PI]`.
pub fn angle_difference(from: f32, to: f32) -> f32 {
    let difference = (to - from) % TAU;
    (2.0 * difference) % TAU - difference
}

/// Interpolates between two angles the short way round.
pub fn lerp_angle(from: f32, to: f32, weight: f32) -> f32 {
    from + angle_difference(from, to) * weight
}

/// Moves `from` toward `to` by at most `delta`, never past it (a negative delta moves away).
pub fn move_toward(from: f32, to: f32, delta: f32) -> f32 {
    let d = to - from;
    if d.abs() <= delta {
        to
    } else if d == 0.0 {
        from
    } else {
        from + d.signum() * delta
    }
}

/// Smooth Hermite step between `from` and `to`; equal edges give a hard step.
pub fn smoothstep(from: f32, to: f32, s: f32) -> f32 {
    if is_equal_approx(from, to) {
        return if from <= to {
            if s <= from {
                0.0
            } else {
                1.0
            }
        } else if s <= to {
            1.0
        } else {
            0.0
        };
    }
    let s = ((s - from) / (to - from)).clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// Godot's `ease(x, curve)`: `x` is clamped to 0..1; curve > 1 eases in, 0..1 eases out,
/// < 0 eases in-out, 0 gives 0.
pub fn ease(x: f32, c: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if c > 0.0 {
        if c < 1.0 {
            1.0 - (1.0 - x).powf(1.0 / c)
        } else {
            x.powf(c)
        }
    } else if c < 0.0 {
        if x < 0.5 {
            (x * 2.0).powf(-c) * 0.5
        } else {
            (1.0 - (1.0 - (x - 0.5) * 2.0).powf(-c)) * 0.5 + 0.5
        }
    } else {
        0.0
    }
}

/// Rounds `value` to the nearest multiple of `step` (step 0 leaves it unchanged).
pub fn snapped(value: f32, step: f32) -> f32 {
    if step != 0.0 {
        (value / step + 0.5).floor() * step
    } else {
        value
    }
}

/// Wraps `value` into `[min, max)`; an empty range gives `min`.
pub fn wrapf(value: f32, min: f32, max: f32) -> f32 {
    let range = max - min;
    if range.abs() < CMP_EPSILON {
        return min;
    }
    let result = value - range * ((value - min) / range).floor();
    if is_equal_approx(result, max) {
        min
    } else {
        result
    }
}
