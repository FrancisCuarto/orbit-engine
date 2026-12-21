//! Tests for algorithms ported from Godot (`motor_core::algo`), one module per PORTING.md task.

/// doctest::Approx with its default epsilon (FLT_EPSILON * 100, scale 1), as Godot's tests use.
fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < f32::EPSILON * 100.0 * (1.0 + a.abs().max(b.abs()))
}

macro_rules! check {
    ($a:expr, $b:expr) => {{
        let (a, b): (f32, f32) = ($a, $b);
        assert!(approx(a, b), "{} = {a}, expected {b}", stringify!($a));
    }};
}

// Ported from tests/core/math/test_math_funcs.cpp.
mod funcs {
    use super::*;
    use glam::FloatExt;
    use motor_core::algo::funcs::*;
    use std::f32::consts::{PI, TAU};

    #[test]
    fn glam_already_covers_lerp_inverse_lerp_and_remap() {
        for (w, a, b) in [
            (-0.1, 1.7, -1.7),
            (0.0, 2.0, -2.0),
            (0.1, 2.3, -2.3),
            (1.0, 5.0, -5.0),
            (2.0, 8.0, -8.0),
        ] {
            check!(2.0f32.lerp(5.0, w), a);
            check!((-2.0f32).lerp(-5.0, w), b);
            check!(f32::inverse_lerp(2.0, 5.0, a), w);
            check!(f32::inverse_lerp(-2.0, -5.0, b), w);
        }
        for (v, out) in [
            (50.0, -500.0),
            (100.0, 0.0),
            (200.0, 1000.0),
            (250.0, 1500.0),
        ] {
            check!(f32::remap(v, 100.0, 200.0, 0.0, 1000.0), out);
            check!(f32::remap(-v, -100.0, -200.0, 0.0, 1000.0), out);
            check!(f32::remap(-v, -100.0, -200.0, 0.0, -1000.0), -out);
        }
    }

    #[test]
    fn angle_difference_takes_the_short_way() {
        check!(angle_difference(0.0, TAU), 0.0);
        check!(angle_difference(PI, -PI), 0.0);
        check!(angle_difference(0.0, TAU * 4.0), 0.0);
        check!(angle_difference(0.0, PI), -PI);
        check!(angle_difference(0.0, -PI), PI);
        check!(angle_difference(PI, 0.0), PI);
        check!(angle_difference(-PI, 0.0), -PI);
        check!(angle_difference(0.0, 3.0), 3.0);
        check!(angle_difference(1.0, -2.0), -3.0);
        check!(angle_difference(-1.0, 2.0), 3.0);
        check!(angle_difference(-2.0, -4.5), -2.5);
        check!(angle_difference(100.0, 102.5), 2.5);
    }

    #[test]
    fn lerp_angle_wraps() {
        check!(lerp_angle(0.24 * TAU, 0.75 * TAU, 0.5), -0.005 * TAU);
        // Exactly half a turn apart (here and below) is a tie: Godot's test runs it in f64 (0.0); in f32 the
        // rounded inputs sit just under PI apart, so either halfway angle is right.
        let tie = lerp_angle(0.25 * TAU, 0.75 * TAU, 0.5);
        assert!(approx(tie, 0.0) || approx(tie, PI), "tie = {tie}");
        check!(lerp_angle(0.26 * TAU, 0.75 * TAU, 0.5), 0.505 * TAU);
        let tie = lerp_angle(-0.25 * TAU, 1.25 * TAU, 0.5);
        assert!(approx(tie, -0.5 * TAU) || approx(tie, 0.0), "tie = {tie}");
        check!(lerp_angle(0.72 * TAU, 1.44 * TAU, 0.96), 0.4512 * TAU);
        check!(lerp_angle(0.72 * TAU, 1.44 * TAU, 1.04), 0.4288 * TAU);
        for w in [-1.0, 0.0, 0.5, 1.0, 500.0] {
            check!(lerp_angle(-4.0 * TAU, 4.0 * TAU, w), -4.0 * TAU);
        }
    }

    #[test]
    fn move_toward_stops_at_target() {
        check!(move_toward(2.0, 5.0, -1.0), 1.0);
        check!(move_toward(2.0, 5.0, 2.5), 4.5);
        check!(move_toward(2.0, 5.0, 4.0), 5.0);
        check!(move_toward(-2.0, -5.0, -1.0), -1.0);
        check!(move_toward(-2.0, -5.0, 2.5), -4.5);
        check!(move_toward(-2.0, -5.0, 4.0), -5.0);
        // Godot's SIGN(0) is 0: already at the target, a negative delta stays put.
        check!(move_toward(3.0, 3.0, -1.0), 3.0);
    }

    #[test]
    fn smoothstep_curve() {
        check!(smoothstep(0.0, 2.0, -5.0), 0.0);
        check!(smoothstep(0.0, 2.0, 0.5), 0.15625);
        check!(smoothstep(0.0, 2.0, 1.0), 0.5);
        check!(smoothstep(0.0, 2.0, 2.0), 1.0);
        // Equal edges are a step, not a division by zero.
        check!(smoothstep(1.0, 1.0, 0.5), 0.0);
        check!(smoothstep(1.0, 1.0, 1.5), 1.0);
    }

    #[test]
    fn ease_curves() {
        check!(ease(0.1, 1.0), 0.1);
        check!(ease(0.1, 2.0), 0.01);
        check!(ease(0.1, 0.5), 0.19);
        check!(ease(0.1, 0.0), 0.0);
        check!(ease(0.1, -0.5), 0.223_606_8);
        check!(ease(0.1, -1.0), 0.1);
        check!(ease(0.1, -2.0), 0.02);
        for c in [1.0, 2.0, 0.5, 0.0, -0.5, -1.0, -2.0] {
            check!(ease(-1.0, c), 0.0);
        }
    }

    #[test]
    fn snapped_to_step() {
        check!(snapped(0.5, 0.04), 0.52);
        check!(snapped(-0.5, 0.04), -0.48);
        check!(snapped(0.0, 0.04), 0.0);
        check!(snapped(128_000.025_f64 as f32, 0.04), 128_000.04);
        check!(snapped(0.5, 400.0), 0.0);
        check!(snapped(-0.5, 400.0), 0.0);
        check!(snapped(0.0, 400.0), 0.0);
        check!(snapped(128_000.025_f64 as f32, 400.0), 128_000.0);
        check!(snapped(0.5, 0.0), 0.5);
        check!(snapped(-0.5, 0.0), -0.5);
        check!(snapped(0.0, 0.0), 0.0);
        check!(snapped(128_000.025_f64 as f32, 0.0), 128_000.0);
        check!(snapped(0.5, -1.0), 0.0);
        check!(snapped(-0.5, -1.0), -1.0);
        check!(snapped(0.0, -1.0), 0.0);
        check!(snapped(128_000.025_f64 as f32, -1.0), 128_000.0);
    }

    #[test]
    fn wrapf_into_range() {
        check!(wrapf(-30.0, -20.0, 160.0), 150.0);
        check!(wrapf(30.0, -2.0, 160.0), 30.0);
        check!(wrapf(300.0, -20.0, 160.0), 120.0);
        check!(wrapf(15_000_000.0, -20.0, 160.0), 60.0);
        check!(wrapf(5.0, 3.0, 3.0), 3.0);
        check!(wrapf(160.0, -20.0, 160.0), -20.0);
    }
}
