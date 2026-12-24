use motor_core::{
    fmt_exact, parse_dsl, read_save, save_scene_of, serialize_dsl, simulate_with_inputs,
    validate_slot, write_save, GameStatus, GotoRequest, InputScript, InputState, Restored, World,
    AUTOSAVE_SLOT, DEFAULT_SLOT, SAVE_VERSION,
};

const DT: f32 = 1.0 / 60.0;

fn game_state(w: &World) -> World {
    let mut c = w.clone();
    c.events.clear();
    c.input = InputState::default();
    c.logic.goto = None;
    c.logic.save = None;
    c.logic.load = None;
    c
}

#[test]
fn slot_names() {
    assert_eq!(SAVE_VERSION, 1);
    assert_eq!(DEFAULT_SLOT, "1");
    assert_eq!(AUTOSAVE_SLOT, "auto");

    for ok in ["1", "auto", "nivel-2_b"] {
        assert_eq!(validate_slot(ok).as_deref(), Ok(ok), "slot '{ok}'");
    }
    let too_long = "a".repeat(33);
    for bad in ["", "../x", "a b", "a/b", "a\\b", too_long.as_str()] {
        assert!(validate_slot(bad).is_err(), "slot '{bad}' should fail");
    }
    let max_ok = "a".repeat(32);
    assert_eq!(validate_slot(&max_ok), Ok(max_ok));
}

#[test]
fn save_restores_exact_world() {
    let scene = "\
scene nivel1 mode=2d
var monedas=0
def heroe @rect(1,1) +ctrl_basic +dyn +col +hp(3)
def moneda @circle(0.3) col(#ffd166)
e suelo @rect(40,1) at(0,0) +static +col
e heroe :heroe at(0,1)
e plat1 @rect(3,0.5) at(3,3) +col +patrol(3,3,0..7,3,0 v=2)
e puerta @rect(1,2) at(7,1.5) +col
e pinchos @rect(1,1) at(16.5,1) +hazard
e moneda_1 :moneda at(2,1)
e moneda_2 :moneda at(4,1)
e moneda_3 :moneda at(18,1)
on touch(:heroe :moneda) -> destroy(other), add(monedas 1)
on timer(1) -> spawn(:moneda at(6,2))
on start -> p(puerta -col)";

    let base = parse_dsl(scene).unwrap();
    let mut w = base.clone();
    w.logic.scene = Some("nivel1".to_string());

    // Hero picks up moneda_1 (x=2) and moneda_2 (x=4) before t=1s (tick 60), so timer(1)
    // reuses id moneda_1 at the end of entities (after moneda_3, requiring `order`), walks
    // through puerta, hits pinchos (+hazard) near tick 186 so invuln is still active at
    // tick 240, then turns left holding act.
    let script1 = InputScript::parse("0-199:right,200-239:left+act").unwrap();
    simulate_with_inputs(&mut w, 240, DT, &script1);

    let text = write_save(&w, &base).unwrap();
    assert!(text.contains("gone "), "{text}");
    assert!(text.contains("e puerta"), "{text}");
    assert!(text.contains("s heroe"), "{text}");
    assert!(text.contains("var monedas="), "{text}");
    assert!(text.contains("order "), "{text}");
    assert!(text.contains("inv="), "{text}");
    assert!(text.contains("pat="), "{text}");
    assert!(text.contains("held interact"), "{text}");

    let restored: Restored = read_save(&text, base.clone()).unwrap();
    assert_eq!(restored.skipped, 0);
    assert_eq!(game_state(&restored.world), game_state(&w));

    let script2 = InputScript::parse("0-150:right,20-30:jump,151-299:left").unwrap();
    let mut w_from_save = restored.world;
    simulate_with_inputs(&mut w, 300, DT, &script2);
    simulate_with_inputs(&mut w_from_save, 300, DT, &script2);
    assert_eq!(w, w_from_save);
}

#[test]
fn save_only_writes_differences() {
    let base = parse_dsl(
        "scene a mode=2d\nvar puntos=0\ne suelo @rect(10,1) at(0,0) +static +col\ne heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic +hp(3)\n",
    )
    .unwrap();
    let mut w = base.clone();
    w.logic.scene = Some("a".to_string());
    assert_eq!(write_save(&w, &base).unwrap(), "orbit-save 1\nscene a\n");
}

#[test]
fn save_needs_scene_name() {
    let base = parse_dsl("scene a mode=2d\n").unwrap();
    let err = write_save(&base, &base).unwrap_err();
    assert!(err.contains("save the scene first"), "{err}");
}

#[test]
fn broken_saves_fail_cleanly() {
    let base = parse_dsl("scene a mode=2d\ne heroe @rect(1,1) at(0,1)\n").unwrap();

    let err = read_save("", base.clone()).unwrap_err();
    assert!(err.contains("not an Orbit Engine saved game"), "{err}");

    let err = read_save("orbit-save 2\nscene a\n", base.clone()).unwrap_err();
    assert!(err.contains("newer version"), "{err}");

    let err = read_save("orbit-save 1\n", base.clone()).unwrap_err();
    assert!(err.contains("scene"), "{err}");

    let err = read_save("orbit-save 1\nscene a\nfoo bar\n", base.clone()).unwrap_err();
    assert!(err.contains("line 3"), "{err}");

    let err = read_save("orbit-save 1\nscene a\ns heroe pos(1,x,0)\n", base.clone()).unwrap_err();
    assert!(err.contains("line 3"), "{err}");
}

#[test]
fn missing_things_are_skipped() {
    let base = parse_dsl("scene a mode=2d\ne suelo @rect(10,1) at(0,0) +static +col\n").unwrap();
    let save = "orbit-save 1\nscene a\ngone moneda_2\nvar vidas=2\ns fantasma pos(1,1,0)\n";
    let r = read_save(save, base.clone()).unwrap();
    assert_eq!(r.skipped, 3);
    let mut expected = base;
    expected.logic.scene = Some("a".to_string());
    assert_eq!(r.world, expected);
}

#[test]
fn save_scene_of_reads_header() {
    assert_eq!(
        save_scene_of("orbit-save 1\nscene nivel2\ntick 4\n").as_deref(),
        Ok("nivel2")
    );
    assert!(save_scene_of("")
        .unwrap_err()
        .contains("not an Orbit Engine saved game"));
    assert!(save_scene_of("orbit-save 2\nscene a\n")
        .unwrap_err()
        .contains("newer version"));
    assert!(save_scene_of("orbit-save 1\n")
        .unwrap_err()
        .contains("scene"));
}

#[test]
fn save_covers_all_state_fields_and_ignores_transient_requests() {
    let scene = "\
scene extra mode=2d bg=#121218
var monedas=0
def moneda @circle(0.3) col(#ffd166)
e suelo @rect(20,1) at(0,0) +static +col
e heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic +hp(3)
on var(monedas>=2) -> win";
    let base = parse_dsl(scene).unwrap();
    let mut w = base.clone();
    w.logic.scene = Some("extra".to_string());
    w.tick = 42;
    w.status = GameStatus::Won;
    w.vars[0].value = 2.5;
    w.logic.carried.push(("llaves".to_string(), 3.0));
    w.logic.carried_hp = Some(2);
    w.logic.conds.push(("var(monedas>=2)".to_string(), true));
    w.logic.prev_held.insert("interact".to_string());
    w.logic.pending_dead.push("heroe".to_string());
    w.logic
        .touching
        .push(("heroe".to_string(), "suelo".to_string()));
    w.logic.goto = Some(GotoRequest {
        scene: "next".to_string(),
        at: None,
    });
    w.logic.save = Some("1".to_string());
    w.logic.load = Some("auto".to_string());
    // Spawn a brand-new entity id not in base.
    let mut spawned = w
        .element("moneda")
        .unwrap()
        .instantiate("moneda_1", glam::Vec3::new(3.1234567, 2.0, 0.0));
    spawned.spawn = glam::Vec3::new(3.0, 2.0, 0.0);
    w.entities.push(spawned);

    let text = write_save(&w, &base).unwrap();
    assert!(text.contains("status won"), "{text}");
    assert!(text.contains("carry llaves=3"), "{text}");
    assert!(text.contains("carry_hp 2"), "{text}");
    assert!(text.contains("e moneda_1 :moneda"), "{text}");
    assert!(
        text.contains(&format!("pos({},2,0)", fmt_exact(3.1234567))),
        "{text}"
    );
    assert!(text.contains("cond 1 var(monedas>=2)"), "{text}");
    assert!(text.contains("held interact"), "{text}");
    assert!(text.contains("pending heroe"), "{text}");
    assert!(!text.lines().any(|l| l.starts_with("goto")), "{text}");
    assert!(!text.lines().any(|l| l.starts_with("save")), "{text}");
    assert!(!text.lines().any(|l| l.starts_with("load")), "{text}");

    let r = read_save(&text, base.clone()).unwrap();
    assert_eq!(r.skipped, 0);
    assert_eq!(game_state(&r.world), game_state(&w));
    assert!(r.world.logic.goto.is_none());
    assert!(r.world.logic.save.is_none());
    assert!(r.world.logic.load.is_none());

    // Check skipping an `e` line whose element was removed from the scene.
    let stripped_base =
        parse_dsl("scene extra mode=2d\ne suelo @rect(20,1) at(0,0) +static +col\n").unwrap();
    let r2 = read_save(
        "orbit-save 1\nscene extra\ne moneda_1 :moneda at(3,2)\n",
        stripped_base,
    )
    .unwrap();
    assert_eq!(r2.skipped, 1);
    assert!(r2.world.get_entity("moneda_1").is_none());

    // DSL round-trip still holds.
    assert_eq!(parse_dsl(&serialize_dsl(&base)).unwrap(), base);
}

#[test]
fn fmt_exact_roundtrips_f32_bits() {
    for v in [
        0.0_f32,
        -0.0_f32,
        1.5,
        4.2500005,
        -0.16349998,
        1e-20,
        f32::MIN_POSITIVE,
        f32::MAX,
    ] {
        let s = fmt_exact(v);
        let parsed: f32 = s.parse().unwrap();
        assert_eq!(parsed.to_bits(), v.to_bits(), "v={v} s={s}");
    }
}

#[test]
fn comments_and_missing_components_and_more_errors() {
    let base = parse_dsl("scene a mode=2d\ne suelo @rect(10,1) at(0,0) +static +col\n").unwrap();

    // Comments and blank lines are allowed anywhere, including before header.
    let save =
        "\n# saved game\norbit-save 1\n# scene line\nscene a\n\ns suelo hp=1 inv=5 pat=0.5,back\n";
    assert_eq!(save_scene_of(save).as_deref(), Ok("a"));
    let r = read_save(save, base.clone()).unwrap();
    assert_eq!(r.skipped, 3);
    let mut expected = base.clone();
    expected.logic.scene = Some("a".to_string());
    assert_eq!(r.world, expected);

    // Syntax errors must still fail even when naming missing entities/vars/elements.
    for bad in [
        "orbit-save 1\nscene a\ns fantasma pos(1,bad,0)\n",
        "orbit-save 1\nscene a\nvar ghost=bad\n",
        "orbit-save 1\nscene a\ne x :ghost at(1,bad)\n",
        "orbit-save 1\nscene a\ncond 2 var(x>=1)\n",
        "orbit-save 1\nscene a\nheld 9nope\n",
        "orbit-save 1\nscene a\norder suelo suelo\n",
        "orbit-save 1\nscene a\nstatus paused\n",
        "orbit-save 1\nscene a\ntick -5\n",
        "orbit-save 1\nscene a\ns suelo ground=2\n",
        "orbit-save 1\nscene a\ns suelo face=up\n",
        "orbit-save 1\nscene a\ns suelo pat=0.5,sideways\n",
        "orbit-save 1\nscene a\ncam\n",
        "orbit-save 1\nscene a\ncam +bad\n",
    ] {
        let err = read_save(bad, base.clone()).unwrap_err();
        assert!(err.contains("line 3"), "input:\n{bad}\nerr: {err}");
    }
}

#[test]
fn held_actions_read_old_act_and_skip_unknown() {
    let base = parse_dsl("scene a mode=2d\ninput dash=Shift\n").unwrap();
    let r = read_save("orbit-save 1\nscene a\nheld act dash gone\n", base.clone()).unwrap();
    assert_eq!(r.skipped, 1);
    let held: Vec<&str> = r.world.logic.prev_held.iter().map(String::as_str).collect();
    assert_eq!(held, ["dash", "interact"]);
    let text = write_save(&r.world, &base).unwrap();
    assert!(text.contains("held dash interact"), "{text}");
}

#[test]
fn save_keeps_the_active_camera() {
    assert_eq!(SAVE_VERSION, 1);
    let base = parse_dsl(
        "scene a mode=3d\n\
         cam a follow=h\n\
         cam b at(5,5,5) look=h\n\
         e h @box(1,1,1) at(0,0,0)\n",
    )
    .unwrap();

    // With the first camera active, no `cam` line is written.
    let mut w = base.clone();
    w.logic.scene = Some("a".to_string());
    let fresh = write_save(&w, &base).unwrap();
    assert_eq!(fresh, "orbit-save 1\nscene a\n");

    // With `b` active, `\ncam b\n` is written (after `carry_hp`) and restored.
    w.logic.carried_hp = Some(2);
    w.logic.camera = Some("b".to_string());
    let text = write_save(&w, &base).unwrap();
    assert!(text.contains("\ncam b\n"), "{text}");
    let hp_pos = text.find("carry_hp 2").unwrap();
    let cam_pos = text.find("cam b").unwrap();
    assert!(cam_pos > hp_pos, "cam should follow carry_hp:\n{text}");

    let restored = read_save(&text, base.clone()).unwrap();
    assert_eq!(restored.skipped, 0);
    assert_eq!(restored.world.logic.camera.as_deref(), Some("b"));
    assert_eq!(game_state(&restored.world), game_state(&w));

    // If the scene no longer has camera `b`, it is skipped and the first camera stays active.
    let without_b = parse_dsl(
        "scene a mode=3d\n\
         cam a follow=h\n\
         e h @box(1,1,1) at(0,0,0)\n",
    )
    .unwrap();
    let restored2 = read_save(&text, without_b).unwrap();
    assert_eq!(restored2.skipped, 1);
    assert_eq!(restored2.world.logic.camera, None);
    assert_eq!(
        motor_core::active_cam(&restored2.world).map(|c| c.id.as_str()),
        Some("a")
    );
}
