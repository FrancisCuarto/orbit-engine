//! Sound in the DSL and in the simulation (F2). The core only says what should be heard.

use std::io::Cursor;

use motor_core::assets::{
    list_assets, list_model_assets, list_png_assets, missing_sounds, sound_seconds, AssetKind,
};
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

/// A `fmt ` chunk: format tag, channels, rate, bits.
fn fmt(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
    let block = channels * bits / 8;
    let mut out = tag.to_le_bytes().to_vec();
    out.extend(channels.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * u32::from(block)).to_le_bytes());
    out.extend(block.to_le_bytes());
    out.extend(bits.to_le_bytes());
    out
}

fn riff(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut body = b"WAVE".to_vec();
    for (id, data) in chunks {
        body.extend(*id);
        body.extend((data.len() as u32).to_le_bytes());
        body.extend(*data);
        body.extend(vec![0; data.len() % 2]);
    }
    let mut out = b"RIFF".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

fn seconds(bytes: &[u8]) -> Option<f32> {
    sound_seconds(Cursor::new(bytes))
}

#[test]
fn wav_length() {
    let pcm = fmt(1, 1, 22050, 16);
    let data = vec![0u8; 8820 * 2];
    let good = riff(&[(b"fmt ", &pcm), (b"data", &data)]);
    assert_eq!(seconds(&good), Some(0.4));
    let listed = riff(&[(b"LIST", b"even"), (b"fmt ", &pcm), (b"data", &data)]);
    assert_eq!(seconds(&listed), Some(0.4));
    let float = riff(&[(b"fmt ", &fmt(3, 1, 11025, 32)), (b"data", &data)]);
    assert_eq!(seconds(&float), Some(0.4));

    let extensible = |tag: u8, bits: u16| {
        let mut f = fmt(0xfffe, 1, 22050, bits);
        f.extend([22, 0, bits as u8, 0, 4, 0, 0, 0, tag, 0]);
        f.extend(*b"\0\0\0\0\x10\0\x80\0\0\xaa\0\x38\x9b\x71");
        riff(&[(b"fmt ", &f), (b"data", &data)])
    };
    assert_eq!(seconds(&extensible(1, 16)), Some(0.4));
    assert_eq!(seconds(&extensible(3, 32)), Some(0.2));

    // 24 bits in 4 bytes: `fmt` only makes whole containers.
    let mut wide = fmt(1, 1, 11025, 32);
    wide[14] = 24;
    assert_eq!(
        seconds(&riff(&[(b"fmt ", &wide), (b"data", &data)])),
        Some(0.4)
    );
    wide[14] = 16;
    let mut twenty = extensible(1, 24);
    // Valid bits, after RIFF (12), the chunk's header (8), the format (16) and its size (2).
    twenty[38] = 20;
    // 8192 bytes per sample, which is 65536 bits.
    let mut huge = extensible(1, 16);
    huge[28..34].copy_from_slice(&[0, 0x40, 0xc4, 0x0a, 0, 0x20]);
    let mut float_extra = fmt(3, 1, 11025, 32);
    float_extra.extend([4, 0]);
    let mut endless = good.clone();
    let at = good.len() - data.len() - 4;
    endless[at..at + 4].fill(0xff);
    let mut no_rate = pcm.clone();
    no_rate[4..12].fill(0);
    let mut no_byte_rate = pcm.clone();
    no_byte_rate[8..12].fill(0);
    let mut no_channels = pcm.clone();
    no_channels[2..4].fill(0);
    for (name, bad) in [
        (
            "adpcm",
            riff(&[(b"fmt ", &fmt(2, 1, 22050, 16)), (b"data", &data)]),
        ),
        (
            "f64",
            riff(&[(b"fmt ", &fmt(3, 1, 22050, 64)), (b"data", &data)]),
        ),
        ("other subformat", extensible(6, 16)),
        ("rate 0", riff(&[(b"fmt ", &no_rate), (b"data", &data)])),
        (
            "byte rate 0",
            riff(&[(b"fmt ", &no_byte_rate), (b"data", &data)]),
        ),
        (
            "channels 0",
            riff(&[(b"fmt ", &no_channels), (b"data", &data)]),
        ),
        ("no samples", riff(&[(b"fmt ", &pcm), (b"data", b"")])),
        ("no fmt", riff(&[(b"data", &data)])),
        (
            "16 bits in 4 bytes",
            riff(&[(b"fmt ", &wide), (b"data", &data)]),
        ),
        ("20 valid bits", twenty),
        ("huge samples", huge),
        (
            "float with extra",
            riff(&[(b"fmt ", &float_extra), (b"data", &data)]),
        ),
        ("length not whole samples", endless),
        (
            "odd chunk",
            riff(&[(b"LIST", b"odd"), (b"fmt ", &pcm), (b"data", &data)]),
        ),
        (
            "long fact",
            riff(&[(b"fact", b"12345678"), (b"fmt ", &pcm), (b"data", &data)]),
        ),
        ("only empty chunks", [&good[..12], &[0; 1 << 20]].concat()),
        ("empty", vec![]),
        ("cut", good[..10].to_vec()),
    ] {
        assert_eq!(seconds(&bad), None, "{name}");
    }
    // `data` says more than there is.
    assert_eq!(seconds(&good[..44 + 8820]), Some(0.2));
}

const TONE: &[u8] = include_bytes!("data/tone.ogg");

#[test]
fn ogg_length() {
    assert!((seconds(TONE).unwrap() - 0.4).abs() < 0.001);
    let mut opus = TONE.to_vec();
    opus[28..36].copy_from_slice(b"OpusHead");
    for bad in [b"just some text".as_slice(), &TONE[..30], &opus] {
        assert_eq!(seconds(bad), None);
    }
}

fn assets(name: &str, files: &[(&str, &[u8])]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("orbit-sound-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, bytes) in files {
        std::fs::write(dir.join(file), bytes).unwrap();
    }
    dir
}

#[test]
fn sounds_are_listed_apart_from_images_and_models() {
    let dir = assets(
        "list",
        &[("b.OGG", TONE), ("a.wav", b"no"), ("c.png", b"no")],
    );
    let all = list_assets(&dir);
    let names: Vec<_> = all
        .iter()
        .map(|a| (a.file.as_str(), a.kind, a.is_valid()))
        .collect();
    assert_eq!(
        names,
        [
            ("a.wav", AssetKind::Sound, false),
            ("b.OGG", AssetKind::Sound, true),
            ("c.png", AssetKind::Image, false),
        ]
    );
    assert_eq!(list_png_assets(&dir).len(), 1);
    assert_eq!(list_model_assets(&dir).len(), 0);
}

#[test]
fn missing_sounds_looks_everywhere() {
    let w = parse_dsl(
        "scene a mode=2d music=m.ogg\ndef d @rect(1,1) sfx(jump=d.wav)\n\
         e x @rect(1,1) at(0,0) sfx(land=x.wav hurt=ok.ogg)\n\
         on start -> sound(r.wav), sound(m.ogg), p(x sfx(hurt=p.wav))",
    )
    .unwrap();
    let dir = assets("missing", &[("ok.ogg", TONE), ("r.wav", b"broken")]);
    let all = ["d.wav", "m.ogg", "p.wav", "r.wav", "x.wav"];
    assert_eq!(missing_sounds(&w, &dir), all);
    for file in all {
        std::fs::write(dir.join(file), TONE).unwrap();
    }
    assert_eq!(missing_sounds(&w, &dir), [""; 0]);
}
