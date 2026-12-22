//! The demo game `examples/nova`: every scene loads, every image exists, and the parts of
//! the level that need a precise move (spikes, moving platforms, the portal) work. Its Spanish
//! copy `examples/nova-es` is the same game with other names.

use std::path::{Path, PathBuf};

use motor_core::assets::list_png_assets;
use motor_core::project::{check_project, simulate_game, DirSource, SceneSource};
use motor_core::{apply_patch, GameStatus, InputScript, SimEvent, World};

const DT: f32 = 1.0 / 60.0;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/nova")
}

fn spanish_folder() -> PathBuf {
    folder().with_file_name("nova-es")
}

fn game() -> DirSource {
    DirSource::open(&folder()).expect("examples/nova opens")
}

/// Plays `scene` with Nova moved to `(x, y)` (after `patch`), returning the world and events.
fn play_from(
    scene: &str,
    x: f32,
    y: f32,
    patch: &str,
    inputs: &str,
    ticks: u32,
) -> (World, Vec<SimEvent>) {
    let src = game();
    let mut world = src.load(scene).unwrap();
    apply_patch(&mut world, &format!("p nova at({x},{y})\n{patch}")).unwrap();
    let script = InputScript::parse(inputs).unwrap();
    let events = simulate_game(&mut world, ticks, DT, &script, &src);
    (world, events)
}

fn nova(world: &World) -> &motor_core::Entity {
    world.get_entity("nova").expect("Nova is in the scene")
}

fn hp(world: &World) -> u32 {
    nova(world).hp.unwrap().current
}

/// Checks one copy of the game: its scenes, and that every image they use can be drawn.
fn check_copy(folder: &Path, scenes: [&str; 3], swapped_in: [&str; 2]) {
    let src = DirSource::open(folder).unwrap();
    assert!(check_project(&src).is_empty(), "{:?}", check_project(&src));
    assert_eq!(src.project().unwrap().start, scenes[0]);
    let assets = list_png_assets(&folder.join("assets"));
    for scene in scenes {
        let world = src.load(scene).unwrap();
        for e in &world.entities {
            let Some(sprite) = &e.sprite else {
                panic!("{scene}: {} has no image", e.id)
            };
            let info = assets
                .iter()
                .find(|a| a.file == sprite.file)
                .unwrap_or_else(|| panic!("{scene}: {} is missing", sprite.file));
            assert!(info.is_valid(), "{} is not a readable PNG", sprite.file);
            assert_eq!(info.width % sprite.frames, 0, "{} frames", sprite.file);
        }
    }
    // The rules swap in these images while playing.
    for file in swapped_in {
        assert!(
            assets.iter().any(|a| a.file == file && a.is_valid()),
            "{file}"
        );
    }
}

#[test]
fn every_scene_loads_and_every_image_exists() {
    check_copy(
        &folder(),
        ["title", "level1", "ending"],
        ["beacon_on.png", "portal_on.png"],
    );
    check_copy(
        &spanish_folder(),
        ["inicio", "nivel1", "fin"],
        ["baliza_on.png", "portal_on.png"],
    );
}

/// Whoever edits the English scenes has to run `tools/spanish.py` after.
#[test]
fn the_spanish_copy_plays_the_same() {
    let (english, spanish) = (game(), DirSource::open(&spanish_folder()).unwrap());
    for (en, es) in [("title", "inicio"), ("level1", "nivel1"), ("ending", "fin")] {
        let mut a = english.load(en).unwrap();
        let mut b = spanish.load(es).unwrap();
        assert_eq!(a.rules.len(), b.rules.len(), "{en}: run tools/spanish.py");
        let script = InputScript::parse("0-317:right,84-89:jump,168-173:jump").unwrap();
        for ticks in [0, 317] {
            simulate_game(&mut a, ticks, DT, &script, &english);
            simulate_game(&mut b, ticks, DT, &script, &spanish);
            let places = |w: &World| -> Vec<_> {
                let place = |e: &motor_core::Entity| (e.transform.pos, e.hp.map(|h| h.current));
                w.entities.iter().map(place).collect()
            };
            assert_eq!(places(&a), places(&b), "{en}: run tools/spanish.py");
        }
    }
}

#[test]
fn the_title_screen_leads_into_the_level() {
    let src = game();
    let mut world = src.load("title").unwrap();
    let script = InputScript::parse("0-400:right").unwrap();
    let events = simulate_game(&mut world, 400, DT, &script, &src);
    assert!(events.contains(&SimEvent::SceneChanged {
        scene: "level1".into()
    }));
    assert_eq!(world.config.name, "level1");
}

#[test]
fn the_spike_pit_can_be_jumped() {
    let (w, _) = play_from("level1", 46.0, 2.5, "", "0-100:right,20-26:jump", 110);
    assert!(
        nova(&w).transform.pos.x > 53.0,
        "{:?}",
        nova(&w).transform.pos
    );
    assert_eq!(hp(&w), 5);
}

#[test]
fn the_moving_platform_carries_nova_over_the_abyss() {
    let (w, _) = play_from("level1", 71.0, 0.5, "", "0-62:right,0-5:jump", 180);
    let pos = nova(&w).transform.pos;
    assert!(pos.x > 79.0 && (pos.y - 1.5).abs() < 0.05, "{pos:?}");
    assert_eq!(hp(&w), 5);
}

#[test]
fn the_lift_takes_nova_up_to_the_cave() {
    let (w, _) = play_from("level1", 87.5, 2.0, "", "0-30:right,0-5:jump", 200);
    assert!(
        nova(&w).transform.pos.y > 4.5,
        "{:?}",
        nova(&w).transform.pos
    );
    assert_eq!(hp(&w), 5);
}

#[test]
fn falling_into_a_pit_costs_a_heart_and_respawns() {
    let (w, _) = play_from("level1", 66.5, 1.5, "", "0-40:right", 120);
    assert_eq!(hp(&w), 4);
    // Back where she started (a checkpoint would have moved this point).
    assert_eq!(nova(&w).transform.pos.x, 66.5);
}

#[test]
fn checkpoints_light_up_and_become_the_respawn_point() {
    let (w, _) = play_from("level1", 63.0, 1.5, "", "0-30:right", 40);
    let beacon = w.get_entity("beacon1").unwrap();
    assert_eq!(beacon.sprite.as_ref().unwrap().file, "beacon_on.png");
    assert!(
        (nova(&w).spawn.x - 64.665).abs() < 0.01,
        "{:?}",
        nova(&w).spawn
    );
}

#[test]
fn the_third_core_opens_the_portal_and_the_ship_ends_the_game() {
    let (w, events) = play_from(
        "level1",
        199.0,
        2.5,
        "var cores=2 max=3\np core3 at(201,2.6)",
        "0-400:right",
        400,
    );
    assert!(events.contains(&SimEvent::SceneChanged {
        scene: "ending".into()
    }));
    assert_eq!(w.status, GameStatus::Won);
}
