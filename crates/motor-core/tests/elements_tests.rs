//! Sprites (`img(...)`), reusable elements (`def`) and linked copies (`e <id> :<name>`).

use std::path::{Path, PathBuf};

use motor_core::assets::validate_asset_path;
use motor_core::feedback::assets_dir;
use motor_core::{
    apply_patch, format_sprite, override_tokens, parse_dsl, serialize_dsl, serialize_dsl_filtered,
    validate_element_name, Sprite,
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
            fps: 30.0
        }),
        "img(x.png)"
    );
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
