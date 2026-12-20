use std::fs;
use std::path::{Component, Path, PathBuf};

use motor_core::project::{
    after_tick, game_key, scene_name_for, simulate_game_with_saves, DirSource, MemSource,
    SceneSource,
};
use motor_core::{
    parse_dsl, read_save, save_scene_of, saves_dir_in, step, DirSaves, GameStatus, InputScript,
    InputState, MemSaves, SaveStore, SimEvent, World, AUTOSAVE_SLOT,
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

fn mem_source(scenes: &[(&str, &str)], keep: &[&str], autosave: bool) -> MemSource {
    MemSource {
        scenes: scenes
            .iter()
            .map(|(n, s)| (n.to_string(), s.to_string()))
            .collect(),
        keep: keep.iter().map(|k| k.to_string()).collect(),
        autosave,
    }
}

fn load_named(src: &MemSource, name: &str) -> World {
    let mut w = src.load(name).unwrap();
    w.logic.scene = Some(name.to_string());
    w
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orbit_save_runner_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn normal_components_under<'a>(path: &'a Path, base: &Path) -> Vec<&'a str> {
    let rel = path
        .strip_prefix(base)
        .unwrap_or_else(|_| panic!("{} must stay inside {}", path.display(), base.display()));
    rel.components()
        .map(|c| match c {
            Component::Normal(s) => s.to_str().expect("utf-8 component"),
            other => panic!("unexpected component {other:?} in {}", path.display()),
        })
        .collect()
}

fn is_clean_key(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[test]
fn save_then_load_returns_to_saved_moment() {
    let scene_a = "\
scene a mode=2d
e suelo @rect(40,1) at(0,0) +static +col
e heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic
on timer(0.5) -> save
on timer(2) -> load";
    let src = mem_source(&[("a", scene_a)], &[], false);
    let mut w = load_named(&src, "a");
    let mut saves = MemSaves::default();
    let script = InputScript::parse("0-200:right").unwrap();

    let mut events = Vec::new();
    let mut after_step_30 = None;
    let mut pos_before_load = 0.0;

    for t in 0..120 {
        w.input = script.at(t);
        step(&mut w, DT);
        events.extend(w.events.iter().cloned());
        if t == 119 {
            pos_before_load = w.get_entity("heroe").unwrap().transform.pos.x;
        }
        events.extend(after_tick(&mut w, &src, &mut saves));
        if t == 29 {
            after_step_30 = Some(game_state(&w));
        }
    }

    let snapshot = after_step_30.expect("captured at step 30");
    assert!(
        pos_before_load > snapshot.get_entity("heroe").unwrap().transform.pos.x + 5.0,
        "hero should have kept walking before load"
    );
    assert_eq!(game_state(&w), snapshot);
    assert!(
        events.contains(&SimEvent::GameSaved { slot: "1".into() }),
        "{events:?}"
    );
    assert!(
        events.contains(&SimEvent::GameLoaded {
            slot: "1".into(),
            scene: "a".into(),
            skipped: 0,
        }),
        "{events:?}"
    );
}

#[test]
fn save_then_goto_saves_scene_before() {
    let src = mem_source(
        &[
            ("a", "scene a mode=2d\non start -> save, goto(b)"),
            ("b", "scene b mode=2d"),
        ],
        &[],
        false,
    );
    let mut w = load_named(&src, "a");
    let mut saves = MemSaves::default();

    step(&mut w, DT);
    let events = after_tick(&mut w, &src, &mut saves);

    assert_eq!(w.config.name, "b");
    assert_eq!(w.logic.scene.as_deref(), Some("b"));
    assert_eq!(
        events,
        vec![
            SimEvent::GameSaved { slot: "1".into() },
            SimEvent::SceneChanged { scene: "b".into() },
        ]
    );

    let text = saves
        .read("1")
        .unwrap()
        .expect("slot 1 should have been saved");
    assert_eq!(save_scene_of(&text).as_deref(), Ok("a"));
    assert!(!text.contains("goto"), "{text}");

    let restored = read_save(&text, src.load("a").unwrap()).unwrap();
    assert!(restored.world.logic.goto.is_none());
}

#[test]
fn load_other_scene_replaces_world() {
    let src = mem_source(
        &[
            (
                "b",
                "scene b mode=2d\nvar puntos=7\non start -> save, goto(a)",
            ),
            ("a", "scene a mode=2d\non timer(1) -> load"),
        ],
        &[],
        false,
    );
    let mut w = load_named(&src, "b");
    let mut saves = MemSaves::default();

    let events =
        simulate_game_with_saves(&mut w, 65, DT, &InputScript::default(), &src, &mut saves);

    assert_eq!(w.config.name, "b");
    assert_eq!(w.logic.scene.as_deref(), Some("b"));
    assert_eq!(w.var("puntos").unwrap().value, 7.0);
    assert!(
        events.contains(&SimEvent::GameLoaded {
            slot: "1".into(),
            scene: "b".into(),
            skipped: 0,
        }),
        "{events:?}"
    );
}

#[test]
fn load_without_save_fails_softly() {
    let scene_a = "\
scene a mode=2d
e suelo @rect(4,1) at(0,0) +static +col
e heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic
on oob -> respawn, load";
    let src = mem_source(&[("a", scene_a)], &[], false);
    let mut w = load_named(&src, "a");
    let mut saves = MemSaves::default();
    let script = InputScript::parse("0-40:right").unwrap();

    let events = simulate_game_with_saves(&mut w, 300, DT, &script, &src, &mut saves);

    let failures: Vec<&SimEvent> = events
        .iter()
        .filter(|e| matches!(e, SimEvent::ActionFailed { .. }))
        .collect();
    assert_eq!(failures.len(), 1, "{events:?}");
    match failures[0] {
        SimEvent::ActionFailed { rule, msg } => {
            assert_eq!(rule, "load");
            assert!(msg.contains("no saved game"), "{msg}");
        }
        other => panic!("unexpected event {other:?}"),
    }
    assert!(
        events.contains(&SimEvent::Respawned {
            entity: "heroe".into()
        }),
        "{events:?}"
    );
    assert_eq!(w.status, GameStatus::Playing);
    assert!(w.get_entity("heroe").unwrap().transform.pos.y >= 0.5);
}

#[test]
fn autosave_on_scene_change() {
    let scenes = [
        ("a", "scene a mode=2d\non start -> goto(b)"),
        ("b", "scene b mode=2d"),
    ];

    let src_on = mem_source(&scenes, &[], true);
    let mut w_on = load_named(&src_on, "a");
    let mut saves_on = MemSaves::default();
    let events_on = simulate_game_with_saves(
        &mut w_on,
        5,
        DT,
        &InputScript::default(),
        &src_on,
        &mut saves_on,
    );
    let auto_text = saves_on
        .read(AUTOSAVE_SLOT)
        .unwrap()
        .expect("autosave should write slot 'auto'");
    assert_eq!(save_scene_of(&auto_text).as_deref(), Ok("b"));
    assert!(
        events_on.contains(&SimEvent::GameSaved {
            slot: AUTOSAVE_SLOT.into(),
        }),
        "{events_on:?}"
    );

    let src_off = mem_source(&scenes, &[], false);
    let mut w_off = load_named(&src_off, "a");
    let mut saves_off = MemSaves::default();
    let events_off = simulate_game_with_saves(
        &mut w_off,
        5,
        DT,
        &InputScript::default(),
        &src_off,
        &mut saves_off,
    );
    assert_eq!(saves_off.read(AUTOSAVE_SLOT).unwrap(), None);
    assert!(
        !events_off
            .iter()
            .any(|e| matches!(e, SimEvent::GameSaved { .. })),
        "{events_off:?}"
    );
}

#[test]
fn dir_saves_roundtrip() {
    let root = temp_dir("dir_saves");
    let dir = root.join("nested").join("saves");
    let mut store = DirSaves::new(dir.clone());

    assert_eq!(store.dir(), dir.as_path());
    assert_eq!(store.read("1"), Ok(None));
    assert!(store.slots().is_empty());
    assert_eq!(store.clear(), Ok(0));

    let payload = "orbit-save 1\nscene a\n";
    store.write("1", payload).unwrap();
    assert!(dir.join("1.save").is_file());
    assert!(!dir.join("1.save.tmp").exists());
    assert_eq!(store.read("1"), Ok(Some(payload.to_string())));
    assert_eq!(store.read("2"), Ok(None));

    fs::write(dir.join("x.txt"), "not a save").unwrap();
    assert_eq!(store.slots(), vec!["1".to_string()]);
    assert_eq!(store.clear(), Ok(1));
    assert!(store.slots().is_empty());
    assert!(!dir.join("1.save").exists());
    assert!(dir.join("x.txt").is_file());

    // Multiple slots are listed in sorted order; invalid slot names are rejected.
    store.write("auto", payload).unwrap();
    store.write("2", payload).unwrap();
    store.write("1", "orbit-save 1\nscene b\n").unwrap();
    assert_eq!(
        store.slots(),
        vec!["1".to_string(), "2".to_string(), "auto".to_string()]
    );
    assert_eq!(store.read("1"), Ok(Some("orbit-save 1\nscene b\n".into())));
    assert!(store.write("../escape", payload).is_err());
    assert!(store.read("../escape").is_err());
    assert_eq!(store.clear(), Ok(3));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn mem_saves_roundtrip() {
    let mut store = MemSaves::default();
    assert_eq!(store.read("1"), Ok(None));
    assert!(store.slots().is_empty());
    assert_eq!(store.clear(), Ok(0));

    store.write("auto", "orbit-save 1\nscene b\n").unwrap();
    store.write("1", "orbit-save 1\nscene a\n").unwrap();
    store.write("1", "orbit-save 1\nscene c\n").unwrap();
    assert_eq!(store.slots(), vec!["1".to_string(), "auto".to_string()]);
    assert_eq!(store.read("1"), Ok(Some("orbit-save 1\nscene c\n".into())));
    assert!(store.write("../bad", "x").is_err());
    assert!(store.read("../bad").is_err());
    assert_eq!(store.clear(), Ok(2));
    assert!(store.slots().is_empty());
}

#[test]
fn saves_dir_layout() {
    let base = Path::new("/d");
    let simple = saves_dir_in(base, "Mi_juego");
    assert_eq!(
        normal_components_under(&simple, base),
        ["OrbitEngine", "games", "Mi_juego", "saves"]
    );

    let dir = temp_dir("layout_proj");
    fs::write(dir.join("proyecto.orbit"), "game ../../Juego:1 start=a\n").unwrap();
    fs::write(dir.join("a.dsl"), "scene a\n").unwrap();
    let src = DirSource::open(&dir).unwrap();
    let key = game_key(&src);
    assert!(is_clean_key(&key), "unclean key: '{key}'");
    let proj_saves = saves_dir_in(base, &key);
    assert_eq!(
        normal_components_under(&proj_saves, base),
        ["OrbitEngine", "games", key.as_str(), "saves"]
    );

    let direct = saves_dir_in(base, "../../x:1");
    let comps = normal_components_under(&direct, base);
    assert_eq!(comps.len(), 4);
    assert_eq!(comps[0], "OrbitEngine");
    assert_eq!(comps[1], "games");
    assert!(is_clean_key(comps[2]), "unclean key: '{}'", comps[2]);
    assert_eq!(comps[3], "saves");

    let empty = saves_dir_in(base, "");
    assert_eq!(
        normal_components_under(&empty, base),
        ["OrbitEngine", "games", "game", "saves"]
    );

    // Without proyecto.orbit, game_key uses the folder name.
    fs::remove_file(dir.join("proyecto.orbit")).unwrap();
    let plain = DirSource::open(&dir).unwrap();
    let folder_key = game_key(&plain);
    assert!(
        is_clean_key(&folder_key),
        "unclean folder key: '{folder_key}'"
    );
    assert!(folder_key.contains("layout_proj"), "{folder_key}");
    assert!(!plain.autosave());

    // DirSource::autosave mirrors proyecto.orbit.
    fs::write(dir.join("proyecto.orbit"), "game J start=a autosave\n").unwrap();
    assert!(DirSource::open(&dir).unwrap().autosave());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scene_name_for_validates_file_stem() {
    assert_eq!(
        scene_name_for(Path::new("nivel1.dsl")).as_deref(),
        Some("nivel1")
    );
    assert_eq!(
        scene_name_for(Path::new("/juegos/mi_juego/nivel-2_b.dsl")).as_deref(),
        Some("nivel-2_b")
    );
    assert_eq!(scene_name_for(Path::new("con espacios.dsl")), None);
    assert_eq!(scene_name_for(Path::new("")), None);
}

#[test]
fn save_and_load_work_even_when_game_is_over() {
    let src = mem_source(
        &[
            ("a", "scene a mode=2d\non start -> win, save, goto(b)"),
            ("b", "scene b mode=2d"),
        ],
        &[],
        false,
    );
    let mut w = load_named(&src, "a");
    let mut saves = MemSaves::default();

    let events = simulate_game_with_saves(&mut w, 5, DT, &InputScript::default(), &src, &mut saves);
    assert_eq!(w.status, GameStatus::Won);
    assert_eq!(w.config.name, "a");
    assert!(
        events.contains(&SimEvent::GameSaved { slot: "1".into() }),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, SimEvent::SceneChanged { .. })),
        "{events:?}"
    );

    // Loading from a Lost world still works.
    let mut lost = parse_dsl("scene b mode=2d\n").unwrap();
    lost.status = GameStatus::Lost;
    lost.logic.load = Some("1".into());
    let load_events = after_tick(&mut lost, &src, &mut saves);
    assert_eq!(
        load_events,
        vec![SimEvent::GameLoaded {
            slot: "1".into(),
            scene: "a".into(),
            skipped: 0,
        }]
    );
    assert_eq!(lost.config.name, "a");
    assert_eq!(lost.status, GameStatus::Won);
}

#[test]
fn load_discards_goto_while_failed_load_keeps_goto() {
    let src = mem_source(
        &[
            ("a", "scene a mode=2d\non start -> load, goto(b)"),
            ("b", "scene b mode=2d"),
        ],
        &[],
        false,
    );

    // Failed load leaves goto active so step 3 moves to b.
    let mut w_fail = load_named(&src, "a");
    let mut empty_saves = MemSaves::default();
    step(&mut w_fail, DT);
    let ev_fail = after_tick(&mut w_fail, &src, &mut empty_saves);
    assert_eq!(w_fail.config.name, "b");
    assert!(matches!(&ev_fail[0], SimEvent::ActionFailed { rule, .. } if rule == "load"));
    assert_eq!(ev_fail[1], SimEvent::SceneChanged { scene: "b".into() });

    // Successful load replaces the world and discards the pending goto.
    let mut saves = MemSaves::default();
    saves.write("1", "orbit-save 1\nscene a\ntick 7\n").unwrap();
    let mut w_ok = load_named(&src, "a");
    step(&mut w_ok, DT);
    let ev_ok = after_tick(&mut w_ok, &src, &mut saves);
    assert_eq!(w_ok.config.name, "a");
    assert_eq!(w_ok.tick, 7);
    assert_eq!(
        ev_ok,
        vec![SimEvent::GameLoaded {
            slot: "1".into(),
            scene: "a".into(),
            skipped: 0,
        }]
    );
}

#[test]
fn simulate_game_with_saves_is_deterministic() {
    let src = mem_source(
        &[
            (
                "a",
                "scene a mode=2d\n\
                 e suelo @rect(40,1) at(0,0) +static +col\n\
                 e heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic\n\
                 on timer(0.5) -> save\n\
                 on timer(1) -> goto(b)",
            ),
            ("b", "scene b mode=2d\non timer(0.5) -> load"),
        ],
        &[],
        true,
    );
    let script = InputScript::parse("0-120:right").unwrap();

    let mut w1 = load_named(&src, "a");
    let mut s1 = MemSaves::default();
    let e1 = simulate_game_with_saves(&mut w1, 120, DT, &script, &src, &mut s1);

    let mut w2 = load_named(&src, "a");
    let mut s2 = MemSaves::default();
    let e2 = simulate_game_with_saves(&mut w2, 120, DT, &script, &src, &mut s2);

    assert_eq!(w1, w2);
    assert_eq!(e1, e2);
    assert_eq!(s1.slots, s2.slots);
}
