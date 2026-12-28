use std::fs;
use std::path::PathBuf;

use glam::Vec2;
use motor_core::assets::{asset_refs, missing_sounds};
use motor_core::library::parse_library;
use motor_core::project::{
    check_project, press_button, simulate_game, simulate_game_with_saves, DirSource, MemSource,
    ProjectIssue, SceneSource,
};
use motor_core::{
    apply_patch, button_now, check_script_actions, format_ui, parse_dsl, save_scene_of, screen_of,
    serialize_dsl, serialize_dsl_filtered, simulate_with_inputs, step, ui_level, ui_text,
    validate_ui, GameStatus, GotoRequest, InputScript, MemSaves, SaveStore, SimEvent, UiItem,
    UiKind, UiPlace, UiScreen, World, AUTOSAVE_SLOT,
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

const DT: f32 = 1.0 / 60.0;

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
    let dir = std::env::temp_dir().join(format!("orbit_ui_test_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn buttons_run_actions() {
    let dsl = "\
scene s mode=2d
var a=0
var b=1
var muertes=0
e suelo @rect(20,1) at(0,0) +static +col
e heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic +hp(2)
ui ops button(Ops) -> set(a 5), add(b 2), hurt(self)
ui matar button(Matar) -> hurt(self 2)
ui ganar button(Ganar) -> win
on dead(heroe) -> add(muertes 1)";

    let src = MemSource::default();
    let mut saves = MemSaves::default();
    let mut w = parse_dsl(dsl).unwrap();

    // `set`, `add` and `hurt(self)` run and `Clicked` comes first.
    let ops = w.ui("ops").unwrap().clone();
    let ev = press_button(&mut w, &ops, &src, &mut saves);
    assert_eq!(
        ev.first(),
        Some(&SimEvent::Clicked {
            button: "ops".into()
        })
    );
    assert_eq!(w.var("a").unwrap().value, 5.0);
    assert_eq!(w.var("b").unwrap().value, 3.0);
    assert_eq!(w.get_entity("heroe").unwrap().hp.unwrap().current, 1);
    assert!(ev.contains(&SimEvent::Hurt {
        entity: "heroe".into(),
        hp: 1,
        max: 2,
    }));

    // Death caused by a button fires `dead(...)` on the next tick.
    let mut w2 = parse_dsl(dsl).unwrap();
    let matar = w2.ui("matar").unwrap().clone();
    let ev = press_button(&mut w2, &matar, &src, &mut saves);
    assert_eq!(
        ev.first(),
        Some(&SimEvent::Clicked {
            button: "matar".into()
        })
    );
    assert_eq!(w2.get_entity("heroe").unwrap().hp.unwrap().current, 0);
    assert!(ev.contains(&SimEvent::Dead {
        entity: "heroe".into()
    }));
    assert_eq!(w2.var("muertes").unwrap().value, 0.0);
    assert!(w2.logic.pending_dead.contains(&"heroe".to_string()));
    step(&mut w2, DT);
    assert_eq!(w2.var("muertes").unwrap().value, 1.0);

    // `win` from a button ends the game.
    let mut w3 = parse_dsl(dsl).unwrap();
    let ganar = w3.ui("ganar").unwrap().clone();
    let ev = press_button(&mut w3, &ganar, &src, &mut saves);
    assert_eq!(w3.status, GameStatus::Won);
    assert_eq!(
        ev,
        vec![
            SimEvent::Clicked {
                button: "ganar".into()
            },
            SimEvent::GameOver {
                status: GameStatus::Won
            },
        ]
    );

    // `self` without a player emits `ActionFailed` with `button <id>`.
    let mut no_player =
        parse_dsl("scene s mode=2d\nui golpe button(Golpe) -> hurt(self)\n").unwrap();
    let golpe = no_player.ui("golpe").unwrap().clone();
    let ev = press_button(&mut no_player, &golpe, &src, &mut saves);
    assert_eq!(
        ev.first(),
        Some(&SimEvent::Clicked {
            button: "golpe".into()
        })
    );
    assert!(
        ev.iter()
            .any(|e| matches!(e, SimEvent::ActionFailed { rule, .. } if rule == "button golpe")),
        "{ev:?}"
    );
}

#[test]
fn a_menu_and_back() {
    let src = mem_source(
        &[
            (
                "menu",
                "scene menu mode=2d\nui jugar button(Jugar) -> goto(nivel)\n",
            ),
            (
                "nivel",
                "scene nivel mode=2d\n\
                 e heroe @rect(1,1) at(0,0) +ctrl_basic\n\
                 ui volver button(Volver) screen=won -> goto(menu)\n\
                 on timer(1) -> win\n",
            ),
            (
                "nivel_regla",
                "scene nivel_regla mode=2d\non timer(0.5) -> win, goto(menu)\n",
            ),
        ],
        &[],
        false,
    );
    let script = InputScript::parse("10:click(jugar),200:click(volver)").unwrap();

    let mut w1 = load_named(&src, "menu");
    let ev1 = simulate_game(&mut w1, 300, DT, &script, &src);

    let mut w2 = load_named(&src, "menu");
    let ev2 = simulate_game(&mut w2, 300, DT, &script, &src);

    assert_eq!(ev1, ev2);
    assert_eq!(w1, w2);
    assert_eq!(w1.config.name, "menu");
    assert_eq!(w1.status, GameStatus::Playing);
    assert_eq!(
        ev1,
        vec![
            SimEvent::Clicked {
                button: "jugar".into()
            },
            SimEvent::SceneChanged {
                scene: "nivel".into()
            },
            SimEvent::GameOver {
                status: GameStatus::Won
            },
            SimEvent::Clicked {
                button: "volver".into()
            },
            SimEvent::SceneChanged {
                scene: "menu".into()
            },
        ]
    );

    // A rule with `goto` after winning still does nothing.
    let mut w_rule = load_named(&src, "nivel_regla");
    let ev_rule = simulate_game(&mut w_rule, 60, DT, &InputScript::default(), &src);
    assert_eq!(w_rule.config.name, "nivel_regla");
    assert_eq!(w_rule.status, GameStatus::Won);
    assert!(!ev_rule
        .iter()
        .any(|e| matches!(e, SimEvent::SceneChanged { .. })));
}

#[test]
fn a_menu_does_not_overwrite_the_autosave() {
    let src = mem_source(
        &[
            (
                "menu",
                "scene menu mode=2d\n\
                 ui jugar button(Jugar) -> goto(nivel)\n\
                 ui continuar button(Continuar) -> load(auto)\n",
            ),
            (
                "nivel",
                "scene nivel mode=2d\n\
                 var monedas=0\n\
                 e heroe @rect(1,1) at(0,0) +ctrl_basic\n\
                 ui salir button(Menu) screen=pause -> goto(menu)\n\
                 ui a_corte button(Corte) screen=pause -> goto(corte)\n\
                 ui a_pausa button(Pausa) screen=pause -> goto(pausa_sola)\n\
                 on start -> add(monedas 1)\n",
            ),
            ("corte", "scene corte mode=2d\n"),
            (
                "pausa_sola",
                "scene pausa_sola mode=2d\nui seguir button(Seguir) screen=pause\n",
            ),
            (
                "nivel_regla",
                "scene nivel_regla mode=2d\n\
                 e heroe @rect(1,1) at(0,0) +ctrl_basic\n\
                 on timer(0.1) -> goto(menu)\n",
            ),
        ],
        &[],
        true,
    );

    let mut saves = MemSaves::default();
    let mut w = load_named(&src, "menu");

    // menu -> nivel autosaves `nivel`.
    let jugar = w.ui("jugar").unwrap().clone();
    let ev = press_button(&mut w, &jugar, &src, &mut saves);
    assert_eq!(w.config.name, "nivel");
    assert!(ev.contains(&SimEvent::GameSaved {
        slot: AUTOSAVE_SLOT.into()
    }));

    // nivel -> menu does NOT overwrite `auto`.
    let salir = w.ui("salir").unwrap().clone();
    let ev = press_button(&mut w, &salir, &src, &mut saves);
    assert_eq!(w.config.name, "menu");
    assert!(
        !ev.iter().any(|e| matches!(e, SimEvent::GameSaved { .. })),
        "{ev:?}"
    );
    let saved_text = saves.read(AUTOSAVE_SLOT).unwrap().unwrap();
    assert_eq!(save_scene_of(&saved_text).unwrap(), "nivel");

    // `load(auto)` from the menu returns to `nivel`.
    let continuar = w.ui("continuar").unwrap().clone();
    let ev = press_button(&mut w, &continuar, &src, &mut saves);
    assert_eq!(w.config.name, "nivel");
    assert!(ev.contains(&SimEvent::GameLoaded {
        slot: AUTOSAVE_SLOT.into(),
        scene: "nivel".into(),
        skipped: 0,
    }));

    // A rule going to a menu does not overwrite `auto` either.
    let mut w_rule = load_named(&src, "nivel_regla");
    let ev = simulate_game_with_saves(
        &mut w_rule,
        20,
        DT,
        &InputScript::default(),
        &src,
        &mut saves,
    );
    assert_eq!(w_rule.config.name, "menu");
    assert!(
        !ev.iter().any(|e| matches!(e, SimEvent::GameSaved { .. })),
        "{ev:?}"
    );
    let saved_text = saves.read(AUTOSAVE_SLOT).unwrap().unwrap();
    assert_eq!(save_scene_of(&saved_text).unwrap(), "nivel");

    // A playerless scene WITHOUT `ui` still autosaves.
    let mut w_corte = load_named(&src, "nivel");
    let a_corte = w_corte.ui("a_corte").unwrap().clone();
    let ev = press_button(&mut w_corte, &a_corte, &src, &mut saves);
    assert_eq!(w_corte.config.name, "corte");
    assert!(ev.contains(&SimEvent::GameSaved {
        slot: AUTOSAVE_SLOT.into()
    }));
    let saved_text = saves.read(AUTOSAVE_SLOT).unwrap().unwrap();
    assert_eq!(save_scene_of(&saved_text).unwrap(), "corte");

    // A playerless scene whose only button is `screen=pause` still autosaves.
    let mut w_pausa = load_named(&src, "nivel");
    let a_pausa = w_pausa.ui("a_pausa").unwrap().clone();
    let ev = press_button(&mut w_pausa, &a_pausa, &src, &mut saves);
    assert_eq!(w_pausa.config.name, "pausa_sola");
    assert!(ev.contains(&SimEvent::GameSaved {
        slot: AUTOSAVE_SLOT.into()
    }));
    let saved_text = saves.read(AUTOSAVE_SLOT).unwrap().unwrap();
    assert_eq!(save_scene_of(&saved_text).unwrap(), "pausa_sola");
}

#[test]
fn playing_again_after_dying_has_health() {
    let src = mem_source(
        &[
            (
                "menu",
                "scene menu mode=2d\nui jugar button(Jugar) -> goto(nivel)\n",
            ),
            (
                "nivel",
                "scene nivel mode=2d\n\
                 var monedas=0\n\
                 e heroe @rect(1,1) at(0,0) +ctrl_basic +hp(3)\n\
                 ui matar button(Matar) -> hurt(self 3)\n\
                 ui herir button(Herir) -> hurt(self 1)\n\
                 ui otra button(Otra) screen=lost -> goto(nivel)\n\
                 ui al_menu button(Menu) screen=lost -> goto(menu)\n\
                 ui siguiente button(Sig) -> goto(nivel2)\n\
                 on start -> add(monedas 2)\n\
                 on dead(heroe) -> lose\n",
            ),
            (
                "nivel_sin_lose",
                "scene nivel_sin_lose mode=2d\n\
                 var monedas=0\n\
                 e heroe @rect(1,1) at(0,0) +ctrl_basic +hp(3)\n\
                 ui matar button(Matar) -> hurt(self 3)\n\
                 on start -> add(monedas 2)\n\
                 on dead(heroe) -> goto(menu)\n",
            ),
            (
                "nivel2",
                "scene nivel2 mode=2d\n\
                 var monedas=0\n\
                 e heroe @rect(1,1) at(0,0) +ctrl_basic +hp(3)\n",
            ),
        ],
        &["monedas", "hp"],
        false,
    );

    // 1. Die, press `goto(nivel)` -> full health (3), kept `monedas` passes, and can die again.
    let mut w = load_named(&src, "nivel");
    let script = InputScript::parse("5:click(matar),10:click(otra),15:click(matar)").unwrap();
    let ev = simulate_game(&mut w, 25, DT, &script, &src);
    assert_eq!(w.status, GameStatus::Lost);
    assert_eq!(w.var("monedas").unwrap().value, 4.0);
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e, SimEvent::Dead { entity } if entity == "heroe"))
            .count(),
        2,
        "{ev:?}"
    );

    // Check health right after clicking `otra` (before dying a second time).
    let mut w = load_named(&src, "nivel");
    let script = InputScript::parse("5:click(matar),10:click(otra)").unwrap();
    simulate_game(&mut w, 12, DT, &script, &src);
    assert_eq!(w.status, GameStatus::Playing);
    assert_eq!(w.get_entity("heroe").unwrap().hp.unwrap().current, 3);
    assert_eq!(w.var("monedas").unwrap().value, 4.0);

    // 2. Same passing through a playerless menu (`carried_hp` must not store 0).
    let mut w = load_named(&src, "nivel");
    let mut saves = MemSaves::default();
    let script = InputScript::parse("5:click(matar),10:click(al_menu)").unwrap();
    simulate_game_with_saves(&mut w, 12, DT, &script, &src, &mut saves);
    assert_eq!(w.config.name, "menu");
    assert_eq!(w.logic.carried_hp, None);
    let jugar = w.ui("jugar").unwrap().clone();
    press_button(&mut w, &jugar, &src, &mut saves);
    assert_eq!(w.config.name, "nivel");
    assert_eq!(w.get_entity("heroe").unwrap().hp.unwrap().current, 3);
    assert_eq!(w.var("monedas").unwrap().value, 2.0);
    // And can die again.
    let script = InputScript::parse("1:click(matar)").unwrap();
    simulate_game_with_saves(&mut w, 5, DT, &script, &src, &mut saves);
    assert_eq!(w.status, GameStatus::Lost);

    // 3. Same with `on dead(heroe) -> goto(menu)` without `lose`.
    let mut w = load_named(&src, "nivel_sin_lose");
    let script = InputScript::parse("5:click(matar),10:click(jugar)").unwrap();
    simulate_game(&mut w, 12, DT, &script, &src);
    assert_eq!(w.config.name, "nivel");
    assert_eq!(w.status, GameStatus::Playing);
    assert_eq!(w.get_entity("heroe").unwrap().hp.unwrap().current, 3);
    assert_eq!(w.var("monedas").unwrap().value, 4.0);
    let script = InputScript::parse("1:click(matar)").unwrap();
    simulate_game(&mut w, 5, DT, &script, &src);
    assert_eq!(w.status, GameStatus::Lost);

    // 4. With 2 of 3 health and the game still playing, 2 IS kept.
    let mut w = load_named(&src, "nivel");
    let script = InputScript::parse("5:click(herir),10:click(siguiente)").unwrap();
    simulate_game(&mut w, 12, DT, &script, &src);
    assert_eq!(w.config.name, "nivel2");
    assert_eq!(w.get_entity("heroe").unwrap().hp.unwrap().current, 2);
    assert_eq!(w.var("monedas").unwrap().value, 2.0);
}

#[test]
fn clicks_that_cannot_be() {
    assert_eq!(screen_of(GameStatus::Playing), UiScreen::Game);
    assert_eq!(screen_of(GameStatus::Won), UiScreen::Won);
    assert_eq!(screen_of(GameStatus::Lost), UiScreen::Lost);

    // Range with click is an error with the exact hint.
    for bad in [
        "30-40:click(jugar)",
        "30-30:click(jugar)",
        "0-5:right+click(jugar)",
    ] {
        let err = InputScript::parse(bad).unwrap_err();
        assert!(
            err.contains("click needs a single tick, as 30:click(jugar)"),
            "{bad} -> {err}"
        );
    }

    let mut w = parse_dsl(
        "scene s mode=2d\n\
         var n=0\n\
         ui aviso text(Hola)\n\
         ui pausa button(Pausa) screen=pause -> add(n 1)\n\
         ui otra button(Otra) screen=lost -> add(n 10)\n\
         ui ganar button(Ganar) -> win\n\
         ui juego button(Juego) -> add(n 100)\n",
    )
    .unwrap();

    assert_eq!(button_now(&w, "nada").unwrap_err(), "no button 'nada'");
    assert_eq!(button_now(&w, "aviso").unwrap_err(), "no button 'aviso'");
    assert_eq!(
        button_now(&w, "otra").unwrap_err(),
        "button 'otra' is on the lost screen"
    );
    assert_eq!(button_now(&w, "pausa").unwrap().id, "pausa");

    // `check_script_actions` ignores clicks (the button may live in another scene).
    let script = InputScript::parse(
        "0:click(nada),1:click(otra),2:click(pausa)+click(ganar),3:click(juego),4:click(pausa)",
    )
    .unwrap();
    check_script_actions(&w, &script).unwrap();
    let clicks_2: Vec<&str> = script.clicks(2).collect();
    assert_eq!(clicks_2, ["pausa", "ganar"]);
    assert!(script.clicks_from(4));
    assert!(!script.clicks_from(5));

    let ev = simulate_with_inputs(&mut w, 10, DT, &script);
    assert!(
        ev.contains(&SimEvent::ActionFailed {
            rule: "click(nada)".into(),
            msg: "no button 'nada'".into(),
        }),
        "{ev:?}"
    );
    assert!(
        ev.contains(&SimEvent::ActionFailed {
            rule: "click(otra)".into(),
            msg: "button 'otra' is on the lost screen".into(),
        }),
        "{ev:?}"
    );
    assert!(
        ev.contains(&SimEvent::ActionFailed {
            rule: "click(juego)".into(),
            msg: "button 'juego' is on the game screen".into(),
        }),
        "{ev:?}"
    );
    assert_eq!(w.status, GameStatus::Won);
    assert_eq!(w.var("n").unwrap().value, 2.0);
}

#[test]
fn scripts_without_clicks_run_the_same() {
    let raw = include_str!("../../../examples/logica/monedas.dsl");
    let script = InputScript::parse("0-400:right,40-45:act").unwrap();
    assert!(!script.clicks_from(0));

    let mut w = parse_dsl(raw).unwrap();
    let ev = simulate_with_inputs(&mut w, 600, DT, &script);
    assert_eq!(w.status, GameStatus::Won);
    assert_eq!(w.tick, 170, "monedas.dsl must stop on the exact same tick");

    let src = mem_source(&[("monedas", raw)], &[], false);
    let mut w_game = load_named(&src, "monedas");
    let ev_game = simulate_game(&mut w_game, 600, DT, &script, &src);
    assert_eq!(w_game.status, GameStatus::Won);
    assert_eq!(w_game.tick, w.tick);
    assert_eq!(ev_game, ev);
}

#[test]
fn restart_and_quit_from_a_button() {
    // With a scenes folder (`MemSource`).
    let src = mem_source(
        &[
            (
                "a",
                "scene a mode=2d\n\
                 var n=0\n\
                 ui ir button(Ir) -> goto(b)\n\
                 ui salir button(Salir) screen=pause -> quit\n\
                 on every(0.1) -> add(n 1)\n",
            ),
            (
                "b",
                "scene b mode=2d\n\
                 var n=0\n\
                 ui reinicia button(Reinicia) screen=pause -> restart\n",
            ),
        ],
        &["n"],
        false,
    );
    let mut w = load_named(&src, "a");
    let script = InputScript::parse("10:click(ir),15:click(reinicia),25:click(salir)").unwrap();
    let ev = simulate_game(&mut w, 100, DT, &script, &src);
    assert_eq!(w.config.name, "a");
    assert_eq!(w.tick, 10);
    assert_eq!(w.var("n").unwrap().value, 1.0);
    assert!(ev.contains(&SimEvent::Clicked {
        button: "reinicia".into()
    }));
    assert!(ev.contains(&SimEvent::Restarted));
    assert_eq!(
        ev.last(),
        Some(&SimEvent::Quit),
        "quit stops before tick 25: {ev:?}"
    );

    // Without a scenes folder (`simulate_with_inputs`).
    let single = "scene s mode=2d\n\
                  var n=0\n\
                  ui reinicia button(Reinicia) screen=pause -> restart\n\
                  ui salir button(Salir) screen=pause -> quit\n\
                  ui ir button(Ir) -> goto(otra)\n\
                  on every(0.1) -> add(n 1)\n";
    let mut w = parse_dsl(single).unwrap();
    let script = InputScript::parse("10:click(reinicia),15:click(salir)").unwrap();
    let ev = simulate_with_inputs(&mut w, 100, DT, &script);
    assert_eq!(w.tick, 5);
    assert_eq!(w.var("n").unwrap().value, 0.0);
    assert!(ev.contains(&SimEvent::Restarted));
    assert_eq!(ev.last(), Some(&SimEvent::Quit));

    // Pending `goto` from a button stays in `world.logic` when there is no scene folder.
    let mut w = parse_dsl(single).unwrap();
    let script = InputScript::parse("2:click(ir)").unwrap();
    simulate_with_inputs(&mut w, 5, DT, &script);
    assert_eq!(
        w.logic.goto,
        Some(GotoRequest {
            scene: "otra".into(),
            at: None,
        })
    );
}

#[test]
fn project_checks_look_at_buttons() {
    let dir = temp_dir("checks");
    fs::create_dir_all(dir.join("assets")).unwrap();
    let dsl = "scene menu mode=2d\n\
               e h @rect(1,1) at(0,0)\n\
               ui aviso text(Mira img(x.png) y -> sound(falso.wav))\n\
               ui jugar button(Jugar) -> goto(falta)\n\
               ui tono button(Tono -> img(no.png)) -> sound(clic.wav), p(h img(real.png))\n";
    fs::write(dir.join("menu.dsl"), dsl).unwrap();
    fs::write(dir.join("proyecto.orbit"), "game J start=menu\n").unwrap();

    let src = DirSource::open(&dir).unwrap();
    let issues = check_project(&src);
    assert!(
        issues.contains(&ProjectIssue::MissingScene {
            from: "menu".into(),
            to: "falta".into(),
        }),
        "{issues:?}"
    );

    let world = src.load("menu").unwrap();
    assert_eq!(missing_sounds(&world, &dir.join("assets")), ["clic.wav"]);

    let refs: Vec<String> = asset_refs(dsl).into_iter().collect();
    assert_eq!(refs, ["clic.wav", "real.png"]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_button_that_destroys_and_saves_leaves_a_clean_save() {
    let src = mem_source(
        &[(
            "nivel",
            "scene nivel mode=2d\n\
             e suelo @rect(20,1) at(0,0) +static +col\n\
             e puerta @rect(1,1) at(0,1) +static +col\n\
             ui abrir button(Abrir) -> destroy(puerta), save\n\
             ui cargar button(Cargar) -> load\n",
        )],
        &[],
        false,
    );
    let mut w = load_named(&src, "nivel");
    let script = InputScript::parse("5:click(abrir),10:click(cargar)").unwrap();
    let ev = simulate_game(&mut w, 15, DT, &script, &src);
    assert!(
        ev.contains(&SimEvent::GameLoaded {
            slot: "1".into(),
            scene: "nivel".into(),
            skipped: 0,
        }),
        "{ev:?}"
    );
    assert!(w.get_entity("puerta").is_none());
}
