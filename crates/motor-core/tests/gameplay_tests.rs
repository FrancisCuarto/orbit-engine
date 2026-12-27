use glam::Vec3;
use motor_core::assets::{list_model_assets, list_png_assets, missing_sounds};
use motor_core::project::{simulate_game_with_saves, DirSource, SceneSource};
use motor_core::{
    apply_patch, check_overlaps, format_shape, parse_dsl, serialize_dsl, simulate,
    simulate_with_inputs, step, GameStatus, InputScript, InputState, MemSaves, Shape, SimEvent,
};

const MINIGAME: &str = include_str!("../../../examples/minigame.dsl");

/// Winning input for `examples/sprites/escena.dsl` (also quoted in the README).
const SPRITES_SCRIPT: &str = "0-300:right,15:jump";

#[test]
fn sprites_example_is_valid_and_winnable() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sprites");
    let text = std::fs::read_to_string(dir.join("escena.dsl")).expect("example scene exists");
    let mut world = parse_dsl(&text).unwrap();

    assert!(world.elements.len() >= 4, "example defines its elements");
    assert!(
        world.entities.iter().all(|e| e.element.is_some()),
        "every entity in the example is a copy of an element"
    );

    let assets = list_png_assets(&dir.join("assets"));
    let sprites: Vec<_> = world
        .entities
        .iter()
        .filter_map(|e| e.sprite.as_ref())
        .collect();
    assert!(
        sprites.len() >= 3,
        "example shows hero, bat and coin images"
    );
    for sprite in sprites {
        let info = assets
            .iter()
            .find(|a| a.file == sprite.file)
            .unwrap_or_else(|| panic!("{} missing from examples/sprites/assets", sprite.file));
        assert!(info.is_valid(), "{} is not a readable PNG", sprite.file);
        assert_eq!(
            info.width % sprite.frames,
            0,
            "{} frames split evenly",
            sprite.file
        );
    }

    let script = InputScript::parse(SPRITES_SCRIPT).unwrap();
    simulate_with_inputs(&mut world, 900, 1.0 / 60.0, &script);
    assert_eq!(world.status, GameStatus::Won);
}

/// Winning input for `examples/sonido/proyecto.orbit` (also quoted in the README).
const SOUND_SCRIPT: &str = "0-899:right,45:jump";

#[test]
fn sound_example_is_valid_and_winnable() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sonido");
    let src = DirSource::open(&dir).unwrap();
    for scene in ["nivel1", "nivel2"] {
        let world = src.load(scene).unwrap();
        assert_eq!(
            serialize_dsl(&parse_dsl(&serialize_dsl(&world)).unwrap()),
            serialize_dsl(&world)
        );
        assert!(world.config.music.is_some(), "{scene}");
        assert_eq!(missing_sounds(&world, &dir.join("assets")), [""; 0]);
    }

    let mut world = src.load("nivel1").unwrap();
    let script = InputScript::parse(SOUND_SCRIPT).unwrap();
    let events = simulate_game_with_saves(
        &mut world,
        900,
        1.0 / 60.0,
        &script,
        &src,
        &mut MemSaves::default(),
    );
    assert_eq!(world.status, GameStatus::Won);
    assert_eq!(world.config.name, "nivel2");
    for wanted in ["salto.wav", "caida.wav", "golpe.wav", "moneda.wav"] {
        let heard = |e: &SimEvent| matches!(e, SimEvent::Sound { file, .. } if file == wanted);
        assert!(events.iter().any(heard), "{wanted}");
    }
}

/// Winning input for `examples/modelos/escena.dsl` (also quoted in the README).
const MODELS_SCRIPT: &str = "0-300:right";

#[test]
fn models_example_is_valid_and_winnable() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/modelos");
    let text = std::fs::read_to_string(dir.join("escena.dsl")).expect("example scene exists");
    let mut world = parse_dsl(&text).unwrap();
    assert_eq!(
        serialize_dsl(&parse_dsl(&serialize_dsl(&world)).unwrap()),
        serialize_dsl(&world)
    );

    let models = list_model_assets(&dir.join("assets"));
    let used: Vec<_> = world
        .entities
        .iter()
        .filter_map(|e| e.model.as_ref())
        .collect();
    assert!(
        used.len() >= 4,
        "example shows house, trees and coin models"
    );
    for model in used {
        let info = models
            .iter()
            .find(|a| a.file == model.file)
            .unwrap_or_else(|| panic!("{} missing from examples/modelos/assets", model.file));
        assert!(info.is_valid(), "{} is not a readable GLB", model.file);
    }

    let script = InputScript::parse(MODELS_SCRIPT).unwrap();
    simulate_with_inputs(&mut world, 900, 1.0 / 60.0, &script);
    assert_eq!(world.status, GameStatus::Won);
}

#[test]
fn failed_patch_leaves_world_untouched() {
    let mut world = parse_dsl(MINIGAME).unwrap();
    let before = world.clone();

    let err = apply_patch(
        &mut world,
        "e extra @box(1,1,1) at(0,0,0)\np plat1 v=9\np missing at(0,0,0)",
    );
    assert!(err.is_err());
    assert_eq!(world, before, "partial patch must not leak into the world");

    // Same within a single `p` line: first token valid, second invalid.
    assert!(apply_patch(&mut world, "p player at(9,9,9) col(nope)").is_err());
    assert_eq!(world, before);
}

#[test]
fn minigame_is_winnable_with_scripted_input() {
    let mut world = parse_dsl(MINIGAME).unwrap();
    let script = InputScript::parse("0-500:right,60-70:jump").unwrap();
    let events = simulate_with_inputs(&mut world, 600, 1.0 / 60.0, &script);

    assert_eq!(world.status, GameStatus::Won);
    assert!(events.contains(&SimEvent::GameOver {
        status: GameStatus::Won
    }));
    assert!(
        world.tick < 600,
        "simulation should stop once the game is won"
    );
    assert!(
        world.input.is_idle(),
        "scripted input is cleared afterwards"
    );
}

#[test]
fn without_input_the_player_stays_put() {
    let mut world = parse_dsl(MINIGAME).unwrap();
    simulate(&mut world, 300, 1.0 / 60.0);
    assert_eq!(world.status, GameStatus::Playing);
    let player = world.get_entity("player").unwrap();
    assert!((player.transform.pos.x - -4.0).abs() < 1e-3);
}

#[test]
fn jump_only_when_grounded() {
    let mut world = parse_dsl(
        "scene j\ne floor @box(10,1,10) at(0,-0.5,0) +static +col\ne p @box(1,1,1) at(0,0.5,0) +dyn +col +ctrl_basic",
    )
    .unwrap();
    simulate(&mut world, 5, 1.0 / 60.0);
    assert!(world.get_entity("p").unwrap().physics.grounded);

    world.input = InputState::default();
    world.input.press("jump");
    step(&mut world, 1.0 / 60.0);
    let vy = world.get_entity("p").unwrap().physics.velocity.y;
    assert!(vy > 6.0, "jump should launch upwards, got vy={vy}");

    // Still holding jump mid-air must not re-launch.
    step(&mut world, 1.0 / 60.0);
    let vy2 = world.get_entity("p").unwrap().physics.velocity.y;
    assert!(vy2 < vy);
}

#[test]
fn hazard_respawns_and_oob_loses() {
    let src = "scene r
e floor @box(20,1,4) at(0,-0.5,0) +static +col
e p @box(1,1,1) at(-3,0.5,0) +dyn +col +ctrl_basic
e spikes @box(1,1,4) at(0,0.5,0) +hazard
on hazard -> respawn
on oob -> lose";
    let mut world = parse_dsl(src).unwrap();
    let script = InputScript::parse("0-120:right").unwrap();
    let events = simulate_with_inputs(&mut world, 60, 1.0 / 60.0, &script);
    assert!(events.contains(&SimEvent::Respawned { entity: "p".into() }));
    assert_eq!(world.status, GameStatus::Playing);

    apply_patch(&mut world, "d floor").unwrap();
    simulate(&mut world, 600, 1.0 / 60.0);
    assert_eq!(world.status, GameStatus::Lost);
}

#[test]
fn rules_roundtrip_and_can_be_removed_by_patch() {
    let mut world = parse_dsl(MINIGAME).unwrap();
    let dsl = serialize_dsl(&world);
    assert!(dsl.contains("on goal -> win"));
    assert_eq!(parse_dsl(&dsl).unwrap().rules, world.rules);

    assert_eq!(
        apply_patch(&mut world, "on goal -> none").unwrap(),
        "ok: rules:1"
    );
    assert!(!serialize_dsl(&world).contains("on goal"));
    assert!(apply_patch(&mut world, "on goal -> explode").is_err());
}

#[test]
fn rider_is_carried_by_moving_platform() {
    let src = "scene c
e plat @box(4,0.5,2) at(0,0,0) +col +patrol(0,0,0..10,0,0 v=2)
e rider @box(1,1,1) at(0,0.75,0) +dyn +col";
    let mut world = parse_dsl(src).unwrap();
    simulate(&mut world, 60, 1.0 / 60.0);
    let plat_x = world.get_entity("plat").unwrap().transform.pos.x;
    let rider = world.get_entity("rider").unwrap();
    assert!(plat_x > 1.5);
    assert!(
        (rider.transform.pos.x - plat_x).abs() < 0.1,
        "rider x={} should follow platform x={plat_x}",
        rider.transform.pos.x
    );
    assert!(rider.physics.grounded);
}

#[test]
fn rotated_box_aabb_encloses_rotation() {
    let world = parse_dsl("scene r\ne bar @box(4,0.5,1) at(0,0,0) rot(0,0,90)").unwrap();
    let (min, max) = world.get_entity("bar").unwrap().aabb();
    let size = max - min;
    assert!(
        (size.x - 0.5).abs() < 1e-4 && (size.y - 4.0).abs() < 1e-4,
        "{size:?}"
    );
}

#[test]
fn broadphase_matches_brute_force() {
    let mut src = String::from("scene b mode=3d\n");
    for i in 0..60 {
        let x = (i * 37 % 23) as f32 * 0.7;
        let y = (i * 11 % 7) as f32 * 0.9;
        let z = (i % 3) as f32;
        src.push_str(&format!("e n{i} @box(1.5,1,1.2) at({x},{y},{z})\n"));
    }
    let world = parse_dsl(&src).unwrap();

    let mut brute = Vec::new();
    for i in 0..world.entities.len() {
        for j in (i + 1)..world.entities.len() {
            let (amin, amax) = world.entities[i].aabb();
            let (bmin, bmax) = world.entities[j].aabb();
            let o: Vec3 = amax.min(bmax) - amin.max(bmin);
            if o.x > 0.0 && o.y > 0.0 && o.z > 0.0 {
                brute.push((world.entities[i].id.clone(), world.entities[j].id.clone()));
            }
        }
    }
    assert!(!brute.is_empty());
    assert_eq!(check_overlaps(&world), brute);
}

#[test]
fn input_script_parsing() {
    let s = InputScript::parse("0-2:right, 1:jump+left").unwrap();
    assert!(s.at(0).is_held("right") && !s.at(0).is_held("jump"));
    let t1 = s.at(1);
    assert!(t1.is_held("right") && t1.is_held("jump") && t1.is_held("left"));
    assert!(s.at(3).is_idle());
    // Any action name parses; `check_script_actions` rejects the ones a scene lacks.
    assert!(InputScript::parse("0-2:fly").is_ok());
    assert!(InputScript::parse("0-2:f ly").is_err());
    assert!(InputScript::parse("5-2:left").is_err());
    assert!(InputScript::parse("abc").is_err());
}

#[test]
fn patch_can_change_shape() {
    let mut world = parse_dsl(MINIGAME).unwrap();
    apply_patch(&mut world, "p goal @box(1,1,1)").unwrap();
    assert_eq!(
        world.get_entity("goal").unwrap().shape,
        Shape::Box { size: Vec3::ONE }
    );

    let before = world.clone();
    assert!(apply_patch(&mut world, "p goal @cone(1)").is_err());
    assert_eq!(world, before);

    assert_eq!(format_shape(&Shape::Sphere { radius: 0.5 }), "@sphere(0.5)");
}

/// Winning inputs for `examples/camaras/`: the 3D one waits at the plate while the lighthouse is
/// shown.
#[test]
fn camera_examples_are_valid_and_winnable() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/camaras");
    let play = |file: &str, script: &str| {
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        let mut world = parse_dsl(&text).unwrap();
        assert_eq!(parse_dsl(&serialize_dsl(&world)).unwrap(), world);
        let script = InputScript::parse(script).unwrap();
        let events = simulate_with_inputs(&mut world, 600, 1.0 / 60.0, &script);
        assert_eq!(world.status, GameStatus::Won, "{file}");
        events
    };
    let events = play("escena.dsl", "0-70:right,310-600:right");
    let cameras: Vec<&str> = events
        .iter()
        .filter_map(|e| match e {
            SimEvent::CameraChanged { camera, .. } => Some(camera.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(cameras, ["faro", "principal"]);
    assert!(events.iter().any(|e| matches!(e, SimEvent::Shake { .. })));
    play("lateral.dsl", "0-600:right");
}
