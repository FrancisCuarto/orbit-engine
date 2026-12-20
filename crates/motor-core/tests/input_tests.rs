use motor_core::{
    apply_patch, effective_bindings, has_action, parse_dsl, serialize_dsl, RuleEvent,
};

const HEAD: &str = "scene s mode=2d bg=#121218";

fn keys(world: &motor_core::World, action: &str) -> Vec<String> {
    effective_bindings(world)
        .into_iter()
        .find(|(a, _)| a == action)
        .map(|(_, k)| k)
        .unwrap_or_default()
}

#[test]
fn round_trips_input_lines() {
    let src =
        format!("{HEAD}\nvar n=0\ninput dash=Shift,PadB\ninput jump=Enter\ne a @rect(1,1) at(0,0)");
    let world = parse_dsl(&src).unwrap();
    assert_eq!(serialize_dsl(&world), src);
    assert_eq!(parse_dsl(&serialize_dsl(&world)).unwrap(), world);
}

#[test]
fn input_lines_are_written_after_vars_wherever_they_were() {
    let src = format!("{HEAD}\ne a @rect(1,1) at(0,0)\ninput dash=Shift\nvar n=0");
    let world = parse_dsl(&src).unwrap();
    assert_eq!(
        serialize_dsl(&world),
        format!("{HEAD}\nvar n=0\ninput dash=Shift\ne a @rect(1,1) at(0,0)")
    );
}

#[test]
fn lowercase_key_is_canonical() {
    let world = parse_dsl(&format!("{HEAD}\ninput dash=shift,pada,mouseleft")).unwrap();
    assert_eq!(keys(&world, "dash"), ["Shift", "PadA", "MouseLeft"]);
    assert!(serialize_dsl(&world).contains("input dash=Shift,PadA,MouseLeft"));
}

#[test]
fn unknown_key_errors() {
    let err = parse_dsl(&format!("{HEAD}\ninput dash=Foo")).unwrap_err();
    assert!(err.to_string().contains("unknown key 'Foo'"), "{err}");
}

#[test]
fn bad_input_lines_error() {
    for line in [
        "input dash=Shift\ninput dash=J",
        "input 1dash=Shift",
        "input dash",
        "input dash=",
        "input dash=Shift extra",
    ] {
        assert!(parse_dsl(&format!("{HEAD}\n{line}")).is_err(), "{line}");
    }
}

#[test]
fn builtin_override_replaces_keys() {
    let plain = parse_dsl(HEAD).unwrap();
    assert_eq!(keys(&plain, "jump"), ["Space", "PadA"]);
    assert_eq!(keys(&plain, "left"), ["A", "Left", "PadLeft", "StickLeft"]);
    let world = parse_dsl(&format!("{HEAD}\ninput jump=Enter")).unwrap();
    assert_eq!(keys(&world, "jump"), ["Enter"]);
}

#[test]
fn custom_actions_follow_builtins() {
    let world = parse_dsl(&format!("{HEAD}\ninput zoom=Z\ninput dash=Shift")).unwrap();
    let names: Vec<String> = effective_bindings(&world)
        .into_iter()
        .map(|(a, _)| a)
        .collect();
    assert_eq!(
        names,
        ["left", "right", "fwd", "back", "jump", "attack", "interact", "pause", "zoom", "dash"]
    );
    assert!(has_action(&world, "dash"));
    assert!(has_action(&world, "pause"));
    assert!(!has_action(&world, "dsah"));
}

#[test]
fn patch_input_upserts_in_place() {
    let mut world = parse_dsl(&format!("{HEAD}\ninput a=A\ninput b=B")).unwrap();
    let out = apply_patch(&mut world, "input a=Z,PadA\ninput c=C").unwrap();
    assert!(out.contains("inputs:2"), "{out}");
    assert!(serialize_dsl(&world).ends_with("input a=Z,PadA\ninput b=B\ninput c=C"));
}

#[test]
fn patch_empty_removes_custom_and_resets_builtin() {
    let mut world = parse_dsl(&format!("{HEAD}\ninput dash=Shift\ninput jump=Enter")).unwrap();
    apply_patch(&mut world, "input dash=\ninput jump=").unwrap();
    assert!(world.inputs.is_empty());
    assert_eq!(keys(&world, "jump"), ["Space", "PadA"]);
    // Resetting a built-in that was never changed is fine and writes nothing.
    apply_patch(&mut world, "input pause=").unwrap();
    assert_eq!(serialize_dsl(&world), HEAD);
    // A custom action that does not exist cannot be removed.
    assert!(apply_patch(&mut world, "input nada=").is_err());
}

#[test]
fn patch_cannot_remove_action_used_by_rule() {
    let src = format!("{HEAD}\nvar n=0\ninput dash=Shift\non press(dash) -> add(n 1)");
    let mut world = parse_dsl(&src).unwrap();
    let before = world.clone();
    let err = apply_patch(&mut world, "input dash=").unwrap_err();
    assert!(err.to_string().contains("dash"), "{err}");
    assert_eq!(world, before);
}

#[test]
fn press_rule_needs_existing_action() {
    let err = parse_dsl(&format!("{HEAD}\nvar n=0\non press(dash) -> add(n 1)")).unwrap_err();
    assert!(
        err.to_string().contains("action 'dash' does not exist"),
        "{err}"
    );
    // Built-in actions need no input line.
    assert!(parse_dsl(&format!("{HEAD}\non press(pause) -> lose")).is_ok());
}

#[test]
fn press_rule_round_trips() {
    let src = format!("{HEAD}\nvar n=0\ninput dash=Shift\non press(dash) -> add(n 1)");
    let world = parse_dsl(&src).unwrap();
    assert_eq!(world.rules[0].event, RuleEvent::Press("dash".to_string()));
    assert_eq!(serialize_dsl(&world), src);
}
