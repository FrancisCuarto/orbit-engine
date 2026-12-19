use std::path::PathBuf;
use std::process::Command;

fn example(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/proyecto")
        .join(file)
}

fn run(file: &str, inputs: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_motor-cli"))
        .args(["run"])
        .arg(example(file))
        .args(["--ticks", "900", "--inputs", inputs])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// Level 1 (right, through the door at tick ~148), then level 2 from its entrance: right
/// over the coin, then forward to the exit.
const WIN: &str = "0-195:right,196-899:fwd";

#[test]
fn run_project_plays_from_the_start_scene() {
    let out = run("proyecto.orbit", WIN);
    assert!(out.contains("status=won"), "{out}");
    assert!(out.contains("scene(nivel2)"), "{out}");
    assert!(out.contains("scene(fin)"), "{out}");
    assert!(out.contains("var(monedas=3)"), "{out}");
    assert!(out.contains("hurt(jugador 2/3)"), "{out}");
}

#[test]
fn run_scene_follows_goto() {
    let out = run("nivel1.dsl", "0-299:right");
    assert!(out.contains("scene(nivel2)"), "{out}");
}

#[test]
fn broken_project_file_does_not_block_a_scene() {
    let dir = std::env::temp_dir().join(format!("orbit_cli_broken_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("proyecto.orbit"), "esto no es un proyecto\n").unwrap();
    std::fs::write(dir.join("a.dsl"), "scene a mode=2d\non start -> win\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_motor-cli"))
        .arg("run")
        .arg(dir.join("a.dsl"))
        .args(["--ticks", "5"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("status=won"));
    assert!(String::from_utf8_lossy(&out.stderr).contains("proyecto.orbit"));
    let _ = std::fs::remove_dir_all(&dir);
}
