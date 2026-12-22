use std::fs;
use std::path::PathBuf;

use motor_core::project::{
    change_scene, check_project, simulate_game, DirSource, MemSource, ProjectIssue,
};
use motor_core::{parse_dsl, GameStatus, GotoRequest, InputScript, SimEvent, World};

const DT: f32 = 1.0 / 60.0;

fn ground(name: &str, extra: &str) -> String {
    format!("scene {name} mode=2d\ne suelo @rect(60,1) at(0,0) +static +col\n{extra}")
}

fn source(scenes: &[(&str, String)], keep: &[&str]) -> MemSource {
    MemSource {
        scenes: scenes
            .iter()
            .map(|(n, s)| (n.to_string(), s.clone()))
            .collect(),
        keep: keep.iter().map(|k| k.to_string()).collect(),
        autosave: false,
    }
}

fn load(src: &MemSource, name: &str) -> World {
    let text = &src.scenes.iter().find(|(n, _)| n == name).unwrap().1;
    parse_dsl(text).unwrap()
}

fn request(w: &mut World, scene: &str, at: Option<&str>) {
    w.logic.goto = Some(GotoRequest {
        scene: scene.into(),
        at: at.map(str::to_string),
    });
}

fn changes(events: &[SimEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            SimEvent::SceneChanged { scene } => Some(scene.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn three_scenes_keep_vars_and_hp() {
    let src = source(
        &[
            (
                "nivel1",
                ground(
                    "nivel1",
                    "var monedas=2\ne heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic +hp(3)\ne lava @rect(1,1) at(2,1) +hazard\ne meta @rect(1,2) at(6,1) +goal\non goal -> add(monedas 1), goto(pasillo)",
                ),
            ),
            (
                "pasillo",
                ground(
                    "pasillo",
                    "e heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic\non start -> goto(nivel2 at=puerta)",
                ),
            ),
            (
                "nivel2",
                ground(
                    "nivel2",
                    "var monedas=0\ne heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic +hp(5)\ne puerta @rect(1,2) at(5,1)",
                ),
            ),
        ],
        &["monedas", "hp"],
    );
    let mut w = load(&src, "nivel1");
    let events = simulate_game(
        &mut w,
        600,
        DT,
        &InputScript::parse("0-599:right").unwrap(),
        &src,
    );
    assert_eq!(changes(&events), ["pasillo", "nivel2"], "{events:?}");
    assert_eq!(w.config.name, "nivel2");
    assert_eq!(w.var("monedas").unwrap().value, 3.0);
    let heroe = w.get_entity("heroe").unwrap();
    assert_eq!(heroe.hp.unwrap().current, 2);
    assert_eq!(heroe.hp.unwrap().max, 5);
    assert_eq!(heroe.spawn, w.get_entity("puerta").unwrap().transform.pos);
    assert!(heroe.transform.pos.x >= 5.0);
}

#[test]
fn goto_missing_scene_keeps_world() {
    let src = source(&[("a", ground("a", ""))], &[]);
    let mut w = load(&src, "a");
    request(&mut w, "nada", None);
    let before = w.clone();
    let ev = change_scene(&mut w, &src).unwrap();
    match ev {
        SimEvent::ActionFailed { rule, msg } => {
            assert_eq!(rule, "goto(nada)");
            assert!(msg.contains("nada"), "{msg}");
        }
        other => panic!("{other:?}"),
    }
    assert!(w.logic.goto.is_none());
    w.logic = before.logic.clone();
    assert_eq!(w, before);
}

#[test]
fn goto_at_missing_entity_fails() {
    let src = source(&[("a", ground("a", "")), ("b", ground("b", ""))], &[]);
    let mut w = load(&src, "a");
    request(&mut w, "b", Some("zz"));
    let ev = change_scene(&mut w, &src).unwrap();
    assert!(
        matches!(&ev, SimEvent::ActionFailed { rule, msg } if rule == "goto(b at=zz)" && msg.contains("zz")),
        "{ev:?}"
    );
    assert_eq!(w.config.name, "a");
}

#[test]
fn kept_value_clamped_to_max() {
    let src = source(
        &[
            ("a", ground("a", "var monedas=9")),
            ("b", ground("b", "var monedas=0 max=5")),
        ],
        &["monedas"],
    );
    let mut w = load(&src, "a");
    request(&mut w, "b", None);
    assert_eq!(
        change_scene(&mut w, &src),
        Some(SimEvent::SceneChanged { scene: "b".into() })
    );
    assert_eq!(w.var("monedas").unwrap().value, 5.0);
}

#[test]
fn unkept_vars_reset() {
    let src = source(
        &[
            ("a", ground("a", "var monedas=9")),
            ("b", ground("b", "var monedas=0")),
        ],
        &[],
    );
    let mut w = load(&src, "a");
    request(&mut w, "b", None);
    change_scene(&mut w, &src);
    assert_eq!(w.var("monedas").unwrap().value, 0.0);
}

#[test]
fn same_scene_restarts() {
    let src = source(
        &[(
            "a",
            ground("a", "e heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic"),
        )],
        &[],
    );
    let mut w = load(&src, "a");
    simulate_game(
        &mut w,
        60,
        DT,
        &InputScript::parse("0-59:right").unwrap(),
        &src,
    );
    assert!(w.get_entity("heroe").unwrap().transform.pos.x > 1.0);
    request(&mut w, "a", None);
    change_scene(&mut w, &src);
    assert_eq!(w.tick, 0);
    assert_eq!(w.get_entity("heroe").unwrap().transform.pos.x, 0.0);
}

#[test]
fn last_goto_in_tick_wins() {
    let src = source(
        &[
            ("s", ground("s", "on start -> goto(a), goto(b)")),
            ("a", ground("a", "")),
            ("b", ground("b", "")),
        ],
        &[],
    );
    let mut w = load(&src, "s");
    let events = simulate_game(&mut w, 5, DT, &InputScript::default(), &src);
    assert_eq!(changes(&events), ["b"]);
}

#[test]
fn game_over_ignores_goto() {
    let src = source(
        &[
            ("s", ground("s", "on start -> win, goto(b)")),
            ("b", ground("b", "")),
        ],
        &[],
    );
    let mut w = load(&src, "s");
    let events = simulate_game(&mut w, 5, DT, &InputScript::default(), &src);
    assert!(changes(&events).is_empty());
    assert_eq!(w.status, GameStatus::Won);
    assert_eq!(w.config.name, "s");
}

#[test]
fn scenes_without_goto_play_as_before() {
    let text = ground(
        "s",
        "e heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic\ne meta @rect(1,2) at(4,1) +goal",
    );
    let src = source(&[("s", text.clone())], &[]);
    let script = InputScript::parse("0-299:right").unwrap();
    let mut a = parse_dsl(&text).unwrap();
    let mut b = a.clone();
    let ea = motor_core::simulate_with_inputs(&mut a, 300, DT, &script);
    let eb = simulate_game(&mut b, 300, DT, &script, &src);
    assert_eq!(ea, eb);
    assert_eq!(a, b);
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orbit_runner_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn dir_source_reads_folder() {
    let dir = temp_dir("dir");
    fs::write(
        dir.join("proyecto.orbit"),
        "game Juego start=b\nkeep monedas\n",
    )
    .unwrap();
    fs::write(dir.join("b.dsl"), "scene b\n").unwrap();
    fs::write(dir.join("a.dsl"), "scene a\n").unwrap();
    fs::write(dir.join("x.txt"), "no").unwrap();
    let src = DirSource::open(&dir).unwrap();
    assert_eq!(src.scenes(), ["a", "b"]);
    assert_eq!(src.project().unwrap().start, "b");
    assert_eq!(src.dir(), dir.as_path());
    use motor_core::project::SceneSource;
    assert_eq!(src.keep(), ["monedas"]);
    assert_eq!(src.load("a").unwrap().config.name, "a");
    assert!(src.load("zz").unwrap_err().contains("zz"));
    let same = DirSource::for_scene(&dir.join("a.dsl")).unwrap();
    assert_eq!(same.scenes(), ["a", "b"]);

    fs::write(dir.join("proyecto.orbit"), "nonsense\n").unwrap();
    assert!(DirSource::open(&dir).is_err());
    fs::remove_file(dir.join("proyecto.orbit")).unwrap();
    let plain = DirSource::open(&dir).unwrap();
    assert!(plain.project().is_none());
    assert!(plain.keep().is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_project_reports_issues() {
    let dir = temp_dir("check");
    fs::write(
        dir.join("proyecto.orbit"),
        "game J start=nope\nkeep ghost hp\n",
    )
    .unwrap();
    fs::write(
        dir.join("a.dsl"),
        "scene a\non goal -> goto(c)\non start -> goto(b at=zz)\n",
    )
    .unwrap();
    fs::write(dir.join("b.dsl"), "scene b\ne puerta @rect(1,1) at(0,0)\n").unwrap();
    fs::write(dir.join("rota.dsl"), "scene r\ne x @nope\n").unwrap();
    let src = DirSource::open(&dir).unwrap();
    let issues = check_project(&src);
    assert_eq!(issues[0], ProjectIssue::MissingStart("nope".into()));
    assert!(issues.contains(&ProjectIssue::MissingScene {
        from: "a".into(),
        to: "c".into()
    }));
    assert!(issues.contains(&ProjectIssue::MissingEntry {
        from: "a".into(),
        scene: "b".into(),
        at: "zz".into()
    }));
    assert!(issues.contains(&ProjectIssue::UnusedKeep("ghost".into())));
    assert!(issues
        .iter()
        .any(|i| matches!(i, ProjectIssue::BrokenScene { scene, .. } if scene == "rota")));
    assert!(!issues.contains(&ProjectIssue::UnusedKeep("hp".into())));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn change_scene_sets_scene_name() {
    let src = source(
        &[
            ("a", ground("a", "on start -> goto(b)")),
            ("b", ground("b", "")),
        ],
        &[],
    );
    let mut w = load(&src, "a");
    motor_core::step(&mut w, DT);
    let ev = change_scene(&mut w, &src);
    assert_eq!(ev, Some(SimEvent::SceneChanged { scene: "b".into() }));
    assert_eq!(w.logic.scene.as_deref(), Some("b"));
}
