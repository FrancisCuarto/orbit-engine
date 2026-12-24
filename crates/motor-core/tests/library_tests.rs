//! Shared elements: `use <file>.dsl`, the `share` patch and the scene/library split.

use motor_core::{
    apply_patch, apply_patch_sharing_in, library_in, parse_dsl, parse_dsl_with, read_scene_file,
    serialize_dsl, serialize_dsl_filtered, serialize_library, write_scene_file, World,
    ENGLISH_LIBRARY,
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

// ---------------------------------------------------------------------------------------
// Files

use motor_core::project::{DirSource, MemSource, SceneSource};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("orbit-lib-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn read_write_roundtrip_in_temp_dir() {
    let dir = temp_dir("rt");
    let w = sample();
    write_scene_file(&dir.join("nivel1.dsl"), &w).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("elementos.dsl")).unwrap(),
        "def moneda @circle(0.3) col(#ffd54f)\n"
    );
    assert!(!std::fs::read_to_string(dir.join("nivel1.dsl"))
        .unwrap()
        .contains("def moneda"));
    assert_eq!(read_scene_file(&dir.join("nivel1.dsl")).unwrap(), w);
}

#[test]
fn write_keeps_other_scenes_elements() {
    let dir = temp_dir("keep");
    std::fs::write(
        dir.join("elementos.dsl"),
        "def moneda @circle(0.3) col(#ffd54f)\ndef llave @rect(0.5,0.2)\n",
    )
    .unwrap();
    // Scene B never loaded the file: it shares its own element.
    let mut b = parse_dsl("scene b mode=2d bg=#121218\ndef cofre @rect(1,1)").unwrap();
    apply_patch(&mut b, "share cofre\ndef llave @rect(0.6,0.2)\nshare llave").unwrap();
    write_scene_file(&dir.join("b.dsl"), &b).unwrap();
    let lib = std::fs::read_to_string(dir.join("elementos.dsl")).unwrap();
    assert_eq!(
        lib,
        "def cofre @rect(1,1)\ndef llave @rect(0.6,0.2)\ndef moneda @circle(0.3) col(#ffd54f)\n"
    );
}

#[test]
fn write_drops_removed_shared() {
    let dir = temp_dir("drop");
    let path = dir.join("nivel1.dsl");
    write_scene_file(&path, &sample()).unwrap();
    let mut w = read_scene_file(&path).unwrap();
    apply_patch(&mut w, "d :moneda").unwrap();
    write_scene_file(&path, &w).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("elementos.dsl")).unwrap(),
        ""
    );
    assert!(read_scene_file(&path).unwrap().element("moneda").is_none());
}

#[test]
fn missing_library_is_a_clear_error() {
    let dir = temp_dir("missing");
    let path = dir.join("nivel1.dsl");
    std::fs::write(&path, "scene s\nuse elementos.dsl\n").unwrap();
    let err = read_scene_file(&path).unwrap_err();
    assert!(
        err.contains("elementos.dsl not found next to the scene"),
        "{err}"
    );
}

#[test]
fn sources_resolve_use_and_skip_the_library() {
    let dir = temp_dir("src");
    write_scene_file(&dir.join("nivel1.dsl"), &sample()).unwrap();
    let src = DirSource::open(&dir).unwrap();
    assert_eq!(src.scenes(), ["nivel1"]);
    assert!(src.load("nivel1").unwrap().element("moneda").is_some());

    let mem = MemSource {
        scenes: vec![
            (
                "n".into(),
                "scene n\nuse elementos.dsl\ne m :moneda at(0,0)".into(),
            ),
            ("elementos".into(), LIB.into()),
        ],
        keep: vec![],
        autosave: false,
    };
    assert!(mem.load("n").unwrap().element("moneda").unwrap().shared);
}

#[test]
fn local_element_clashing_with_the_file_stops_the_save() {
    let dir = temp_dir("clash");
    std::fs::write(dir.join("elementos.dsl"), "def llave @rect(0.5,0.2)\n").unwrap();
    let mut b = parse_dsl("scene b\ndef llave @rect(1,1)\ndef cofre @rect(1,1)").unwrap();
    apply_patch(&mut b, "share cofre").unwrap();
    let err = write_scene_file(&dir.join("b.dsl"), &b).unwrap_err();
    assert!(err.contains("'llave' is already in elementos.dsl"), "{err}");
    assert!(!dir.join("b.dsl").exists());
    apply_patch(&mut b, "share llave").unwrap();
    write_scene_file(&dir.join("b.dsl"), &b).unwrap();
    assert!(read_scene_file(&dir.join("b.dsl")).is_ok());
}

/// A folder with these files, for `write_scene_file`.
fn game(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("orbit_lib_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir
}

const COIN: &str = "scene a mode=2d\nuse elements.dsl\n";

#[test]
fn a_damaged_shared_file_is_never_replaced_by_another() {
    let dir = game(
        "damaged",
        &[("elements.dsl", "def coin @circle(0.3)\n"), ("a.dsl", COIN)],
    );
    let loaded = read_scene_file(&dir.join("a.dsl")).unwrap();
    let mut new = parse_dsl("scene b\ndef box @rect(1,1)").unwrap();
    apply_patch(&mut new, "share box").unwrap();

    let damaged = "<<<<<<< mine\ndef coin @circle(0.3)\n";
    std::fs::write(dir.join("elements.dsl"), damaged).unwrap();
    for (scene, world) in [("a.dsl", &loaded), ("b.dsl", &new)] {
        let err = write_scene_file(&dir.join(scene), world).unwrap_err();
        assert!(err.contains("cannot update elements.dsl"), "{err}");
    }
    assert!(!dir.join("elementos.dsl").exists());
    let kept = std::fs::read_to_string(dir.join("elements.dsl")).unwrap();
    assert_eq!(kept, damaged);

    // A tab is as good as a space.
    std::fs::write(dir.join("elements.dsl"), "def\tcoin @circle(0.3)\n").unwrap();
    write_scene_file(&dir.join("b.dsl"), &new).unwrap();
    assert!(!dir.join("elementos.dsl").exists());
}

#[test]
fn with_both_files_each_scene_keeps_its_own() {
    let elements = "def coin @circle(0.3)\n";
    let files = [
        ("elements.dsl", elements),
        ("elementos.dsl", "def key @rect(1,1)\n"),
        ("a.dsl", COIN),
    ];
    let dir = game("both", &files);
    let loaded = read_scene_file(&dir.join("a.dsl")).unwrap();
    write_scene_file(&dir.join("a.dsl"), &loaded).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("a.dsl"))
            .unwrap()
            .lines()
            .nth(1),
        Some("use elements.dsl")
    );

    // A scene that starts sharing goes where new scenes and Studio's button look.
    let mut new = parse_dsl("scene b\ndef coin @rect(9,9)").unwrap();
    apply_patch_sharing_in(&mut new, "share coin", ENGLISH_LIBRARY).unwrap();
    write_scene_file(&dir.join("b.dsl"), &new).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("elements.dsl")).unwrap(),
        elements
    );
    assert!(read_scene_file(&dir.join("b.dsl"))
        .unwrap()
        .element("key")
        .is_some());
}

#[test]
fn a_scene_never_shares_into_its_own_file() {
    for scene in ["elements.dsl", "Elements.dsl"] {
        let dir = game("own", &[]);
        let mut w = parse_dsl("scene b\ndef coin @rect(1,1)").unwrap();
        apply_patch_sharing_in(&mut w, "share coin", ENGLISH_LIBRARY).unwrap();
        write_scene_file(&dir.join(scene), &w).unwrap();
        assert_eq!(library_in(&dir), Some("elementos.dsl"));
        assert!(read_scene_file(&dir.join(scene))
            .unwrap()
            .element("coin")
            .is_some());
    }
}
