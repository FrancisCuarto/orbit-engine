use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

fn example_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/guardado")
}

#[test]
fn cli_runs_save_example() {
    let dir = example_dir();
    let script = std::fs::read_to_string(dir.join("guion.txt"))
        .expect("examples/guardado/guion.txt should exist");
    let out = Command::new(env!("CARGO_BIN_EXE_motor-cli"))
        .arg("run")
        .arg(dir.join("proyecto.orbit"))
        .args(["--ticks", "900", "--inputs", script.trim()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    for want in [
        "status=won",
        "saved(1)",
        "loaded(1 nivel1)",
        "scene(nivel2)",
        "saved(auto)",
    ] {
        assert!(stdout.contains(want), "missing {want} in:\n{stdout}");
    }
}

#[test]
fn cli_saves_dir_persists() {
    let dir = std::env::temp_dir().join(format!("orbit_cli_saves_persist_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let saves = dir.join("saves");
    std::fs::create_dir_all(&dir).unwrap();
    let scene = dir.join("a.dsl");
    std::fs::write(&scene, "scene a mode=2d\non start -> save\n").unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_motor-cli"))
        .arg("run")
        .arg(&scene)
        .args(["--ticks", "5", "--saves"])
        .arg(&saves)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("saved(1)"), "{stdout}");

    let save_file = saves.join("1.save");
    let text = std::fs::read_to_string(&save_file).expect("1.save should exist");
    assert!(text.starts_with("orbit-save 1"), "{text}");

    // A second run with the same --saves folder can load the saved game.
    let loader = dir.join("b.dsl");
    std::fs::write(&loader, "scene b mode=2d\non start -> load\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_motor-cli"))
        .arg("run")
        .arg(&loader)
        .args(["--ticks", "5", "--saves"])
        .arg(&saves)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("loaded(1 a)"), "{stdout}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cli_broken_save_file_reports() {
    let dir = std::env::temp_dir().join(format!("orbit_cli_saves_broken_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let saves = dir.join("saves");
    std::fs::create_dir_all(&saves).unwrap();
    std::fs::write(saves.join("1.save"), "basura").unwrap();
    let scene = dir.join("a.dsl");
    std::fs::write(&scene, "scene a mode=2d\non start -> load\n").unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_motor-cli"))
        .arg("run")
        .arg(&scene)
        .args(["--ticks", "5", "--saves"])
        .arg(&saves)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("failed(load: "), "{stdout}");
    assert!(
        stdout.contains("not an Orbit Engine saved game"),
        "{stdout}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_simulate_runs_save_example_in_memory() {
    let dir = example_dir();
    let script = std::fs::read_to_string(dir.join("guion.txt")).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_motor-cli"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn motor-cli mcp");
    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());

    let mut call = |id: u64, name: &str, arguments: Value| -> String {
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        });
        writeln!(stdin, "{req}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let resp: Value = serde_json::from_str(&line).unwrap();
        assert_ne!(resp["result"]["isError"], json!(true), "{resp}");
        resp["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string()
    };

    // Unsaved scene reports unfollowed save.
    call(
        1,
        "apply_patch",
        json!({"patch_str": "scene unsaved mode=2d\non start -> save"}),
    );
    let unsaved = call(2, "simulate", json!({"ticks": 5}));
    assert!(
        unsaved.contains("save not followed: save the scene in the game's folder first"),
        "{unsaved}"
    );

    // Loading the example scene gives MCP the folder and scene name so save/load/autosave work.
    let loaded = call(3, "load_scene", json!({"path": dir.join("nivel1.dsl")}));
    assert!(!loaded.contains("warn"), "{loaded}");
    let sim = call(
        4,
        "simulate",
        json!({"ticks": 900, "inputs": script.trim()}),
    );
    for want in [
        "status=won",
        "saved(1)",
        "loaded(1 nivel1)",
        "scene(nivel2)",
        "saved(auto)",
    ] {
        assert!(sim.contains(want), "missing {want} in:\n{sim}");
    }

    drop(stdin);
    let _ = child.wait();
}
