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
