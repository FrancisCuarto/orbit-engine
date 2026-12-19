use motor_core::{apply_patch, parse_dsl, serialize_dsl, Health, World};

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
