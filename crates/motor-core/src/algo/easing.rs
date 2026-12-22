// Adapted from Godot Engine (MIT): scene/animation/easing_equations.h. See LICENSES/godot-LICENSE.txt
// Derived from Robert Penner's easing equations (MIT). See LICENSES/penner-easing-LICENSE.txt
//! Tween easing: a transition curve shaped by an ease type, on a normalized time.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The curve's shape (Godot's `Tween.TransitionType`, same order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    Linear,
    Sine,
    Quint,
    Quart,
    Quad,
    Expo,
    Elastic,
    Cubic,
    Circ,
    Bounce,
    Back,
    Spring,
}

/// Which end the curve applies to (Godot's `Tween.EaseType`, same order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
    In,
    Out,
    InOut,
    OutIn,
}

const BACK: f32 = 1.70158;

/// Progress (0 → 1, may overshoot) at time `t` in `0..=1`, as Godot's Tween computes its weight.
pub fn ease(trans: Transition, easing: Ease, t: f32) -> f32 {
    use Transition::*;
    match (trans, easing) {
        (Linear, _) => t,
        (_, Ease::In) => ease_in(trans, t),
        (_, Ease::Out) => ease_out(trans, t),
        // These three have their own in-out constants; the rest are two halves joined.
        (Expo, Ease::InOut) => match t {
            0.0 => 0.0,
            1.0 => 1.0,
            _ if t < 0.5 => 0.5 * 2f32.powf(10.0 * (2.0 * t - 1.0)) - 0.0005,
            _ => 0.5 * 1.0005 * (2.0 - 2f32.powf(-10.0 * (2.0 * t - 1.0))),
        },
        (Elastic, Ease::InOut) => match t {
            0.0 => 0.0,
            1.0 => 1.0,
            _ => {
                let (p, t) = (0.45, 2.0 * t - 1.0);
                let wave = ((t - p / 4.0) * TAU / p).sin();
                if t < 0.0 {
                    -0.5 * 2f32.powf(10.0 * t) * wave
                } else {
                    0.5 * 2f32.powf(-10.0 * t) * wave + 1.0
                }
            }
        },
        (Back, Ease::InOut) => {
            let s = BACK * 1.525;
            let t = 2.0 * t;
            if t < 1.0 {
                0.5 * t * t * ((s + 1.0) * t - s)
            } else {
                let t = t - 2.0;
                0.5 * (t * t * ((s + 1.0) * t + s) + 2.0)
            }
        }
        (_, Ease::InOut) => halves(t, |t| ease_in(trans, t), |t| ease_out(trans, t)),
        (_, Ease::OutIn) => halves(t, |t| ease_out(trans, t), |t| ease_in(trans, t)),
    }
}

/// `first` squeezed into the first half of the time and range, `second` into the other.
fn halves(t: f32, first: impl Fn(f32) -> f32, second: impl Fn(f32) -> f32) -> f32 {
    if t < 0.5 {
        0.5 * first(2.0 * t)
    } else {
        0.5 + 0.5 * second(2.0 * t - 1.0)
    }
}

fn ease_in(trans: Transition, t: f32) -> f32 {
    use Transition::*;
    match trans {
        Linear => t,
        Sine => 1.0 - (t * FRAC_PI_2).cos(),
        Quint => t.powi(5),
        Quart => t.powi(4),
        Quad => t * t,
        // Godot's offsets (0.001) keep the curve continuous at its special-cased ends.
        Expo if t == 0.0 => 0.0,
        Expo => 2f32.powf(10.0 * (t - 1.0)) - 0.001,
        Elastic if t == 0.0 || t == 1.0 => t,
        Elastic => {
            let (p, t) = (0.3, t - 1.0);
            -(2f32.powf(10.0 * t) * ((t - p / 4.0) * TAU / p).sin())
        }
        Cubic => t * t * t,
        Circ => 1.0 - (1.0 - t * t).sqrt(),
        Bounce | Spring => 1.0 - ease_out(trans, 1.0 - t),
        Back => t * t * ((BACK + 1.0) * t - BACK),
    }
}

fn ease_out(trans: Transition, t: f32) -> f32 {
    use Transition::*;
    match trans {
        Linear => t,
        Sine => (t * FRAC_PI_2).sin(),
        Quint => (t - 1.0).powi(5) + 1.0,
        Quart => 1.0 - (t - 1.0).powi(4),
        Quad => -t * (t - 2.0),
        Expo if t == 1.0 => 1.0,
        Expo => 1.001 * (1.0 - 2f32.powf(-10.0 * t)),
        Elastic if t == 0.0 || t == 1.0 => t,
        Elastic => {
            let p = 0.3;
            2f32.powf(-10.0 * t) * ((t - p / 4.0) * TAU / p).sin() + 1.0
        }
        Cubic => (t - 1.0).powi(3) + 1.0,
        Circ => (1.0 - (t - 1.0) * (t - 1.0)).sqrt(),
        Bounce => {
            let k = 7.5625;
            if t < 1.0 / 2.75 {
                k * t * t
            } else if t < 2.0 / 2.75 {
                let t = t - 1.5 / 2.75;
                k * t * t + 0.75
            } else if t < 2.5 / 2.75 {
                let t = t - 2.25 / 2.75;
                k * t * t + 0.9375
            } else {
                let t = t - 2.625 / 2.75;
                k * t * t + 0.984375
            }
        }
        Back => {
            let t = t - 1.0;
            t * t * ((BACK + 1.0) * t + BACK) + 1.0
        }
        Spring => {
            let s = 1.0 - t;
            ((t * PI * (0.2 + 2.5 * t * t * t)).sin() * s.powf(2.2) + t) * (1.0 + 1.2 * s)
        }
    }
}
