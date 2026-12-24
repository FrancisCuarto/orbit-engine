//! The exported game's program without a window: it plays its `data` folder like `motor-cli run`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use motor_core::project::{DirSource, SceneSource};
use motor_core::{InputScript, MemSaves};

fn data_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orbit-player-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn play(data: &Path, more: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_motor-player"))
        .arg("--headless")
        .arg("--data")
        .arg(data)
        .args(more)
        .output()
        .unwrap()
}

#[test]
fn plays_a_game_like_motor_cli_run() {
    let nova = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/nova");
    let data = data_dir("nova");
    for entry in std::fs::read_dir(&nova).unwrap().flatten() {
        if entry.path().is_file() {
            std::fs::copy(entry.path(), data.join(entry.file_name())).unwrap();
        }
    }
    std::fs::write(data.join("exportar.orbit"), "title Nova\nid test1\n").unwrap();

    let source = DirSource::open(&nova).unwrap();
    let mut world = source.load("title").unwrap();
    world.logic.scene = Some("title".into());
    let script = InputScript::parse("0-400:right,60-70:jump").unwrap();
    let expected =
        motor_tools::play_script(&mut world, 400, &script, &source, &mut MemSaves::default());
    assert!(expected.contains("level1"), "{expected}");

    let args = ["--ticks", "400", "--inputs", "0-400:right,60-70:jump"];
    let out = play(&data, &args);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
}

#[test]
fn saves_go_on_in_the_next_run() {
    let data = data_dir("saves");
    std::fs::write(data.join("exportar.orbit"), "title S\nid test2\n").unwrap();
    std::fs::write(data.join("proyecto.orbit"), "game S start=a\n").unwrap();
    std::fs::write(
        data.join("a.dsl"),
        "scene a mode=2d\nvar n=0\non start -> load\non press(attack) -> add(n 5), save\n",
    )
    .unwrap();
    let saves = data.join("partidas");
    let saves = saves.to_str().unwrap();
    let args = ["--saves", saves, "--ticks", "20"];
    let first = play(&data, &[&args[..], &["--inputs", "5-6:attack"]].concat());
    assert!(first.status.success(), "{first:?}");
    let second = play(&data, &args);
    let text = String::from_utf8_lossy(&second.stdout);
    assert!(text.contains("n=5"), "{text}");
}

#[test]
fn without_its_files_it_says_what_to_do() {
    let out = play(&data_dir("empty"), &[]);
    assert!(!out.status.success());
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(text.contains(".zip"), "{text}");

    // Half extracted: the project file is missing.
    let data = data_dir("half");
    std::fs::write(data.join("exportar.orbit"), "title S\nid test3\n").unwrap();
    let out = play(&data, &[]);
    assert!(!out.status.success());
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(text.contains(".zip"), "{text}");
    assert!(text.contains("proyecto.orbit"), "{text}");
}
