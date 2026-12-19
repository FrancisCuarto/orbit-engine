//! Shared elements: `use <file>.dsl`, the `share` patch and the scene/library split.

use motor_core::{
    apply_patch, parse_dsl, parse_dsl_with, serialize_dsl, serialize_dsl_filtered,
    serialize_library, World,
};

const LIB: &str = "def moneda @circle(0.3) col(#ffd54f)";

fn lib_resolver(text: &str) -> impl FnMut(&str) -> Result<String, String> + '_ {
    move |file: &str| {
        if file == "elementos.dsl" {
            Ok(text.to_string())
        } else {
            Err(format!("{file} not found next to the scene"))
        }
    }
}

fn parse_with_lib(scene: &str, lib: &str) -> Result<World, String> {
    let mut resolve = lib_resolver(lib);
    parse_dsl_with(scene, &mut resolve).map_err(|e| e.to_string())
}

fn sample() -> World {
    parse_with_lib(
        "scene s mode=2d bg=#121218\nuse elementos.dsl\ndef heroe @rect(0.8,1) col(#4fc3f7) +ctrl_basic\ne m1 :moneda at(1,0)\ne p :heroe at(0,0)",
        LIB,
    )
    .unwrap()
}

fn roundtrips(w: &World) {
    let lib = serialize_library(w).unwrap_or_default();
    let back = parse_with_lib(&serialize_dsl(w), &lib).unwrap();
    assert_eq!(&back, w);
}

#[test]
fn use_loads_library_defs() {
    let w = sample();
    assert!(w.element("moneda").unwrap().shared);
    assert!(!w.element("heroe").unwrap().shared);
    assert_eq!(w.library.as_ref().unwrap().file, "elementos.dsl");
    assert_eq!(
        w.get_entity("m1").unwrap().element.as_deref(),
        Some("moneda")
    );
}

#[test]
fn roundtrip_scene_and_library() {
    let w = sample();
    let text = serialize_dsl(&w);
    assert!(
        text.starts_with("scene s mode=2d bg=#121218\nuse elementos.dsl\n"),
        "{text}"
    );
    assert!(!text.contains("def moneda"), "{text}");
    assert!(text.contains("def heroe"), "{text}");
    assert_eq!(
        serialize_library(&w).unwrap(),
        "def moneda @circle(0.3) col(#ffd54f)\n"
    );
    roundtrips(&w);
}

#[test]
fn no_use_is_unchanged() {
    let src = "scene s mode=2d bg=#121218\nvar monedas=0\ndef moneda @circle(0.3) col(#ffd54f)\ne m1 :moneda at(1,0)";
    let w = parse_dsl(src).unwrap();
    assert_eq!(serialize_dsl(&w), src);
    assert!(w.library.is_none());
    assert_eq!(serialize_library(&w), None);
}

#[test]
fn use_without_folder_errors() {
    let err = parse_dsl("scene s\nuse elementos.dsl")
        .unwrap_err()
        .to_string();
    assert!(err.contains("use needs the scene's folder"), "{err}");
}

#[test]
fn local_def_clashing_with_library_errors() {
    let err = parse_with_lib("scene s\nuse elementos.dsl\ndef moneda @rect(1,1)", LIB).unwrap_err();
    assert!(err.contains("already in elementos.dsl"), "{err}");
}

#[test]
fn library_with_other_lines_errors() {
    let err = parse_with_lib(
        "scene s\nuse elementos.dsl",
        "# coins\ndef moneda @circle(0.3)\ne x @rect(1,1) at(0,0)",
    )
    .unwrap_err();
    assert!(err.contains("can only have 'def' lines"), "{err}");
    assert!(err.contains("elementos.dsl"), "{err}");
}

#[test]
fn bad_library_name_errors() {
    for bad in ["use ../x.dsl", "use x.txt", "use", "use a.dsl b c"] {
        let err = parse_with_lib(&format!("scene s\n{bad}"), LIB);
        assert!(err.is_err(), "{bad} should fail");
    }
}

#[test]
fn use_must_come_first() {
    let err = parse_with_lib("scene s\ndef a @rect(1,1)\nuse elementos.dsl", LIB).unwrap_err();
    assert!(err.contains("use must come before"), "{err}");
    let err = parse_with_lib("scene s\nuse elementos.dsl\nuse elementos.dsl", LIB).unwrap_err();
    assert!(err.contains("once"), "{err}");
}

#[test]
fn share_patch_moves_element_to_library() {
    let mut w =
        parse_dsl("scene s mode=2d bg=#121218\ndef heroe @rect(1,1)\ne p :heroe at(0,0)").unwrap();
    apply_patch(&mut w, "share heroe").unwrap();
    assert!(w.element("heroe").unwrap().shared);
    assert_eq!(w.library.as_ref().unwrap().file, "elementos.dsl");
    roundtrips(&w);
    assert!(apply_patch(&mut w, "share nadie").is_err());
    // Sharing twice changes nothing.
    let before = w.clone();
    apply_patch(&mut w, "share heroe").unwrap();
    assert_eq!(w, before);
}

#[test]
fn share_moves_to_end_of_shared_block() {
    let mut w = parse_with_lib(
        "scene s mode=2d bg=#121218\nuse elementos.dsl\ndef a @rect(1,1)\ndef b @rect(2,2)",
        LIB,
    )
    .unwrap();
    apply_patch(&mut w, "share b").unwrap();
    let names: Vec<_> = w
        .elements
        .iter()
        .map(|d| (d.name.as_str(), d.shared))
        .collect();
    assert_eq!(names, [("moneda", true), ("b", true), ("a", false)]);
    roundtrips(&w);
}

#[test]
fn def_patch_keeps_shared() {
    let mut w = sample();
    apply_patch(&mut w, "def moneda @circle(0.5) col(#ff0000)").unwrap();
    assert!(w.element("moneda").unwrap().shared);
    roundtrips(&w);
}

#[test]
fn delete_shared_records_removed() {
    let mut w = sample();
    apply_patch(&mut w, "d :moneda").unwrap();
    assert_eq!(w.library.as_ref().unwrap().removed, ["moneda"]);
    apply_patch(&mut w, "def moneda @circle(0.2)\nshare moneda").unwrap();
    assert!(w.library.as_ref().unwrap().removed.is_empty());
    // Deleting a local element records nothing.
    apply_patch(&mut w, "d :heroe").unwrap();
    assert!(w.library.as_ref().unwrap().removed.is_empty());
}

#[test]
fn view_lists_shared_names() {
    let w = sample();
    let view = serialize_dsl_filtered(&w, None);
    assert!(view.contains("\nuse elementos.dsl moneda\n"), "{view}");
    assert!(view.contains("def moneda"), "{view}");
    // The names on a `use` line are checked against the library.
    let err = parse_with_lib("scene s\nuse elementos.dsl nadie", LIB).unwrap_err();
    assert!(err.contains("nadie"), "{err}");
    assert!(parse_with_lib("scene s\nuse elementos.dsl moneda", LIB).is_ok());
}
