use glam::Vec2;
use motor_core::library::parse_library;
use motor_core::{
    apply_patch, format_ui, parse_dsl, serialize_dsl, serialize_dsl_filtered, ui_level, ui_text,
    validate_ui, UiItem, UiKind, UiPlace, UiScreen,
};

#[test]
fn ui_roundtrip() {
    // All six lines from the design spec example round-trip byte for byte.
    let src = "\
scene isla mode=2d bg=#121218
var monedas=0 max=5
ui marcador text(Monedas: {monedas} de {monedas.max})
ui vida bar(hp) top-right
ui titulo text(La isla del faro) center size=64
ui jugar button(Jugar) -> goto(nivel1)
ui seguir button(Seguir) screen=pause
ui otra button(Otra vez) screen=lost -> restart";

    let world = parse_dsl(src).unwrap();
    let out = serialize_dsl(&world);
    assert_eq!(out, src);
    assert_eq!(parse_dsl(&out).unwrap(), world);

    // Options in another order, and explicit default values, normalize to canonical output and
    // parse into the exact same World.
    let reordered = "\
scene isla mode=2d bg=#121218
var monedas=0 max=5
ui marcador text(  Monedas: {monedas} de {monedas.max}  ) col(#f4f4f8) size=24 top-left
ui vida bar(hp) w=200 size=18 top-right col(#ff4d6d)
ui titulo text(La isla del faro) size=64 center col(#F4F4F8)
ui jugar button(Jugar) w=260 size=24 col(#2f5fd0) center -> goto(nivel1)
ui seguir button(Seguir) screen=pause center
ui otra button(Otra vez) col(#2f5fd0) screen=lost center w=260 size=24 -> restart";

    let w_reordered = parse_dsl(reordered).unwrap();
    assert_eq!(serialize_dsl(&w_reordered), src);
    assert_eq!(w_reordered, world);

    // Accents, ñ, ¿¡, paired parentheses, two consecutive spaces inside text, non-default
    // options, `at(0,0)`, all screens, and multiple button actions.
    let rich = "\
scene s mode=2d bg=#121218
var año=1 max=10
ui saludo text(¿Listo?  ¡Sí, año {año}! (nivel 1)) bottom-left at(0,0) size=32 w=400 col(#ffd166)
ui progreso bar(año) bottom at(-12,8.5) size=24 w=320 col(#00ffaa)
ui ganar text(¡Ganaste!) top screen=won
ui ir button(Ir  (ahora)) right at(10,-20) size=28 w=300 col(#112233) screen=pause -> add(año 1), goto(nivel2)
e saludo @rect(1,1) at(0,0)";

    let w_rich = parse_dsl(rich).unwrap();
    assert_eq!(w_rich.ui[0].at, Some(Vec2::ZERO));
    assert_eq!(w_rich.ui[1].at, Some(Vec2::new(-12.0, 8.5)));
    assert_eq!(serialize_dsl(&w_rich), rich);
    assert_eq!(parse_dsl(&serialize_dsl(&w_rich)).unwrap(), w_rich);

    // All 9 places round-trip cleanly.
    assert_eq!(UiPlace::ALL.len(), 9);
    let place_names: Vec<&str> = UiPlace::ALL.iter().map(|p| p.name()).collect();
    assert_eq!(
        place_names,
        [
            "top-left",
            "top",
            "top-right",
            "left",
            "center",
            "right",
            "bottom-left",
            "bottom",
            "bottom-right",
        ]
    );
    for (i, place) in UiPlace::ALL.into_iter().enumerate() {
        let mut item = UiItem::new(&format!("p{i}"), UiKind::Text("x".into()));
        item.place = place;
        let line = format_ui(&item);
        let parsed = parse_dsl(&format!("scene s mode=2d\n{line}")).unwrap();
        assert_eq!(parsed.ui[0].place, place);
    }

    // Constructors and defaults.
    let txt = UiItem::new("t", UiKind::Text("Hola".into()));
    assert_eq!(txt.place, UiPlace::TopLeft);
    assert_eq!(txt.size(), 24.0);
    assert_eq!(txt.w(), None);
    assert_eq!(txt.screen, UiScreen::Game);
    assert_eq!(format_ui(&txt), "ui t text(Hola)");

    let bar = UiItem::new("b", UiKind::Bar("hp".into()));
    assert_eq!(bar.place, UiPlace::TopLeft);
    assert_eq!(bar.size(), 18.0);
    assert_eq!(bar.w(), Some(200.0));
    assert_eq!(format_ui(&bar), "ui b bar(hp)");

    let btn = UiItem::new(
        "k",
        UiKind::Button {
            text: "Ok".into(),
            actions: vec![],
        },
    );
    assert_eq!(btn.place, UiPlace::Center);
    assert_eq!(btn.size(), 24.0);
    assert_eq!(btn.w(), Some(260.0));
    assert_eq!(
        UiItem::default_place(&UiKind::Text("x".into()), UiScreen::Pause),
        UiPlace::Center
    );
    assert_eq!(
        UiItem::default_place(&UiKind::Bar("hp".into()), UiScreen::Won),
        UiPlace::Center
    );
    assert_eq!(
        UiItem::default_place(&UiKind::Text("x".into()), UiScreen::Lost),
        UiPlace::Center
    );

    // Default colors match the spec (#f4f4f8, #ff4d6d, #2f5fd0).
    let to_hex = motor_core::format_hex_color;
    assert_eq!(to_hex(txt.color()), "#f4f4f8");
    assert_eq!(to_hex(bar.color()), "#ff4d6d");
    assert_eq!(to_hex(btn.color()), "#2f5fd0");
}

#[test]
fn scenes_without_ui_do_not_change() {
    let raw = include_str!("../../../examples/minigame.dsl");
    let world = parse_dsl(raw).unwrap();
    assert!(world.ui.is_empty());
    let serialized = serialize_dsl(&world);
    assert!(!serialized.contains("\nui "), "{serialized}");
    let expected = "\
scene minigame mode=3d bg=#121218
e floor @box(24,1,10) at(0,-0.5,0) col(#2a2a35) +static +col
e player @box(1,2,1) at(-4,3,0) col(#4cc9f0) +dyn +col +ctrl_basic
e plat1 @box(4,0.5,2) at(0,1.5,0) col(#f72585) +col +patrol(0,1.5,0..5,1.5,0 v=2.5)
e goal @sphere(0.8) at(6,1.2,0) col(#ffd166) +static +col +goal
on goal -> win
on oob -> respawn";
    assert_eq!(serialized, expected);
}

#[test]
fn ui_place_in_the_file() {
    // Regardless of input order, `ui` is written after `cam` and before `def`.
    let shuffled = "\
scene s mode=2d bg=#121218
def moneda @circle(0.3)
e h @rect(1,1) at(0,0)
ui marcador text(Monedas: {monedas})
cam c follow=h
input dash=Shift
var monedas=0
on start -> add(monedas 1)";

    let world = parse_dsl(shuffled).unwrap();
    assert_eq!(
        serialize_dsl(&world),
        "\
scene s mode=2d bg=#121218
var monedas=0
input dash=Shift
cam c follow=h
ui marcador text(Monedas: {monedas})
def moneda @circle(0.3)
e h @rect(1,1) at(0,0)
on start -> add(monedas 1)"
    );

    // Filtered views omit `ui`, just like `var`, `input` and `cam`.
    let filtered = serialize_dsl_filtered(&world, Some("h"));
    assert!(!filtered.contains("\nui "), "{filtered}");
    let unfiltered = serialize_dsl_filtered(&world, None);
    assert!(
        unfiltered.contains("\nui marcador text(Monedas: {monedas})"),
        "{unfiltered}"
    );

    // A shared elements file does not allow `ui`.
    assert!(parse_library("elementos.dsl", "ui a text(Hola)\n").is_err());
}

#[test]
fn ui_patches() {
    let mut world = parse_dsl("scene s mode=2d bg=#121218").unwrap();

    // Create variable and UI item in the same patch, `ui` before `var`.
    let res = apply_patch(
        &mut world,
        "ui marcador text(Monedas: {monedas}/{monedas.max})\nui barra bar(monedas)\nvar monedas=0 max=5",
    )
    .unwrap();
    assert_eq!(res, "ok: vars:1 ui:2");
    assert_eq!(world.ui.len(), 2);

    // Create `var` before `ui` works too.
    let res = apply_patch(&mut world, "var puntos=0\nui pts text({puntos})").unwrap();
    assert_eq!(res, "ok: vars:1 ui:1");

    // Replacing `barra` keeps its slot between `marcador` and `pts`.
    let res = apply_patch(&mut world, "ui barra bar(monedas) top-right w=300").unwrap();
    assert_eq!(res, "ok: ui:1");
    let ids: Vec<&str> = world.ui.iter().map(|u| u.id.as_str()).collect();
    assert_eq!(ids, ["marcador", "barra", "pts"]);
    assert_eq!(world.ui[1].place, UiPlace::TopRight);
    assert_eq!(world.ui[1].w(), Some(300.0));

    // Removing an existing item works.
    let res = apply_patch(&mut world, "ui barra none").unwrap();
    assert_eq!(res, "ok: ui:1");
    let ids: Vec<&str> = world.ui.iter().map(|u| u.id.as_str()).collect();
    assert_eq!(ids, ["marcador", "pts"]);

    // Removing a non-existent item fails and leaves world untouched.
    let before = world.clone();
    let err = apply_patch(&mut world, "ui nada none")
        .unwrap_err()
        .to_string();
    assert!(err.contains("ui 'nada':"), "{err}");
    assert_eq!(world, before);

    // A patch with a bad line leaves the world untouched.
    let before = world.clone();
    assert!(apply_patch(&mut world, "ui ok text(Bien)\nui malo text()").is_err());
    assert_eq!(world, before);

    // Removing a variable used by a text fails, names the UI item, and leaves world untouched.
    let before = world.clone();
    let err = apply_patch(&mut world, "var puntos none")
        .unwrap_err()
        .to_string();
    assert!(err.contains("ui 'pts':"), "{err}");
    assert!(err.contains("puntos"), "{err}");
    assert_eq!(world, before);

    // Removing `max` from a variable used with `.max` fails and names the UI item.
    let before = world.clone();
    let err = apply_patch(&mut world, "var monedas=0")
        .unwrap_err()
        .to_string();
    assert!(err.contains("ui 'marcador':"), "{err}");
    assert!(err.contains("max"), "{err}");
    assert_eq!(world, before);

    // Unknown keyword / command errors mention `ui`.
    let kw_err = parse_dsl("scene s\nbogus x").unwrap_err().to_string();
    assert!(kw_err.contains("'ui'"), "{kw_err}");
    let cmd_err = apply_patch(&mut world, "bogus x").unwrap_err().to_string();
    assert!(cmd_err.contains("ui"), "{cmd_err}");
}

#[test]
fn ui_errors() {
    let base = "\
scene s mode=2d
var puntos=0
var monedas=0 max=5
e heroe @rect(1,1) at(0,0) +ctrl_basic";

    let parse_err = |line: &str| {
        parse_dsl(&format!("{base}\n{line}"))
            .unwrap_err()
            .to_string()
    };

    // Empty text (text & button).
    for bad in [
        "ui a text()",
        "ui a text(   )",
        "ui a button() -> restart",
        "ui a button(  ) -> restart",
    ] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'a':"), "{bad} -> {err}");
    }

    // Unclosed / stray braces or empty `{}`.
    for bad in [
        "ui a text(Hola {puntos)",
        "ui a text(Hola puntos})",
        "ui a text(Hola {a{b}})",
        "ui a text(Hola {})",
        "ui a text(Hola {.max})",
        "ui a text(Hola {puntos.min})",
        "ui a button(Ir {puntos) -> restart",
    ] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'a':"), "{bad} -> {err}");
    }

    // Unbalanced parentheses in text.
    assert!(parse_dsl(&format!("{base}\nui a text(hola (1)")).is_err());
    let err = parse_err("ui a text(hola)(mundo)");
    assert!(err.contains("ui 'a':"), "{err}");

    // Variable that does not exist.
    for bad in [
        "ui a text({nadie})",
        "ui a text({nadie.max})",
        "ui a bar(nadie)",
        "ui a button({nadie}) -> restart",
        "ui a button(Ir) -> add(nadie 1)",
    ] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'a':"), "{bad} -> {err}");
        assert!(err.contains("nadie"), "{bad} -> {err}");
    }

    // `.max` or `bar` of a variable without `max`.
    for bad in ["ui a text({puntos.max})", "ui a bar(puntos)"] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'a':"), "{bad} -> {err}");
        assert!(err.contains("max"), "{bad} -> {err}");
    }

    // `size` or `w` out of range.
    for bad in [
        "ui a text(Hola) size=7.9",
        "ui a text(Hola) size=200.1",
        "ui a bar(hp) w=15.9",
        "ui a bar(hp) w=1280.1",
        "ui a button(Ir) size=0 -> restart",
        "ui a button(Ir) w=2000 -> restart",
    ] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'a':"), "{bad} -> {err}");
    }

    // `->` on a text or bar.
    for bad in ["ui a text(Hola) -> win", "ui a bar(hp) -> restart"] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'a':"), "{bad} -> {err}");
    }

    // Button without actions outside `screen=pause`, or empty `->`.
    for bad in [
        "ui jugar button(Jugar)",
        "ui jugar button(Jugar) screen=won",
        "ui jugar button(Jugar) screen=lost",
        "ui jugar button(Jugar) ->",
        "ui jugar button(Jugar) screen=pause ->",
    ] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'jugar':"), "{bad} -> {err}");
    }

    // `other` as target of a button action.
    for bad in [
        "ui jugar button(Jugar) -> destroy(other)",
        "ui jugar button(Jugar) -> hurt(other)",
        "ui jugar button(Jugar) -> heal(other 2)",
        "ui jugar button(Jugar) -> respawn(other)",
        "ui jugar button(Jugar) -> p(other -col)",
    ] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'jugar':"), "{bad} -> {err}");
        assert!(err.contains("a button has no 'other'"), "{bad} -> {err}");
    }

    // `ui x none` outside a patch.
    let err = parse_err("ui x none");
    assert!(err.contains("ui 'x':"), "{err}");
    assert!(err.contains("patches"), "{err}");

    // Duplicate id.
    let err = parse_dsl(&format!("{base}\nui x text(A)\nui x text(B)"))
        .unwrap_err()
        .to_string();
    assert!(err.contains("ui 'x':"), "{err}");
    assert!(err.contains("twice"), "{err}");

    // Duplicate options and invalid options/ids.
    for bad in [
        "ui a text(Hola) top bottom",
        "ui a text(Hola) at(1,2) at(3,4)",
        "ui a text(Hola) size=24 size=24",
        "ui a bar(hp) w=200 w=200",
        "ui a text(Hola) col(#ffffff) col(#000000)",
        "ui a text(Hola) screen=pause screen=won",
        "ui a text(Hola) screen=game",
        "ui a text(Hola) foo=1",
        "ui a bar()",
        "ui a nope(x)",
    ] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'a':"), "{bad} -> {err}");
    }
    assert!(parse_dsl(&format!("{base}\nui")).is_err());
    assert!(parse_dsl(&format!("{base}\nui a")).is_err());
    assert!(parse_dsl(&format!("{base}\nui 1a text(Hola)")).is_err());
    assert!(parse_dsl(&format!("{base}\nui *a text(Hola)")).is_err());

    // Button action referencing missing entity/camera/element fails validation.
    for bad in [
        "ui a button(X) -> destroy(fantasma)",
        "ui a button(X) -> camera(no_cam)",
        "ui a button(X) -> spawn(:no_elem)",
    ] {
        let err = parse_err(bad);
        assert!(err.contains("ui 'a':"), "{bad} -> {err}");
    }

    // Programmatic `validate_ui` checks too.
    let mut w = parse_dsl(base).unwrap();
    w.ui.push(UiItem::new(
        "malo",
        UiKind::Button {
            text: "X".into(),
            actions: vec![],
        },
    ));
    let err = validate_ui(&w).unwrap_err();
    assert!(err.contains("ui 'malo':"), "{err}");
}

#[test]
fn ui_text_values() {
    let mut world = parse_dsl(
        "\
scene s mode=2d
var monedas=2 max=5
var tiempo=12.5000
e heroe @rect(1,1) at(0,0) +ctrl_basic +hp(3)
ui m text(Monedas: {monedas} de {monedas.max} · {tiempo}s · {hp}/{hp.max})
ui v bar(hp)",
    )
    .unwrap();

    // Running values (including decimals formatted like `fmt_f32`).
    world.vars[0].value = 3.0;
    world.vars[1].value = 1.25;
    world.entities[0].hp.as_mut().unwrap().current = 2;

    assert_eq!(
        ui_text(&world, "Monedas: {monedas} de {monedas.max}"),
        "Monedas: 3 de 5"
    );
    assert_eq!(ui_text(&world, "Tiempo: {tiempo}s"), "Tiempo: 1.25s");
    assert_eq!(ui_text(&world, "Vida: {hp}/{hp.max}"), "Vida: 2/3");

    assert_eq!(ui_level(&world, "monedas"), Some((3.0, 5.0)));
    assert_eq!(ui_level(&world, "hp"), Some((2.0, 3.0)));
    assert_eq!(ui_level(&world, "tiempo"), None);
    assert_eq!(ui_level(&world, "nadie"), None);

    // Without a player with health: `{hp}` and `{hp.max}` write 0, `ui_level` is `None`,
    // and `bar(hp)` is still valid.
    let no_hp = parse_dsl(
        "\
scene s mode=2d
var hp=9 max=10
ui t text({hp}/{hp.max})
ui b bar(hp)",
    )
    .unwrap();
    // A scene variable named `hp` is shadowed by player health.
    assert_eq!(ui_text(&no_hp, "{hp}/{hp.max}"), "0/0");
    assert_eq!(ui_level(&no_hp, "hp"), None);
}
