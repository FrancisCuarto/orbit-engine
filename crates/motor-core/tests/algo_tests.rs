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

// Ported from tests/core/math/test_math_funcs.cpp.
mod interp {
    use super::*;
    use motor_core::algo::interp::*;
    use std::f32::consts::PI;

    #[test]
    fn cubic_interpolate_through_points() {
        let c = |w| cubic_interpolate(0.2, 0.8, 0.0, 1.0, w);
        check!(c(0.0), 0.2);
        check!(c(0.25), 0.33125);
        check!(c(0.5), 0.5);
        check!(c(0.75), 0.66875);
        check!(c(1.0), 0.8);
        let c = |w| cubic_interpolate(20.2, 30.1, -100.0, 32.0, w);
        check!(c(-50.0), -6_662_732.3);
        check!(c(-5.0), -9356.3);
        check!(c(0.0), 20.2);
        check!(c(1.0), 30.1);
        check!(c(4.0), 1853.2);
    }

    #[test]
    fn cubic_interpolate_angle_through_points() {
        let c = |w| cubic_interpolate_angle(PI / 6.0, PI * 5.0 / 6.0, 0.0, PI, w);
        check!(c(0.0), PI / 6.0);
        check!(c(0.25), 0.973566);
        check!(c(0.5), PI / 2.0);
        check!(c(0.75), 2.16803);
        check!(c(1.0), PI * 5.0 / 6.0);
    }

    #[test]
    fn cubic_interpolate_in_time_through_points() {
        let c = |w| cubic_interpolate_in_time(0.2, 0.8, 0.0, 1.0, w, 0.5, 0.0, 1.0);
        check!(c(0.0), 0.0);
        check!(c(0.25), 0.1625);
        check!(c(0.5), 0.4);
        check!(c(0.75), 0.6375);
        check!(c(1.0), 0.8);
    }

    #[test]
    fn cubic_interpolate_angle_in_time_through_points() {
        let c = |w| {
            cubic_interpolate_angle_in_time(PI / 6.0, PI * 5.0 / 6.0, 0.0, PI, w, 0.5, 0.0, 1.0)
        };
        check!(c(0.0), 0.0);
        check!(c(0.25), 0.494964);
        check!(c(0.5), 1.27627);
        check!(c(0.75), 2.07394);
        check!(c(1.0), PI * 5.0 / 6.0);
    }

    #[test]
    fn bezier_interpolate_through_points() {
        let b = |t| bezier_interpolate(0.0, 0.2, 0.8, 1.0, t);
        check!(b(0.0), 0.0);
        check!(b(0.25), 0.2125);
        check!(b(0.5), 0.5);
        check!(b(0.75), 0.7875);
        check!(b(1.0), 1.0);
    }

    // Godot has no test for it: check the end tangents and a finite difference.
    #[test]
    fn bezier_derivative_matches_slope() {
        let d = |t| bezier_derivative(0.0, 0.2, 0.8, 1.0, t);
        check!(d(0.0), 0.6);
        check!(d(1.0), 0.6);
        let h = 1e-3;
        let slope = (bezier_interpolate(0.0, 0.2, 0.8, 1.0, 0.3 + h)
            - bezier_interpolate(0.0, 0.2, 0.8, 1.0, 0.3 - h))
            / (2.0 * h);
        assert!((d(0.3) - slope).abs() < 1e-3, "{} vs {slope}", d(0.3));
    }
}

// Godot has no tests for scene/animation/easing_equations.h: these follow the equations' behaviour.
mod easing {
    use super::*;
    use motor_core::algo::easing::{ease, Ease, Transition, Transition::*};
    use std::f32::consts::PI;

    const ALL: [Transition; 12] = [
        Linear, Sine, Quint, Quart, Quad, Expo, Elastic, Cubic, Circ, Bounce, Back, Spring,
    ];
    const EASES: [Ease; 4] = [Ease::In, Ease::Out, Ease::InOut, Ease::OutIn];

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn starts_at_zero_and_ends_at_one() {
        for trans in ALL {
            for e in EASES {
                let (start, end) = (ease(trans, e, 0.0), ease(trans, e, 1.0));
                assert!(near(start, 0.0), "{trans:?} {e:?} at 0 = {start}");
                // Godot's Expo `in` stops 0.001 short of the end; Tween snaps to the final value.
                let want = match (trans, e) {
                    (Expo, Ease::In) => 0.999,
                    (Expo, Ease::OutIn) => 0.9995,
                    _ => 1.0,
                };
                assert!(near(end, want), "{trans:?} {e:?} at 1 = {end}");
            }
        }
    }

    #[test]
    fn halves_meet_in_the_middle() {
        for trans in ALL {
            for e in [Ease::InOut, Ease::OutIn] {
                let want = if (trans, e) == (Expo, Ease::InOut) {
                    0.50025
                } else {
                    0.5
                };
                let got = ease(trans, e, 0.5);
                assert!(near(got, want), "{trans:?} {e:?} at 0.5 = {got}");
            }
        }
    }

    #[test]
    fn in_mirrors_out() {
        for trans in [Sine, Quint, Quart, Quad, Cubic, Circ, Back, Bounce, Spring] {
            for t in [0.1, 0.3, 0.5, 0.7, 0.9] {
                let (i, o) = (ease(trans, Ease::In, t), ease(trans, Ease::Out, 1.0 - t));
                assert!(near(i, 1.0 - o), "{trans:?} in({t}) = {i}, out = {o}");
            }
        }
    }

    #[test]
    fn known_values() {
        for e in EASES {
            check!(ease(Linear, e, 0.3), 0.3);
        }
        check!(ease(Quad, Ease::In, 0.5), 0.25);
        check!(ease(Cubic, Ease::Out, 0.5), 0.875);
        check!(ease(Quad, Ease::OutIn, 0.25), 0.375);
        check!(
            ease(Sine, Ease::InOut, 0.25),
            (1.0 - (PI / 4.0).cos()) / 2.0
        );
        check!(ease(Bounce, Ease::Out, 0.5), 0.765625);
        // Back dips below 0 and Elastic overshoots 1.
        check!(ease(Back, Ease::In, 0.5), 0.25 * (2.70158 * 0.5 - 1.70158));
        check!(ease(Elastic, Ease::Out, 0.1), 1.25);
    }
}

// Ported from tests/core/math/test_random_number_generator.cpp. `randomize()` uses the clock,
// so those cases use fixed seeds; golden values come from the reference PCG32 C code.
mod rng {
    use motor_core::algo::rng::Rng;

    #[test]
    fn matches_reference_pcg32() {
        let mut rng = Rng::new(0);
        assert_eq!(rng.state(), 10116158231463745938);
        let n: Vec<u32> = (0..3).map(|_| rng.randi()).collect();
        assert_eq!(n, [881477183, 1327520283, 692503688]);

        rng.set_seed(0);
        let f: Vec<f32> = (0..3).map(|_| rng.randf()).collect();
        assert_eq!(f, [0.20227185, 0.1253594, 0.35858086]);

        rng.set_seed(0);
        let r: Vec<i32> = (0..5).map(|_| rng.randi_range(-25, 25)).collect();
        assert_eq!(r, [-8, -1, 10, 14, -1]);
    }

    #[test]
    fn float() {
        let mut rng = Rng::new(0);
        for _ in 0..1000 {
            let n = rng.randf();
            assert!((0.0..=1.0).contains(&n));
        }
    }

    #[test]
    fn integer_range_via_modulo() {
        let mut rng = Rng::new(0);
        for _ in 0..1000 {
            assert!(rng.randi() % 100 < 100);
        }
    }

    #[test]
    fn integer_32_bit() {
        let mut rng = Rng::new(0);
        assert!((0..1000).any(|_| rng.randi() > 0x0fff_ffff));
    }

    #[test]
    fn float_and_integer_range() {
        let mut rng = Rng::new(0);
        let initial_state = rng.state();
        let initial_seed = rng.seed();
        for _ in 0..1000 {
            assert!((-100.0..=100.0).contains(&rng.randf_range(-100.0, 100.0)));
        }
        rng.set_seed(12345);
        for _ in 0..1000 {
            assert!((-75.0..=75.0).contains(&rng.randf_range(-75.0, 75.0)));
        }
        rng.set_state(initial_state);
        for _ in 0..1000 {
            assert!((-50..=50).contains(&rng.randi_range(-50, 50)));
        }
        rng.set_seed(initial_seed);
        for _ in 0..1000 {
            assert!((-25..=25).contains(&rng.randi_range(-25, 25)));
        }
        rng.randf();
        rng.randf();
        for _ in 0..1000 {
            assert!((-10.0..=10.0).contains(&rng.randf_range(-10.0, 10.0)));
        }
        rng.randi();
        rng.randi();
        for _ in 0..1000 {
            assert!((-5.0..=5.0).contains(&rng.randf_range(-5.0, 5.0)));
        }
    }

    #[test]
    fn integer_range_edges() {
        let mut rng = Rng::new(7);
        assert_eq!(rng.randi_range(3, 3), 3);
        for _ in 0..1000 {
            assert!((-4..=9).contains(&rng.randi_range(9, -4)));
        }
        // The full i32 span can't add 1 to its width: every u32 is a valid offset.
        let _ = rng.randi_range(i32::MIN, i32::MAX);
    }

    #[test]
    fn normal_distribution() {
        let mut rng = Rng::new(1);
        for _ in 0..100 {
            assert!((-5.0..=5.0).contains(&rng.randfn(0.0, 1.0)));
        }
        rng.randf();
        rng.randi();
        for _ in 0..100 {
            assert!((-5.0..=5.0).contains(&rng.randfn(0.0, 1.0)));
        }
        for _ in 0..100 {
            assert!((-45.0..=55.0).contains(&rng.randfn(5.0, 10.0)));
        }
        rng.set_seed(98765);
        for _ in 0..100 {
            assert!((-12.0..=18.0).contains(&rng.randfn(3.0, 3.0)));
        }
    }

    #[test]
    fn zero_for_first_number_immediately_after_seeding() {
        let mut rng = Rng::new(0);
        assert_ne!(rng.randi(), 0);
        rng.set_seed(1);
        assert_ne!(rng.randi(), 0);
    }

    #[test]
    fn restore_state() {
        let mut rng = Rng::new(424242);
        let last_seed = rng.seed();
        rng.randi();
        rng.randi();
        assert_eq!(
            rng.seed(),
            last_seed,
            "the seed stays after generating numbers"
        );
        let saved = rng.state();
        let before = (rng.randf(), rng.randf());
        rng.set_state(saved);
        assert_eq!((rng.randf(), rng.randf()), before);
    }

    #[test]
    fn restore_from_seed() {
        let mut rng = Rng::new(0);
        let before = (rng.randi(), rng.randi());
        rng.set_seed(9000);
        let other = (rng.randi(), rng.randi());
        rng.set_seed(0);
        assert_eq!((rng.randi(), rng.randi()), before);
        assert_ne!(other, before);
    }

    #[test]
    fn randi_range_bias_check() {
        let mut rng = Rng::new(2024);
        let ones = (0..10000).filter(|_| rng.randi_range(0, 1) == 1).count();
        let zeros = 10000 - ones;
        assert!((zeros as f64 / ones as f64 - 1.0).abs() < 0.1);

        let mut vals = [0u32; 10];
        for _ in 0..1_000_000 {
            vals[rng.randi_range(0, 9) as usize] += 1;
        }
        for v in vals {
            assert!((v as f64 / 1_000_000.0 - 0.1).abs() < 0.01);
        }
    }
}
