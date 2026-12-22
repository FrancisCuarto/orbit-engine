//! Sprites (`img(...)`), reusable elements (`def`) and linked copies (`e <id> :<name>`).

use std::path::{Path, PathBuf};

use glam::{Vec2, Vec3};
use motor_core::assets::{list_png_assets, png_dimensions, validate_asset_path};
use motor_core::feedback::assets_dir;
use motor_core::{
    apply_patch, format_hex_color, format_sprite, get_entity_state, has_overrides, override_tokens,
    parse_dsl, serialize_dsl, serialize_dsl_filtered, step, validate_element_name, InputState,
    MotorError, Shape, Sprite,
};

const CAVE: &str = "scene cueva mode=2d bg=#121218
def heroe @rect(1,2) img(heroe.png frames=4) +dyn +col +ctrl_basic +player
def murcielago @rect(1,0.6) img(bat.png frames=2) +hazard
e p1 :heroe at(0,1)
e bat1 :murcielago at(4,3) +patrol(4,3,0..8,3,0 v=2)
e bat2 :murcielago at(9,3) col(#ff0000) -hazard
on goal -> win";

#[test]
fn img_parses_serializes_and_patches() {
    let mut w =
        parse_dsl("scene t mode=2d\ne a @rect(1,2) at(0,0) img(heroe.png frames=4)").unwrap();
    let s = w.get_entity("a").unwrap().sprite.clone().unwrap();
    assert_eq!((s.file.as_str(), s.frames, s.fps), ("heroe.png", 4, 8.0));
    assert!(serialize_dsl(&w).contains("e a @rect(1,2) at(0,0) img(heroe.png frames=4)"));
    apply_patch(&mut w, "p a img(sub/bat.png frames=2 fps=12)").unwrap();
    assert!(serialize_dsl(&w).contains("img(sub/bat.png frames=2 fps=12)"));
    apply_patch(&mut w, "p a -img").unwrap();
    assert!(w.get_entity("a").unwrap().sprite.is_none());
    assert_eq!(
        format_sprite(&Sprite {
            file: "x.png".into(),
            frames: 1,
            fps: 30.0,
            ..Sprite::still("x.png")
        }),
        "img(x.png)"
    );
}

#[test]
fn img_tile_and_parallax_round_trip() {
    let src = "scene t mode=2d\ne cielo @rect(40,10) at(0,4,-5) img(cielo.png tile parallax=0.2)";
    let w = parse_dsl(src).unwrap();
    let s = w.get_entity("cielo").unwrap().sprite.clone().unwrap();
    assert_eq!(s.tile, 1.0);
    assert_eq!(s.parallax, 0.2);
    assert!(serialize_dsl(&w).contains("img(cielo.png tile parallax=0.2)"));
    let anim = parse_dsl("scene t mode=2d\ne a @rect(1,1) at(0,0) img(a.png frames=2 fps=4 tile)")
        .unwrap();
    assert_eq!(
        format_sprite(anim.get_entity("a").unwrap().sprite.as_ref().unwrap()),
        "img(a.png frames=2 fps=4 tile)"
    );
    // Defaults are omitted, and bad values name the option.
    assert_eq!(format_sprite(&Sprite::still("a.png")), "img(a.png)");
    let wide = parse_dsl("scene t mode=2d\ne m @rect(64,6) at(0,0) img(m.png tile=16)").unwrap();
    assert!(serialize_dsl(&wide).contains("img(m.png tile=16)"));
    for bad in [
        "parallax=-1",
        "parallax=3",
        "parallax=x",
        "tile=0",
        "tile=-2",
    ] {
        let err = parse_dsl(&format!(
            "scene t mode=2d\ne a @rect(1,1) at(0,0) img(a.png {bad})"
        ))
        .unwrap_err()
        .to_string();
        let option = bad.split('=').next().unwrap();
        assert!(err.contains(option), "{bad}: {err}");
    }
}

#[test]
fn bad_img_paths_are_rejected() {
    for bad in [
        "img(../x.png)",
        "img(/abs.png)",
        "img(x.jpg)",
        "img(a\\b.png)",
        "img(c:x.png)",
        "img(x.png frames=0)",
        "img(x.png fps=0)",
        "img(x.png wat=1)",
        "img()",
    ] {
        let src = format!("scene t\ne a @rect(1,1) at(0,0) {bad}");
        assert!(parse_dsl(&src).is_err(), "{bad} should fail");
    }
    assert!(validate_asset_path("Sub/X.PNG").is_ok());
}

#[test]
fn assets_dir_is_next_to_scene() {
    assert_eq!(
        assets_dir(Some(Path::new("lv/a.dsl"))),
        PathBuf::from("lv/assets")
    );
    assert_eq!(assets_dir(None), PathBuf::from("./assets"));
}

#[test]
fn elements_and_copies_roundtrip() {
    let w = parse_dsl(CAVE).unwrap();
    assert_eq!(w.elements.len(), 2);
    let bat2 = w.get_entity("bat2").unwrap();
    assert_eq!(bat2.element.as_deref(), Some("murcielago"));
    assert!(!bat2.has_tag("hazard"));
    assert_eq!(bat2.sprite.as_ref().unwrap().frames, 2);
    assert!(w.get_entity("p1").unwrap().controller.is_some());
    let out = serialize_dsl(&w);
    assert_eq!(out, CAVE); // canonical text is stable
    assert_eq!(serialize_dsl(&parse_dsl(&out).unwrap()), out);
}

#[test]
fn override_tokens_lists_only_differences() {
    let w = parse_dsl(CAVE).unwrap();
    let def = w.element("murcielago").unwrap();
    assert!(override_tokens(def, w.get_entity("bat1").unwrap()).is_empty());
    assert_eq!(
        override_tokens(def, w.get_entity("bat2").unwrap()),
        ["col(#ff0000)", "-hazard"]
    );
    assert_eq!(w.element_use_count("murcielago"), 2);
}

#[test]
fn copy_before_def_is_a_clear_error() {
    let err = parse_dsl("scene t\ne b :bat at(0,0)\ndef bat @rect(1,1)")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("line 2") && err.contains("unknown element 'bat'"),
        "{err}"
    );
    let err = parse_dsl("scene t\ndef bat @rect(1,1) at(0,0)")
        .unwrap_err()
        .to_string();
    assert!(err.contains("'at' is per entity"), "{err}");
    assert!(parse_dsl("scene t\ndef a @rect(1,1)\ndef a @rect(1,1)").is_err());
}

#[test]
fn element_names_allow_accents_but_not_syntax_chars() {
    assert!(parse_dsl("scene t\ndef murciélago @rect(1,1)\ne m1 :murciélago at(0,0)").is_ok());
    for bad in ["", "+x", "-x", "@x", "#x", ":x", "a(b"] {
        assert!(validate_element_name(bad).is_err(), "{bad}");
    }
}

#[test]
fn filtered_slice_includes_used_defs_and_matches_element_name() {
    let w = parse_dsl(CAVE).unwrap();
    let s = serialize_dsl_filtered(&w, Some("murcielago"));
    assert!(s.contains("def murcielago") && s.contains("e bat1") && s.contains("e bat2"));
    assert!(!s.contains("def heroe") && !s.contains("e p1"));
}

#[test]
fn replacing_element_updates_copies_but_keeps_their_overrides() {
    let mut w = parse_dsl(CAVE).unwrap();
    let r = apply_patch(
        &mut w,
        "def murcielago @rect(2,1) col(#00ff00) img(bat2.png) +hazard +volador",
    )
    .unwrap();
    assert!(r.contains("defs:1"), "{r}");
    let (b1, b2) = (w.get_entity("bat1").unwrap(), w.get_entity("bat2").unwrap());
    assert_eq!(
        b1.shape,
        Shape::Rect {
            size: Vec2::new(2.0, 1.0)
        }
    );
    assert_eq!(b1.sprite.as_ref().unwrap().file, "bat2.png");
    assert!(b1.has_tag("volador") && b1.has_tag("hazard"));
    assert_eq!(format_hex_color(b2.color), "#ff0000"); // own color kept
    assert!(!b2.has_tag("hazard") && b2.has_tag("volador")); // own removal kept
    assert!(b1.patrol.is_some()); // per-copy data kept
}

#[test]
fn link_resets_copy_and_delete_detaches() {
    let mut w = parse_dsl(CAVE).unwrap();
    apply_patch(&mut w, "p bat2 :murcielago").unwrap();
    assert!(!has_overrides(
        w.element("murcielago").unwrap(),
        w.get_entity("bat2").unwrap()
    ));
    assert_eq!(
        w.get_entity("bat2").unwrap().transform.pos,
        Vec3::new(9.0, 3.0, 0.0)
    );
    apply_patch(&mut w, "d :murcielago").unwrap();
    assert!(w.element("murcielago").is_none());
    let b = w.get_entity("bat1").unwrap();
    assert!(b.element.is_none() && b.sprite.is_some() && b.has_tag("hazard"));
    assert!(serialize_dsl(&w).contains("e bat1 @rect(1,0.6) at(4,3) img(bat.png frames=2)"));
    assert!(matches!(
        apply_patch(&mut w, "d :nope"),
        Err(MotorError::ElementNotFound(_))
    ));
    assert!(matches!(
        apply_patch(&mut w, "p p1 :nope"),
        Err(MotorError::ElementNotFound(_))
    ));
}

#[test]
fn failed_element_patch_leaves_world_untouched() {
    let mut w = parse_dsl(CAVE).unwrap();
    let before = w.clone();
    assert!(apply_patch(&mut w, "def murcielago @rect(5,5)\ne x :nope at(0,0)").is_err());
    assert_eq!(w, before);
}

#[test]
fn facing_follows_input_and_patrol_direction() {
    let mut w = parse_dsl(
        "scene t mode=2d\ne p @rect(1,1) at(0,5) +dyn +ctrl_basic\ne b @rect(1,1) at(0,0) +patrol(0,0,0..1,0,0 v=6)",
    )
    .unwrap();
    w.input.press("left");
    step(&mut w, 1.0 / 60.0);
    assert!(w.get_entity("p").unwrap().facing_left);
    w.input = InputState::default();
    step(&mut w, 1.0 / 60.0);
    assert!(w.get_entity("p").unwrap().facing_left); // keeps last facing
    assert!(!w.get_entity("b").unwrap().facing_left); // patrol going +x
    for _ in 0..10 {
        step(&mut w, 1.0 / 60.0); // reached the end, going back
    }
    assert!(w.get_entity("b").unwrap().facing_left);
}

#[test]
fn entity_probe_mentions_element_and_image() {
    let w = parse_dsl(CAVE).unwrap();
    let s = get_entity_state(&w, "bat1").unwrap();
    assert!(
        s.contains("element=murcielago") && s.contains("img=bat.png"),
        "{s}"
    );
}

/// Just enough of a PNG for the header parser: signature + IHDR with width/height.
fn png_header(w: u32, h: u32) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    b.extend_from_slice(b"IHDR");
    b.extend_from_slice(&w.to_be_bytes());
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

#[test]
fn png_dimensions_reads_the_header() {
    assert_eq!(png_dimensions(&png_header(4, 2)), Some((4, 2)));
    assert_eq!(png_dimensions(b"nope"), None);
}

#[test]
fn list_png_assets_walks_subfolders_and_flags_invalid_files() {
    let dir = std::env::temp_dir().join(format!("aif-assets-list-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("a.png"), png_header(4, 2)).unwrap();
    std::fs::write(dir.join("sub/b.PNG"), png_header(2, 2)).unwrap();
    std::fs::write(dir.join("c.txt"), "x").unwrap();
    std::fs::write(dir.join("bad.png"), "garbage").unwrap();
    let got: Vec<(String, u32, u32)> = list_png_assets(&dir)
        .into_iter()
        .map(|a| (a.file, a.width, a.height))
        .collect();
    assert_eq!(
        got,
        [
            ("a.png".to_string(), 4, 2),
            ("bad.png".to_string(), 0, 0),
            ("sub/b.PNG".to_string(), 2, 2)
        ]
    );
    assert!(list_png_assets(&dir.join("missing")).is_empty());
}
