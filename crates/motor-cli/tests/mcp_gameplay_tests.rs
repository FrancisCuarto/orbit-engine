use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

struct Session {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    reader: BufReader<std::process::ChildStdout>,
    next_id: u64,
}

impl Session {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_motor-cli"))
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn motor-cli mcp");
        let stdin = child.stdin.take().unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            stdin,
            reader,
            next_id: 1,
        }
    }

    fn rpc(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let req = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        writeln!(self.stdin, "{req}").unwrap();
        self.stdin.flush().unwrap();
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn call(&mut self, name: &str, arguments: Value) -> Value {
        self.rpc(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )["result"]
            .clone()
    }

    fn call_text(&mut self, name: &str, arguments: Value) -> String {
        let result = self.call(name, arguments);
        assert_ne!(result["isError"], json!(true), "{name} failed: {result}");
        result["content"][0]["text"].as_str().unwrap().to_string()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn play_test_feedback_and_inline_frame_via_mcp() {
    let dir =
        std::env::temp_dir().join(format!("orbit_engine_mcp_gameplay_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let scene = dir.join("level.dsl");
    std::fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/minigame.dsl"),
        &scene,
    )
    .unwrap();

    let mut s = Session::start();

    let init = s.rpc(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {} }),
    );
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");

    s.call_text("load_scene", json!({ "path": scene.to_str().unwrap() }));

    // Patch errors are atomic: the valid first line must not be applied.
    let bad = s.call(
        "apply_patch",
        json!({ "patch_str": "e tmp @box(1,1,1) at(0,0,0)\nd nope" }),
    );
    assert_eq!(bad["isError"], json!(true));
    assert!(s.call("get_entity", json!({ "id": "tmp" }))["isError"] == json!(true));

    // Scripted play-test reaches the goal.
    let sim = s.call_text(
        "simulate",
        json!({ "ticks": 600, "inputs": "0-500:right,60-70:jump" }),
    );
    assert!(sim.contains("status=won"), "{sim}");
    assert!(sim.contains("gameover(won)"), "{sim}");
    // The play-test ran on a copy: the same test again needs no reload.
    let again = s.call_text(
        "simulate",
        json!({ "ticks": 600, "inputs": "0-500:right,60-70:jump" }),
    );
    assert_eq!(again, sim);

    let player = s.call_text("get_entity", json!({ "id": "player" }));
    assert!(player.starts_with("player shape=box"), "{player}");

    // Feedback written by Studio next to the scene is readable and clearable.
    std::fs::write(
        dir.join("pin_feedback.json"),
        r#"[{"entity_id":"plat1","pos":[0.0,1.5,0.0],"note":"mas rapida"}]"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("intent.ir.txt"),
        "CARD c1 [Entidad] \"Player\": salto doble\n",
    )
    .unwrap();
    let fb = s.call_text("get_feedback", json!({ "clear": true }));
    assert!(fb.contains("PIN plat1 (0,1.5,0): mas rapida"), "{fb}");
    assert!(fb.contains("CARD c1"), "{fb}");
    assert!(!dir.join("pin_feedback.json").exists());
    assert_eq!(s.call_text("get_feedback", json!({})), "feedback: none");

    // capture_frame returns the PNG inline (skipped when no GPU adapter is available).
    let frame = s.call("capture_frame", json!({ "width": 64, "height": 48 }));
    if frame["isError"] != json!(true) {
        assert_eq!(frame["content"][0]["type"], "image");
        assert_eq!(frame["content"][0]["mimeType"], "image/png");
        assert!(frame["content"][0]["data"]
            .as_str()
            .unwrap()
            .starts_with("iVBORw0KGgo"));
    } else {
        eprintln!("capture_frame skipped: {frame}");
    }

    std::fs::remove_dir_all(&dir).ok();
}

/// Text block of a `capture_frame` result (content = [image, text]); `None` when the
/// machine has no GPU/software adapter (as in the other capture tests).
fn capture_note(s: &mut Session) -> Option<String> {
    let frame = s.call("capture_frame", json!({ "width": 32, "height": 32 }));
    if frame["isError"] == json!(true) {
        let text = frame["content"][0]["text"].as_str().unwrap_or_default();
        assert!(
            text.contains("renderer init error"),
            "capture failed: {frame}"
        );
        eprintln!("capture_frame skipped: {text}");
        return None;
    }
    Some(frame["content"][1]["text"].as_str().unwrap().to_string())
}

#[test]
fn sprites_via_mcp() {
    let dir = std::env::temp_dir().join(format!("aif-mcp-sprites-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]))
        .save(dir.join("assets/red.png"))
        .unwrap();
    let scene = dir.join("escena.dsl");
    std::fs::write(
        &scene,
        "scene s mode=2d\ndef heroe @rect(1,1) img(red.png)\ne h1 :heroe at(0,0)",
    )
    .unwrap();

    let mut s = Session::start();
    s.call_text("load_scene", json!({ "path": scene.to_str().unwrap() }));
    let assets = s.call_text("list_assets", json!({}));
    assert!(assets.contains("red.png 4x4"), "{assets}");
    if let Some(note) = capture_note(&mut s) {
        assert!(!note.contains("missing"), "{note}");
    }

    s.call_text("apply_patch", json!({ "patch_str": "p h1 img(nope.png)" }));
    if let Some(note) = capture_note(&mut s) {
        assert!(note.contains("missing assets: nope.png"), "{note}");
    }

    let entity = s.call_text("get_entity", json!({ "id": "h1" }));
    assert!(entity.contains("element=heroe"), "{entity}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn simulate_names_missing_sounds() {
    let dir = std::env::temp_dir().join(format!("aif-mcp-sounds-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    let scene = dir.join("escena.dsl");
    std::fs::write(&scene, "scene s mode=2d\non start -> sound(nada.ogg)").unwrap();
    let mut s = Session::start();
    s.call_text("load_scene", json!({ "path": scene }));
    let one = s.call_text("simulate", json!({ "ticks": 3 }));
    assert!(one.ends_with("; missing sounds: nada.ogg"), "{one}");
    let tries = s.call_text("simulate", json!({ "ticks": 3, "tries": ["", ""] }));
    assert_eq!(tries.matches("missing sounds").count(), 1, "{tries}");
    assert!(tries.ends_with("; missing sounds: nada.ogg"), "{tries}");

    let tone = include_bytes!("../../motor-core/tests/data/tone.ogg");
    std::fs::write(dir.join("assets/nada.ogg"), tone).unwrap();
    let there = s.call_text("simulate", json!({ "ticks": 3 }));
    assert!(!there.contains("missing"), "{there}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn load_scene_tells_about_the_project_and_simulate_follows_goto() {
    let examples = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut s = Session::start();
    s.rpc("initialize", json!({}));

    let level = examples.join("proyecto/nivel1.dsl");
    let text = s.call_text("load_scene", json!({ "path": level }));
    assert!(
        text.contains(
            "project Ejemplo_de_niveles start=nivel1 keep=monedas,hp scenes=fin,nivel1,nivel2"
        ),
        "{text}"
    );
    assert!(!text.contains("warn"), "{text}");
    let text = s.call_text("simulate", json!({ "ticks": 200, "inputs": "0-199:right" }));
    assert!(text.contains("scene(nivel2)"), "{text}");

    // A scene outside any project answers as before.
    let plain = examples.join("logica/monedas.dsl");
    let text = s.call_text("load_scene", json!({ "path": plain }));
    assert!(!text.contains("project"), "{text}");
}

#[test]
fn save_scene_writes_the_library() {
    let dir = std::env::temp_dir().join(format!("orbit_mcp_lib_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("elementos.dsl"), "def moneda @circle(0.3)\n").unwrap();
    std::fs::write(
        dir.join("a.dsl"),
        "scene a mode=2d\nuse elementos.dsl\ndef cofre @rect(1,1)\ne m :moneda at(0,0)\n",
    )
    .unwrap();

    let mut s = Session::start();
    s.rpc("initialize", json!({}));
    s.call_text("load_scene", json!({ "path": dir.join("a.dsl") }));
    let view = s.call_text("get_dsl_slice", json!({}));
    assert!(view.contains("use elementos.dsl moneda"), "{view}");
    s.call_text("apply_patch", json!({ "patch_str": "share cofre" }));
    let text = s.call_text("save_scene", json!({ "path": dir.join("a.dsl") }));
    assert!(text.contains("elementos.dsl"), "{text}");
    let lib = std::fs::read_to_string(dir.join("elementos.dsl")).unwrap();
    assert_eq!(lib, "def moneda @circle(0.3)\ndef cofre @rect(1,1)\n");
    assert!(!std::fs::read_to_string(dir.join("a.dsl"))
        .unwrap()
        .contains("def "));
}

#[test]
fn share_uses_the_shared_file_the_game_has() {
    let dir = std::env::temp_dir().join(format!("orbit_mcp_lib_en_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("elements.dsl"), "def coin @circle(0.3)\n").unwrap();

    // A new scene, never loaded from the game's folder.
    let mut s = Session::start();
    s.rpc("initialize", json!({}));
    let patch = "scene a mode=2d\ndef box @rect(1,1)\nshare box";
    s.call_text("apply_patch", json!({ "patch_str": patch }));
    let text = s.call_text("save_scene", json!({ "path": dir.join("a.dsl") }));
    assert!(text.contains("elements.dsl"), "{text}");
    let lib = std::fs::read_to_string(dir.join("elements.dsl")).unwrap();
    assert_eq!(lib, "def box @rect(1,1)\ndef coin @circle(0.3)\n");
    assert!(!dir.join("elementos.dsl").exists());
}

#[test]
fn capture_frame_from_a_camera() {
    let mut s = Session::start();
    s.rpc("initialize", json!({}));

    // Scene without cameras: error says so before creating the renderer.
    s.call_text(
        "apply_patch",
        json!({ "patch_str": "scene nocam mode=3d\ne box1 @box(2,2,2) at(0,0,0) col(#ff0000)" }),
    );
    let err = s.call(
        "capture_frame",
        json!({ "camera": "x", "width": 32, "height": 32 }),
    );
    assert_eq!(err["isError"], json!(true));
    assert_eq!(
        err["content"][0]["text"],
        "camera 'x' does not exist; this scene has no cameras"
    );

    // Scene with cameras: error lists them, also before creating the renderer.
    s.call_text(
        "apply_patch",
        json!({
            "patch_str": "cam a at(0,2,10) look(0,0,0)\n\
                          cam b at(0,0,-20) look(0,0,-30)\n\
                          e far @box(8,8,1) at(0,0,-26) col(#00ff00)"
        }),
    );
    let err = s.call(
        "capture_frame",
        json!({ "camera": "x", "width": 32, "height": 32 }),
    );
    assert_eq!(err["isError"], json!(true));
    assert_eq!(
        err["content"][0]["text"],
        "camera 'x' does not exist; this scene has: a, b"
    );

    // Capturing from camera "b" returns a different image than the default view.
    let normal = s.call("capture_frame", json!({ "width": 64, "height": 48 }));
    if normal["isError"] == json!(true) {
        let text = normal["content"][0]["text"].as_str().unwrap_or_default();
        assert!(
            text.contains("renderer init error"),
            "capture failed: {normal}"
        );
        eprintln!("capture_frame skipped: {text}");
        return;
    }
    let from_b = s.call(
        "capture_frame",
        json!({ "width": 64, "height": 48, "camera": "b" }),
    );
    assert_ne!(from_b["isError"], json!(true), "camera b failed: {from_b}");
    let normal_png = normal["content"][0]["data"].as_str().unwrap();
    let from_b_png = from_b["content"][0]["data"].as_str().unwrap();
    assert!(normal_png.starts_with("iVBORw0KGgo"));
    assert!(from_b_png.starts_with("iVBORw0KGgo"));
    assert_ne!(
        normal_png, from_b_png,
        "camera 'b' should show a different view"
    );
}
