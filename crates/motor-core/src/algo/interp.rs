// Adapted from Godot Engine (MIT): core/math/math_funcs.h. See LICENSES/godot-LICENSE.txt
//! Cubic (Catmull-Rom) and Bézier interpolation of scalars.

use glam::FloatExt;
use std::f32::consts::TAU;

/// Catmull-Rom spline from `from` to `to`, with `pre` and `post` the points around them.
pub fn cubic_interpolate(from: f32, to: f32, pre: f32, post: f32, weight: f32) -> f32 {
    0.5 * ((from * 2.0)
        + (-pre + to) * weight
        + (2.0 * pre - 5.0 * from + 4.0 * to - post) * (weight * weight)
        + (-pre + 3.0 * from - 3.0 * to + post) * (weight * weight * weight))
}

/// Unwraps the four angles so each step goes the short way round.
fn unwrap_angles(from: f32, to: f32, pre: f32, post: f32) -> [f32; 4] {
    let from_rot = from % TAU;
    let pre_diff = (pre - from_rot) % TAU;
    let pre_rot = from_rot + (2.0 * pre_diff) % TAU - pre_diff;
    let to_diff = (to - from_rot) % TAU;
    let to_rot = from_rot + (2.0 * to_diff) % TAU - to_diff;
    let post_diff = (post - to_rot) % TAU;
    let post_rot = to_rot + (2.0 * post_diff) % TAU - post_diff;
    [from_rot, to_rot, pre_rot, post_rot]
}

/// [`cubic_interpolate`] for angles (radians), taking the short way round.
pub fn cubic_interpolate_angle(from: f32, to: f32, pre: f32, post: f32, weight: f32) -> f32 {
    let [f, t, a, b] = unwrap_angles(from, to, pre, post);
    cubic_interpolate(f, t, a, b, weight)
}

/// [`cubic_interpolate`] with uneven spacing: `to_t`, `pre_t`, `post_t` are the times of
/// `to`, `pre` and `post` relative to `from` (Barry-Goldman).
#[allow(clippy::too_many_arguments)]
pub fn cubic_interpolate_in_time(
    from: f32,
    to: f32,
    pre: f32,
    post: f32,
    weight: f32,
    to_t: f32,
    pre_t: f32,
    post_t: f32,
) -> f32 {
    let t = 0.0.lerp(to_t, weight);
    let a1 = pre.lerp(
        from,
        if pre_t == 0.0 {
            0.0
        } else {
            (t - pre_t) / -pre_t
        },
    );
    let a2 = from.lerp(to, if to_t == 0.0 { 0.5 } else { t / to_t });
    let a3 = to.lerp(
        post,
        if post_t - to_t == 0.0 {
            1.0
        } else {
            (t - to_t) / (post_t - to_t)
        },
    );
    let b1 = a1.lerp(
        a2,
        if to_t - pre_t == 0.0 {
            0.0
        } else {
            (t - pre_t) / (to_t - pre_t)
        },
    );
    let b2 = a2.lerp(a3, if post_t == 0.0 { 1.0 } else { t / post_t });
    b1.lerp(b2, if to_t == 0.0 { 0.5 } else { t / to_t })
}

/// [`cubic_interpolate_in_time`] for angles (radians), taking the short way round.
#[allow(clippy::too_many_arguments)]
pub fn cubic_interpolate_angle_in_time(
    from: f32,
    to: f32,
    pre: f32,
    post: f32,
    weight: f32,
    to_t: f32,
    pre_t: f32,
    post_t: f32,
) -> f32 {
    let [f, t, a, b] = unwrap_angles(from, to, pre, post);
    cubic_interpolate_in_time(f, t, a, b, weight, to_t, pre_t, post_t)
}

/// Point at `t` on the cubic Bézier `start`, `control_1`, `control_2`, `end`.
pub fn bezier_interpolate(start: f32, control_1: f32, control_2: f32, end: f32, t: f32) -> f32 {
    let omt = 1.0 - t;
    let omt2 = omt * omt;
    let t2 = t * t;
    start * omt2 * omt + control_1 * omt2 * t * 3.0 + control_2 * omt * t2 * 3.0 + end * t2 * t
}

/// Derivative (slope) of [`bezier_interpolate`] at `t`.
pub fn bezier_derivative(start: f32, control_1: f32, control_2: f32, end: f32, t: f32) -> f32 {
    let omt = 1.0 - t;
    (control_1 - start) * 3.0 * omt * omt
        + (control_2 - control_1) * 6.0 * omt * t
        + (end - control_2) * 3.0 * t * t
}
