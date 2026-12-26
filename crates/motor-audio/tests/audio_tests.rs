//! What a game sounds like, sample by sample: these tests never open a sound device.

use std::path::{Path, PathBuf};

use motor_audio::Audio;
use motor_core::{parse_dsl, SimEvent, World};

const TONE: &[u8] = include_bytes!("../../motor-core/tests/data/tone.ogg");
/// Samples (both channels) in a second.
const SECOND: usize = 48000 * 2;

fn wav(rate: u32, samples: impl Iterator<Item = f32>) -> Vec<u8> {
    let data: Vec<u8> = samples
        .flat_map(|s| ((s * 32767.0) as i16).to_le_bytes())
        .collect();
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(b"\x02\0\x10\0data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}

/// A tone of `seconds` with a peak of 0.5.
fn beep(seconds: f32) -> Vec<u8> {
    let n = (seconds * 24000.0) as usize;
    wav(24000, (0..n).map(|i| (i as f32 * 0.12).sin() * 0.5))
}

fn folder(name: &str, files: &[(&str, Vec<u8>)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orbit-audio-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, bytes) in files {
        std::fs::write(dir.join(file), bytes).unwrap();
    }
    dir
}

fn offline(dir: &Path) -> (Audio, impl Iterator<Item = f32>) {
    let (mut audio, heard) = Audio::offline();
    audio.set_dir(Some(dir.to_path_buf()));
    (audio, heard)
}

fn scene(music: &str) -> World {
    parse_dsl(&format!("scene a mode=2d {music}")).unwrap()
}

fn sound(file: &str, vol: f32) -> SimEvent {
    SimEvent::Sound {
        file: file.into(),
        vol,
    }
}

/// Listens for `seconds` and returns the peak.
fn peak(heard: &mut impl Iterator<Item = f32>, seconds: f32) -> f32 {
    heard
        .take((seconds * SECOND as f32) as usize)
        .fold(0.0, |max, s| max.max(s.abs()))
}

const SILENT: f32 = 0.001;

#[test]
fn music_loops() {
    let dir = folder("loop", &[("m.wav", beep(0.1))]);
    let (mut audio, mut heard) = offline(&dir);
    audio.frame(&scene("music=m.wav"), &[]);
    for _ in 0..10 {
        assert!(peak(&mut heard, 0.05) > 0.4);
    }
}

#[test]
fn music_volume() {
    let ramp = wav(24000, (0..24000).map(|i| i as f32 / 24000.0));
    let dir = folder("volume", &[("m.wav", beep(1.0)), ("ramp.wav", ramp)]);
    let (mut audio, mut heard) = offline(&dir);
    audio.frame(&scene("music=m.wav"), &[]);
    let full = peak(&mut heard, 0.2);
    let (mut audio, mut heard) = offline(&dir);
    audio.frame(&scene("music=m.wav vol=0.5"), &[]);
    let half = peak(&mut heard, 0.2);
    assert!((half / full - 0.5).abs() < 0.05, "{half} {full}");

    let (mut audio, mut heard) = offline(&dir);
    audio.frame(&scene("music=ramp.wav"), &[]);
    assert!((peak(&mut heard, 0.5) - 0.5).abs() < 0.03);
    audio.frame(&scene("music=ramp.wav vol=0.5"), &[]);
    peak(&mut heard, 0.1);
    let later = peak(&mut heard, 0.1);
    assert!(
        (later - 0.35).abs() < 0.03,
        "goes on at half volume: {later}"
    );
}

#[test]
fn same_music_goes_on_in_the_next_scene() {
    let ramp = wav(24000, (0..24000).map(|i| i as f32 / 24000.0));
    let dir = folder("next", &[("ramp.wav", ramp), ("b.wav", beep(1.0))]);
    let (mut audio, mut heard) = offline(&dir);
    audio.frame(&scene("music=ramp.wav"), &[]);
    peak(&mut heard, 0.5);
    let mut other = scene("music=ramp.wav");
    other.config.name = "b".into();
    audio.frame(&other, &[]);
    let later = peak(&mut heard, 0.1);
    assert!((later - 0.6).abs() < 0.03, "not from the start: {later}");

    audio.frame(&scene("music=b.wav"), &[]);
    peak(&mut heard, 0.05);
    assert!(
        (peak(&mut heard, 0.1) - 0.5).abs() < 0.03,
        "only the new one"
    );
    audio.frame(&scene(""), &[]);
    peak(&mut heard, 0.05);
    assert!(peak(&mut heard, 0.2) < SILENT);
}

#[test]
fn events_play_once() {
    let dir = folder("once", &[("s.wav", beep(0.1))]);
    let (mut audio, mut heard) = offline(&dir);
    audio.frame(&scene(""), &[sound("s.wav", 1.0)]);
    let one = peak(&mut heard, 0.1);
    assert!(one > 0.4);
    peak(&mut heard, 0.2);
    assert!(peak(&mut heard, 0.3) < SILENT);

    audio.frame(&scene(""), &[sound("s.wav", 0.2), sound("s.wav", 1.0)]);
    let two = peak(&mut heard, 0.1);
    assert!((two - one).abs() < 0.02, "one sound: {two} {one}");
}

#[test]
fn at_most_32_effects() {
    // A constant, so the peak counts how many there are.
    let flat = wav(24000, (0..48000).map(|_| 0.01));
    let dir = folder("many", &[("s.wav", flat)]);
    let (mut audio, mut heard) = offline(&dir);
    for _ in 0..100 {
        audio.frame(&scene(""), &[sound("s.wav", 1.0)]);
        peak(&mut heard, 0.01);
    }
    let all = peak(&mut heard, 0.05);
    assert!((all / 0.01 - 32.0).abs() < 1.0, "{all}");
}

/// A device that is open but does not ask for samples must not gather open files.
#[cfg(target_os = "linux")]
#[test]
fn a_stalled_device_does_not_gather_files() {
    let dir = folder("stalled", &[("s.wav", beep(0.1))]);
    let file = dir.join("s.wav");
    let (mut audio, mut heard) = offline(&dir);
    for _ in 0..300 {
        audio.frame(&scene(""), &[sound("s.wav", 1.0)]);
    }
    let open = std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .filter(|f| std::fs::read_link(f.as_ref().unwrap().path()).is_ok_and(|to| to == file))
        .count();
    assert!(open <= 64, "{open}");
    peak(&mut heard, 0.3);
    audio.frame(&scene(""), &[sound("s.wav", 1.0)]);
    assert!(peak(&mut heard, 0.1) > 0.4, "it is heard again");
}

#[test]
fn pause_and_stop() {
    let ramp = wav(24000, (0..24000).map(|i| i as f32 / 24000.0));
    let dir = folder("pause", &[("ramp.wav", ramp), ("s.wav", beep(0.5))]);
    let (mut audio, mut heard) = offline(&dir);
    let world = scene("music=ramp.wav");
    audio.frame(&world, &[sound("s.wav", 0.1)]);
    peak(&mut heard, 0.3);
    audio.set_paused(true);
    peak(&mut heard, 0.02);
    assert!(peak(&mut heard, 1.0) < SILENT);
    audio.set_paused(false);
    let on = peak(&mut heard, 0.1);
    assert!((0.38..0.5).contains(&on), "goes on where it was: {on}");
    audio.stop();
    peak(&mut heard, 0.02);
    assert!(peak(&mut heard, 0.5) < SILENT);
    audio.frame(&world, &[]);
    assert!(peak(&mut heard, 0.1) < 0.12, "from the start");
}

#[test]
fn ogg_plays() {
    let dir = folder("ogg", &[("t.ogg", TONE.to_vec())]);
    let (mut audio, mut heard) = offline(&dir);
    audio.frame(&scene(""), &[sound("t.ogg", 1.0)]);
    assert!(peak(&mut heard, 0.3) > 0.05);
}

#[test]
fn missing_and_broken_files_are_silent() {
    let mut no_rate = beep(0.1);
    no_rate[24..32].fill(0);
    let dir = folder(
        "broken",
        &[
            ("text.ogg", b"hello".to_vec()),
            ("cut.ogg", TONE[..60].to_vec()),
            ("empty.wav", vec![]),
            ("rate.wav", no_rate),
        ],
    );
    let (mut audio, mut heard) = offline(&dir);
    for file in ["no.ogg", "text.ogg", "cut.ogg", "empty.wav", "rate.wav"] {
        audio.frame(&scene(&format!("music={file}")), &[sound(file, 1.0)]);
        audio.listen(file, 1.0);
        assert_eq!(audio.listening(), None, "{file}");
        assert!(peak(&mut heard, 0.1) < SILENT, "{file}");
    }

    // A music that is missing is looked for once.
    let world = scene("music=late.wav");
    audio.frame(&world, &[]);
    std::fs::write(dir.join("late.wav"), beep(0.5)).unwrap();
    audio.frame(&world, &[]);
    assert!(peak(&mut heard, 0.1) < SILENT);
    audio.stop();
    audio.frame(&world, &[]);
    assert!(peak(&mut heard, 0.1) > 0.4);
}

/// Whatever is wrong inside a file, the game goes on.
#[test]
fn damaged_files_never_panic() {
    let good = [("d.ogg", TONE.to_vec()), ("d.wav", beep(0.1))];
    let dir = folder("damaged", &[]);
    let mut seed = 7u32;
    let mut random = move |n: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize % n
    };
    for round in 0..300 {
        let (file, bytes) = &good[round % 2];
        let mut bytes = bytes.clone();
        for _ in 0..1 + random(8) {
            let at = random(bytes.len());
            bytes[at] = random(256) as u8;
        }
        bytes.truncate(bytes.len() - random(2) * random(bytes.len()));
        std::fs::write(dir.join(file), bytes).unwrap();
        let (mut audio, mut heard) = offline(&dir);
        audio.frame(&scene(&format!("music={file}")), &[sound(file, 1.0)]);
        assert!(peak(&mut heard, 0.6).is_finite());
        audio.frame(&scene(""), &[]);
    }
}

#[test]
fn listen_toggles() {
    let dir = folder("listen", &[("s.wav", beep(0.2)), ("t.wav", beep(0.2))]);
    let (mut audio, mut heard) = offline(&dir);
    audio.set_paused(true);
    audio.listen("s.wav", 1.0);
    assert_eq!(audio.listening(), Some("s.wav"));
    assert!(
        peak(&mut heard, 0.05) > 0.4,
        "also while the game is paused"
    );
    audio.listen("s.wav", 1.0);
    assert_eq!(audio.listening(), None);
    peak(&mut heard, 0.02);
    assert!(peak(&mut heard, 0.05) < SILENT);

    audio.listen("s.wav", 1.0);
    audio.listen("t.wav", 1.0);
    assert_eq!(
        audio.listening(),
        Some("t.wav"),
        "another one takes its place"
    );
    peak(&mut heard, 0.4);
    assert_eq!(audio.listening(), None, "it ended");
}

#[test]
fn without_a_device_nothing_waits() {
    let dir = folder("lost", &[("s.wav", beep(0.2))]);
    let (mut audio, heard) = offline(&dir);
    audio.frame(&scene("music=s.wav"), &[]);
    audio.listen("s.wav", 1.0);
    drop(heard);
    assert_eq!(audio.listening(), None);
    audio.frame(&scene("music=s.wav"), &[sound("s.wav", 1.0)]);
}
