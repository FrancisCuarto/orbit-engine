//! Sound in the DSL and in the simulation (F2). The core only says what should be heard.

use motor_core::{
    apply_patch, get_entity_state, inspect_world_summary, parse_dsl, serialize_dsl, simulate, step,
    InputScript, SimEvent, Sound, World,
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

#[test]
fn sfx_roundtrip() {
    let dsl = "\
scene a mode=2d bg=#101010
def d @rect(1,1) mdl(m.glb) sfx(jump=a.wav land=t/b.ogg hurt=c.wav vol=0.8) +dyn
e x @rect(1,1) at(0,0) mdl(m.glb) sfx(jump=a.wav) +static
e y @rect(1,1) at(3,0) sfx(land=b.ogg hurt=c.wav)";
    let w = parse_dsl(dsl).unwrap();
    assert_eq!(serialize_dsl(&w), dsl);
    assert_eq!(parse_dsl(&serialize_dsl(&w)).unwrap(), w);
    let messy =
        parse_dsl("scene a\ne x @box(1,1,1) +static sfx(vol=0.5 hurt=c.wav jump=a.wav)").unwrap();
    assert!(serialize_dsl(&messy).ends_with("sfx(jump=a.wav hurt=c.wav vol=0.5) +static"));
}

#[test]
fn sfx_errors() {
    let mut w = parse_dsl("scene a\ne h @box(1,1,1) at(0,0,0)").unwrap();
    let before = w.clone();
    for sfx in [
        "sfx()",
        "sfx(vol=0.5)",
        "sfx(jump=)",
        "sfx(run=a.wav)",
        "sfx(jump=a.mp3)",
        "sfx(jump=a.wav vol=2)",
        "sfx(jump=a.wav jump=b.wav)",
    ] {
        assert!(apply_patch(&mut w, &format!("p h {sfx}")).is_err(), "{sfx}");
        assert_eq!(w, before, "{sfx}");
    }
}

#[test]
fn sfx_on_copies() {
    let dsl = "\
scene a mode=2d bg=#101010
def d @rect(1,1) sfx(jump=a.wav)
e own :d at(0,0) sfx(jump=b.wav vol=0.5)
e mute :d at(2,0) -sfx
e same :d at(4,0)";
    let mut w = parse_dsl(dsl).unwrap();
    assert_eq!(serialize_dsl(&w), dsl);
    apply_patch(&mut w, "def d @rect(1,1) sfx(hurt=c.wav)").unwrap();
    let out = serialize_dsl(&w);
    assert!(out.contains("e own :d at(0,0) sfx(jump=b.wav vol=0.5)"));
    assert!(out.contains("e mute :d at(2,0) -sfx"));
    assert!(out.ends_with("e same :d at(4,0)"));
    let sfx = |id: &str| w.get_entity(id).unwrap().sfx.clone();
    assert_eq!(sfx("same").unwrap().hurt.as_deref(), Some("c.wav"));
    assert_eq!(sfx("same").unwrap().jump, None);
    assert_eq!(sfx("mute"), None);
}

#[test]
fn sfx_patch() {
    let dsl = "scene a mode=2d bg=#101010\ne h @rect(1,1) at(0,0) sfx(hurt=c.wav vol=0.5)";
    let w = patched(dsl, "p h sfx(jump=a.wav)");
    assert!(serialize_dsl(&w).ends_with("at(0,0) sfx(jump=a.wav)"));
    let w = patched(dsl, "p h -sfx");
    assert!(serialize_dsl(&w).ends_with("at(0,0)"));

    let mut w = parse_dsl(&format!("{dsl}\non start -> p(h sfx(jump=a.wav))")).unwrap();
    step(&mut w, DT);
    let sfx = w.get_entity("h").unwrap().sfx.clone().unwrap();
    assert_eq!((sfx.jump.as_deref(), sfx.hurt), (Some("a.wav"), None));
}

/// Plays with `input` per tick and returns `(tick, file)` for each sound.
fn heard(w: &mut World, ticks: u32, input: &str) -> Vec<(u64, String)> {
    let script = InputScript::parse(input).unwrap();
    let mut out = Vec::new();
    for t in 0..ticks {
        w.input = script.at(t);
        step(w, DT);
        let tick = w.tick;
        out.extend(sounds(&w.events).into_iter().map(|(f, _)| (tick, f)));
    }
    out
}

const HERO: &str = "scene a mode=2d\n\
    e s1 @rect(2,1) at(0,0) +static +col\ne s2 @rect(2,1) at(2,0) +static +col\n\
    e s3 @rect(9,1) at(7.5,-0.05) +static +col\n\
    e h @rect(1,1) at(0,1) sfx(jump=a.wav land=b.wav vol=0.8) +dyn +col +ctrl_basic";

#[test]
fn jump_sounds_once_per_jump() {
    let mut w = parse_dsl(HERO).unwrap();
    // The second press comes in the air.
    let all = heard(&mut w, 60, "10:jump,30:jump");
    let jumps: Vec<_> = all.iter().filter(|(_, f)| f == "a.wav").collect();
    assert_eq!(jumps, [&(11, "a.wav".to_string())]);
}

#[test]
fn landing_needs_a_real_fall() {
    let mut w = parse_dsl(HERO).unwrap();
    assert_eq!(heard(&mut w, 120, ""), [], "resting on the ground");
    assert_eq!(
        heard(&mut w, 60, "0-59:right"),
        [],
        "blocks and a small step"
    );
    assert!(w.get_entity("h").unwrap().transform.pos.x > 4.0);

    let script = InputScript::parse("0:jump").unwrap();
    let mut landed = Vec::new();
    for t in 0..120 {
        w.input = script.at(t);
        let before = w.get_entity("h").unwrap().physics.grounded;
        step(&mut w, DT);
        let touched_down = !before && w.get_entity("h").unwrap().physics.grounded;
        let sounded = sounds(&w.events).contains(&("b.wav".to_string(), 0.8));
        assert_eq!(touched_down, sounded, "tick {t}");
        landed.extend(sounded.then_some(t));
    }
    assert_eq!(landed.len(), 1);

    let mut w = parse_dsl(
        "scene a\ne s @box(5,1,5) at(0,0,0) +static +col\n\
         e c @box(1,1,1) at(0,4,0) sfx(land=b.wav) +dyn +col",
    )
    .unwrap();
    assert_eq!(heard(&mut w, 200, "").len(), 1);
}

#[test]
fn hurt_sounds_when_health_is_lost() {
    let mut w = parse_dsl(
        "scene a mode=2d\ne h @rect(1,1) at(0,0) sfx(hurt=c.wav) +ctrl_basic +hp(3)\n\
         e p @rect(1,1) at(0,0) +hazard",
    )
    .unwrap();
    let events = simulate(&mut w, 130, DT);
    let hurts = events
        .iter()
        .filter(|e| matches!(e, SimEvent::Hurt { .. }))
        .count();
    assert_eq!((hurts, sounds(&events).len()), (3, 3));

    let mut w = parse_dsl(
        "scene a mode=2d\ne h @rect(1,1) at(0,0) sfx(hurt=c.wav) +ctrl_basic +hp(3)\n\
         on press(attack) -> hurt(self)",
    )
    .unwrap();
    assert_eq!(
        heard(&mut w, 30, "5:attack,9:attack"),
        [(6, "c.wav".to_string())]
    );
}

#[test]
fn sfx_are_deterministic() {
    let play = |dsl: &str| {
        let mut w = parse_dsl(dsl).unwrap();
        let heard = heard(&mut w, 240, "0-60:right,20:jump,115:jump");
        (heard, w.get_entity("h").unwrap().transform.pos)
    };
    let with = play(HERO);
    assert_eq!(with, play(HERO));
    assert_eq!(with.0.len(), 4);
    let without = HERO.replace(" sfx(jump=a.wav land=b.wav vol=0.8)", "");
    assert_eq!(play(&without), (vec![], with.1));
}

#[test]
fn get_entity_shows_the_sfx() {
    let w = parse_dsl("scene a\ne h @box(1,1,1) sfx(hurt=c.wav jump=a.wav)").unwrap();
    let state = get_entity_state(&w, "h").unwrap();
    assert!(state.ends_with(" sfx=jump:a.wav,hurt:c.wav"), "{state}");
}
