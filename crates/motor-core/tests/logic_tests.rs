use motor_core::{apply_patch, parse_dsl, serialize_dsl, Health, RuleAction, RuleEvent, World};

/// `world` survives serialize → parse unchanged (after one canonical pass, since the
/// default background color is not exactly representable as hex).
fn assert_roundtrip(world: &World) {
    let once = parse_dsl(&serialize_dsl(world)).unwrap();
    let twice = parse_dsl(&serialize_dsl(&once)).unwrap();
    assert_eq!(twice, once);
    assert_eq!(serialize_dsl(&once), serialize_dsl(world));
}

#[test]
fn vars_roundtrip_in_canonical_order() {
    let src = "scene s mode=2d\non goal -> win\nvar llaves=0 max=3\nvar monedas=0\ne a @rect(1,1) at(0,0)";
    let world = parse_dsl(src).unwrap();
    let out = serialize_dsl(&world);
    assert_eq!(
        out,
        "scene s mode=2d bg=#121218\nvar llaves=0 max=3\nvar monedas=0\ne a @rect(1,1) at(0,0)\non goal -> win"
    );
    assert_roundtrip(&world);
    assert_eq!(world.var("monedas").unwrap().value, 0.0);
    assert_eq!(world.var("llaves").unwrap().max, Some(3.0));
}

#[test]
fn duplicate_var_in_file_is_an_error() {
    assert!(parse_dsl("scene s\nvar a=1\nvar a=2").is_err());
}

#[test]
fn var_patch_sets_and_removes() {
    let mut w = parse_dsl("scene s mode=2d").unwrap();
    apply_patch(&mut w, "var vida=3 max=5").unwrap();
    let v = w.var("vida").unwrap();
    assert_eq!((v.initial, v.value, v.max), (3.0, 3.0, Some(5.0)));

    apply_patch(&mut w, "var vida=4").unwrap();
    let v = w.var("vida").unwrap();
    assert_eq!((v.initial, v.value, v.max), (4.0, 4.0, None));
    assert_eq!(w.vars.len(), 1);

    apply_patch(&mut w, "var vida none").unwrap();
    assert!(w.var("vida").is_none());

    assert!(apply_patch(&mut w, "var 1x=2").is_err());
    assert!(apply_patch(&mut w, "var vida=abc").is_err());
    assert!(apply_patch(&mut w, "var vida=1 tope=2").is_err());
    assert!(apply_patch(&mut w, "var niños=1").is_ok());
}

#[test]
fn hp_on_entity_def_and_copy() {
    let mut w = parse_dsl(
        "scene s mode=2d\ndef heroe @rect(1,1) +hp(3)\ne h :heroe at(0,0)\ne h2 :heroe at(1,0) +hp(5)",
    )
    .unwrap();
    assert_eq!(
        w.get_entity("h").unwrap().hp,
        Some(Health {
            max: 3,
            current: 3,
            invuln: 0
        })
    );
    let out = serialize_dsl(&w);
    assert!(out.contains("def heroe @rect(1,1) +hp(3)"), "{out}");
    assert!(out.contains("e h :heroe at(0,0)\n"), "{out}");
    assert!(out.contains("e h2 :heroe at(1,0) +hp(5)"), "{out}");

    apply_patch(&mut w, "p h -hp").unwrap();
    assert!(serialize_dsl(&w).contains("e h :heroe at(0,0) -hp"));
    assert_roundtrip(&w);

    assert!(apply_patch(&mut w, "p h +hp(0)").is_err());
    assert!(apply_patch(&mut w, "p h +hp(x)").is_err());
}

#[test]
fn hp_serializes_after_controller_before_patrol() {
    let w = parse_dsl(
        "scene s mode=2d\ne p @rect(1,1) at(0,0) +ctrl_basic +hp(2) +patrol(0,0,0..2,0,0 v=1)",
    )
    .unwrap();
    let out = serialize_dsl(&w);
    assert!(
        out.contains("+ctrl_basic +hp(2) +patrol("),
        "hp goes between ctrl_basic and patrol: {out}"
    );
    assert_roundtrip(&w);
}

const RULES_BASE: &str = "scene s mode=2d\nvar monedas=0\ndef heroe @rect(1,1)\ndef moneda @circle(0.3)\ne viejo @rect(1,1) at(3,0)\ne puerta @rect(1,2) at(8,1) +col";

fn with_rule(line: &str) -> String {
    format!("{RULES_BASE}\n{line}")
}

#[test]
fn all_rule_forms_roundtrip() {
    for line in [
        "on start -> set(monedas 0)",
        "on touch(:heroe :moneda) -> destroy(other), add(monedas 1)",
        "on touch(:heroe +pinchos) -> hurt(self)",
        "on touch(viejo +pinchos) -> hurt(self 2)",
        "on interact(:heroe viejo) -> heal(self)",
        "on var(monedas>=5) -> p(puerta -col)",
        "on var(monedas!=2) -> win",
        "on var(monedas<1.5) -> lose",
        "on timer(2.5) -> lose",
        "on every(10) -> spawn(:moneda at(4,3))",
        "on every(0.5) -> spawn(:moneda)",
        "on dead(:heroe) -> respawn(self)",
        "on goal -> win",
        "on oob -> respawn",
    ] {
        let src = with_rule(line);
        let world = parse_dsl(&src).unwrap_or_else(|e| panic!("{line}: {e}"));
        let out = serialize_dsl(&world);
        assert!(
            out.ends_with(&format!("\n{line}")),
            "{line} serialized as:\n{out}"
        );
        assert_roundtrip(&world);
    }
}

#[test]
fn patch_action_roundtrips() {
    let line = "on var(monedas>=1) -> p(puerta col(#00ff00) -col), add(monedas -1)";
    let world = parse_dsl(&with_rule(line)).unwrap();
    assert_eq!(world.rules.len(), 1);
    assert_eq!(world.rules[0].actions.len(), 2);
    assert!(serialize_dsl(&world).ends_with(line));
    assert_roundtrip(&world);
}

#[test]
fn legacy_rule_replaced_not_duplicated() {
    let mut w = parse_dsl(RULES_BASE).unwrap();
    apply_patch(&mut w, "on goal -> win").unwrap();
    apply_patch(&mut w, "on goal -> lose").unwrap();
    assert_eq!(w.rules.len(), 1);
    assert_eq!(w.rules[0].actions, vec![RuleAction::Lose]);

    apply_patch(&mut w, "on touch(:heroe :moneda) -> win").unwrap();
    apply_patch(&mut w, "on touch(:heroe :moneda) -> lose, add(monedas 1)").unwrap();
    assert_eq!(w.rules.len(), 2);
    apply_patch(&mut w, "on touch(:heroe :moneda) -> none").unwrap();
    assert_eq!(w.rules.len(), 1);
    assert_eq!(w.rules[0].event, RuleEvent::Goal);
}

#[test]
fn rule_references_are_checked() {
    for bad in [
        "on var(nada>1) -> win",
        "on start -> add(nada 1)",
        "on start -> spawn(:nadie)",
        "on touch(:nadie :moneda) -> win",
        "on start -> destroy(fantasma)",
        "on touch(+cualquiera fantasma) -> win",
        "on start -> p(fantasma -col)",
    ] {
        let mut w = parse_dsl(RULES_BASE).unwrap();
        let before = w.clone();
        assert!(apply_patch(&mut w, bad).is_err(), "{bad} should fail");
        assert_eq!(w, before, "{bad} left the world untouched");
        assert!(
            parse_dsl(&with_rule(bad)).is_err(),
            "{bad} fails in files too"
        );
    }
    let mut w = parse_dsl(RULES_BASE).unwrap();
    apply_patch(&mut w, "on touch(+cualquiera +otra) -> win").unwrap();
    // A patch may declare a variable after the rule that uses it.
    apply_patch(&mut w, "on start -> add(vidas 1)\nvar vidas=3").unwrap();
}

#[test]
fn cannot_delete_what_a_rule_uses() {
    let mut w = parse_dsl(&with_rule(
        "on var(monedas>=5) -> win\non touch(:moneda viejo) -> win",
    ))
    .unwrap();
    let err = apply_patch(&mut w, "var monedas none")
        .unwrap_err()
        .to_string();
    assert!(err.contains("on var(monedas>=5)"), "{err}");
    let err = apply_patch(&mut w, "d :moneda").unwrap_err().to_string();
    assert!(err.contains("on touch(:moneda viejo)"), "{err}");
    let err = apply_patch(&mut w, "d viejo").unwrap_err().to_string();
    assert!(err.contains("on touch(:moneda viejo)"), "{err}");
}

#[test]
fn bad_rule_syntax_errors() {
    for bad in [
        "on touch(:heroe) -> win",
        "on var(monedas~5) -> win",
        "on timer(0) -> win",
        "on every(-1) -> win",
        "on goal -> fly",
        "on goal ->",
        "on goal win",
        "on start -> hurt(self 0)",
        "on start -> destroy()",
        "on start -> win,, lose",
        "on start -> set(monedas)",
    ] {
        assert!(parse_dsl(&with_rule(bad)).is_err(), "{bad} should fail");
    }
}

#[test]
fn save_load_actions_roundtrip() {
    let src = "scene s mode=2d bg=#121218\non goal -> save\non start -> save(2), load(auto)\non oob -> respawn, load";
    let world = parse_dsl(src).unwrap();
    let out = serialize_dsl(&world);
    assert!(out.contains("on goal -> save\n"), "{out}");
    assert!(out.contains("save(2), load(auto)"), "{out}");
    assert!(out.contains("respawn, load"), "{out}");
    assert_eq!(parse_dsl(&out).unwrap(), world);
    assert_roundtrip(&world);

    let explicit_default =
        parse_dsl("scene s mode=2d bg=#121218\non goal -> save(1)\non oob -> load(1)").unwrap();
    let out_default = serialize_dsl(&explicit_default);
    assert!(out_default.contains("on goal -> save\n"), "{out_default}");
    assert!(out_default.contains("on oob -> load"), "{out_default}");
    assert!(!out_default.contains("save(1)"), "{out_default}");
    assert!(!out_default.contains("load(1)"), "{out_default}");
    assert_eq!(parse_dsl(&out_default).unwrap(), explicit_default);
}

#[test]
fn bad_slot_is_parse_error() {
    for bad in [
        "on goal -> save(../x)",
        "on goal -> load(a b)",
        "on goal -> save()",
        "on goal -> load()",
        "on goal -> save(a/b)",
    ] {
        assert!(parse_dsl(&with_rule(bad)).is_err(), "{bad} should fail");
    }
}

#[test]
fn summary_shows_vars_and_entity_hp() {
    let mut w =
        parse_dsl("scene s mode=2d\nvar monedas=2\nvar vida=3\ne heroe @rect(1,1) at(0,0) +hp(3)")
            .unwrap();
    let summary = motor_core::inspect_world_summary(&w);
    assert!(summary.contains(" vars:monedas=2,vida=3"), "{summary}");
    assert!(!motor_core::inspect_world_summary(&parse_dsl("scene s").unwrap()).contains("vars:"));

    w.entities[0].hp = Some(Health {
        max: 3,
        current: 2,
        invuln: 10,
    });
    let state = motor_core::get_entity_state(&w, "heroe").unwrap();
    assert!(state.contains(" hp=2/3"), "{state}");
    assert!(state.contains(" invuln"), "{state}");
}
