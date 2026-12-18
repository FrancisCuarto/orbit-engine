use motor_core::{
    apply_patch, check_overlaps, get_entity_state, inspect_world_summary, parse_dsl, probe_spatial,
    serialize_dsl, serialize_dsl_filtered, simulate, MotorError, SceneMode, Shape, SimEvent,
};

const DEMO_SCENE: &str = r#"
# Orbit Engine demo scene
scene demo mode=3d bg=#121218
e floor @box(20,1,20) at(0,-0.5,0) col(#2a2a35) +static +col
e player @box(1,2,1) at(0,2,0) col(#4cc9f0) +dyn +col +ctrl_basic
e plat1 @box(4,0.5,2) at(4,1.5,0) col(#f72585) +col +patrol(4,1.5,0..8,1.5,0 v=2.5)
"#;

#[test]
fn parse_and_roundtrip_demo_scene() {
    let world = parse_dsl(DEMO_SCENE).expect("demo scene should parse");
    assert_eq!(world.config.name, "demo");
    assert_eq!(world.config.mode, SceneMode::D3);
    assert_eq!(world.entities.len(), 3);

    let floor = world.get_entity("floor").expect("floor exists");
    assert_eq!(
        floor.shape,
        Shape::Box {
            size: glam::Vec3::new(20.0, 1.0, 20.0)
        }
    );
    assert!(floor.physics.is_static);
    assert!(floor.physics.has_collider);
    assert!(!floor.physics.is_dynamic);

    let player = world.get_entity("player").expect("player exists");
    assert!(player.physics.is_dynamic);
    assert!(player.physics.has_collider);
    assert!(player.controller.is_some());

    let plat1 = world.get_entity("plat1").expect("plat1 exists");
    let patrol = plat1.patrol.expect("plat1 has patrol");
    assert_eq!(patrol.start, glam::Vec3::new(4.0, 1.5, 0.0));
    assert_eq!(patrol.end, glam::Vec3::new(8.0, 1.5, 0.0));
    assert!((patrol.speed - 2.5).abs() < 1e-5);

    // Roundtrip serialization
    let serialized = serialize_dsl(&world);
    let reparsed = parse_dsl(&serialized).expect("re-parse serialized DSL");
    assert_eq!(reparsed.config.name, world.config.name);
    assert_eq!(reparsed.entities.len(), world.entities.len());
    assert_eq!(reparsed.get_entity("plat1").unwrap().patrol, plat1.patrol);

    // Filtered serialization
    let filtered = serialize_dsl_filtered(&world, Some("plat"));
    assert!(filtered.contains("scene demo mode=3d bg=#121218"));
    assert!(filtered.contains("e plat1 "));
    assert!(!filtered.contains("e floor "));
    assert!(!filtered.contains("e player "));
}

#[test]
fn apply_three_patches_e_p_d_and_errors() {
    let mut world = parse_dsl(DEMO_SCENE).unwrap();

    // 1. Add entity (e)
    let res1 = apply_patch(
        &mut world,
        "e goal_pad @box(2,0.5,2) at(6,0.25,0) col(#00ff88) +col +goal",
    )
    .unwrap();
    assert_eq!(res1, "ok: +1");
    assert_eq!(world.entities.len(), 4);
    assert!(world
        .get_entity("goal_pad")
        .unwrap()
        .tags
        .contains(&"goal".to_string()));

    // 2. Patch entity (p): move player, change color, update patrol speed, remove/add tag
    let res2 = apply_patch(
        &mut world,
        "# update player and plat1\np player at(0,3,0) rot(0,45,0) +hero\np plat1 v=4.0",
    )
    .unwrap();
    assert_eq!(res2, "ok: ~2");
    let player = world.get_entity("player").unwrap();
    assert_eq!(player.transform.pos, glam::Vec3::new(0.0, 3.0, 0.0));
    assert_eq!(player.transform.rot, glam::Vec3::new(0.0, 45.0, 0.0));
    assert!(player.tags.contains(&"hero".to_string()));
    assert!((world.get_entity("plat1").unwrap().patrol.unwrap().speed - 4.0).abs() < 1e-5);

    // 3. Delete entity (d)
    let res3 = apply_patch(&mut world, "d goal_pad").unwrap();
    assert_eq!(res3, "ok: -1");
    assert!(world.get_entity("goal_pad").is_none());
    assert_eq!(world.entities.len(), 3);

    // Multi-line batch confirmation
    let batch = apply_patch(
        &mut world,
        "e box2 @box(1,1,1) at(2,1,0) +col\np player -hero\nd box2",
    )
    .unwrap();
    assert_eq!(batch, "ok: +1 ~1 -1");

    // Error cases
    assert!(matches!(
        apply_patch(&mut world, "e player @box(1,1,1) at(0,0,0)"),
        Err(MotorError::DuplicateEntity(ref id)) if id == "player"
    ));
    assert!(matches!(
        apply_patch(&mut world, "p missing at(0,0,0)"),
        Err(MotorError::EntityNotFound(ref id)) if id == "missing"
    ));
    assert!(matches!(
        apply_patch(&mut world, "d missing"),
        Err(MotorError::EntityNotFound(ref id)) if id == "missing"
    ));
    assert!(matches!(
        apply_patch(&mut world, "p player col(not_hex)"),
        Err(MotorError::InvalidColor(_))
    ));
}

#[test]
fn simulate_120_ticks_gravity_grounding_patrol_and_probes() {
    let mut world = parse_dsl(DEMO_SCENE).unwrap();
    let dt = 1.0 / 60.0;

    let events = simulate(&mut world, 120, dt);
    assert_eq!(world.tick, 120);

    // Player started at y=2.0 with height=2.0 (half_extent=1.0), floor top is at y=0.0.
    // After 2 seconds (120 ticks), player must have landed on floor at y=1.0 and be grounded.
    let player = world.get_entity("player").unwrap();
    assert!(
        player.physics.grounded,
        "player should be grounded on floor"
    );
    assert!(
        (player.transform.pos.y - 1.0).abs() < 1e-3,
        "player y should be ~1.0, got {}",
        player.transform.pos.y
    );
    assert!(player.physics.velocity.y.abs() < 1e-3);

    // Overlap event should have been recorded when player hit floor
    assert!(events.iter().any(|ev| matches!(
        ev,
        SimEvent::Overlap { a, b } if (a == "floor" && b == "player") || (a == "player" && b == "floor")
    )));

    // Patrol platform moved from x=4 to x=8 at v=2.5 over 2.0s (distance 4, total travel 5.0 -> bounced back to x=7.0)
    let plat1 = world.get_entity("plat1").unwrap();
    assert!(
        (plat1.transform.pos.x - 7.0).abs() < 1e-2,
        "plat1 should have bounced to x~7.0, got {}",
        plat1.transform.pos.x
    );
    assert!(!plat1.patrol.unwrap().forward);

    // Symbolic probes
    let summary = inspect_world_summary(&world);
    assert!(summary.contains("scene:demo(3d)"));
    assert!(summary.contains("tick:120"));
    assert!(summary.split_whitespace().count() < 150);

    let player_state = get_entity_state(&world, "player").unwrap();
    assert!(player_state.contains("grounded=true"));
    assert!(get_entity_state(&world, "nonexistent").is_none());

    let spatial = probe_spatial(&world);
    assert!(spatial.contains("tick:120 ents:3"));
    assert!(spatial.contains("oob: none"));
    assert!(spatial.contains("player (0,1,0) grounded"));
}

#[test]
fn simulate_goal_reached_out_of_bounds_and_2d_mode() {
    let dsl_2d = r#"
scene platformer mode=2d bg=#101018
e ground @rect(20,2) at(0,-1) +static +col
e hero @circle(0.5) at(0,2) +dyn +col +ctrl_basic
e flag @rect(1,2) at(0,1) +goal
e abyss_orb @circle(0.5) at(10,-49.5) +dyn
"#;

    let mut world = parse_dsl(dsl_2d).unwrap();
    assert_eq!(world.config.mode, SceneMode::D2);

    // Hero falls from y=2 through flag at y=1 onto ground at top y=0 (hero lands at y=0.5).
    // abyss_orb falls from y=-49.5 below -50.0, triggering OutOfBounds.
    let events = simulate(&mut world, 60, 1.0 / 60.0);

    assert!(events.iter().any(|ev| matches!(
        ev,
        SimEvent::GoalReached { entity, goal } if entity == "hero" && goal == "flag"
    )));
    assert!(events.iter().any(|ev| matches!(
        ev,
        SimEvent::OutOfBounds { entity } if entity == "abyss_orb"
    )));

    // Verify check_overlaps detects static overlap if two boxes overlap
    apply_patch(
        &mut world,
        "e box_a @rect(2,2) at(5,5)\ne box_b @rect(2,2) at(5.5,5.5)",
    )
    .unwrap();
    let overlaps = check_overlaps(&world);
    assert!(overlaps.contains(&("box_a".to_string(), "box_b".to_string())));

    let summary = inspect_world_summary(&world);
    assert!(summary.contains("oob:1"));
}
