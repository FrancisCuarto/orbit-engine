use glam::{Vec2, Vec3};
use motor_core::project::{simulate_game, MemSource};
use motor_core::{
    active_cam, apply_patch, cam_back, format_cam, inspect_world_summary, parse_dsl, serialize_dsl,
    serialize_dsl_filtered, simulate_with_inputs, step, Cam, CamAim, CamFollow, CamLook,
    InputScript, SimEvent,
};

#[test]
fn cam_lines_roundtrip() {
    let d3 = "\
scene s mode=3d bg=#121218
var n=0
input dash=Shift
cam a follow=h
cam b follow=h dist=9 height=1.5 yaw=90 pitch=-25 smooth=0 fov=60
cam c at(10,6,-4) look=h
cam d at(0,5,9) look(0,1,0) fov=30
def cosa @box(1,1,1)
e h @box(1,1,1) at(0,0,0)";

    let world = parse_dsl(d3).unwrap();
    let out = serialize_dsl(&world);
    assert_eq!(out, d3);
    assert_eq!(parse_dsl(&out).unwrap(), world);

    // Filtered views omit cameras, just like `var` and `input`.
    let filtered = serialize_dsl_filtered(&world, Some("h"));
    assert!(!filtered.contains("\ncam "), "{filtered}");

    // Canonical placement: `cam` between `input` and `def`, regardless of source order.
    let shuffled = "\
scene s mode=3d bg=#121218
def cosa @box(1,1,1)
e h @box(1,1,1) at(0,0,0)
cam a dist=8 pitch=-20 follow=h
input dash=Shift";
    let w_shuffled = parse_dsl(shuffled).unwrap();
    assert_eq!(
        serialize_dsl(&w_shuffled),
        "\
scene s mode=3d bg=#121218
input dash=Shift
cam a follow=h
def cosa @box(1,1,1)
e h @box(1,1,1) at(0,0,0)"
    );

    // 2D cameras.
    let d2 = "\
scene s mode=2d bg=#121218
cam a follow=h bounds(-20,-5..40,15) deadzone(2,1) zoom=2
cam b at(3,4) zoom=0.5
e h @rect(1,1) at(0,0)";
    let w2 = parse_dsl(d2).unwrap();
    let out2 = serialize_dsl(&w2);
    assert_eq!(out2, d2);
    assert_eq!(parse_dsl(&out2).unwrap(), w2);

    // Camera names are separate from entity ids.
    let same_id =
        "scene s mode=3d bg=#121218\ncam faro at(10,6,-4) look=faro\ne faro @box(1,1,1) at(0,0,0)";
    assert_eq!(serialize_dsl(&parse_dsl(same_id).unwrap()), same_id);

    // Constructors and defaults.
    let cf = CamFollow::new("h");
    assert_eq!(cf.dist, 8.0);
    assert_eq!(cf.height, 1.0);
    assert_eq!(cf.yaw, 0);
    assert_eq!(cf.pitch, -20);
    assert_eq!(cf.smooth, 0.15);
    assert_eq!(cf.bounds, None);
    assert_eq!(cf.deadzone, Vec2::ZERO);

    let follow_cam = Cam::follow("a", "h");
    assert_eq!(follow_cam.fov, 45.0);
    assert_eq!(follow_cam.zoom, 1.0);
    assert_eq!(format_cam(&follow_cam), "cam a follow=h");

    let fixed_cam = Cam::fixed("b", Vec3::new(3.0, 4.0, 0.0), CamLook::Point(Vec3::ZERO));
    assert_eq!(fixed_cam.fov, 45.0);
    assert_eq!(fixed_cam.zoom, 1.0);
    assert_eq!(format_cam(&fixed_cam), "cam b at(3,4)");
    assert!(matches!(fixed_cam.aim, CamAim::Fixed { .. }));
}

#[test]
fn cam_errors_name_the_line() {
    for bad in [
        "cam",
        "cam a",
        "cam a follow=h at(1,2,3)",
        "cam a at(1,2,3) dist=4",
        "cam a follow=h look=h",
        "cam a follow=h pitch=-90",
        "cam a follow=h yaw=1.5",
        "cam a follow=h bounds(5,0..1,9)",
        "cam a follow=h foo=1",
        "cam a none",
    ] {
        let src = format!("scene s mode=3d\n{bad}\ne h @box(1,1,1) at(0,0,0)");
        let err = parse_dsl(&src).unwrap_err().to_string();
        assert!(err.contains("line 2"), "input '{bad}' gave: {err}");
    }

    // Duplicate camera id on line 2.
    let dup = "cam a follow=h\ncam a follow=h\ne h @box(1,1,1) at(0,0,0)";
    let err = parse_dsl(dup).unwrap_err().to_string();
    assert!(err.contains("line 2"), "{err}");
    assert!(err.contains("declared twice"), "{err}");

    // Additional range/combination checks.
    for bad in [
        "cam a follow=h dist=0.4",
        "cam a follow=h dist=501",
        "cam a follow=h height=-101",
        "cam a follow=h height=101",
        "cam a follow=h yaw=361",
        "cam a follow=h pitch=90",
        "cam a follow=h smooth=-0.1",
        "cam a follow=h smooth=11",
        "cam a follow=h bounds(1,0..1,9)",
        "cam a follow=h bounds(0,0..0.00001,9)",
        "cam a follow=h deadzone(-1,0)",
        "cam a follow=h fov=9",
        "cam a follow=h fov=121",
        "cam a follow=h zoom=0.04",
        "cam a follow=h zoom=101",
        "cam a at(1,2,3) smooth=0",
        "cam +bad follow=h",
    ] {
        let src = format!("scene s mode=3d\n{bad}\ne h @box(1,1,1) at(0,0,0)");
        let err = parse_dsl(&src).unwrap_err().to_string();
        assert!(err.contains("line 2"), "input '{bad}' gave: {err}");
    }
}

#[test]
fn cam_references_are_checked() {
    let err = parse_dsl("scene s mode=3d\ncam a follow=nadie")
        .unwrap_err()
        .to_string();
    assert_eq!(err, "cam 'a': entity 'nadie' does not exist");

    let err = parse_dsl("scene s mode=3d\ncam a at(1,2,3) look=nadie")
        .unwrap_err()
        .to_string();
    assert_eq!(err, "cam 'a': entity 'nadie' does not exist");

    let err = parse_dsl("scene s mode=2d\ncam a follow=h dist=9\ne h @rect(1,1) at(0,0)")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("dist is for 3d scenes, use zoom in 2d"),
        "{err}"
    );

    let err = parse_dsl("scene s mode=3d\ncam a follow=h zoom=2\ne h @box(1,1,1) at(0,0,0)")
        .unwrap_err()
        .to_string();
    assert!(err.contains("zoom is for 2d scenes"), "{err}");

    let err = parse_dsl("scene s mode=3d\ncam a at(0,0,0)")
        .unwrap_err()
        .to_string();
    assert!(err.contains("the same point"), "{err}");

    // So close that the file would write the same point.
    assert!(parse_dsl("scene s mode=3d\ncam a at(0,0,0.00001)").is_err());

    // In 2D, `at(0,0)` is valid because `look` is not used.
    assert!(parse_dsl("scene s mode=2d\ncam a at(0,0)").is_ok());

    // Other mode mismatches are rejected too.
    for bad_2d in [
        "cam a follow=h yaw=90",
        "cam a follow=h pitch=-10",
        "cam a follow=h fov=60",
        "cam a at(1,2) look=h",
        "cam a at(1,2) look(1,2,3)",
    ] {
        let src = format!("scene s mode=2d\n{bad_2d}\ne h @rect(1,1) at(0,0)");
        assert!(parse_dsl(&src).is_err(), "{bad_2d} should fail in 2D");
    }
    for bad_3d in [
        "cam a follow=h bounds(0,0..10,10)",
        "cam a follow=h deadzone(1,1)",
    ] {
        let src = format!("scene s mode=3d\n{bad_3d}\ne h @box(1,1,1) at(0,0,0)");
        assert!(parse_dsl(&src).is_err(), "{bad_3d} should fail in 3D");
    }
}

#[test]
fn cam_patches() {
    let mut world = parse_dsl("scene s mode=3d bg=#121218").unwrap();
    // Camera declared before the entity in the same patch.
    let res = apply_patch(&mut world, "cam a follow=h\ne h @box(1,1,1) at(0,0,0)").unwrap();
    assert_eq!(res, "ok: +1 cams:1");
    assert_eq!(world.cams.len(), 1);

    // Replacing `a` keeps its slot between two cameras.
    let mut w = parse_dsl(
        "scene s mode=3d bg=#121218\ncam x at(1,2,3) look=h\ncam a follow=h\ncam y at(4,5,6) look=h\ne h @box(1,1,1) at(0,0,0)",
    )
    .unwrap();
    let res = apply_patch(&mut w, "cam a follow=h dist=12").unwrap();
    assert_eq!(res, "ok: cams:1");
    let ids: Vec<&str> = w.cams.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["x", "a", "y"]);
    assert!(serialize_dsl(&w).contains("cam a follow=h dist=12"));

    // Removing an existing camera works.
    apply_patch(&mut w, "cam a none").unwrap();
    let ids: Vec<&str> = w.cams.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["x", "y"]);

    // Removing a missing camera fails and leaves world untouched.
    let before = w.clone();
    assert!(apply_patch(&mut w, "cam zz none").is_err());
    assert_eq!(w, before);

    // Deleting an entity followed or looked at by a camera fails and leaves world untouched.
    let before = world.clone();
    let err = apply_patch(&mut world, "d h").unwrap_err().to_string();
    assert!(err.contains("entity 'h' does not exist"), "{err}");
    assert_eq!(world, before);

    let before = w.clone();
    assert!(apply_patch(&mut w, "d h").is_err());
    assert_eq!(w, before);

    // Error messages listing commands include `cam`.
    let kw_err = parse_dsl("scene s\nbogus x").unwrap_err().to_string();
    assert!(kw_err.contains("'cam'"), "{kw_err}");
    let cmd_err = apply_patch(&mut w, "bogus x").unwrap_err().to_string();
    assert!(cmd_err.contains("cam"), "{cmd_err}");
}

#[test]
fn summary_lists_cameras() {
    let plain = parse_dsl("scene s mode=3d\ne h @box(1,1,1) at(0,0,0)").unwrap();
    let plain_summary = inspect_world_summary(&plain);
    assert!(!plain_summary.contains("cams:"), "{plain_summary}");

    let mut w = parse_dsl(
        "scene s mode=3d\ncam a follow=h\ncam b at(5,5,5) look=h\ne h @box(1,1,1) at(0,0,0)",
    )
    .unwrap();
    let summary = inspect_world_summary(&w);
    assert!(summary.contains(" cams:a*,b"), "{summary}");

    w.logic.camera = Some("b".to_string());
    let summary_b = inspect_world_summary(&w);
    assert!(summary_b.contains(" cams:a,b*"), "{summary_b}");
}

#[test]
fn active_cam_defaults_to_first() {
    let empty = parse_dsl("scene s mode=3d").unwrap();
    assert_eq!(active_cam(&empty), None);

    let mut w = parse_dsl(
        "scene s mode=3d\ncam a follow=h\ncam b at(5,5,5) look=h\ne h @box(1,1,1) at(0,0,0)",
    )
    .unwrap();
    assert_eq!(active_cam(&w).map(|c| c.id.as_str()), Some("a"));

    w.logic.camera = Some("b".to_string());
    assert_eq!(active_cam(&w).map(|c| c.id.as_str()), Some("b"));

    w.logic.camera = Some("nadie".to_string());
    assert_eq!(active_cam(&w).map(|c| c.id.as_str()), Some("a"));
}

#[test]
fn camera_actions_roundtrip() {
    let src = "\
scene s mode=3d bg=#121218
cam a follow=h
cam b at(5,5,5) look=h
e h @box(1,1,1) at(0,0,0)
on start -> camera(b 2), shake(0.3)
on goal -> camera(b)";

    let world = parse_dsl(src).unwrap();
    let out = serialize_dsl(&world);
    assert_eq!(out, src);
    assert_eq!(parse_dsl(&out).unwrap(), world);

    for bad in [
        "on start -> camera()",
        "on start -> camera(b 0)",
        "on start -> camera(b x)",
        "on start -> shake(0)",
        "on start -> shake()",
    ] {
        let dsl = format!(
            "scene s mode=3d\ncam a follow=h\ncam b at(5,5,5) look=h\ne h @box(1,1,1) at(0,0,0)\n{bad}"
        );
        assert!(parse_dsl(&dsl).is_err(), "{bad} should fail");
    }

    let missing = parse_dsl(
        "scene s mode=3d\ncam a follow=h\ne h @box(1,1,1) at(0,0,0)\non start -> camera(zz)",
    )
    .unwrap_err()
    .to_string();
    assert!(missing.contains("camera 'zz' does not exist"), "{missing}");
}

#[test]
fn camera_action_switches_and_emits() {
    let mut w = parse_dsl(
        "scene s mode=3d\n\
         cam a follow=h\n\
         cam b at(5,5,5) look=h\n\
         e h @box(1,1,1) at(0,0,0)\n\
         on start -> camera(b 2), shake(0.3)\n\
         on every(0.1) -> camera(b)",
    )
    .unwrap();

    step(&mut w, 1.0 / 60.0);
    assert_eq!(active_cam(&w).map(|c| c.id.as_str()), Some("b"));
    assert_eq!(w.logic.camera.as_deref(), Some("b"));
    assert!(
        w.events.contains(&SimEvent::CameraChanged {
            camera: "b".to_string(),
            seconds: 2.0,
        }),
        "{:?}",
        w.events
    );
    assert!(
        w.events.contains(&SimEvent::Shake { seconds: 0.3 }),
        "{:?}",
        w.events
    );

    // Repeating camera(b) when `b` is already active emits nothing.
    for _ in 0..10 {
        step(&mut w, 1.0 / 60.0);
        assert!(
            !w.events
                .iter()
                .any(|e| matches!(e, SimEvent::CameraChanged { .. })),
            "unexpected camera event: {:?}",
            w.events
        );
    }

    // `camera(b), camera(a 1)` in one tick ends on `a` with `logic.camera == None`.
    let mut w2 = parse_dsl(
        "scene s mode=3d\n\
         cam a follow=h\n\
         cam b at(5,5,5) look=h\n\
         e h @box(1,1,1) at(0,0,0)\n\
         on start -> camera(b), camera(a 1)",
    )
    .unwrap();
    step(&mut w2, 1.0 / 60.0);
    assert_eq!(active_cam(&w2).map(|c| c.id.as_str()), Some("a"));
    assert_eq!(w2.logic.camera, None);
    assert!(w2.events.contains(&SimEvent::CameraChanged {
        camera: "a".to_string(),
        seconds: 1.0,
    }));
}

#[test]
fn removing_a_used_camera_fails() {
    let mut w = parse_dsl(
        "scene s mode=3d\n\
         cam a follow=h\n\
         cam b at(5,5,5) look=h\n\
         e h @box(1,1,1) at(0,0,0)\n\
         on start -> camera(b)",
    )
    .unwrap();
    let before = w.clone();
    let err = apply_patch(&mut w, "cam b none").unwrap_err().to_string();
    assert!(err.contains("camera 'b' does not exist"), "{err}");
    assert_eq!(w, before);
}

#[test]
fn goto_starts_with_the_first_camera() {
    let src = MemSource {
        scenes: vec![
            (
                "s1".into(),
                "scene s1 mode=3d\n\
                 cam a follow=h\n\
                 cam b at(5,5,5) look=h\n\
                 e h @box(1,1,1) at(0,0,0)\n\
                 on start -> camera(b)\n\
                 on timer(0.1) -> goto(s2)"
                    .into(),
            ),
            (
                "s2".into(),
                "scene s2 mode=3d\n\
                 cam x follow=h\n\
                 cam y at(5,5,5) look=h\n\
                 e h @box(1,1,1) at(0,0,0)"
                    .into(),
            ),
        ],
        keep: vec![],
        autosave: false,
    };

    let mut w = parse_dsl(&src.scenes[0].1).unwrap();
    let empty = InputScript::default();
    simulate_game(&mut w, 1, 1.0 / 60.0, &empty, &src);
    assert_eq!(w.logic.camera.as_deref(), Some("b"));

    simulate_game(&mut w, 15, 1.0 / 60.0, &empty, &src);
    assert_eq!(w.config.name, "s2");
    assert_eq!(w.logic.camera, None);
    assert_eq!(active_cam(&w).map(|c| c.id.as_str()), Some("x"));
}

#[test]
fn camera_runs_are_deterministic() {
    let dsl = "\
scene s mode=3d
cam a follow=h
cam b at(5,5,5) look=h
e floor @box(20,1,20) at(0,-0.5,0) +static +col
e h @box(1,1,1) at(0,1,0) +dyn +col +ctrl_basic
on start -> camera(b 2), shake(0.3)
on timer(1) -> camera(a 0.5)
on timer(2) -> camera(b), shake(0.5)";

    let script = InputScript::parse("0-150:right,40-50:jump,151-299:left").unwrap();
    let mut w1 = parse_dsl(dsl).unwrap();
    let mut w2 = parse_dsl(dsl).unwrap();
    let e1 = simulate_with_inputs(&mut w1, 300, 1.0 / 60.0, &script);
    let e2 = simulate_with_inputs(&mut w2, 300, 1.0 / 60.0, &script);
    assert_eq!(w1, w2);
    assert_eq!(e1, e2);
}

#[test]
fn orbit_roundtrip() {
    let text =
        "scene s mode=3d bg=#121218\ncam a follow=h dist=9 fov=60 orbit\ne h @box(1,1,1) at(0,0,0)";
    let world = parse_dsl(text).unwrap();
    assert_eq!(serialize_dsl(&world), text);
    let bad = |mode: &str, cam: &str| {
        parse_dsl(&format!(
            "scene s mode={mode}\ncam a {cam}\ne h @box(1,1,1) at(0,0,0)"
        ))
        .unwrap_err()
        .to_string()
    };
    let e = bad("3d", "at(1,2,3) orbit");
    assert!(e.contains("'orbit' is only for 'follow' cameras"), "{e}");
    let e = bad("2d", "follow=h orbit");
    assert!(e.contains("orbit is for 3d scenes"), "{e}");
}

#[test]
fn movement_follows_camera_and_orbit_look() {
    let run = |cam_line: &str, inputs: &str| -> Vec3 {
        let mut w = parse_dsl(&format!(
            "scene s mode=3d\n{cam_line}\ne h @box(1,1,1) at(0,0,0) +ctrl_basic"
        ))
        .unwrap();
        let script = InputScript::parse(inputs).unwrap();
        simulate_with_inputs(&mut w, 60, 1.0 / 60.0, &script);
        w.get_entity("h").unwrap().transform.pos
    };

    // yaw=0: fwd goes -Z, x == 0 exact.
    let p0 = run("cam a follow=h yaw=0", "0-59:fwd");
    assert_eq!(p0.x, 0.0);
    assert!((p0.z - (-5.0)).abs() < 1e-3, "{p0:?}");

    // yaw=90: fwd goes -X, z == 0 exact; right goes -Z.
    let p90 = run("cam a follow=h yaw=90", "0-59:fwd");
    assert!((p90.x - (-5.0)).abs() < 1e-3, "{p90:?}");
    assert_eq!(p90.z, 0.0);

    let r90 = run("cam a follow=h yaw=90", "0-59:right");
    assert_eq!(r90.x, 0.0);
    assert!((r90.z - (-5.0)).abs() < 1e-3, "{r90:?}");

    // Fixed camera at (10,6,0) looking at origin: fwd goes -X.
    let pf = run("cam a at(10,6,0) look(0,0,0)", "0-59:fwd");
    assert!((pf.x - (-5.0)).abs() < 1e-3, "{pf:?}");
    assert!(pf.z.abs() < 1e-3, "{pf:?}");

    // Vertical fixed camera uses world axes (-Z).
    let pv = run("cam a at(0,10,0) look(0,0,0)", "0-59:fwd");
    assert_eq!(pv.x, 0.0);
    assert!((pv.z - (-5.0)).abs() < 1e-3, "{pv:?}");

    // Follow camera with pitch=-89 still uses yaw=90 (-X).
    let pp = run("cam a follow=h yaw=90 pitch=-89", "0-59:fwd");
    assert!((pp.x - (-5.0)).abs() < 1e-3, "{pp:?}");

    // look(90) turns only `orbit` cameras.
    let po = run("cam a follow=h orbit", "0-59:fwd+look(90)");
    assert!((po.x - (-5.0)).abs() < 1e-3, "{po:?}");
    let pno = run("cam a follow=h", "0-59:fwd+look(90)");
    assert_eq!(pno.x, 0.0);
    assert!((pno.z - (-5.0)).abs() < 1e-3, "{pno:?}");

    // Normalization and preservation across overlapping segments.
    let s = InputScript::parse("0-200:fwd+look(450),100:jump").unwrap();
    assert_eq!(s.at(100).look, 90);
    let s2 = InputScript::parse("0-10:look(-90)").unwrap();
    assert_eq!(s2.at(5).look, 270);
    assert!(InputScript::parse("0-10:look(x)").is_err());
    assert!(InputScript::parse("0-10:look(1.5)").is_err());
}

#[test]
fn cam_back_is_exact_on_quarter_turns_and_deterministic() {
    for (yaw, want) in [
        (0, (0.0, 1.0)),
        (90, (1.0, 0.0)),
        (180, (0.0, -1.0)),
        (270, (-1.0, 0.0)),
        (-90, (-1.0, 0.0)),
        (360, (0.0, 1.0)),
    ] {
        let w = parse_dsl(&format!(
            "scene s mode=3d\ncam a follow=h yaw={yaw}\ne h @box(1,1,1) at(0,0,0)"
        ))
        .unwrap();
        let b = cam_back(&w).unwrap();
        assert_eq!((b.x, b.y), want, "yaw={yaw}");
    }

    // Determinism across two runs with non-cardinal yaw + camera switch + look.
    let dsl = "scene s mode=3d\ncam a follow=h yaw=37 orbit\ncam b at(5,5,5) look=h\n\
               e h @box(1,1,1) at(0,0,0) +ctrl_basic\non timer(1) -> camera(b 1)";
    let script = InputScript::parse("0-120:fwd+right+look(19)").unwrap();
    let mut w1 = parse_dsl(dsl).unwrap();
    let mut w2 = parse_dsl(dsl).unwrap();
    simulate_with_inputs(&mut w1, 300, 1.0 / 60.0, &script);
    simulate_with_inputs(&mut w2, 300, 1.0 / 60.0, &script);
    assert_eq!(w1, w2);
}

#[test]
fn controls_survive_a_lost_target() {
    let mut w = parse_dsl(
        "scene s mode=3d\ncam a follow=guia yaw=90\n\
         e guia @box(1,1,1) at(0,0,0)\ne h @box(1,1,1) at(0,0,0) +ctrl_basic\n\
         on start -> destroy(guia)",
    )
    .unwrap();
    let script = InputScript::parse("0-59:fwd").unwrap();
    simulate_with_inputs(&mut w, 60, 1.0 / 60.0, &script);
    let p = w.get_entity("h").unwrap().transform.pos;
    assert!((p.x - (-5.0)).abs() < 1e-3, "{p:?}");
}

#[test]
fn no_camera_or_a_lost_view_uses_world_axes() {
    let run = |scene: &str| {
        let mut w = parse_dsl(scene).unwrap();
        let script = InputScript::parse("0-59:fwd+right").unwrap();
        simulate_with_inputs(&mut w, 60, 1.0 / 60.0, &script);
        w.get_entity("h").unwrap().transform.pos
    };
    let h = "e h @box(1,1,1) at(0,0,0) +ctrl_basic";
    let plain = run(&format!("scene s mode=3d\n{h}"));
    // A camera that looks at an entity in its same place, and one whose entity is gone.
    let reached =
        format!("scene s mode=3d\ncam a at(5,0,0) look=g\n{h}\ne g @box(1,1,1) at(5,0,0)");
    assert_eq!(run(&reached), plain);
    let lost = format!(
        "scene s mode=3d\ncam a at(5,0,0) look=g\n{h}\ne g @box(1,1,1) at(0,0,0)\non start -> destroy(g)"
    );
    // The first tick still sees it.
    assert!(run(&lost).distance(plain) < 0.2);
    let d2 = run("scene s mode=2d\ncam a follow=h\ne h @rect(1,1) at(0,0) +ctrl_basic");
    assert_eq!((d2.x, d2.z), (plain.x, 0.0));
}
