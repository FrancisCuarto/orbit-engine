//! Files referenced from the DSL and stored in the scene's `assets/` folder: PNG images
//! (`img(...)`) and `.glb` 3D models (`mdl(...)`).

use std::collections::BTreeSet;
use std::path::Path;

use glam::{Mat4, Quat, Vec3};
use serde_json::Value;

/// What kind of file an asset is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetKind {
    #[default]
    Image,
    Model,
}

/// A file found in `assets/`. An image with `width == height == 0`, or a model with no
/// `model` info, is listed but not usable (broken or unsupported).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AssetInfo {
    /// Path relative to `assets/`, with `/` separators (what `img(...)`/`mdl(...)` expect).
    pub file: String,
    pub width: u32,
    pub height: u32,
    pub kind: AssetKind,
    /// Model details, for valid `.glb` files.
    pub model: Option<GlbInfo>,
}

impl AssetInfo {
    pub fn is_valid(&self) -> bool {
        match self.kind {
            AssetKind::Image => self.width > 0 && self.height > 0,
            AssetKind::Model => self.model.is_some(),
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

/// Every `.png` and `.glb` (any case) under `dir`, recursively, sorted by path.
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
        }
    }
}

fn read_header(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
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
    let lower = file.to_ascii_lowercase();
    if !lower.ends_with(".ogg") && !lower.ends_with(".wav") {
        return Err(format!("'{file}': only .ogg and .wav sounds are supported"));
    }
    Ok(())
}

/// Every file of `assets/` that some DSL text names: `img(...)` and `mdl(...)`, also inside rules.
/// Comments don't count.
pub fn asset_refs(dsl: &str) -> BTreeSet<String> {
    let mut refs = BTreeSet::new();
    for line in dsl.lines().filter(|l| !l.trim_start().starts_with('#')) {
        for open in ["img(", "mdl("] {
            for (at, _) in line.match_indices(open) {
                let starts_token = !line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
                let file = line[at + open.len()..]
                    .trim_start()
                    .split(|c: char| c.is_whitespace() || c == ')')
                    .next()
                    .unwrap_or_default();
                if starts_token && !file.is_empty() {
                    refs.insert(file.to_string());
                }
            }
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
    fn finds_the_files_of_entities_elements_and_rules() {
        let dsl = "scene a\n# e x img(notes.png)\ndef d @rect(1,1) img(d/tira.png frames=4)\n\
            e m @box(1,1,1) mdl(casa.glb fit=none)\n\
            on start -> p(m img(on.png)), p(m mdl(b.glb)), spawn(:d)\n";
        let refs: Vec<_> = asset_refs(dsl).into_iter().collect();
        assert_eq!(refs, ["b.glb", "casa.glb", "d/tira.png", "on.png"]);
    }
}
