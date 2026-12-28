//! Files referenced from the DSL and stored in the scene's `assets/` folder: PNG images
//! (`img(...)`), `.glb` 3D models (`mdl(...)`) and `.ogg`/`.wav` sounds (`music=`, `sound(...)`,
//! `sfx(...)`).

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use glam::{Mat4, Quat, Vec3};
use serde_json::Value;

use crate::dsl::{parse_sfx, strip_func, tokenize_line};
use crate::types::{RuleAction, Sfx, World};

/// What kind of file an asset is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetKind {
    #[default]
    Image,
    Model,
    Sound,
}

/// A file found in `assets/`. An image with `width == height == 0`, a model with no
/// `model` info, or a sound with no `seconds`, is listed but not usable (broken or unsupported).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AssetInfo {
    /// Path relative to `assets/`, with `/` separators (what `img(...)`/`mdl(...)` expect).
    pub file: String,
    pub width: u32,
    pub height: u32,
    pub kind: AssetKind,
    /// Model details, for valid `.glb` files.
    pub model: Option<GlbInfo>,
    /// Length of a valid sound.
    pub seconds: Option<f32>,
}

impl AssetInfo {
    pub fn is_valid(&self) -> bool {
        match self.kind {
            AssetKind::Image => self.width > 0 && self.height > 0,
            AssetKind::Model => self.model.is_some(),
            AssetKind::Sound => self.seconds.is_some(),
        }
    }
}

/// What a `.glb` holds, read from its JSON chunk without decoding meshes or textures.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlbInfo {
    pub meshes: usize,
    pub animations: usize,
    /// Bounding-box size of the default scene (x, y, z), node transforms applied.
    pub size: [f32; 3],
    /// `asset.generator` (e.g. `sculta-core 0.4.7`), empty when absent.
    pub generator: String,
}

/// Reads a binary glTF (`.glb`) header and JSON chunk. `None` when it is not a valid GLB.
pub fn glb_info(bytes: &[u8]) -> Option<GlbInfo> {
    let json = glb_json(bytes)?;
    let len = |key: &str| json.get(key).and_then(Value::as_array).map_or(0, Vec::len);
    let generator = json
        .pointer("/asset/generator")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let (min, max) = scene_bounds(&json).unwrap_or((Vec3::ZERO, Vec3::ZERO));
    Some(GlbInfo {
        meshes: len("meshes"),
        animations: len("animations"),
        size: (max - min).to_array(),
        generator,
    })
}

/// The parsed JSON chunk of a GLB container (magic, version 2, first chunk `JSON`).
fn glb_json(bytes: &[u8]) -> Option<Value> {
    let u32_at = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    if bytes.get(0..4)? != b"glTF" || u32_at(4)? != 2 || bytes.get(16..20)? != b"JSON" {
        return None;
    }
    let len = u32_at(12)? as usize;
    let chunk = bytes.get(20..20usize.checked_add(len)?)?;
    let json: Value = serde_json::from_slice(chunk).ok()?;
    json.get("asset")?;
    Some(json)
}

/// Bounds of every mesh in the default scene (or all root nodes), from the POSITION
/// accessors' `min`/`max` corners transformed by each node's world matrix.
fn scene_bounds(json: &Value) -> Option<(Vec3, Vec3)> {
    let nodes = json.get("nodes")?.as_array()?;
    let roots: Vec<usize> = match json
        .get("scenes")
        .and_then(Value::as_array)
        .and_then(|s| s.get(json.get("scene").and_then(Value::as_u64).unwrap_or(0) as usize))
        .and_then(|s| s.get("nodes"))
        .and_then(Value::as_array)
    {
        Some(list) => list
            .iter()
            .filter_map(|n| n.as_u64())
            .map(|n| n as usize)
            .collect(),
        None => (0..nodes.len()).collect(),
    };
    let mut bounds: Option<(Vec3, Vec3)> = None;
    let mut stack: Vec<(usize, Mat4, u32)> =
        roots.into_iter().map(|n| (n, Mat4::IDENTITY, 0)).collect();
    while let Some((idx, parent, depth)) = stack.pop() {
        let Some(node) = nodes.get(idx) else { continue };
        if depth > 64 {
            continue; // malformed (cyclic) hierarchy
        }
        let world = parent * node_matrix(node);
        if let Some(mesh) = node.get("mesh").and_then(Value::as_u64) {
            for (lo, hi) in mesh_position_bounds(json, mesh as usize) {
                for i in 0..8 {
                    let corner = Vec3::new(
                        if i & 1 == 0 { lo.x } else { hi.x },
                        if i & 2 == 0 { lo.y } else { hi.y },
                        if i & 4 == 0 { lo.z } else { hi.z },
                    );
                    let p = world.transform_point3(corner);
                    bounds = Some(match bounds {
                        Some((a, b)) => (a.min(p), b.max(p)),
                        None => (p, p),
                    });
                }
            }
        }
        for child in node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(c) = child.as_u64() {
                stack.push((c as usize, world, depth + 1));
            }
        }
    }
    bounds
}

fn vec3_of(v: Option<&Value>) -> Option<Vec3> {
    let a = v?.as_array()?;
    let f = |i: usize| a.get(i).and_then(Value::as_f64).map(|x| x as f32);
    Some(Vec3::new(f(0)?, f(1)?, f(2)?))
}

fn node_matrix(node: &Value) -> Mat4 {
    if let Some(m) = node.get("matrix").and_then(Value::as_array) {
        let cols: Vec<f32> = m
            .iter()
            .filter_map(Value::as_f64)
            .map(|x| x as f32)
            .collect();
        if cols.len() == 16 {
            return Mat4::from_cols_slice(&cols);
        }
    }
    let t = vec3_of(node.get("translation")).unwrap_or(Vec3::ZERO);
    let s = vec3_of(node.get("scale")).unwrap_or(Vec3::ONE);
    let r = node
        .get("rotation")
        .and_then(Value::as_array)
        .map(|q| {
            q.iter()
                .filter_map(Value::as_f64)
                .map(|x| x as f32)
                .collect::<Vec<_>>()
        })
        .filter(|q| q.len() == 4)
        .map_or(Quat::IDENTITY, |q| {
            Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize()
        });
    Mat4::from_scale_rotation_translation(s, r, t)
}

fn mesh_position_bounds(json: &Value, mesh: usize) -> Vec<(Vec3, Vec3)> {
    let Some(prims) = json
        .pointer(&format!("/meshes/{mesh}/primitives"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    prims
        .iter()
        .filter_map(|p| {
            let acc = p.pointer("/attributes/POSITION")?.as_u64()?;
            let acc = json.pointer(&format!("/accessors/{acc}"))?;
            Some((vec3_of(acc.get("min"))?, vec3_of(acc.get("max"))?))
        })
        .collect()
}

/// Width and height from a PNG header (signature + `IHDR`), without decoding the image.
pub fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

/// Every `.png` (any case) under `dir`, recursively, sorted by path. A missing folder is
/// simply empty.
pub fn list_png_assets(dir: &Path) -> Vec<AssetInfo> {
    let mut out: Vec<AssetInfo> = list_assets(dir)
        .into_iter()
        .filter(|a| a.kind == AssetKind::Image)
        .collect();
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

/// Every `.png`, `.glb`, `.ogg` and `.wav` (any case) under `dir`, recursively, sorted by path.
pub fn list_assets(dir: &Path) -> Vec<AssetInfo> {
    let mut out = Vec::new();
    collect_assets(dir, "", &mut out);
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

/// Every `.glb` (any case) under `dir`, recursively, sorted by path.
pub fn list_model_assets(dir: &Path) -> Vec<AssetInfo> {
    list_assets(dir)
        .into_iter()
        .filter(|a| a.kind == AssetKind::Model)
        .collect()
}

fn collect_assets(dir: &Path, prefix: &str, out: &mut Vec<AssetInfo>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = format!("{prefix}{name}");
        let path = entry.path();
        let lower = name.to_ascii_lowercase();
        if path.is_dir() {
            collect_assets(&path, &format!("{rel}/"), out);
        } else if lower.ends_with(".png") {
            let (width, height) = read_header(&path).unwrap_or((0, 0));
            out.push(AssetInfo {
                file: rel,
                width,
                height,
                ..AssetInfo::default()
            });
        } else if lower.ends_with(".glb") {
            let model = std::fs::read(&path).ok().and_then(|b| glb_info(&b));
            out.push(AssetInfo {
                file: rel,
                kind: AssetKind::Model,
                model,
                ..AssetInfo::default()
            });
        } else if is_sound(&lower) {
            out.push(AssetInfo {
                file: rel,
                kind: AssetKind::Sound,
                seconds: seconds_of(&path),
                ..AssetInfo::default()
            });
        }
    }
}

fn is_sound(lowercase_name: &str) -> bool {
    lowercase_name.ends_with(".ogg") || lowercase_name.ends_with(".wav")
}

fn seconds_of(path: &Path) -> Option<f32> {
    sound_seconds(std::fs::File::open(path).ok()?)
}

/// Length of a `.wav` (PCM or float) or `.ogg` (Vorbis), from its headers. `None` when the engine
/// cannot play it.
pub fn sound_seconds(mut file: impl Read + Seek) -> Option<f32> {
    let magic: [u8; 4] = read_bytes(&mut file)?;
    match &magic {
        b"RIFF" => wav_seconds(file),
        b"OggS" => vorbis_seconds(file),
        _ => None,
    }
}

fn read_bytes<const N: usize>(file: &mut impl Read) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

/// `file` is just after `RIFF`. Accepts what the decoder (`hound`) reads, and nothing else.
fn wav_seconds(mut file: impl Read + Seek) -> Option<f32> {
    let [_, _, _, _, wave @ ..] = read_bytes::<8>(&mut file)?;
    if wave != *b"WAVE" {
        return None;
    }
    let mut fmt = None;
    // A damaged file can be millions of empty chunks.
    for _ in 0..64 {
        let head: [u8; 8] = read_bytes(&mut file)?;
        let len = u32::from_le_bytes(head[4..].try_into().ok()?);
        let start = file.stream_position().ok()?;
        match &head[..4] {
            b"fmt " => fmt = Some(wav_format(&mut file, len)?),
            b"data" => {
                let (block, byte_rate) = fmt?;
                if len % block != 0 {
                    return None;
                }
                let there = file.seek(SeekFrom::End(0)).ok()?.saturating_sub(start);
                let seconds = there.min(len.into()) as f32 / byte_rate as f32;
                return (seconds > 0.0).then_some(seconds);
            }
            // The decoder always reads 4 bytes of this one, and forgets the padding of odd ones.
            b"fact" if len != 4 => return None,
            _ if len % 2 != 0 => return None,
            _ => {}
        }
        file.seek(SeekFrom::Start(start + u64::from(len))).ok()?;
    }
    None
}

/// Bytes per sample of all the channels and per second of a `fmt ` chunk of `len` bytes, if its
/// samples can be decoded.
fn wav_format(file: &mut impl Read, len: u32) -> Option<(u32, u32)> {
    const PCM: u16 = 1;
    const FLOAT: u16 = 3;
    const EXTENSIBLE: u16 = 0xfffe;
    let fmt: [u8; 16] = read_bytes(file)?;
    let u16_at = |at: usize| u16::from_le_bytes([fmt[at], fmt[at + 1]]);
    let u32_at = |at: usize| u32::from(u16_at(at)) | u32::from(u16_at(at + 2)) << 16;
    let (channels, rate, byte_rate) = (u16_at(2), u32_at(4), u32_at(8));
    let (block, bits) = (u16_at(12), u16_at(14));
    let container = block.checked_div(channels)?;
    let consistent = block % channels == 0 && Some(byte_rate) == u32::from(block).checked_mul(rate);
    let int = |bits| matches!((bits, container), (8, 1) | (16, 2) | (24, 3 | 4) | (32, 4));
    let float = |bits| (bits, container) == (32, 4);
    let playable = match (u16_at(0), len) {
        (PCM, 16) => int(bits),
        (PCM, 18 | 40) => int(bits) && bits != 32,
        (FLOAT, 16) => float(bits),
        (FLOAT, 18) => float(bits) && read_bytes(file)? == [0, 0],
        (EXTENSIBLE, 40) => {
            let extra: [u8; 24] = read_bytes(file)?;
            // The size of what follows, and the end every standard subformat shares.
            let standard = extra[..2] == [22, 0]
                && extra[10..] == *b"\0\0\0\0\x10\0\x80\0\0\xaa\0\x38\x9b\x71";
            let valid = match u16::from_le_bytes([extra[2], extra[3]]) {
                0 => bits,
                valid => valid,
            };
            standard
                && bits % 8 == 0
                && (1..=container).contains(&(bits / 8))
                && match u16::from_le_bytes([extra[8], extra[9]]) {
                    PCM => int(valid),
                    FLOAT => float(valid),
                    _ => false,
                }
        }
        _ => false,
    };
    (playable && consistent && byte_rate > 0).then_some((block.into(), byte_rate))
}

/// `file` is just after the first `OggS`. The last page says how many samples there are.
fn vorbis_seconds(mut file: impl Read + Seek) -> Option<f32> {
    /// The longest a page can be.
    const PAGE: u64 = 65307;
    let head: [u8; 40] = read_bytes(&mut file)?;
    if head[24..31] != *b"\x01vorbis" {
        return None;
    }
    let rate = u32::from_le_bytes(head[36..40].try_into().ok()?);
    let len = file.seek(SeekFrom::End(0)).ok()?;
    file.seek(SeekFrom::Start(len.saturating_sub(PAGE))).ok()?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).ok()?;
    let samples = tail.windows(14).rev().find_map(|w| {
        let samples = i64::from_le_bytes(w[6..].try_into().ok()?);
        (w.starts_with(b"OggS") && samples >= 0).then_some(samples)
    })?;
    (rate > 0 && samples > 0).then_some(samples as f32 / rate as f32)
}

/// Every sound file the scene names, also in elements without copies and inside rules.
fn sound_refs(world: &World) -> BTreeSet<String> {
    fn own(sfx: &Sfx) -> impl Iterator<Item = String> + '_ {
        [&sfx.jump, &sfx.land, &sfx.hurt]
            .into_iter()
            .flatten()
            .cloned()
    }
    let mut refs: BTreeSet<String> = world
        .elements
        .iter()
        .filter_map(|d| d.sfx.as_ref())
        .chain(world.entities.iter().filter_map(|e| e.sfx.as_ref()))
        .flat_map(own)
        .collect();
    refs.extend(world.config.music.iter().map(|m| m.file.clone()));
    for action in world.actions() {
        match action {
            RuleAction::Sound(s) => {
                refs.insert(s.file.clone());
            }
            RuleAction::Patch { tokens, .. } => refs.extend(
                tokens
                    .iter()
                    .filter_map(|t| parse_sfx(strip_func(t, "sfx")?).ok())
                    .flat_map(|s| own(&s).collect::<Vec<_>>()),
            ),
            _ => {}
        }
    }
    refs
}

/// Sound files the scene names that are missing from `assets_dir` or cannot be played, sorted.
pub fn missing_sounds(world: &World, assets_dir: &Path) -> Vec<String> {
    sound_refs(world)
        .into_iter()
        .filter(|f| seconds_of(&assets_dir.join(f)).is_none())
        .collect()
}

fn read_header(path: &Path) -> Option<(u32, u32)> {
    let mut head = [0u8; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    png_dimensions(&head)
}

/// Checks that `file` is a safe `.png` path relative to `assets/`: no `..` segments, no
/// absolute path, no `\` or `:`, no whitespace or parentheses (they would break the DSL).
pub fn validate_asset_path(file: &str) -> Result<(), String> {
    if file.is_empty() {
        return Err("img(...) needs a file name, e.g. img(heroe.png)".to_string());
    }
    validate_relative_path(file, "image")?;
    if !file.to_ascii_lowercase().ends_with(".png") {
        return Err(format!("'{file}': only .png images are supported"));
    }
    Ok(())
}

/// Like [`validate_asset_path`], for `.glb` models (`mdl(...)`).
pub fn validate_model_path(file: &str) -> Result<(), String> {
    if file.is_empty() {
        return Err("mdl(...) needs a file name, e.g. mdl(casa.glb)".to_string());
    }
    validate_relative_path(file, "model")?;
    if !file.to_ascii_lowercase().ends_with(".glb") {
        return Err(format!("'{file}': only .glb models are supported"));
    }
    Ok(())
}

/// Like [`validate_asset_path`], for sounds (`music=`, `sound(...)`).
pub fn validate_sound_path(file: &str) -> Result<(), String> {
    if file.is_empty() {
        return Err("a sound needs a file name, e.g. sound(salto.wav)".to_string());
    }
    validate_relative_path(file, "sound")?;
    if !is_sound(&file.to_ascii_lowercase()) {
        return Err(format!("'{file}': only .ogg and .wav sounds are supported"));
    }
    Ok(())
}

/// Every file of `assets/` that some DSL text names: the images, models and sounds, also inside
/// rules and button actions. Comments and `ui` text labels don't count.
pub fn asset_refs(dsl: &str) -> BTreeSet<String> {
    let mut refs = BTreeSet::new();
    for line in dsl.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let first = trimmed.split_whitespace().next();
        let scan: Cow<'_, str> = if first == Some("ui") {
            let Ok(tokens) = tokenize_line(trimmed) else {
                continue;
            };
            let Some(arrow) = tokens.iter().position(|t| t == "->") else {
                continue;
            };
            Cow::Owned(tokens[arrow + 1..].join(" "))
        } else {
            Cow::Borrowed(line)
        };
        for open in ["img(", "mdl(", "sound(", "sfx("] {
            for (at, _) in scan.match_indices(open) {
                if scan[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                    continue; // the end of another word
                }
                let inside = scan[at + open.len()..].split(')').next();
                let mut words = inside.unwrap_or_default().split_whitespace();
                if open == "sfx(" {
                    let files = words.filter_map(|w| w.split_once('='));
                    refs.extend(files.filter(|f| f.0 != "vol").map(|f| f.1.to_string()));
                } else {
                    refs.extend(words.next().map(str::to_string));
                }
            }
        }
        if first == Some("scene") {
            let music = trimmed
                .split_whitespace()
                .skip(1)
                .filter_map(|w| w.strip_prefix("music="));
            refs.extend(music.filter(|f| *f != "none").map(str::to_string));
        }
    }
    refs
}

fn validate_relative_path(file: &str, what: &str) -> Result<(), String> {
    if file
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '(' | ')' | '\\' | ':'))
    {
        return Err(format!(
            "invalid {what} path '{file}': no spaces, parentheses, '\\\\' or ':'"
        ));
    }
    if file.starts_with('/') || file.split('/').any(|seg| seg == ".." || seg.is_empty()) {
        return Err(format!(
            "{what} path '{file}' must be relative to assets/ (no '..' or leading '/')"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod asset_refs_tests {
    use super::asset_refs;

    #[test]
    fn finds_the_sounds() {
        let dsl = "scene a mode=2d music=t/a.ogg vol=0.5\n# scene b music=notes.ogg\n\
            var music=0\ninput jump=Space\n\
            def d @rect(1,1) sfx(jump=c.wav land=d.wav hurt=e.wav vol=1) +music\n\
            on start -> sound(b.wav vol=0.5), p(x sfx(hurt=f.wav)), set(music 1)\n\
            on touch(a b) -> sound(g.wav)\n";
        let refs: Vec<_> = asset_refs(dsl).into_iter().collect();
        let files = [
            "b.wav", "c.wav", "d.wav", "e.wav", "f.wav", "g.wav", "t/a.ogg",
        ];
        assert_eq!(refs, files);
        assert!(asset_refs("scene a music=none\n").is_empty());
    }

    #[test]
    fn finds_the_files_of_entities_elements_and_rules() {
        let dsl = "scene a\n# e x img(notes.png)\ndef d @rect(1,1) img(d/tira.png frames=4)\n\
            e m @box(1,1,1) mdl(casa.glb fit=none)\n\
            on start -> p(m img(on.png)), p(m mdl(b.glb)), spawn(:d)\n";
        let refs: Vec<_> = asset_refs(dsl).into_iter().collect();
        assert_eq!(refs, ["b.glb", "casa.glb", "d/tira.png", "on.png"]);
    }
}
