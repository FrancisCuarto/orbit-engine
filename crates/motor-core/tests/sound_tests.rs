//! Sound in the DSL and in the simulation (F2). The core only says what should be heard.

use motor_core::{
    apply_patch, inspect_world_summary, parse_dsl, serialize_dsl, simulate, step, SimEvent, Sound,
    World,
};

const DT: f32 = 1.0 / 60.0;

fn sounds(events: &[SimEvent]) -> Vec<(String, f32)> {
    events
        .iter()
        .filter_map(|e| match e {
            SimEvent::Sound { file, vol } => Some((file.clone(), *vol)),
            _ => None,
        })
        .collect()
}

fn patched(dsl: &str, patch: &str) -> World {
    let mut w = parse_dsl(dsl).unwrap();
    apply_patch(&mut w, patch).unwrap_or_else(|e| panic!("{patch}: {e}"));
    w
}

fn music(file: &str, vol: f32) -> Option<Sound> {
    Some(Sound {
        file: file.into(),
        vol,
    })
}

#[test]
fn music_roundtrip() {
    let line = "scene a mode=2d bg=#101010 music=t/tema.ogg vol=0.6";
    let w = parse_dsl(line).unwrap();
    assert_eq!(w.config.music, music("t/tema.ogg", 0.6));
    assert_eq!(serialize_dsl(&w), line);
    let full = parse_dsl("scene a mode=2d bg=#101010 music=a.OGG vol=1").unwrap();
    assert_eq!(
        serialize_dsl(&full),
        "scene a mode=2d bg=#101010 music=a.OGG"
    );
    let silent = "scene a mode=2d bg=#101010";
    assert_eq!(serialize_dsl(&parse_dsl(silent).unwrap()), silent);
}

#[test]
fn music_patches() {
    let base = "scene a mode=2d bg=#101010";
    let w = patched(base, "scene music=a.ogg");
    assert_eq!(
        serialize_dsl(&w),
        "scene a mode=2d bg=#101010 music=a.ogg",
        "name, mode and bg stay"
    );
    let with = "scene a mode=2d bg=#101010 music=a.ogg vol=0.6";
    let config = |patch: &str| patched(with, patch).config.music;
    assert_eq!(config("scene vol=0.3"), music("a.ogg", 0.3));
    assert_eq!(config("scene music=b.wav"), music("b.wav", 1.0));
    assert_eq!(config("scene music=none"), None);
    assert_eq!(config("scene vol=0.3 music=c.ogg"), music("c.ogg", 0.3));
    assert_eq!(config("scene bg=#000000"), music("a.ogg", 0.6));

    for (dsl, patch) in [(base, "scene vol=0.3"), (with, "scene music=none vol=0.3")] {
        let mut w = parse_dsl(dsl).unwrap();
        let before = w.clone();
        let err = apply_patch(&mut w, patch).unwrap_err().to_string();
        assert!(err.contains("vol needs music"), "{err}");
        assert_eq!(w, before);
    }
}

#[test]
fn sound_action_roundtrip() {
    for rule in [
        "on start -> sound(a.ogg)",
        "on start -> sound(a.wav vol=0.5), win",
    ] {
        let dsl = format!("scene a mode=2d bg=#101010\n{rule}");
        assert_eq!(serialize_dsl(&parse_dsl(&dsl).unwrap()), dsl);
    }
}

#[test]
fn sound_errors() {
    let mut w = parse_dsl("scene a mode=2d music=a.ogg").unwrap();
    let before = w.clone();
    for (line, want) in [
        (
            "scene music=a.mp3",
            "only .ogg and .wav sounds are supported",
        ),
        ("scene music=../a.ogg", "relative to assets/"),
        ("scene music=", "needs a file name"),
        ("scene vol=1.5", "vol must be a number from 0 to 1"),
        ("scene vol=-1", "vol must be"),
        ("scene vol=x", "vol must be"),
        ("on start -> sound()", "needs a file name"),
        ("on start -> sound(a.ogg 0.5)", "vol="),
        ("on start -> sound(a.ogg vol=2)", "vol must be"),
        ("on start -> sound(a.ogg vol=1 vol=1)", "vol="),
    ] {
        let err = apply_patch(&mut w, line).unwrap_err().to_string();
        assert!(err.contains(want), "{line}: {err}");
        assert_eq!(w, before, "{line}");
    }
}

#[test]
fn sound_action_emits_the_event() {
    let play = || {
        let mut w = parse_dsl("scene a mode=2d\non timer(0.1) -> sound(a.ogg vol=0.5)").unwrap();
        let mut heard = Vec::new();
        for _ in 0..30 {
            step(&mut w, DT);
            heard.extend(sounds(&w.events).into_iter().map(|s| (w.tick, s)));
        }
        heard
    };
    assert_eq!(play(), [(6, ("a.ogg".to_string(), 0.5))]);
    assert_eq!(play(), play());
}

#[test]
fn sound_never_changes_the_game() {
    let game = |music: &str, sound: &str| {
        let mut w = parse_dsl(&format!(
            "scene a mode=2d{music}\nvar n=0\ne h @rect(1,1) at(0,3) +dyn +col\n\
             e s @rect(9,1) at(0,0) +static +col\non every(0.1) -> {sound}add(n 1)"
        ))
        .unwrap();
        simulate(&mut w, 120, DT);
        (w.entities, w.vars)
    };
    assert_eq!(game("", ""), game(" music=t.ogg", "sound(a.wav), "));
}

#[test]
fn summary_shows_the_music() {
    let summary = |dsl: &str| inspect_world_summary(&parse_dsl(dsl).unwrap());
    assert!(summary("scene a music=tema.ogg vol=0.5").contains(" music:tema.ogg"));
    assert!(!summary("scene a").contains("music"));
}
