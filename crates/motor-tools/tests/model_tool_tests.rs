//! `make_model`: Sculta makes a `.glb` in assets/, and `list_assets` shows models.

use std::path::{Path, PathBuf};

use motor_tools::{find_sculta, list_assets, make_model};
use serde_json::json;

fn tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("motor_tools_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A GLB with no meshes, just an `asset.generator`.
fn empty_glb(generator: &str) -> Vec<u8> {
    let mut json =
        format!(r#"{{"asset":{{"version":"2.0","generator":"{generator}"}}}}"#).into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut out = Vec::new();
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(((12 + 8 + json.len()) as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    out
}

/// The real Sculta, or `None` (the test prints "Skipping" and passes).
fn sculta(test: &str) -> Option<PathBuf> {
    let found = find_sculta();
    if found.is_none() {
        eprintln!("Skipping {test}: Sculta not found (set ORBIT_ENGINE_SCULTA or add it to PATH)");
    }
    found
}

#[test]
fn bad_names_are_rejected_before_running_anything() {
    let dir = tempdir("bad_names");
    let fake = Path::new("/no/such/sculta");
    for name in ["", "../x", "a b", "Casa", "x.glb", &"a".repeat(41)] {
        let err = make_model(
            &dir,
            &json!({"name": name, "code": "x = box(1,1,1)"}),
            Some(fake),
        )
        .unwrap_err();
        assert!(err.contains("name"), "{name}: {err}");
    }
    assert!(make_model(&dir, &json!({"code": "x"}), Some(fake)).is_err());
}

#[test]
fn without_sculta_the_tool_says_what_to_do_instead() {
    let dir = tempdir("no_sculta");
    let err = make_model(
        &dir,
        &json!({"name": "casa", "code": "x = box(1,1,1)"}),
        None,
    )
    .unwrap_err();
    assert!(err.contains("Sculta"), "{err}");
    assert!(err.contains("@box"), "suggests building from shapes: {err}");
    assert!(!dir.join("casa.glb").exists());
}

#[test]
fn models_made_by_someone_else_are_never_overwritten() {
    let dir = tempdir("overwrite");
    std::fs::write(dir.join("casa.glb"), empty_glb("Blender 4.2")).unwrap();
    std::fs::write(dir.join("roto.glb"), b"broken").unwrap();
    for name in ["casa", "roto"] {
        let err = make_model(
            &dir,
            &json!({"name": name, "code": "x = box(1,1,1)"}),
            Some(Path::new("/no/such/sculta")),
        )
        .unwrap_err();
        assert!(err.contains("another name"), "{err}");
    }
    assert_eq!(std::fs::read(dir.join("roto.glb")).unwrap(), b"broken");
}

#[test]
fn list_assets_shows_models_with_size() {
    let dir = tempdir("list");
    std::fs::write(dir.join("nada.glb"), empty_glb("x")).unwrap();
    std::fs::write(dir.join("roto.glb"), b"broken").unwrap();
    let text = list_assets(&dir);
    assert!(text.contains("nada.glb model 0 meshes"), "{text}");
    assert!(text.contains("roto.glb invalid GLB"), "{text}");
}

#[test]
fn sculta_makes_a_model_with_a_short_report_and_no_image() {
    let Some(sculta) = sculta("sculta_makes_a_model_with_a_short_report_and_no_image") else {
        return;
    };
    let dir = tempdir("make").join("assets");
    let code = "base = box(2, 1, 1, z0=0) | mat(\"pared\", color=(0.9,0.8,0.6))\n\
                techo = box(2.2, 1.2, 0.5, z0=1) | mat(\"teja\", color=(0.7,0.2,0.1))";
    let made = make_model(&dir, &json!({"name": "casa", "code": code}), Some(&sculta)).unwrap();
    assert!(made.text.contains("assets/casa.glb"), "{}", made.text);
    assert!(made.text.contains("mdl(casa.glb)"), "{}", made.text);
    // Sculta is Z-up; the saved glTF is Y-up: 2.2 wide, 1.5 tall, 1.2 deep.
    assert!(made.text.contains("2.2x1.5x1.2"), "{}", made.text);
    // Tokens matter: no image unless asked, and a compact report.
    assert!(made.preview_png.is_none());
    assert!(
        made.text.len() < 600,
        "{} chars: {}",
        made.text.len(),
        made.text
    );
    assert!(dir.join("casa.glb").exists());

    // Remaking a Sculta model with the same name is allowed; `preview` adds the image.
    let again = make_model(
        &dir,
        &json!({"name": "casa", "code": "x = box(1,1,1)", "preview": true}),
        Some(&sculta),
    )
    .unwrap();
    assert!(again
        .preview_png
        .as_ref()
        .is_some_and(|p| p.starts_with(b"\x89PNG")));
}

#[test]
fn a_failing_script_reports_sculta_errors_and_writes_nothing() {
    let Some(sculta) = sculta("a_failing_script_reports_sculta_errors_and_writes_nothing") else {
        return;
    };
    let dir = tempdir("fail");
    let err = make_model(
        &dir,
        &json!({"name": "malo", "code": "x = nope(1)"}),
        Some(&sculta),
    )
    .unwrap_err();
    assert!(err.contains("Sculta"), "{err}");
    assert!(!dir.join("malo.glb").exists());
}

#[test]
fn name_alone_returns_the_language_reference() {
    let Some(sculta) = sculta("name_alone_returns_the_language_reference") else {
        return;
    };
    let dir = tempdir("help");
    let made = make_model(&dir, &json!({"name": "casa"}), Some(&sculta)).unwrap();
    assert!(made.text.contains("box("), "{}", made.text);
    assert!(made.preview_png.is_none());
    assert!(!dir.join("casa.glb").exists());
}
