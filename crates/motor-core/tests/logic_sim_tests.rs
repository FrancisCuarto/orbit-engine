use motor_core::{
    apply_patch, parse_dsl, simulate, simulate_with_inputs, GameStatus, InputScript, SimEvent,
    World,
};

const DT: f32 = 1.0 / 60.0;

/// A 2D hero resting on a long floor.
const GROUND: &str = "scene s mode=2d\ne suelo @rect(60,1) at(0,0) +static +col\ne heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic";

/// `GROUND` plus `extra`; `p …` lines in `extra` are applied as a patch afterwards.
fn scene(extra: &str) -> World {
    let (patches, lines): (Vec<&str>, Vec<&str>) = extra.lines().partition(|l| l.starts_with("p "));
    let mut w = parse_dsl(&format!("{GROUND}\n{}", lines.join("\n")))
        .unwrap_or_else(|e| panic!("{e}\n{extra}"));
    if !patches.is_empty() {
        apply_patch(&mut w, &patches.join("\n")).unwrap();
    }
    w
}

fn var(w: &World, name: &str) -> f32 {
    w.var(name).unwrap().value
}

fn run(w: &mut World, ticks: u32, inputs: &str) -> Vec<SimEvent> {
    simulate_with_inputs(w, ticks, DT, &InputScript::parse(inputs).unwrap())
}

#[test]
fn coin_pickup_counts_once() {
    let mut w = scene(
        "var monedas=0\ne m1 @circle(0.3) at(2,1) +moneda\ne m2 @circle(0.3) at(4,1) +moneda\non touch(heroe +moneda) -> destroy(other), add(monedas 1)",
    );
    let events = run(&mut w, 120, "0-119:right");
    assert_eq!(var(&w, "monedas"), 2.0);
    assert!(w.get_entity("m1").is_none() && w.get_entity("m2").is_none());
    let changes = events
        .iter()
        .filter(|e| matches!(e, SimEvent::VarChanged { .. }))
        .count();
    assert_eq!(changes, 2);
    assert!(events.contains(&SimEvent::Destroyed {
        entity: "m1".into()
    }));
}

#[test]
fn touch_fires_on_contact_start_only() {
    let mut w = scene("var n=0\non touch(heroe suelo) -> add(n 1)");
    simulate(&mut w, 300, DT);
    assert_eq!(var(&w, "n"), 1.0);
}

#[test]
fn hazard_hurts_actor_with_hp_then_dead_rule() {
    let mut w = scene("e lava @rect(3,1) at(0,1) +hazard\np heroe +hp(2)\non dead(heroe) -> lose");
    let events = simulate(&mut w, 200, DT);
    assert_eq!(w.status, GameStatus::Lost);
    let hurts: Vec<(usize, u32)> = events
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            SimEvent::Hurt { entity, hp, max } if entity == "heroe" && *max == 2 => Some((i, *hp)),
            _ => None,
        })
        .collect();
    assert_eq!(hurts.iter().map(|h| h.1).collect::<Vec<_>>(), vec![1, 0]);
    assert!(events.contains(&SimEvent::Dead {
        entity: "heroe".into()
    }));
}

#[test]
fn hurt_waits_for_invulnerability() {
    let mut w = scene("e lava @rect(3,1) at(0,1) +hazard\np heroe +hp(5)");
    simulate(&mut w, 60, DT);
    assert_eq!(w.get_entity("heroe").unwrap().hp.unwrap().current, 4);
    simulate(&mut w, 1, DT);
    assert_eq!(w.get_entity("heroe").unwrap().hp.unwrap().current, 3);
}

#[test]
fn timer_every_start() {
    let mut w = scene("var a=0\nvar b=0\non start -> set(a 1)\non timer(1) -> add(a 10)\non every(0.5) -> add(b 1)");
    simulate(&mut w, 120, DT);
    assert_eq!(var(&w, "a"), 11.0);
    assert_eq!(var(&w, "b"), 4.0);
}

#[test]
fn var_rule_fires_on_rising_edge_only() {
    let mut w =
        scene("var m=0\nvar hits=0\non every(0.1) -> add(m 1)\non var(m>=3) -> add(hits 1)");
    simulate(&mut w, 60, DT);
    assert_eq!(var(&w, "m"), 10.0);
    assert_eq!(var(&w, "hits"), 1.0);
}

#[test]
fn max_clamps_add() {
    let mut w = scene("var llaves=0 max=3\non every(0.1) -> add(llaves 1)");
    simulate(&mut w, 60, DT);
    assert_eq!(var(&w, "llaves"), 3.0);
}

#[test]
fn interact_needs_key_and_reach() {
    let near = "var x=0\ne viejo @rect(1,1) at(1.5,1)\non interact(heroe viejo) -> set(x 1)";
    let mut w = scene(near);
    simulate(&mut w, 30, DT);
    assert_eq!(var(&w, "x"), 0.0, "no key, no interaction");

    let mut w = scene(near);
    let events = run(&mut w, 30, "10:act");
    assert_eq!(var(&w, "x"), 1.0);
    assert!(events.contains(&SimEvent::Interact {
        a: "heroe".into(),
        b: "viejo".into()
    }));

    let mut w = scene("var x=0\ne viejo @rect(1,1) at(6,1)\non interact(heroe viejo) -> set(x 1)");
    run(&mut w, 30, "10:act");
    assert_eq!(var(&w, "x"), 0.0, "too far away");

    assert!(InputScript::parse("3:act+left").is_ok());
}

#[test]
fn spawn_ids_are_unique_and_reused() {
    let mut w =
        scene("def bicho @rect(1,1) col(#ff0000) +malo\non every(0.1) -> spawn(:bicho at(0,5))");
    simulate(&mut w, 18, DT);
    for id in ["bicho_1", "bicho_2", "bicho_3"] {
        let e = w.get_entity(id).unwrap_or_else(|| panic!("{id} spawned"));
        assert_eq!(e.element.as_deref(), Some("bicho"));
        assert!(e.has_tag("malo"));
        assert_eq!(e.spawn, glam::Vec3::new(0.0, 5.0, 0.0));
    }
    apply_patch(&mut w, "d bicho_2").unwrap();
    simulate(&mut w, 6, DT);
    assert!(w.get_entity("bicho_2").is_some());
    assert!(w.get_entity("bicho_4").is_none());
}

#[test]
fn spawn_without_at_uses_self_position() {
    let mut w = scene("def chispa @circle(0.1)\non touch(heroe suelo) -> spawn(:chispa)");
    simulate(&mut w, 5, DT);
    let spark = w.get_entity("chispa_1").unwrap();
    assert!((spark.transform.pos.x - 0.0).abs() < 0.01);
}

#[test]
fn patch_action_changes_play_world() {
    let mut w = scene("var m=0\ne puerta @rect(1,2) at(5,1) +static +col\non start -> add(m 1)\non var(m>=1) -> p(puerta -col col(#00ff00))");
    simulate(&mut w, 3, DT);
    let door = w.get_entity("puerta").unwrap();
    assert!(!door.physics.has_collider);
    assert_eq!(motor_core::format_hex_color(door.color), "#00ff00");

    let mut w = scene("e puerta @rect(1,2) at(5,1) +static +col\non start -> p(puerta @blob(1))");
    let events = simulate(&mut w, 10, DT);
    assert!(events
        .iter()
        .any(|e| matches!(e, SimEvent::ActionFailed { rule, .. } if rule == "start")));
    assert_eq!(w.status, GameStatus::Playing);
    assert_eq!(w.tick, 10);
    assert!(
        w.get_entity("puerta").unwrap().physics.has_collider,
        "failed patch changes nothing"
    );
}

#[test]
fn destroyed_target_fails_softly() {
    let mut w = scene("e m1 @circle(0.3) at(1,1) +moneda\non touch(heroe +moneda) -> destroy(other), p(other col(#ff0000))");
    let events = run(&mut w, 30, "0-29:right");
    assert!(w.get_entity("m1").is_none());
    let failed = events
        .iter()
        .filter(|e| matches!(e, SimEvent::ActionFailed { .. }))
        .count();
    assert_eq!(failed, 1);
}

#[test]
fn rules_still_respawn_and_win_like_before() {
    let mut w = scene("e meta @rect(1,1) at(3,1) +goal\non goal -> win");
    run(&mut w, 60, "0-59:right");
    assert_eq!(w.status, GameStatus::Won);
}

#[test]
fn logic_is_deterministic() {
    let src = "var monedas=0 max=10\nvar t=0\ndef bicho @rect(1,1) +dyn +col +hp(2)\ne m1 @circle(0.3) at(2,1) +moneda\ne m2 @circle(0.3) at(5,1) +moneda\ne viejo @rect(1,1) at(8,1)\ne pinchos @rect(1,1) at(10,1) +hazard\np heroe +hp(3)\non start -> set(t 1)\non touch(heroe +moneda) -> destroy(other), add(monedas 1)\non every(0.5) -> spawn(:bicho at(6,4))\non touch(heroe :bicho) -> hurt(other)\non dead(:bicho) -> destroy(self), add(monedas 1)\non interact(heroe viejo) -> heal(self)\non var(monedas>=3) -> add(t 1)\non timer(4) -> win";
    let script = "0-200:right,40:jump,90:act,150-160:left";
    let mut a = scene(src);
    let mut b = scene(src);
    let ea = run(&mut a, 300, script);
    let eb = run(&mut b, 300, script);
    assert_eq!(ea, eb);
    assert_eq!(a, b);
}

/// Winning inputs for `examples/logica/` (also quoted in `docs/dsl-spec.md`).
const MONEDAS_SCRIPT: &str = "0-400:right,40-45:act";
const VISTA_SUPERIOR_SCRIPT: &str = "0-47:right,48-160:fwd";

fn example(name: &str) -> World {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/logica")
        .join(name);
    let text = std::fs::read_to_string(&path).expect("example exists");
    let world = parse_dsl(&text).unwrap();
    let again = parse_dsl(&motor_core::serialize_dsl(&world)).unwrap();
    assert_eq!(
        motor_core::serialize_dsl(&again),
        motor_core::serialize_dsl(&world),
        "{name} round-trips"
    );
    world
}

#[test]
fn logic_examples_are_winnable() {
    let mut w = example("monedas.dsl");
    let events = run(&mut w, 600, MONEDAS_SCRIPT);
    assert_eq!(w.status, GameStatus::Won, "{events:?}");
    assert_eq!(var(&w, "monedas"), 3.0);
    assert!(events.iter().any(|e| matches!(e, SimEvent::Spawned { .. })));
    assert!(events.iter().any(|e| matches!(e, SimEvent::Hurt { .. })));

    let mut w = example("vista_superior.dsl");
    let events = run(&mut w, 600, VISTA_SUPERIOR_SCRIPT);
    assert_eq!(w.status, GameStatus::Won, "{events:?}");
    assert!(
        w.entities.iter().all(|e| !e.physics.is_dynamic),
        "top-down: nothing falls, nothing jumps"
    );
}

#[test]
fn logic_examples_can_be_lost() {
    let mut w = example("monedas.dsl");
    simulate(&mut w, 60 * 40, DT);
    assert_eq!(
        w.status,
        GameStatus::Lost,
        "standing still runs out the clock"
    );
    let mut w = example("vista_superior.dsl");
    simulate(&mut w, 60 * 40, DT);
    assert_eq!(w.status, GameStatus::Lost);
}

#[test]
fn spawned_on_top_is_touched_next_tick() {
    let mut w = scene(
        "var c=0\ndef moneda @circle(0.3) +moneda\non start -> spawn(:moneda at(0,1))\non touch(heroe +moneda) -> add(c 1), destroy(other)",
    );
    simulate(&mut w, 5, DT);
    assert_eq!(var(&w, "c"), 1.0, "a coin created on the hero is picked up");
    assert!(w.get_entity("moneda_1").is_none());
}

#[test]
fn save_action_marks_request() {
    let mut w = scene("on start -> save(2), save(3), load");
    motor_core::step(&mut w, DT);
    assert_eq!(w.logic.save.as_deref(), Some("3"));
    assert_eq!(w.logic.load.as_deref(), Some("1"));
}

#[test]
fn restart_goes_back_to_the_start() {
    let extra = "var monedas=0\non every(0.5) -> add(monedas 1)\non timer(1) -> restart";
    let mut w = scene(extra);
    let events = run(&mut w, 61, "");
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, SimEvent::Restarted))
            .count(),
        1,
        "{events:?}"
    );
    assert!(events.contains(&SimEvent::VarChanged {
        name: "monedas".into(),
        value: 1.0,
    }));
    assert_eq!(var(&w, "monedas"), 0.0);
    assert_eq!(w.tick, 1);

    let mut w_again = scene(extra);
    let events_again = run(&mut w_again, 61, "");
    assert_eq!(events, events_again);
    assert_eq!(w, w_again);

    // Across two scenes with `keep monedas`, restart goes back to the first with monedas=0.
    let a_dsl = "scene a mode=2d\nvar monedas=0\non timer(0.1) -> add(monedas 3), goto(b)\n";
    let b_dsl = "scene b mode=2d\nvar monedas=0\non timer(0.1) -> restart\n";
    let src = motor_core::project::MemSource {
        scenes: vec![("a".into(), a_dsl.into()), ("b".into(), b_dsl.into())],
        keep: vec!["monedas".into()],
        autosave: false,
    };
    let mut g1 = parse_dsl(a_dsl).unwrap();
    let e1 = motor_core::project::simulate_game(&mut g1, 13, DT, &InputScript::default(), &src);
    assert_eq!(g1.config.name, "a");
    assert_eq!(var(&g1, "monedas"), 0.0);
    assert_eq!(g1.tick, 1);
    assert!(e1.contains(&SimEvent::SceneChanged { scene: "b".into() }));
    assert!(e1.contains(&SimEvent::Restarted));

    let mut g2 = parse_dsl(a_dsl).unwrap();
    let e2 = motor_core::project::simulate_game(&mut g2, 13, DT, &InputScript::default(), &src);
    assert_eq!(e1, e2);
    assert_eq!(g1, g2);
}

#[test]
fn quit_stops_the_run() {
    let mut w = scene("on timer(1) -> quit");
    let events = run(&mut w, 600, "");
    assert_eq!(w.tick, 60);
    assert_eq!(events.last(), Some(&SimEvent::Quit));

    let src = motor_core::project::MemSource::default();
    let mut g = scene("on timer(1) -> quit");
    let gevents =
        motor_core::project::simulate_game(&mut g, 600, DT, &InputScript::default(), &src);
    assert_eq!(g.tick, 60);
    assert_eq!(gevents.last(), Some(&SimEvent::Quit));
}

#[test]
fn restart_wins_over_goto() {
    let a_dsl = "scene a mode=2d\non timer(1) -> goto(b), restart\n";
    let b_dsl = "scene b mode=2d\n";
    let src = motor_core::project::MemSource {
        scenes: vec![("a".into(), a_dsl.into()), ("b".into(), b_dsl.into())],
        ..motor_core::project::MemSource::default()
    };
    let mut w = parse_dsl(a_dsl).unwrap();
    let events = motor_core::project::simulate_game(&mut w, 61, DT, &InputScript::default(), &src);
    assert_eq!(w.config.name, "a");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, SimEvent::SceneChanged { .. })),
        "{events:?}"
    );
    assert!(events.contains(&SimEvent::Restarted));

    // In the same tick as `restart`, `save` still runs while `load` and `goto` are discarded.
    let save_dsl = "scene a mode=2d\non timer(1) -> save, load, goto(b), restart\n";
    let src_save = motor_core::project::MemSource {
        scenes: vec![("a".into(), save_dsl.into()), ("b".into(), b_dsl.into())],
        ..motor_core::project::MemSource::default()
    };
    let mut ws = parse_dsl(save_dsl).unwrap();
    ws.logic.scene = Some("a".into());
    let mut saves = motor_core::MemSaves::default();
    let evs = motor_core::project::simulate_game_with_saves(
        &mut ws,
        61,
        DT,
        &InputScript::default(),
        &src_save,
        &mut saves,
    );
    assert_eq!(ws.config.name, "a");
    assert!(evs.contains(&SimEvent::GameSaved { slot: "1".into() }));
    assert!(evs.contains(&SimEvent::Restarted));
    assert!(!evs.iter().any(|e| matches!(
        e,
        SimEvent::GameLoaded { .. } | SimEvent::SceneChanged { .. }
    )));
    assert!(!evs
        .iter()
        .any(|e| matches!(e, SimEvent::ActionFailed { .. })));
}

#[test]
fn restart_and_quit_roundtrip() {
    let src = "scene s mode=2d bg=#121218\ne h @rect(1,1) at(0,0) +hp(1)\n\
        on dead(h) -> restart\non press(pause) -> quit";
    let world = parse_dsl(src).unwrap();
    assert_eq!(motor_core::serialize_dsl(&world), src);
    assert_eq!(
        parse_dsl(&motor_core::serialize_dsl(&world)).unwrap(),
        world
    );

    let err = parse_dsl("scene s mode=2d\non start -> restart")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("restart in 'on start' would never let the game begin"),
        "{err}"
    );

    let mut w = parse_dsl("scene s mode=2d").unwrap();
    let before = w.clone();
    let err = apply_patch(&mut w, "on start -> restart")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("restart in 'on start' would never let the game begin"),
        "{err}"
    );
    assert_eq!(w, before);
}
