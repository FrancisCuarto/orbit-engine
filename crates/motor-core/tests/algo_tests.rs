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

// Ported from tests/core/math/test_geometry_2d.cpp (the non-Clipper cases).
mod geometry2d {
    use glam::{vec2, Vec2};
    use motor_core::algo::geometry2d::*;

    /// Vector2::is_equal_approx for the small values these tests use.
    fn eq(a: Vec2, b: Vec2) -> bool {
        a.abs_diff_eq(b, 1e-5)
    }

    #[test]
    fn point_in_circle() {
        assert!(is_point_in_circle(vec2(0.0, 0.0), vec2(0.0, 0.0), 1.0));
        assert!(is_point_in_circle(vec2(0.0, 0.0), vec2(11.99, 0.0), 12.0));
        assert!(is_point_in_circle(vec2(-11.99, 0.0), vec2(0.0, 0.0), 12.0));
        assert!(!is_point_in_circle(vec2(0.0, 0.0), vec2(12.01, 0.0), 12.0));
        assert!(!is_point_in_circle(vec2(-12.01, 0.0), vec2(0.0, 0.0), 12.0));
        assert!(is_point_in_circle(vec2(7.0, -42.0), vec2(4.0, -40.0), 3.7));
        assert!(!is_point_in_circle(vec2(7.0, -42.0), vec2(4.0, -40.0), 3.5));
        // On the edge counts as inside.
        assert!(is_point_in_circle(vec2(1.0, 0.0), vec2(0.0, 0.0), 1.0));
        assert!(is_point_in_circle(vec2(0.0, -1.0), vec2(0.0, 0.0), 1.0));
    }

    #[test]
    fn point_in_triangle() {
        let (a, b, c) = (vec2(-1.0, 1.0), vec2(0.0, -1.0), vec2(1.0, 1.0));
        assert!(is_point_in_triangle(vec2(0.0, 0.0), a, b, c));
        assert!(!is_point_in_triangle(vec2(-1.01, 1.0), a, b, c));
        assert!(is_point_in_triangle(
            vec2(3.0, 2.5),
            vec2(1.0, 4.0),
            vec2(3.0, 2.0),
            vec2(5.0, 4.0)
        ));
        assert!(is_point_in_triangle(
            vec2(-3.0, -2.5),
            vec2(-1.0, -4.0),
            vec2(-3.0, -2.0),
            vec2(-5.0, -4.0)
        ));
        assert!(!is_point_in_triangle(
            vec2(0.0, 0.0),
            vec2(1.0, 4.0),
            vec2(3.0, 2.0),
            vec2(5.0, 4.0)
        ));
        // On the edge counts as outside (unlike circle and polygon).
        assert!(!is_point_in_triangle(vec2(1.0, 1.0), a, b, c));
        assert!(!is_point_in_triangle(vec2(0.0, 1.0), a, b, c));
    }

    #[test]
    fn point_in_polygon() {
        assert!(!is_point_in_polygon(vec2(0.0, 0.0), &[]));
        let p = [
            vec2(-88.0, 120.0),
            vec2(-74.0, -38.0),
            vec2(135.0, -145.0),
            vec2(425.0, 70.0),
            vec2(68.0, 112.0),
            vec2(-120.0, 370.0),
            vec2(-323.0, -145.0),
        ];
        for q in [
            (-350.0, 0.0),
            (-110.0, 60.0),
            (412.0, 96.0),
            (83.0, 130.0),
            (-320.0, -153.0),
        ] {
            assert!(!is_point_in_polygon(q.into(), &p), "{q:?} is outside");
        }
        for q in [
            (0.0, 0.0),
            (-230.0, 0.0),
            (130.0, -110.0),
            (370.0, 55.0),
            (-160.0, 190.0),
        ] {
            assert!(is_point_in_polygon(q.into(), &p), "{q:?} is inside");
        }
        // Vertices and edge midpoints count as inside.
        for i in 0..p.len() {
            let (p1, p2) = (p[i], p[(i + 1) % p.len()]);
            assert!(is_point_in_polygon(p1, &p));
            assert!(is_point_in_polygon((p1 + p2) * 0.5, &p));
        }
    }

    #[test]
    fn polygon_clockwise_and_area() {
        assert!(!is_polygon_clockwise(&[]));
        let mut p = vec![
            vec2(5.0, -5.0),
            vec2(-1.0, -5.0),
            vec2(-5.0, -1.0),
            vec2(-1.0, 3.0),
            vec2(1.0, 5.0),
        ];
        assert!(is_polygon_clockwise(&p));
        p.reverse();
        assert!(!is_polygon_clockwise(&p));
        // Not in Godot: shoelace area, positive counter-clockwise (+y up).
        let square = [
            vec2(0.0, 0.0),
            vec2(2.0, 0.0),
            vec2(2.0, 2.0),
            vec2(0.0, 2.0),
        ];
        assert_eq!(polygon_signed_area(&square), 4.0);
        let mut cw = square;
        cw.reverse();
        assert_eq!(polygon_signed_area(&cw), -4.0);
        assert!(is_polygon_clockwise(&cw));
        assert_eq!(polygon_signed_area(&square[..2]), 0.0);
    }

    #[test]
    fn line_intersection() {
        let r = line_intersects_line(
            vec2(2.0, 0.0),
            vec2(0.0, 1.0),
            vec2(0.0, 2.0),
            vec2(1.0, 0.0),
        );
        assert!(eq(r.unwrap(), vec2(2.0, 2.0)));
        let r = line_intersects_line(
            vec2(-1.0, 1.0),
            vec2(1.0, -1.0),
            vec2(4.0, 1.0),
            vec2(-1.0, -1.0),
        );
        assert!(eq(r.unwrap(), vec2(1.5, -1.5)));
        let r = line_intersects_line(
            vec2(-1.0, 0.0),
            vec2(-1.0, -1.0),
            vec2(1.0, 0.0),
            vec2(1.0, -1.0),
        );
        assert!(eq(r.unwrap(), vec2(0.0, 1.0)));
        let r = line_intersects_line(
            vec2(-1.0, 1.0),
            vec2(1.0, -1.0),
            vec2(0.0, 1.0),
            vec2(1.0, -1.0),
        );
        assert_eq!(r, None, "Parallel lines should not intersect.");
    }

    #[test]
    fn segment_intersection() {
        let (a, b) = (vec2(-1.0, 1.0), vec2(1.0, -1.0));
        let r = segment_intersects_segment(a, b, vec2(1.0, 1.0), vec2(-1.0, -1.0));
        assert!(eq(r.unwrap(), Vec2::ZERO));
        assert_eq!(
            segment_intersects_segment(a, b, vec2(1.0, 1.0), vec2(0.1, 0.1)),
            None
        );
        assert_eq!(
            segment_intersects_segment(a, b, vec2(0.1, 0.1), vec2(1.0, 1.0)),
            None
        );
        assert_eq!(
            segment_intersects_segment(a, b, vec2(0.0, 1.0), vec2(2.0, -1.0)),
            None,
            "Parallel segments should not intersect."
        );
        assert_eq!(
            segment_intersects_segment(
                vec2(1.0, 2.0),
                vec2(3.0, 2.0),
                vec2(0.0, 2.0),
                vec2(-2.0, 2.0)
            ),
            None,
            "Non-overlapping collinear segments should not intersect."
        );
        let r = segment_intersects_segment(Vec2::ZERO, vec2(0.0, 1.0), Vec2::ZERO, vec2(1.0, 0.0));
        assert!(eq(
            r.expect("Touching segments should intersect."),
            Vec2::ZERO
        ));
        let r = segment_intersects_segment(vec2(0.0, 1.0), Vec2::ZERO, Vec2::ZERO, vec2(1.0, 0.0));
        assert!(eq(
            r.expect("Touching segments should intersect."),
            Vec2::ZERO
        ));
    }

    #[test]
    fn segment_intersection_with_circle() {
        let o = Vec2::ZERO;
        let x = |v: f32| vec2(v, 0.0);
        let cases = [
            (x(0.0), x(4.0), 1.0, Some(0.25)),
            (x(4.0), x(0.0), 1.0, Some(0.75)),
            (x(-2.0), x(2.0), 1.0, Some(0.25)),
            (x(2.0), x(-2.0), 1.0, Some(0.25)),
            (x(0.0), x(1.0), 1.0, Some(1.0)),
            (x(1.0), x(0.0), 1.0, Some(0.0)),
            (x(1.0), x(2.0), 1.0, Some(0.0)),
            (x(2.0), x(1.0), 1.0, Some(1.0)),
            (x(-1.0), x(1.0), 2.0, None), // completely inside
            (x(1.0), x(-1.0), 2.0, None),
            (x(2.0), x(3.0), 1.0, None), // completely outside
            (x(3.0), x(2.0), 1.0, None),
        ];
        for (from, to, r, want) in cases {
            let got = segment_intersects_circle(from, to, o, r);
            match (got, want) {
                (Some(g), Some(w)) => assert!(super::approx(g, w), "{from} -> {to}: {g}, want {w}"),
                _ => assert_eq!(got, want, "{from} -> {to}"),
            }
        }
    }

    #[test]
    fn segment_intersection_with_polygon() {
        let a = [
            vec2(-2.0, 2.0),
            vec2(3.0, 4.0),
            vec2(1.0, 1.0),
            vec2(2.0, -2.0),
            vec2(-1.0, -1.0),
        ];
        let hits = [
            ((0.0, 2.0), (2.0, 2.0)),
            ((2.0, 2.0), (0.0, 2.0)),
            ((2.0, 4.0), (3.0, 3.0)),
            ((3.0, 3.0), (2.0, 4.0)),
            ((0.0, 0.0), (1.0, 1.0)),
            ((1.0, 1.0), (0.0, 0.0)),
            ((-2.0, 2.0), (-2.0, -1.0)),
            ((-2.0, 1.0), (-2.0, 2.0)),
        ];
        for (f, t) in hits {
            assert!(
                is_segment_intersecting_polygon(f.into(), t.into(), &a),
                "{f:?} -> {t:?}"
            );
        }
        let misses = [
            ((-1.0, 2.0), (1.0, -1.0)),
            ((1.0, -1.0), (-1.0, 2.0)),
            ((2.0, 2.0), (2.0, -1.0)),
            ((2.0, -1.0), (2.0, 2.0)),
        ];
        for (f, t) in misses {
            assert!(
                !is_segment_intersecting_polygon(f.into(), t.into(), &a),
                "{f:?} -> {t:?}"
            );
        }
    }

    #[test]
    fn closest_point_to_segment_capped_and_uncapped() {
        let (a, b) = (vec2(-4.0, -4.0), vec2(4.0, 4.0));
        assert!(eq(closest_point_to_segment(vec2(4.1, 4.1), a, b), b));
        assert!(eq(closest_point_to_segment(vec2(-4.1, -4.1), a, b), a));
        assert!(eq(
            closest_point_to_segment(vec2(-1.0, 1.0), a, b),
            Vec2::ZERO
        ));
        let p = vec2(1.0, -2.0);
        assert!(eq(closest_point_to_segment(vec2(-3.0, 4.0), p, p), p));

        assert!(eq(
            closest_point_to_segment_uncapped(vec2(-1.0, 1.0), a, b),
            Vec2::ZERO
        ));
        assert!(eq(
            closest_point_to_segment_uncapped(vec2(-4.0, -6.0), a, b),
            vec2(-5.0, -5.0)
        ));
        assert!(eq(
            closest_point_to_segment_uncapped(vec2(4.0, 6.0), a, b),
            vec2(5.0, 5.0)
        ));
    }

    #[test]
    fn closest_points_between_two_segments() {
        let v = |x: f32, y: f32| vec2(x, y);
        let cases = [
            (
                [v(0., 0.), v(0., 0.), v(0., 0.), v(0., 0.)],
                v(0., 0.),
                v(0., 0.),
            ),
            (
                [v(50., -25.), v(50., -10.), v(-50., 10.), v(-40., 10.)],
                v(50., -10.),
                v(-40., 10.),
            ),
            (
                [v(2., 1.), v(4., 3.), v(2., 3.), v(4., 5.)],
                v(3., 2.),
                v(2., 3.),
            ),
            (
                [v(2., 4.), v(2., 3.), v(1., 1.), v(4., 4.)],
                v(2., 3.),
                v(2.5, 2.5),
            ),
            (
                [v(-20., -20.), v(-10., -40.), v(10., 25.), v(25., 40.)],
                v(-20., -20.),
                v(10., 25.),
            ),
            (
                [v(1., 2.), v(2., 1.), v(3., 3.), v(3., 3.)],
                v(1.5, 1.5),
                v(3., 3.),
            ),
            (
                [v(1., 1.), v(1., 1.), v(2., 2.), v(4., 4.)],
                v(1., 1.),
                v(2., 2.),
            ),
            (
                [v(2., 2.), v(3., 3.), v(4., 4.), v(4., 5.)],
                v(3., 3.),
                v(4., 4.),
            ),
            (
                [v(0., 1.), v(-2., -1.), v(0., 0.), v(2., -2.)],
                v(-0.5, 0.5),
                v(0., 0.),
            ),
            (
                [v(-1., 1.), v(1., -1.), v(1., 1.), v(-1., -1.)],
                v(0., 0.),
                v(0., 0.),
            ),
        ];
        for ([p1, q1, p2, q2], w1, w2) in cases {
            let (c1, c2) = closest_points_between_segments(p1, q1, p2, q2);
            assert!(
                eq(c1, w1) && eq(c2, w2),
                "{p1}-{q1} / {p2}-{q2}: got {c1}, {c2}"
            );
        }
    }
}

// Godot has no tests for triangulate.cpp: the expected triangles are the output of its own code.
mod triangulate {
    use super::approx;
    use glam::{vec2, Vec2};
    use motor_core::algo::geometry2d::polygon_signed_area;
    use motor_core::algo::triangulate::triangulate;

    fn poly(points: &[(f32, f32)]) -> Vec<Vec2> {
        points.iter().map(|&(x, y)| vec2(x, y)).collect()
    }

    /// `n - 2` counter-clockwise triangles that add up to the polygon's area.
    fn check_covers(polygon: &[Vec2], triangles: &[[usize; 3]]) {
        assert_eq!(triangles.len(), polygon.len() - 2);
        let areas = triangles
            .iter()
            .map(|t| polygon_signed_area(&t.map(|i| polygon[i])));
        assert!(areas.clone().all(|a| a > 0.0));
        check!(areas.sum(), polygon_signed_area(polygon).abs());
    }

    #[test]
    fn convex_either_winding() {
        let mut square = poly(&[(0., 0.), (4., 0.), (4., 4.), (0., 4.)]);
        let triangles = triangulate(&square).unwrap();
        assert_eq!(triangles, [[3, 0, 1], [1, 2, 3]]);
        check_covers(&square, &triangles);

        square.reverse();
        let triangles = triangulate(&square).unwrap();
        assert_eq!(triangles, [[0, 3, 2], [2, 1, 0]]);
        check_covers(&square, &triangles);
    }

    #[test]
    fn concave() {
        let l = poly(&[(0., 0.), (4., 0.), (4., 1.), (1., 1.), (1., 4.), (0., 4.)]);
        let triangles = triangulate(&l).unwrap();
        assert_eq!(triangles, [[0, 1, 2], [3, 4, 5], [0, 2, 3], [3, 5, 0]]);
        check_covers(&l, &triangles);

        let arrow = poly(&[(0., 0.), (4., 2.), (0., 4.), (1., 2.)]);
        let triangles = triangulate(&arrow).unwrap();
        assert_eq!(triangles, [[3, 0, 1], [1, 2, 3]]);
        check_covers(&arrow, &triangles);
    }

    #[test]
    fn aligned_vertices_avoid_flat_triangles_when_possible() {
        let p = poly(&[(0., 0.), (2., 0.), (4., 0.), (4., 4.), (0., 4.)]);
        let triangles = triangulate(&p).unwrap();
        assert_eq!(triangles, [[4, 0, 1], [1, 2, 3], [3, 4, 1]]);
        check_covers(&p, &triangles);

        // All aligned: only the relaxed round can finish, with flat triangles.
        let flat = poly(&[(0., 0.), (1., 0.), (2., 0.), (3., 0.)]);
        assert_eq!(triangulate(&flat).unwrap(), [[0, 3, 2], [2, 1, 0]]);
    }

    #[test]
    fn rejects_bad_polygons() {
        assert_eq!(triangulate(&[]), None);
        assert_eq!(triangulate(&poly(&[(0., 0.), (1., 0.)])), None);
        let bowtie = poly(&[(0., 0.), (4., 4.), (4., 0.), (0., 4.)]);
        assert_eq!(triangulate(&bowtie), None);
    }
}

// Godot has no tests for AStarGrid2D: these follow its class docs and source.
mod astar_grid {
    use glam::{ivec2, IVec2};
    use motor_core::algo::{
        astar_grid::{AStarGrid, DiagonalMode, Heuristic},
        rng::Rng,
    };

    const MODES: [DiagonalMode; 4] = [
        DiagonalMode::Always,
        DiagonalMode::Never,
        DiagonalMode::AtLeastOneWalkable,
        DiagonalMode::OnlyIfNoObstacles,
    ];

    /// `#` is solid; the first character is cell (0, 0).
    fn grid(rows: &[&str]) -> AStarGrid {
        let size = ivec2(rows[0].len() as i32, rows.len() as i32);
        let mut grid = AStarGrid::new(IVec2::ZERO, size);
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                grid.set_solid(ivec2(x as i32, y as i32), c == '#');
            }
        }
        grid
    }

    fn cells(path: &[(i32, i32)]) -> Option<Vec<IVec2>> {
        Some(path.iter().map(|&(x, y)| ivec2(x, y)).collect())
    }

    #[test]
    fn godot_docs_example() {
        let grid = AStarGrid::new(IVec2::ZERO, ivec2(32, 32));
        assert_eq!(
            grid.find_path(ivec2(0, 0), ivec2(3, 4), false),
            cells(&[(0, 0), (1, 1), (2, 2), (3, 3), (3, 4)])
        );
    }

    #[test]
    fn heuristics() {
        let cost = |h: Heuristic| h.cost(ivec2(1, 5), ivec2(4, 1));
        assert_eq!(cost(Heuristic::Euclidean), 5.0);
        assert_eq!(cost(Heuristic::Manhattan), 7.0);
        assert!((cost(Heuristic::Octile) - 5.242_640_5).abs() < 1e-5);
        assert_eq!(cost(Heuristic::Chebyshev), 4.0);
    }

    #[test]
    fn diagonal_modes() {
        let straight = cells(&[(0, 0), (1, 1)]);
        let around = cells(&[(0, 0), (0, 1), (1, 1)]);
        // Expected paths in the order of `MODES`.
        let cases = [
            // Never: both ways cost the same, the lower row wins.
            (
                ["..", ".."],
                [
                    straight.clone(),
                    cells(&[(0, 0), (1, 0), (1, 1)]),
                    straight.clone(),
                    straight.clone(),
                ],
            ),
            (
                [".#", ".."],
                [straight.clone(), around.clone(), straight.clone(), around],
            ),
            ([".#", "#."], [straight, None, None, None]),
        ];
        for (rows, expected) in cases {
            let mut grid = grid(&rows);
            for (mode, path) in MODES.into_iter().zip(expected) {
                grid.diagonal_mode = mode;
                let found = grid.find_path(ivec2(0, 0), ivec2(1, 1), false);
                assert_eq!(found, path, "{rows:?} {mode:?}");
            }
        }
    }

    #[test]
    fn goes_around_walls() {
        let mut grid = grid(&["...", ".#.", ".#."]);
        grid.diagonal_mode = DiagonalMode::Never;
        assert_eq!(
            grid.find_path(ivec2(0, 2), ivec2(2, 2), false),
            cells(&[(0, 2), (0, 1), (0, 0), (1, 0), (2, 0), (2, 1), (2, 2)])
        );
        // Opening the wall again takes effect without rebuilding the grid.
        grid.set_solid(ivec2(1, 2), false);
        assert_eq!(
            grid.find_path(ivec2(0, 2), ivec2(2, 2), false),
            cells(&[(0, 2), (1, 2), (2, 2)])
        );
    }

    #[test]
    fn compute_heuristic_sets_the_step_cost() {
        // The zigzag is the shortest way, but not when a diagonal costs 2.
        let mut grid = grid(&["#.#.#.#", ".#.#.#.", ".#####.", "......."]);
        let detours = |g: &AStarGrid| {
            let path = g.find_path(ivec2(0, 1), ivec2(6, 1), false).unwrap();
            path.contains(&ivec2(3, 3))
        };
        assert!(!detours(&grid));
        grid.compute_heuristic = Heuristic::Manhattan;
        assert!(detours(&grid));
    }

    #[test]
    fn partial_path_ends_at_the_closest_cell() {
        let grid = grid(&["..#.", "..#.", "..#."]);
        let (from, to) = (ivec2(0, 0), ivec2(3, 1));
        assert_eq!(grid.find_path(from, to, false), None);
        assert_eq!(grid.find_path(from, to, true), cells(&[(0, 0), (1, 1)]));
        // A solid target works too.
        let wall = ivec2(2, 1);
        assert_eq!(grid.find_path(from, wall, false), None);
        assert_eq!(grid.find_path(from, wall, true), cells(&[(0, 0), (1, 1)]));
    }

    #[test]
    fn solid_start_same_cell_and_bounds() {
        let grid = grid(&[".#"]);
        let (free, wall, outside) = (ivec2(0, 0), ivec2(1, 0), ivec2(0, 1));
        assert_eq!(grid.find_path(free, free, false), cells(&[(0, 0)]));
        assert_eq!(grid.find_path(wall, wall, true), None);
        assert_eq!(grid.find_path(free, outside, true), None);
        assert_eq!(grid.find_path(outside, free, true), None);
        assert!(grid.is_solid(wall) && grid.is_solid(outside) && !grid.is_solid(free));

        let empty = AStarGrid::new(IVec2::ZERO, ivec2(-1, 3));
        assert!(empty.is_solid(IVec2::ZERO));
    }

    #[test]
    fn negative_origin() {
        let mut grid = AStarGrid::new(ivec2(-2, -1), ivec2(3, 2));
        grid.set_solid(ivec2(-1, -1), true);
        grid.set_solid(ivec2(5, 5), true); // outside: ignored
        grid.diagonal_mode = DiagonalMode::Never;
        assert_eq!(
            grid.find_path(ivec2(-2, -1), ivec2(0, -1), false),
            cells(&[(-2, -1), (-2, 0), (-1, 0), (0, 0), (0, -1)])
        );
    }

    /// Random maps against a brute-force shortest distance.
    #[test]
    fn paths_are_legal_and_shortest() {
        const N: i32 = 8;
        let mut rng = Rng::new(7);
        for round in 0..200 {
            let mut grid = AStarGrid::new(IVec2::ZERO, IVec2::splat(N));
            grid.diagonal_mode = MODES[round % 4];
            let all = || (0..N * N).map(|i| ivec2(i % N, i / N));
            for cell in all() {
                grid.set_solid(cell, rng.randf() < 0.3);
            }
            let (from, to) = (IVec2::ZERO, IVec2::splat(N - 1));
            grid.set_solid(from, false);
            grid.set_solid(to, false);

            let legal = |a: IVec2, b: IVec2| {
                let d = (b - a).abs();
                if d.max_element() != 1 || grid.is_solid(a) || grid.is_solid(b) {
                    return false;
                }
                let walls =
                    grid.is_solid(ivec2(a.x, b.y)) as u8 + grid.is_solid(ivec2(b.x, a.y)) as u8;
                d.min_element() == 0
                    || match grid.diagonal_mode {
                        DiagonalMode::Always => true,
                        DiagonalMode::Never => false,
                        DiagonalMode::AtLeastOneWalkable => walls < 2,
                        DiagonalMode::OnlyIfNoObstacles => walls == 0,
                    }
            };
            let length = |a: IVec2, b: IVec2| (b - a).as_vec2().length();

            let mut dist = vec![f32::INFINITY; (N * N) as usize];
            dist[0] = 0.0;
            let mut changed = true;
            while changed {
                changed = false;
                for (i, a) in all().enumerate() {
                    for (j, b) in all().enumerate() {
                        if legal(a, b) && dist[i] + length(a, b) < dist[j] - 1e-4 {
                            dist[j] = dist[i] + length(a, b);
                            changed = true;
                        }
                    }
                }
            }

            let shortest = dist[dist.len() - 1];
            let path = grid.find_path(from, to, false);
            assert_eq!(path.is_some(), shortest.is_finite(), "round {round}");
            assert_eq!(path, grid.find_path(from, to, false));
            if let Some(path) = path {
                assert_eq!((path[0], path[path.len() - 1]), (from, to));
                assert!(path.windows(2).all(|w| legal(w[0], w[1])), "round {round}");
                let total: f32 = path.windows(2).map(|w| length(w[0], w[1])).sum();
                assert!((total - shortest).abs() < 1e-2, "round {round}");
            }
        }
    }
}

// Ported from tests/core/math/test_astar.cpp, plus tests for what it doesn't cover.
mod astar {
    use glam::{vec3, Vec3};
    use motor_core::algo::{astar::AStar, rng::Rng};

    const A: u32 = 0;
    const B: u32 = 1;
    const C: u32 = 2;
    const X: u32 = 3;

    fn abcx() -> AStar {
        let mut g = AStar::default();
        g.add_point(A, Vec3::ZERO, 1.0);
        g.add_point(B, Vec3::X, 1.0);
        g.add_point(C, Vec3::Y, 1.0);
        g.add_point(X, Vec3::Z, 1.0);
        for (a, b) in [(A, B), (A, C), (B, C), (X, A)] {
            assert!(g.connect(a, b, true));
        }
        g
    }

    fn abcx_cost(from: u32, to: u32) -> f32 {
        if (from, to) == (A, C) {
            1000.0
        } else {
            100.0
        }
    }

    fn connections(g: &AStar, id: u32) -> Vec<u32> {
        g.point(id).unwrap().connections().collect()
    }

    fn positions(g: &AStar, path: Option<Vec<u32>>) -> Option<Vec<Vec3>> {
        let path = path?;
        Some(
            path.iter()
                .map(|&id| g.point(id).unwrap().position)
                .collect(),
        )
    }

    /// Two different numbers in `0..5`, as Godot's random tests pick them.
    fn random_pair(rng: &mut Rng) -> (u32, u32) {
        let (u, v) = (rng.randi() % 5, rng.randi() % 4);
        (u, if u == v { 4 } else { v })
    }

    #[test]
    fn abc_path() {
        let path = abcx().find_path_with_cost(A, C, false, abcx_cost);
        assert_eq!(path, Some(vec![A, B, C]));
    }

    #[test]
    fn abcx_path() {
        let path = abcx().find_path_with_cost(X, C, false, abcx_cost);
        assert_eq!(path, Some(vec![X, A, B, C]));
    }

    #[test]
    fn add_and_remove() {
        let mut a = AStar::default();
        a.add_point(1, vec3(0.0, 0.0, 0.0), 1.0);
        a.add_point(2, vec3(0.0, 1.0, 0.0), 1.0);
        a.add_point(3, vec3(1.0, 1.0, 0.0), 1.0);
        a.add_point(4, vec3(2.0, 0.0, 0.0), 1.0);
        a.connect(1, 2, true);
        a.connect(1, 3, true);
        a.connect(1, 4, false);

        assert!(a.are_connected(2, 1, true));
        assert!(a.are_connected(4, 1, true));
        assert!(a.are_connected(2, 1, false));
        assert!(!a.are_connected(4, 1, false));

        a.disconnect(1, 2, true);
        assert_eq!(connections(&a, 1), [3, 4]);
        assert!(connections(&a, 2).is_empty());

        a.disconnect(4, 1, false);
        assert_eq!(connections(&a, 1), [3, 4]);
        assert!(connections(&a, 4).is_empty());

        a.disconnect(4, 1, true);
        assert_eq!(connections(&a, 1), [3]);
        assert!(connections(&a, 4).is_empty());

        a.connect(2, 3, false);
        assert_eq!(connections(&a, 2), [3]);
        assert_eq!(connections(&a, 3), [1]);

        a.connect(2, 3, true);
        assert_eq!(connections(&a, 2), [3]);
        assert_eq!(connections(&a, 3), [1, 2]);

        a.disconnect(2, 3, false);
        assert!(connections(&a, 2).is_empty());
        assert_eq!(connections(&a, 3), [1, 2]);

        a.connect(4, 3, true);
        assert_eq!(connections(&a, 3), [1, 2, 4]);
        assert_eq!(connections(&a, 4), [3]);

        a.disconnect(3, 4, false);
        assert_eq!(connections(&a, 3), [1, 2]);
        assert_eq!(connections(&a, 4), [3]);

        a.remove_point(3);
        assert!(connections(&a, 1).is_empty());
        assert!(connections(&a, 2).is_empty());
        assert!(connections(&a, 4).is_empty());

        a.add_point(0, vec3(0.0, -1.0, 0.0), 1.0);
        a.add_point(3, vec3(2.0, 1.0, 0.0), 1.0);
        let closest = |a: &AStar, x, y, expected| {
            let found = a.closest_position_in_segment(vec3(x, y, 0.0)).unwrap();
            assert!(found.abs_diff_eq(expected, 1e-5), "{found} != {expected}");
        };
        a.connect(2, 3, true);
        closest(&a, 0.5, 0.5, vec3(0.5, 1.0, 0.0));

        a.connect(3, 4, true);
        a.connect(0, 3, true);
        a.connect(1, 4, true);
        a.disconnect(1, 4, false);
        a.disconnect(4, 3, false);
        a.disconnect(3, 4, false);
        // Remaining edges: <2, 3>, <0, 3>, <1, 4> (directed).
        closest(&a, 2.0, 0.5, vec3(1.75, 0.75, 0.0));
        closest(&a, -1.0, 0.2, vec3(0.0, 0.0, 0.0));
        closest(&a, 3.0, 2.0, vec3(2.0, 1.0, 0.0));

        let mut rng = Rng::new(0);
        for _ in 0..20000 {
            let (u, v) = random_pair(&mut rng);
            let connect = rng.randi() % 2 == 1;
            if connect {
                a.connect(u, v, false);
            } else {
                a.disconnect(u, v, false);
            }
            assert_eq!(a.are_connected(u, v, false), connect);
        }

        for _ in 0..20000 {
            let mut a = AStar::default();
            for id in 0..5 {
                a.add_point(id, Vec3::ZERO, 1.0);
            }
            for _ in 0..10 {
                let (u, v) = random_pair(&mut rng);
                if rng.randi() % 2 == 1 {
                    a.connect(u, v, false);
                } else {
                    a.disconnect(u, v, false);
                }
            }
            a.remove_point(0);
            assert!((1..5).all(|id| !a.are_connected(0, id, true)));
        }
    }

    #[test]
    fn path_from_disabled_point_is_empty() {
        let (p1, p2) = (Vec3::ZERO, Vec3::Y);
        let mut a = AStar::default();
        a.add_point(1, p1, 1.0);
        a.add_point(2, p2, 1.0);
        a.connect(1, 2, true);

        assert_eq!(a.find_path(1, 1, false), Some(vec![1]));
        assert_eq!(a.find_path(1, 2, false), Some(vec![1, 2]));
        assert_eq!(positions(&a, a.find_path(1, 1, false)), Some(vec![p1]));
        assert_eq!(positions(&a, a.find_path(1, 2, false)), Some(vec![p1, p2]));

        a.point_mut(1).unwrap().disabled = true;
        for allow_partial in [false, true] {
            assert_eq!(a.find_path(1, 1, allow_partial), None);
            assert_eq!(a.find_path(1, 2, allow_partial), None);
        }
    }

    /// 0 - 1 - 3 is the short way, 0 - 2 - 3 the long one.
    fn two_ways() -> AStar {
        let mut g = AStar::default();
        g.add_point(0, Vec3::ZERO, 1.0);
        g.add_point(1, vec3(1.0, 1.0, 0.0), 1.0);
        g.add_point(2, vec3(1.0, -2.0, 0.0), 1.0);
        g.add_point(3, vec3(2.0, 0.0, 0.0), 1.0);
        for (a, b) in [(0, 1), (0, 2), (1, 3), (2, 3)] {
            g.connect(a, b, true);
        }
        g
    }

    #[test]
    fn weights_disabled_points_and_infinite_costs_change_the_way() {
        let mut g = two_ways();
        assert_eq!(g.find_path(0, 3, false), Some(vec![0, 1, 3]));

        let filter = |from, to| {
            if (from, to) == (1, 3) {
                f32::INFINITY
            } else {
                1.0
            }
        };
        let filtered = g.find_path_with_cost(0, 3, false, filter);
        assert_eq!(filtered, Some(vec![0, 2, 3]));

        g.point_mut(1).unwrap().weight_scale = 5.0;
        assert_eq!(g.find_path(0, 3, false), Some(vec![0, 2, 3]));

        g.point_mut(1).unwrap().weight_scale = -5.0; // counts as 0
        assert_eq!(g.find_path(0, 3, false), Some(vec![0, 1, 3]));

        g.point_mut(1).unwrap().disabled = true;
        assert_eq!(g.find_path(0, 3, false), Some(vec![0, 2, 3]));
    }

    #[test]
    fn partial_path_ends_at_the_closest_reachable_point() {
        let mut g = two_ways();
        g.point_mut(3).unwrap().disabled = true;
        assert_eq!(g.find_path(0, 3, false), None);
        assert_eq!(g.find_path(0, 3, true), Some(vec![0, 1]));
        assert_eq!(g.find_path(0, 9, true), None);
        assert_eq!(g.find_path(9, 0, true), None);
    }

    #[test]
    fn one_way_connections_are_only_walked_forward() {
        let mut g = AStar::default();
        g.add_point(0, Vec3::ZERO, 1.0);
        g.add_point(1, Vec3::X, 1.0);
        g.connect(0, 1, false);
        assert_eq!(g.find_path(0, 1, false), Some(vec![0, 1]));
        assert_eq!(g.find_path(1, 0, false), None);
        assert!(!g.connect(0, 0, true));
        assert!(!g.connect(0, 9, true));
        assert_eq!(connections(&g, 0), [1]);
    }

    #[test]
    fn closest_point_skips_disabled_and_ties_go_to_the_lowest_id() {
        let mut g = AStar::default();
        assert_eq!(g.closest_point(Vec3::ZERO, true), None);
        assert_eq!(g.closest_position_in_segment(Vec3::ZERO), None);
        g.add_point(7, Vec3::X, 1.0);
        g.add_point(4, Vec3::NEG_X, 1.0);
        g.add_point(5, Vec3::ZERO, 1.0);
        g.point_mut(5).unwrap().disabled = true;
        assert_eq!(g.closest_point(Vec3::ZERO, false), Some(4));
        assert_eq!(g.closest_point(Vec3::ZERO, true), Some(5));
    }

    #[test]
    fn ids_are_reused_and_adding_again_keeps_connections() {
        let mut g = abcx();
        assert_eq!(g.available_id(), 4);
        g.remove_point(B);
        assert_eq!(g.available_id(), B);
        assert_eq!(g.ids().collect::<Vec<_>>(), [A, C, X]);

        g.point_mut(A).unwrap().disabled = true;
        g.add_point(A, Vec3::ONE, 2.0);
        let a = g.point(A).unwrap();
        assert_eq!((a.position, a.weight_scale), (Vec3::ONE, 2.0));
        assert!(a.disabled);
        assert_eq!(connections(&g, A), [C, X]);
    }

    /// Paths are as short as brute-force relaxation says, on random graphs.
    #[test]
    fn random_paths_are_the_shortest() {
        const N: u32 = 12;
        let mut rng = Rng::new(7);
        for round in 0..300 {
            let mut g = AStar::default();
            for id in 0..N {
                let mut coord = || rng.randf_range(-5.0, 5.0);
                let position = vec3(coord(), coord(), coord());
                g.add_point(id, position, rng.randf_range(1.0, 3.0));
                g.point_mut(id).unwrap().disabled = id != 0 && rng.randi().is_multiple_of(6);
            }
            for _ in 0..20 {
                let (a, b) = (rng.randi() % N, rng.randi() % N);
                g.connect(a, b, rng.randi().is_multiple_of(2));
            }
            let cost = |a: u32, b: u32| {
                let (p, q) = (g.point(a).unwrap(), g.point(b).unwrap());
                let open = g.are_connected(a, b, false) && !p.disabled && !q.disabled;
                open.then(|| p.position.distance(q.position) * q.weight_scale)
            };

            let mut dist = [f32::INFINITY; N as usize];
            dist[0] = 0.0;
            for _ in 0..N {
                for a in 0..N {
                    for b in 0..N {
                        if let Some(c) = cost(a, b) {
                            dist[b as usize] = dist[b as usize].min(dist[a as usize] + c);
                        }
                    }
                }
            }

            for to in 0..N {
                let path = g.find_path(0, to, false);
                let shortest = dist[to as usize];
                assert_eq!(path.is_some(), shortest.is_finite(), "round {round}");
                if let Some(path) = path {
                    assert_eq!((path[0], path[path.len() - 1]), (0, to));
                    let total: f32 = path.windows(2).map(|w| cost(w[0], w[1]).unwrap()).sum();
                    assert!((total - shortest).abs() < 1e-3, "round {round}");
                }
            }
        }
    }
}

// Ported from tests/scene/test_curve.cpp, plus tests for what it doesn't cover.
mod curve {
    use super::*;
    use glam::{vec2, Vec2};
    use motor_core::algo::curve::{Curve, Point, Tangent, DEFAULT_BAKE_RESOLUTION};

    fn point(x: f32, y: f32, mode: Tangent) -> Point {
        Point {
            position: vec2(x, y),
            left_mode: mode,
            right_mode: mode,
            ..Default::default()
        }
    }

    /// "Sawtooth" curve with an open ending towards the end of the domain.
    fn sawtooth(domain: [f32; 2], mode: Tangent) -> Curve {
        let mut curve = Curve::default();
        curve.set_domain(domain[0], domain[1]);
        for (i, (t, y)) in [(0.0, 0.0), (0.25, 1.0), (0.5, 0.0), (0.75, 1.0)]
            .into_iter()
            .enumerate()
        {
            let x = domain[0] + t * (domain[1] - domain[0]);
            assert_eq!(curve.add_point(point(x, y, mode)), i);
        }
        curve
    }

    /// Checks `sample` and the baked curve at offsets given as fractions of the domain.
    fn check_samples(curve: &Curve, resolution: usize, expected: &[(f32, f32)]) {
        let [min, max] = curve.domain();
        let baked = curve.bake(resolution);
        for &(t, y) in expected {
            let x = t * (max - min) + min;
            check!(curve.sample(x), y);
            check!(baked.sample(x), y);
        }
    }

    fn positions(curve: &Curve) -> Vec<Vec2> {
        curve.points().iter().map(|p| p.position).collect()
    }

    #[test]
    fn default_curve_is_empty_and_zero() {
        let curve = Curve::default();
        assert!(curve.points().is_empty());
        check_samples(
            &curve,
            DEFAULT_BAKE_RESOLUTION,
            &[(0.0, 0.0), (0.5, 0.0), (1.0, 0.0)],
        );
    }

    #[test]
    fn free_tangents() {
        for domain in [[0.0, 1.0], [-100.0, 100.0]] {
            let mut curve = sawtooth(domain, Tangent::Free);
            let first = curve.points()[0];
            assert_eq!((first.left_tangent, first.right_tangent), (0.0, 0.0));
            assert_eq!(first.left_mode, Tangent::Free);
            assert_eq!(first.right_mode, Tangent::Free);
            assert_eq!(curve.points().len(), 4);
            check_samples(
                &curve,
                11,
                &[
                    (-0.5, 0.0),
                    (-0.1, 0.0),
                    (0.1, 0.352),
                    (0.4, 0.352),
                    (0.7, 0.896),
                    (1.0, 1.0),
                    (2.0, 1.0),
                ],
            );

            assert!(curve.remove_point(1).is_some());
            check_samples(&curve, 11, &[(0.1, 0.0)]);

            while curve.remove_point(0).is_some() {}
            check_samples(&curve, 11, &[(0.6, 0.0)]);
        }
    }

    #[test]
    fn linear_tangents() {
        for (domain, slope) in [([0.0, 1.0], 4.0), ([-100.0, 100.0], 1.0 / 50.0)] {
            let mut curve = sawtooth(domain, Tangent::Linear);
            let last = curve.points()[3];
            check!(last.left_tangent, slope);
            assert_eq!(last.right_tangent, 0.0);
            assert_eq!(last.left_mode, Tangent::Linear);
            assert_eq!(last.right_mode, Tangent::Linear);
            assert_eq!(curve.points().len(), 4);
            let expected = [
                (-0.1, 0.0),
                (0.1, 0.4),
                (0.4, 0.4),
                (0.7, 0.8),
                (1.0, 1.0),
                (2.0, 1.0),
            ];
            check_samples(&curve, DEFAULT_BAKE_RESOLUTION, &expected);

            // Invalid indices change nothing.
            assert!(curve.remove_point(10).is_none());
            assert!(curve.set_point(300, Point::default()).is_none());
            check_samples(&curve, DEFAULT_BAKE_RESOLUTION, &expected);
        }
    }

    #[test]
    fn straight_line_baked_end_differs_from_just_before_it() {
        let mut curve = Curve::default();
        curve.add_point(point(0.0, 0.0, Tangent::Free));
        curve.add_point(point(1.0, 1.0, Tangent::Free));
        let baked = curve.bake(DEFAULT_BAKE_RESOLUTION);
        let before = 1.0 - 0.5 / DEFAULT_BAKE_RESOLUTION as f32;
        assert_ne!(baked.sample(before), baked.sample(1.0));
    }

    #[test]
    fn points_stay_sorted_and_inside_the_limits() {
        let mut curve = Curve::default();
        assert_eq!(curve.add_point(point(2.0, -3.0, Tangent::Free)), 0);
        assert_eq!(curve.add_point(point(-1.0, 5.0, Tangent::Free)), 0);
        assert_eq!(curve.add_point(point(0.5, 0.5, Tangent::Free)), 1);
        let expected = [vec2(0.0, 1.0), vec2(0.5, 0.5), vec2(1.0, 0.0)];
        assert_eq!(positions(&curve), expected);
    }

    #[test]
    fn limits_never_leave_points_out_nor_collapse() {
        let mut curve = sawtooth([0.0, 1.0], Tangent::Free);
        curve.set_domain(0.4, 0.5);
        curve.set_value_range(0.4, 0.5);
        assert_eq!(curve.domain(), [0.0, 0.75]);
        assert_eq!(curve.value_range(), [0.0, 1.0]);

        let mut curve = Curve::default();
        curve.set_domain(3.0, 2.0);
        curve.set_value_range(3.0, 3.0);
        assert_eq!(curve.domain(), [3.0, 3.01]);
        assert_eq!(curve.value_range(), [3.0, 3.01]);
    }

    #[test]
    fn linear_tangents_follow_edits() {
        let straight = |curve: &Curve| {
            for pair in curve.points().windows(2) {
                let middle = (pair[0].position + pair[1].position) / 2.0;
                check!(curve.sample(middle.x), middle.y);
            }
        };
        let mut curve = sawtooth([0.0, 1.0], Tangent::Linear);
        // Moved without passing another point: same index.
        assert_eq!(
            curve.set_point(1, point(0.3, 0.6, Tangent::Linear)),
            Some(1)
        );
        straight(&curve);
        // Moved past the others, in both directions.
        assert_eq!(
            curve.set_point(1, point(0.9, 0.2, Tangent::Linear)),
            Some(3)
        );
        straight(&curve);
        assert_eq!(
            curve.set_point(3, point(0.1, 0.7, Tangent::Linear)),
            Some(1)
        );
        straight(&curve);
        curve.remove_point(1);
        straight(&curve);
    }

    #[test]
    fn two_points_at_one_offset_make_a_step() {
        let mut curve = Curve::default();
        for (x, y) in [(0.0, 0.2), (0.5, 0.2), (0.5, 0.8), (1.0, 0.8)] {
            curve.add_point(point(x, y, Tangent::Linear));
        }
        for (x, y) in [(0.0, 0.2), (0.49, 0.2), (0.5, 0.8), (0.51, 0.8), (1.0, 0.8)] {
            check!(curve.sample(x), y);
        }
        // Editing one side of the step keeps the order.
        assert_eq!(
            curve.set_point(1, point(0.5, 0.4, Tangent::Linear)),
            Some(1)
        );
        check!(curve.sample(0.25), 0.3);
        check!(curve.sample(0.75), 0.8);
    }

    #[test]
    fn baked_edge_cases() {
        let curve = sawtooth([0.0, 1.0], Tangent::Free);
        // A single baked value is the last one.
        check!(curve.bake(1).sample(0.0), 1.0);
        assert_eq!(curve.bake(0), curve.bake(1));
        let baked = curve.bake(11);
        check!(baked.sample(f32::MAX), 1.0);
        check!(baked.sample(f32::MIN), 0.0);
        for offset in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(baked.sample(offset), 0.0);
        }
    }
}

// Ported from tests/scene/test_gradient.cpp.
mod gradient {
    use super::*;
    use glam::{vec4, Vec4};
    use motor_core::algo::gradient::*;

    fn rgb(r: f32, g: f32, b: f32) -> Vec4 {
        vec4(r, g, b, 1.0)
    }

    fn gradient(points: &[(f32, Vec4)]) -> Gradient {
        Gradient::new(
            points
                .iter()
                .map(|&(offset, color)| Point { offset, color }),
        )
    }

    #[track_caller]
    fn samples(gradient: &Gradient, expected: &[(f32, Vec4)]) {
        for &(offset, color) in expected {
            let got = gradient.sample(offset);
            assert!(
                (0..4).all(|i| approx(got[i], color[i])),
                "at {offset}: {got}, expected {color}"
            );
        }
    }

    #[test]
    fn default_gradient() {
        let gradient = Gradient::default();
        assert_eq!(gradient.points().len(), 2);
        samples(
            &gradient,
            &[
                (0.0, rgb(0.0, 0.0, 0.0)),
                (0.4, rgb(0.4, 0.4, 0.4)),
                (0.8, rgb(0.8, 0.8, 0.8)),
                (1.0, rgb(1.0, 1.0, 1.0)),
                // Out of bounds.
                (-1.0, rgb(0.0, 0.0, 0.0)),
                (1234.0, rgb(1.0, 1.0, 1.0)),
            ],
        );
    }

    #[test]
    fn points_in_order() {
        // Red-yellow-green, with overbright green.
        let mut gradient = gradient(&[
            (0.0, rgb(1.0, 0.0, 0.0)),
            (0.5, rgb(1.0, 1.0, 0.0)),
            (1.0, rgb(0.0, 2.0, 0.0)),
        ]);
        assert_eq!(gradient.points().len(), 3);
        samples(
            &gradient,
            &[
                (0.0, rgb(1.0, 0.0, 0.0)),
                (0.25, rgb(1.0, 0.5, 0.0)),
                (0.5, rgb(1.0, 1.0, 0.0)),
                (0.75, rgb(0.5, 1.5, 0.0)),
                (1.0, rgb(0.0, 2.0, 0.0)),
            ],
        );
        gradient.remove_point(1);
        assert_eq!(gradient.points().len(), 2);
        samples(&gradient, &[(0.5, rgb(0.5, 1.0, 0.0))]);
    }

    #[test]
    fn points_out_of_order() {
        let mut gradient = gradient(&[
            (0.2, rgb(1.0, 0.0, 0.0)),
            (0.0, rgb(1.0, 1.0, 0.0)),
            (0.8, rgb(0.0, 1.0, 0.0)),
            (0.4, rgb(0.0, 1.0, 1.0)),
            (1.0, rgb(0.0, 0.0, 1.0)),
            (0.6, rgb(1.0, 0.0, 1.0)),
        ]);
        assert_eq!(gradient.points().len(), 6);
        samples(
            &gradient,
            &[
                (0.0, rgb(1.0, 1.0, 0.0)),
                (0.3, rgb(0.5, 0.5, 0.5)),
                (0.6, rgb(1.0, 0.0, 1.0)),
                (1.0, rgb(0.0, 0.0, 1.0)),
            ],
        );
        gradient.remove_point(0);
        assert_eq!(gradient.points().len(), 5);
        // Flat before the first point, which is now at 0.2.
        samples(&gradient, &[(0.1, rgb(1.0, 0.0, 0.0))]);
    }

    // Not in Godot's tests.
    #[test]
    fn constant_and_cubic() {
        let mut gradient = gradient(&[
            (0.0, vec4(0.0, 0.0, 0.0, 0.0)),
            (0.5, vec4(1.0, 0.0, 0.0, 1.0)),
            (1.0, vec4(0.0, 0.0, 0.0, 1.0)),
        ]);
        gradient.interpolation = Interpolation::Constant;
        samples(
            &gradient,
            &[
                (0.49, vec4(0.0, 0.0, 0.0, 0.0)),
                (0.5, vec4(1.0, 0.0, 0.0, 1.0)),
                (0.99, vec4(1.0, 0.0, 0.0, 1.0)),
                (1.0, vec4(0.0, 0.0, 0.0, 1.0)),
            ],
        );
        gradient.interpolation = Interpolation::Cubic;
        samples(
            &gradient,
            &[
                (0.0, vec4(0.0, 0.0, 0.0, 0.0)),
                (0.25, vec4(0.5625, 0.0, 0.0, 0.5)),
                (0.5, vec4(1.0, 0.0, 0.0, 1.0)),
                (0.75, vec4(0.5625, 0.0, 0.0, 1.0625)),
                (1.0, vec4(0.0, 0.0, 0.0, 1.0)),
            ],
        );
    }

    // Not in Godot's tests.
    #[test]
    fn edge_cases() {
        let mut gradient = gradient(&[]);
        samples(&gradient, &[(0.5, rgb(0.0, 0.0, 0.0))]);
        assert_eq!(gradient.remove_point(0), None);

        let (red, green, blue) = (rgb(1.0, 0.0, 0.0), rgb(0.0, 1.0, 0.0), rgb(0.0, 0.0, 1.0));
        let mut add = |offset, color| gradient.add_point(Point { offset, color });
        // Two points at one offset make a hard edge, in the order they were added.
        assert_eq!(add(0.5, red), 0);
        assert_eq!(add(0.5, blue), 1);
        assert_eq!(add(0.0, green), 0);
        for interpolation in [
            Interpolation::Linear,
            Interpolation::Constant,
            Interpolation::Cubic,
        ] {
            gradient.interpolation = interpolation;
            samples(&gradient, &[(0.0, green), (0.5, blue), (0.6, blue)]);
        }
        gradient.interpolation = Interpolation::Linear;
        samples(&gradient, &[(0.25, rgb(0.5, 0.5, 0.0))]);
    }
}

mod camera2d {
    use glam::{vec2, Vec2};
    use motor_core::algo::camera2d::{Camera2d, State};

    const DT: f32 = 1.0 / 60.0;

    /// The 400×200 viewport of Godot's tests.
    fn camera() -> Camera2d {
        Camera2d::new(vec2(400.0, 200.0))
    }

    #[track_caller]
    fn near(actual: Vec2, expected: Vec2) {
        assert!(
            actual.abs_diff_eq(expected, 1e-3),
            "{actual} is not {expected}"
        );
    }

    // "Camera positioning": anchor mode (drag center) and limits.
    #[test]
    fn limits() {
        let mut camera = camera();
        let state = camera.snap(Vec2::ZERO);
        near(camera.center(&state), Vec2::ZERO);

        camera.limits.0 = vec2(100.0, 50.0);
        near(camera.center(&state), vec2(300.0, 150.0));
        near(state.pos, Vec2::ZERO);

        camera.limits.0 = Vec2::ZERO;
        near(camera.center(&state), vec2(200.0, 100.0));
        near(state.pos, Vec2::ZERO);
    }

    // "Camera positioning": drag. Godot's left and top are the min side, right and bottom the max.
    #[test]
    fn drag_margins() {
        let mut camera = camera();
        let mut state = camera.snap(Vec2::ZERO);
        let mut go = |camera: &Camera2d, target, expected| {
            state = camera.update(state, target, DT);
            near(state.pos, expected);
            near(camera.center(&state), expected);
        };

        camera.drag_min.x = 0.2;
        camera.drag_max.x = 0.5;
        go(&camera, vec2(100.0, 100.0), vec2(0.0, 100.0));
        go(&camera, vec2(101.0, 101.0), vec2(1.0, 101.0));

        // Godot's `align`.
        near(camera.snap(Vec2::ZERO).pos, Vec2::ZERO);
        go(&camera, vec2(-39.0, 0.0), vec2(1.0, 0.0));

        camera.drag_min = vec2(0.0, 0.3);
        camera.drag_max = vec2(0.0, 0.2);
        go(&camera, vec2(200.0, -20.0), vec2(200.0, 0.0));
        go(&camera, vec2(250.0, -55.0), vec2(250.0, -25.0));
    }

    // "Transforms": zoom, seen here through the size of the view and of the drag margins.
    #[test]
    fn zoom() {
        let mut camera = camera();
        camera.limits.0 = Vec2::ZERO;
        for (zoom, half_view) in [
            (vec2(0.5, 2.0), vec2(400.0, 50.0)),
            (vec2(10.0, 10.0), vec2(20.0, 10.0)),
            (vec2(1.0, 1.0), vec2(200.0, 100.0)),
        ] {
            camera.zoom = zoom;
            near(camera.center(&camera.snap(Vec2::ZERO)), half_view);

            camera.drag_max = Vec2::splat(0.5);
            let state = camera.update(camera.snap(Vec2::ZERO), half_view, DT);
            near(state.pos, half_view * 0.5);
        }
    }

    // The rest is not in Godot's tests.
    #[test]
    fn far_limits_and_a_level_smaller_than_the_view() {
        let mut camera = camera();
        camera.limits = (Vec2::ZERO, vec2(1000.0, 150.0));
        let center = |target| camera.center(&camera.snap(target));
        near(center(vec2(5000.0, 0.0)), vec2(800.0, 75.0));
        near(center(vec2(500.0, 900.0)), vec2(500.0, 75.0));
    }

    #[test]
    fn position_smoothing() {
        let mut camera = camera();
        camera.smoothing_speed = Some(5.0);
        let target = vec2(100.0, 0.0);
        let state = camera.update(camera.snap(Vec2::ZERO), target, 0.1);
        near(state.pos, target);
        near(camera.center(&state), vec2(50.0, 0.0));
        let state = camera.update(state, target, 0.1);
        near(camera.center(&state), vec2(75.0, 0.0));
        // A long frame arrives, it doesn't overshoot.
        near(camera.center(&camera.update(state, target, 10.0)), target);
    }

    #[test]
    fn limit_smoothing() {
        let mut camera = camera();
        camera.smoothing_speed = Some(5.0);
        camera.limits.1.x = 300.0;
        let start = State {
            pos: Vec2::ZERO,
            smoothed: Vec2::ZERO,
        };
        let target = vec2(400.0, 0.0);
        // Without it the view goes at full speed and stops dead at the limit.
        near(
            camera.center(&camera.update(start, target, 0.1)),
            vec2(100.0, 0.0),
        );
        // With it the limit is what the view glides to.
        camera.limit_smoothing = true;
        let state = camera.update(start, target, 0.1);
        near(state.pos, vec2(100.0, 0.0));
        near(camera.center(&state), vec2(50.0, 0.0));
        near(camera.center(&camera.snap(target)), vec2(100.0, 0.0));
    }
}

// Ported from tests/scene/test_curve_2d.cpp.
mod curve2d {
    use super::*;
    use glam::{vec2, Vec2};
    use motor_core::algo::curve2d::{Curve2d, Point, DEFAULT_BAKE_INTERVAL};
    use std::f32::consts::{FRAC_PI_2, PI};

    fn curve(points: &[(Vec2, Vec2, Vec2)]) -> Curve2d {
        let points = points
            .iter()
            .map(|&(position, control_in, control_out)| Point {
                position,
                control_in,
                control_out,
            })
            .collect();
        Curve2d { points }
    }

    fn polyline(points: &[Vec2]) -> Curve2d {
        let points = points.iter().map(|&p| (p, Vec2::ZERO, Vec2::ZERO));
        curve(&points.collect::<Vec<_>>())
    }

    /// Godot's `add_sample_curve_points`: an "S" from (0, 0) to (0, 50).
    fn sample_curve() -> Curve2d {
        curve(&[
            (Vec2::ZERO, Vec2::ZERO, vec2(50.0, 0.0)),
            (vec2(0.0, 50.0), vec2(-50.0, 0.0), Vec2::ZERO),
        ])
    }

    fn straight_line() -> Curve2d {
        polyline(&[Vec2::ZERO, vec2(0.0, 50.0)])
    }

    #[test]
    fn empty_and_single_point_curves() {
        let empty = Curve2d::default();
        assert_eq!(empty.sample(0, 0.5), Vec2::ZERO);
        assert_eq!(empty.samplef(0.5), Vec2::ZERO);
        assert!(empty.tessellate(5, 4.0).is_empty());
        assert!(empty.tessellate_even_length(5, 20.0).is_empty());
        let baked = empty.bake(DEFAULT_BAKE_INTERVAL);
        assert_eq!(baked.length(), 0.0);
        assert!(baked.points().is_empty());
        assert_eq!(baked.sample(1.0), Vec2::ZERO);
        assert_eq!(baked.closest(Vec2::ONE), (0.0, Vec2::ZERO));

        let p = vec2(3.0, 4.0);
        let single = polyline(&[p]);
        assert_eq!(single.sample(0, 0.5), p);
        assert_eq!(single.tessellate(5, 4.0), [p]);
        let baked = single.bake(DEFAULT_BAKE_INTERVAL);
        assert_eq!(baked.length(), 0.0);
        assert_eq!(baked.points(), [p]);
        assert_eq!(baked.sample(1.0), p);
        assert_eq!(baked.sample_cubic(1.0), p);
        assert_eq!(baked.direction(1.0), Vec2::ZERO);
        assert_eq!(baked.closest(Vec2::ONE), (0.0, p));
    }

    #[test]
    fn baked() {
        let line = straight_line().bake(DEFAULT_BAKE_INTERVAL);
        check!(line.length(), 50.0);
        assert_eq!(line.points().len(), 15);

        let curve = sample_curve();
        let fine = curve.bake(DEFAULT_BAKE_INTERVAL);
        assert!(fine.length() > 50.0);
        let coarse = curve.bake(10.0);
        assert!(coarse.length() < fine.length());
        assert!(coarse.points().len() < fine.points().len());
    }

    #[test]
    fn sample_and_samplef() {
        let curve = straight_line();
        for (t, y) in [(0.0, 0.0), (0.5, 25.0), (1.0, 50.0)] {
            assert_eq!(curve.sample(0, t), vec2(0.0, y));
            assert_eq!(curve.samplef(t), vec2(0.0, y));
        }
        // Outside the curve: its ends.
        assert_eq!(curve.sample(7, 0.5), vec2(0.0, 50.0));
        assert_eq!(curve.samplef(-1.0), Vec2::ZERO);
        assert_eq!(curve.samplef(9.5), vec2(0.0, 50.0));
    }

    #[test]
    fn sample_baked() {
        let baked = straight_line().bake(DEFAULT_BAKE_INTERVAL);
        for y in [0.0, 25.0, 50.0] {
            let p = vec2(0.0, y);
            assert_eq!(baked.sample(baked.closest(p).0), p);
            assert_eq!(baked.sample_cubic(baked.closest(p).0), p);
        }
        // Outside the curve: its ends. Not finite: zero.
        assert_eq!(baked.sample(-10.0), Vec2::ZERO);
        assert_eq!(baked.sample(80.0), vec2(0.0, 50.0));
        assert_eq!(baked.sample(f32::NAN), Vec2::ZERO);
    }

    #[test]
    fn sample_baked_with_rotation() {
        for (end, angle) in [
            (vec2(50.0, 0.0), 0.0),
            (vec2(0.0, 50.0), FRAC_PI_2),
            (vec2(-50.0, 0.0), PI),
            (vec2(0.0, -50.0), -FRAC_PI_2),
        ] {
            let baked = polyline(&[Vec2::ZERO, end]).bake(DEFAULT_BAKE_INTERVAL);
            assert_eq!(baked.sample(25.0), end / 2.0);
            assert_eq!(baked.sample_cubic(25.0), end / 2.0);
            check!(baked.direction(25.0).to_angle(), angle);
        }
    }

    #[test]
    fn direction_turns_along_the_curve() {
        // A "C" that leaves to the right and comes back.
        let baked = curve(&[
            (Vec2::ZERO, Vec2::ZERO, vec2(50.0, 0.0)),
            (vec2(0.0, 50.0), vec2(50.0, 0.0), Vec2::ZERO),
        ])
        .bake(DEFAULT_BAKE_INTERVAL);
        for (offset, expected) in [
            (0.0, Vec2::X),
            (baked.length() / 2.0, Vec2::Y),
            (baked.length(), Vec2::NEG_X),
        ] {
            let direction = baked.direction(offset);
            assert!(direction.abs_diff_eq(expected, 1e-3), "{direction}");
        }
    }

    #[test]
    fn closest_point() {
        let baked = straight_line().bake(DEFAULT_BAKE_INTERVAL);
        for (to, y) in [
            (vec2(0.0, 0.0), 0.0),
            (vec2(0.0, 25.0), 25.0),
            (vec2(50.0, 25.0), 25.0),
            (vec2(0.0, 50.0), 50.0),
            (vec2(50.0, 50.0), 50.0),
            (vec2(0.0, 100.0), 50.0),
        ] {
            assert_eq!(baked.closest(to), (y, vec2(0.0, y)));
        }
    }

    /// Godot divides by zero here and answers NaN.
    #[test]
    fn repeated_points_do_not_break_sampling() {
        let (a, b) = (Vec2::ZERO, vec2(0.0, 50.0));
        let baked = polyline(&[a, a, b, b]).bake(DEFAULT_BAKE_INTERVAL);
        assert_eq!(baked.closest(vec2(9.0, 25.0)), (25.0, vec2(0.0, 25.0)));
        assert_eq!(baked.sample(0.0), a);
        assert_eq!(baked.sample(50.0), b);
        assert_eq!(baked.direction(25.0), Vec2::Y);
    }

    /// Regression test for Godot issue #88923.
    #[test]
    fn linear_curve_with_crossed_controls() {
        let baked = curve(&[
            (Vec2::ZERO, vec2(-2.0, 0.0), vec2(1.0, 0.0)),
            (vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(2.0, 0.0)),
        ])
        .bake(0.5);
        assert!(baked.points().len() >= 3);
        let offset = baked.closest(vec2(0.5, 0.0)).0;
        assert!(baked.sample(offset).abs_diff_eq(vec2(0.5, 0.0), 1e-5));
        assert!(baked.direction(offset).abs_diff_eq(Vec2::X, 1e-5));
    }

    #[test]
    fn tessellation() {
        let mut curve = sample_curve();
        let default_size = curve.tessellate(5, 4.0).len();
        assert!(curve.tessellate(6, 4.0).len() > default_size);
        assert!(curve.tessellate(4, 4.0).len() < default_size);
        assert!(curve.tessellate(5, 5.0).len() < default_size);
        assert!(curve.tessellate(5, 3.0).len() > default_size);

        // A straight segment only adds its last point.
        curve.points.push(Point {
            position: vec2(0.0, 100.0),
            ..Default::default()
        });
        let points = curve.tessellate(5, 4.0);
        assert_eq!(points.len(), default_size + 1);
        assert_eq!(
            points[default_size - 1..],
            [vec2(0.0, 50.0), vec2(0.0, 100.0)]
        );
    }

    /// Unlike `tessellate`, straight segments are divided too.
    #[test]
    fn even_length_tessellation() {
        let mut curve = sample_curve();
        let default_size = curve.tessellate_even_length(5, 20.0).len();
        curve.points.push(Point {
            position: vec2(0.0, 150.0),
            ..Default::default()
        });
        assert!(curve.tessellate_even_length(5, 20.0).len() > default_size + 5);
    }
}

// The first test is ported from tests/core/input/test_input_event.cpp. Godot has none for
// `get_axis` and `get_vector`: the rest come from their documented behaviour.
mod axis {
    use super::*;
    use glam::{vec2, Vec2};
    use motor_core::algo::axis::*;

    fn action(raw: f32) -> Action {
        Action { raw, deadzone: 0.5 }
    }

    /// The vector of a stick at (x, y), each action with a deadzone of 0.5.
    fn stick(x: f32, y: f32, deadzone: Option<f32>) -> Vec2 {
        get_vector(action(-x), action(x), action(-y), action(y), deadzone)
    }

    #[test]
    fn strength_grows_linearly_from_the_deadzone() {
        check!(action(0.0).strength(), 0.0);
        check!(action(0.8).strength(), 0.6);
    }

    #[test]
    fn strength_at_the_limits() {
        for (raw, deadzone, expected) in [
            (0.49, 0.5, 0.0),
            (0.5, 0.5, 0.0),
            (1.0, 0.5, 1.0),
            (1.2, 0.5, 1.0),
            (-0.8, 0.5, 0.0),
            (-0.8, 0.0, 0.0),
            (0.3, 0.0, 0.3),
            // A deadzone of 1 only leaves full travel.
            (0.99, 1.0, 0.0),
            (1.0, 1.0, 1.0),
        ] {
            check!(Action { raw, deadzone }.strength(), expected);
        }
    }

    #[test]
    fn axis_is_positive_minus_negative() {
        check!(get_axis(action(0.0), action(1.0)), 1.0);
        check!(get_axis(action(1.0), action(0.0)), -1.0);
        check!(get_axis(action(1.0), action(1.0)), 0.0);
        check!(get_axis(action(-0.8), action(0.8)), 0.6);
    }

    #[test]
    fn vector_has_a_circular_deadzone() {
        assert_eq!(stick(0.0, 0.0, Some(0.0)), Vec2::ZERO);
        assert_eq!(stick(0.3, -0.4, None), Vec2::ZERO);
        // Neither axis passes 0.5 alone, but the stick is 0.6 away from the centre.
        let v = stick(0.36, -0.48, None);
        assert!(v.abs_diff_eq(vec2(0.6, -0.8) * 0.2, 1e-6), "{v}");
    }

    #[test]
    fn vector_is_at_most_one_long() {
        let v = stick(1.0, 1.0, None);
        assert!(v.abs_diff_eq(Vec2::ONE.normalize(), 1e-6), "{v}");
        assert_eq!(stick(-1.0, 0.0, None), Vec2::NEG_X);
    }

    #[test]
    fn vector_deadzone_is_the_average_unless_given() {
        let with = |deadzone| Action { raw: 0.0, deadzone };
        let right = Action {
            raw: 0.6,
            deadzone: 0.8,
        };
        let vector = |deadzone| get_vector(with(0.0), right, with(0.2), with(0.6), deadzone);
        check!(vector(None).x, 1.0 / 3.0);
        check!(vector(Some(0.2)).x, 0.5);
        assert_eq!(vector(Some(0.6)), Vec2::ZERO);
    }
}

/// Godot: tests/scene/test_control.cpp (anchoring, minimum size, grow direction). The presets have
/// no Godot tests: they follow `set_anchors_preset`, `set_offsets_preset` and
/// `set_grow_direction_preset`.
mod anchors {
    use super::approx;
    use glam::{vec2, Vec2};
    use motor_core::algo::anchors::{Layout, Preset};

    const PARENT: Vec2 = Vec2::splat(2.0);

    #[track_caller]
    fn check_rect(layout: Layout, parent: Vec2, pos: Vec2, size: Vec2) {
        let (p, s) = layout.rect(parent);
        assert!(
            approx(p.x, pos.x) && approx(p.y, pos.y) && approx(s.x, size.x) && approx(s.y, size.y),
            "got {p} {s}, expected {pos} {size}"
        );
    }

    #[test]
    fn anchoring_without_offsets() {
        let mut child = Layout {
            anchor_max: vec2(0.75, 0.1),
            ..Layout::default()
        };
        check_rect(child, PARENT, Vec2::ZERO, vec2(1.5, 0.2));
        child.anchor_min = vec2(0.5, 0.01);
        check_rect(child, PARENT, vec2(1.0, 0.02), vec2(0.5, 0.18));
    }

    #[test]
    fn anchoring_with_offsets() {
        let mut child = Layout {
            offset_max: vec2(0.33, 0.2),
            ..Layout::default()
        };
        check_rect(child, PARENT, Vec2::ZERO, vec2(0.33, 0.2));
        child.offset_min = vec2(0.1, 0.05);
        check_rect(child, PARENT, vec2(0.1, 0.05), vec2(0.23, 0.15));
        child.anchor_max = vec2(0.5, 0.3);
        child.anchor_min = vec2(0.2, 0.1);
        check_rect(child, PARENT, vec2(0.5, 0.25), vec2(0.83, 0.55));
        child.offset_max = vec2(-0.1, -0.01);
        child.offset_min = vec2(-0.33, -0.16);
        check_rect(child, PARENT, vec2(0.07, 0.04), vec2(0.83, 0.55));
    }

    #[test]
    fn anchoring_is_preserved_when_the_parent_changes_size() {
        let child = Layout {
            offset_min: vec2(0.05, 0.1),
            offset_max: vec2(-0.05, 0.1),
            anchor_min: vec2(0.2, 0.55),
            anchor_max: vec2(0.3, 0.85),
            ..Layout::default()
        };
        check_rect(child, PARENT, vec2(0.45, 1.2), vec2(0.1, 0.6));
        check_rect(child, vec2(4.0, 1.0), vec2(0.85, 0.65), vec2(0.3, 0.3));
    }

    #[test]
    fn minimum_size_applies_to_each_axis() {
        for (size, expected) in [
            (vec2(0.0, 0.0), vec2(4.0, 2.0)),
            (vec2(5.0, 4.0), vec2(5.0, 4.0)),
            (vec2(1.0, 1.0), vec2(4.0, 2.0)),
            (vec2(3.0, 3.0), vec2(4.0, 3.0)),
            (vec2(10.0, 0.1), vec2(10.0, 2.0)),
        ] {
            let layout = Layout {
                offset_max: size,
                min_size: vec2(4.0, 2.0),
                ..Layout::default()
            };
            check_rect(layout, PARENT, Vec2::ZERO, expected);
        }
    }

    #[test]
    fn grow_direction() {
        for (grow, min_size, pos) in [
            (vec2(1.0, 0.0), vec2(2.0, 2.0), vec2(-1.0, 0.0)),
            (vec2(0.0, 1.0), vec2(4.0, 3.0), vec2(0.0, -2.0)),
            (vec2(0.0, 0.0), vec2(5.0, 3.0), vec2(0.0, 0.0)),
            (vec2(0.5, 0.0), vec2(2.0, 4.0), vec2(-0.5, 0.0)),
            (vec2(0.0, 0.5), vec2(6.0, 3.0), vec2(0.0, -1.0)),
        ] {
            let layout = Layout {
                offset_max: Vec2::ONE,
                grow,
                min_size,
                ..Layout::default()
            };
            check_rect(layout, PARENT, pos, min_size);
        }
    }

    /// A 20×10 box with margin 5 in a 100×60 parent; then the same one forced to be 200×100.
    #[test]
    fn presets_place_and_grow() {
        use Preset::*;
        for (preset, pos, size, grown) in [
            (TopLeft, (5., 5.), (20., 10.), (5., 5.)),
            (TopRight, (75., 5.), (20., 10.), (-105., 5.)),
            (BottomLeft, (5., 45.), (20., 10.), (5., -45.)),
            (BottomRight, (75., 45.), (20., 10.), (-105., -45.)),
            (CenterLeft, (5., 25.), (20., 10.), (5., -20.)),
            (CenterTop, (40., 5.), (20., 10.), (-50., 5.)),
            (CenterRight, (75., 25.), (20., 10.), (-105., -20.)),
            (CenterBottom, (40., 45.), (20., 10.), (-50., -45.)),
            (Center, (40., 25.), (20., 10.), (-50., -20.)),
            (LeftWide, (5., 5.), (20., 50.), (5., -20.)),
            (TopWide, (5., 5.), (90., 10.), (-50., 5.)),
            (RightWide, (75., 5.), (20., 50.), (-105., -20.)),
            (BottomWide, (5., 45.), (90., 10.), (-50., -45.)),
            (VCenterWide, (40., 5.), (20., 50.), (-50., -20.)),
            (HCenterWide, (5., 25.), (90., 10.), (-50., -20.)),
            (FullRect, (5., 5.), (90., 50.), (-50., -20.)),
        ] {
            let parent = vec2(100.0, 60.0);
            let mut layout = Layout::preset(preset, vec2(20.0, 10.0), 5.0);
            check_rect(layout, parent, pos.into(), size.into());
            layout.min_size = vec2(200.0, 100.0);
            check_rect(layout, parent, grown.into(), layout.min_size);
        }
    }
}
