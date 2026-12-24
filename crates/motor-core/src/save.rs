//! Text format for saved games: stores only the differences from a scene's base `World`
//! and reapplies them to reconstruct the exact running state, plus storage backends.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use glam::Vec3;

use crate::camera::active_cam;
use crate::dsl::{
    format_entity, parse_entity_tokens, parse_f32, parse_vec3, strip_func, tokenize_line,
};
use crate::element::validate_element_name;
use crate::input::has_action;
use crate::logic::{plain_id, validate_var_name};
use crate::probe::status_str;
use crate::project::validate_scene_ref;
use crate::types::{ElementDef, Entity, GameStatus, Shape, World};

/// Current saved game file format version (`orbit-save <SAVE_VERSION>`).
pub const SAVE_VERSION: u32 = 1;
/// Default save slot when `save` / `load` has no explicit slot.
pub const DEFAULT_SLOT: &str = "1";
/// Save slot used by project `autosave` on scene change.
pub const AUTOSAVE_SLOT: &str = "auto";

/// Validates a save slot name: 1 to 32 ASCII letters, digits, `_` or `-`.
pub fn validate_slot(s: &str) -> Result<String, String> {
    let ok = !s.is_empty()
        && s.len() <= 32
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !ok {
        return Err(format!(
            "invalid save slot '{s}': use 1 to 32 ASCII letters, digits, _ or -"
        ));
    }
    Ok(s.to_string())
}

/// Exact decimal representation of `v` that round-trips back to the same `f32` via `parse::<f32>`.
pub fn fmt_exact(v: f32) -> String {
    format!("{v}")
}

/// Result of applying a saved game onto a scene's base `World`.
#[derive(Debug, Clone, PartialEq)]
pub struct Restored {
    pub world: World,
    /// Number of saved entries skipped because the scene no longer has the entity, variable or
    /// element they referred to.
    pub skipped: u32,
}

fn f32_eq(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits()
}

fn vec3_eq(a: Vec3, b: Vec3) -> bool {
    f32_eq(a.x, b.x) && f32_eq(a.y, b.y) && f32_eq(a.z, b.z)
}

fn fmt_vec3_exact(v: Vec3) -> String {
    format!("{},{},{}", fmt_exact(v.x), fmt_exact(v.y), fmt_exact(v.z))
}

fn parse_entity_line(line: &str, elements: &[ElementDef]) -> Result<Entity, String> {
    let tokens = tokenize_line(line)?;
    if tokens.first().map(String::as_str) != Some("e") {
        return Err(format!("internal error: expected 'e' line, got '{line}'"));
    }
    parse_entity_tokens(&tokens[1..], elements)
}

fn format_entity_state(entity: &Entity, baseline: &Entity) -> Option<String> {
    let mut fields = Vec::new();
    if !vec3_eq(entity.transform.pos, baseline.transform.pos) {
        fields.push(format!("pos({})", fmt_vec3_exact(entity.transform.pos)));
    }
    if !vec3_eq(entity.spawn, baseline.spawn) {
        fields.push(format!("spawn({})", fmt_vec3_exact(entity.spawn)));
    }
    if !vec3_eq(entity.physics.velocity, baseline.physics.velocity) {
        fields.push(format!("vel({})", fmt_vec3_exact(entity.physics.velocity)));
    }
    if entity.physics.grounded != baseline.physics.grounded {
        fields.push(if entity.physics.grounded {
            "ground=1".to_string()
        } else {
            "ground=0".to_string()
        });
    }
    if let (Some(h), Some(bh)) = (entity.hp, baseline.hp) {
        if h.current != bh.current {
            fields.push(format!("hp={}", h.current));
        }
        if h.invuln != bh.invuln {
            fields.push(format!("inv={}", h.invuln));
        }
    }
    if entity.facing_left != baseline.facing_left {
        fields.push(if entity.facing_left {
            "face=left".to_string()
        } else {
            "face=right".to_string()
        });
    }
    if let (Some(p), Some(bp)) = (&entity.patrol, &baseline.patrol) {
        if !f32_eq(p.progress, bp.progress) || p.forward != bp.forward {
            fields.push(format!(
                "pat={},{}",
                fmt_exact(p.progress),
                if p.forward { "fwd" } else { "back" }
            ));
        }
    }
    if fields.is_empty() {
        None
    } else {
        Some(format!("s {} {}", entity.id, fields.join(" ")))
    }
}

/// Serializes the differences between the running `world` and its freshly parsed `base` scene.
/// Fails if `world.logic.scene` is `None`.
pub fn write_save(world: &World, base: &World) -> Result<String, String> {
    let scene_raw = world
        .logic
        .scene
        .as_deref()
        .ok_or_else(|| "the scene has no file yet: save the scene first".to_string())?;
    let scene = validate_scene_ref(scene_raw)?;

    let mut lines = vec![
        format!("orbit-save {SAVE_VERSION}"),
        format!("scene {scene}"),
    ];

    if world.tick > 0 {
        lines.push(format!("tick {}", world.tick));
    }
    if world.status != GameStatus::Playing {
        lines.push(format!("status {}", status_str(world.status)));
    }

    for var in &world.vars {
        let same = base
            .var(&var.name)
            .is_some_and(|bv| f32_eq(bv.value, var.value));
        if !same {
            lines.push(format!("var {}={}", var.name, fmt_exact(var.value)));
        }
    }

    for (name, value) in &world.logic.carried {
        lines.push(format!("carry {name}={}", fmt_exact(*value)));
    }
    if let Some(hp) = world.logic.carried_hp {
        lines.push(format!("carry_hp {hp}"));
    }
    if let Some(cam) = active_cam(world) {
        if world.cams.first().is_some_and(|first| first.id != cam.id) {
            lines.push(format!("cam {}", cam.id));
        }
    }

    let gone: Vec<&str> = base
        .entities
        .iter()
        .filter(|be| world.get_entity(&be.id).is_none())
        .map(|be| be.id.as_str())
        .collect();
    if !gone.is_empty() {
        lines.push(format!("gone {}", gone.join(" ")));
    }

    let mut e_lines = Vec::new();
    let mut s_lines = Vec::new();
    for entity in &world.entities {
        let parsed_baseline;
        let baseline = match base.get_entity(&entity.id) {
            Some(base_ent) => {
                let mut probe = entity.clone();
                probe.transform.pos = base_ent.transform.pos;
                probe.spawn = base_ent.spawn;
                let probe_line = format_entity(&probe, base);
                let base_line = format_entity(base_ent, base);
                if probe_line != base_line {
                    parsed_baseline = parse_entity_line(&probe_line, &base.elements)?;
                    e_lines.push(probe_line);
                    &parsed_baseline
                } else {
                    base_ent
                }
            }
            None => {
                let line = format_entity(entity, base);
                parsed_baseline = parse_entity_line(&line, &base.elements)?;
                e_lines.push(line);
                &parsed_baseline
            }
        };
        if let Some(s_line) = format_entity_state(entity, baseline) {
            s_lines.push(s_line);
        }
    }
    lines.extend(e_lines);
    lines.extend(s_lines);

    let mut reconstructed: Vec<&str> = base
        .entities
        .iter()
        .map(|e| e.id.as_str())
        .filter(|id| world.get_entity(id).is_some())
        .collect();
    for entity in &world.entities {
        if base.get_entity(&entity.id).is_none() {
            reconstructed.push(entity.id.as_str());
        }
    }
    let actual: Vec<&str> = world.entities.iter().map(|e| e.id.as_str()).collect();
    if reconstructed != actual {
        lines.push(format!("order {}", actual.join(" ")));
    }

    for (a, b) in &world.logic.touching {
        lines.push(format!("touch {a} {b}"));
    }
    for (key, value) in &world.logic.conds {
        lines.push(format!("cond {} {key}", u8::from(*value)));
    }
    if !world.logic.prev_held.is_empty() {
        let held: Vec<&str> = world.logic.prev_held.iter().map(String::as_str).collect();
        lines.push(format!("held {}", held.join(" ")));
    }
    if !world.logic.pending_dead.is_empty() {
        lines.push(format!("pending {}", world.logic.pending_dead.join(" ")));
    }

    let mut out = lines.join("\n");
    out.push('\n');
    Ok(out)
}

fn parse_header(line: &str) -> Result<(), String> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.first() != Some(&"orbit-save") || parts.len() != 2 {
        return Err("not an Orbit Engine saved game".to_string());
    }
    let ver: u32 = parts[1]
        .parse()
        .map_err(|_| "not an Orbit Engine saved game".to_string())?;
    if ver == 0 {
        return Err("not an Orbit Engine saved game".to_string());
    }
    if ver > SAVE_VERSION {
        return Err(format!(
            "saved by a newer version of Orbit Engine (format {ver})"
        ));
    }
    Ok(())
}

/// Validates the saved game header and returns its `scene` name.
pub fn save_scene_of(text: &str) -> Result<String, String> {
    let mut header_ok = false;
    for (idx, raw) in text.lines().enumerate() {
        let line_num = idx + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if !header_ok {
            parse_header(trimmed)?;
            header_ok = true;
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        if parts.next() == Some("scene") {
            let name = parts
                .next()
                .ok_or_else(|| format!("line {line_num}: expected 'scene <name>'"))?;
            if parts.next().is_some() {
                return Err(format!("line {line_num}: expected 'scene <name>'"));
            }
            return validate_scene_ref(name).map_err(|e| format!("line {line_num}: {e}"));
        }
    }
    if !header_ok {
        return Err("not an Orbit Engine saved game".to_string());
    }
    Err("saved game is missing a 'scene' line".to_string())
}

enum StateField {
    Pos(Vec3),
    Spawn(Vec3),
    Vel(Vec3),
    Ground(bool),
    Hp(u32),
    Inv(u32),
    FaceLeft(bool),
    Patrol { progress: f32, forward: bool },
}

fn parse_state_field(tok: &str) -> Result<StateField, String> {
    if let Some(inner) = strip_func(tok, "pos") {
        Ok(StateField::Pos(parse_vec3(inner)?))
    } else if let Some(inner) = strip_func(tok, "spawn") {
        Ok(StateField::Spawn(parse_vec3(inner)?))
    } else if let Some(inner) = strip_func(tok, "vel") {
        Ok(StateField::Vel(parse_vec3(inner)?))
    } else if let Some(v) = tok.strip_prefix("ground=") {
        match v {
            "0" => Ok(StateField::Ground(false)),
            "1" => Ok(StateField::Ground(true)),
            _ => Err(format!("expected ground=0 or ground=1, got '{tok}'")),
        }
    } else if let Some(v) = tok.strip_prefix("hp=") {
        let n = v
            .parse::<u32>()
            .map_err(|_| format!("invalid hp value '{v}'"))?;
        Ok(StateField::Hp(n))
    } else if let Some(v) = tok.strip_prefix("inv=") {
        let n = v
            .parse::<u32>()
            .map_err(|_| format!("invalid inv value '{v}'"))?;
        Ok(StateField::Inv(n))
    } else if let Some(v) = tok.strip_prefix("face=") {
        match v {
            "left" => Ok(StateField::FaceLeft(true)),
            "right" => Ok(StateField::FaceLeft(false)),
            _ => Err(format!("expected face=left or face=right, got '{tok}'")),
        }
    } else if let Some(v) = tok.strip_prefix("pat=") {
        let (prog_str, dir_str) = v
            .split_once(',')
            .ok_or_else(|| format!("expected pat=<progress>,fwd|back, got '{tok}'"))?;
        let progress = parse_f32(prog_str)?;
        let forward = match dir_str {
            "fwd" => true,
            "back" => false,
            _ => return Err(format!("expected fwd or back in '{tok}'")),
        };
        Ok(StateField::Patrol { progress, forward })
    } else {
        Err(format!("unknown state field '{tok}'"))
    }
}

fn parse_save_entity(tokens: &[String], elements: &[ElementDef]) -> Result<Option<Entity>, String> {
    match parse_entity_tokens(tokens, elements) {
        Ok(entity) => Ok(Some(entity)),
        Err(orig_err) => {
            if tokens.len() >= 2 {
                let mut links = tokens[1..].iter().filter_map(|t| t.strip_prefix(':'));
                if let (Some(name), None) = (links.next(), links.next()) {
                    if validate_element_name(name).is_ok()
                        && !elements.iter().any(|d| d.name == name)
                    {
                        let dummy = [ElementDef::new(name, Shape::Box { size: Vec3::ONE })];
                        parse_entity_tokens(tokens, &dummy)?;
                        return Ok(None);
                    }
                }
            }
            Err(orig_err)
        }
    }
}

fn parse_name_value(assign: &str) -> Result<(String, f32), String> {
    let (name, val_str) = assign
        .split_once('=')
        .ok_or_else(|| format!("expected '<name>=<number>', got '{assign}'"))?;
    validate_var_name(name)?;
    let value = parse_f32(val_str)?;
    Ok((name.to_string(), value))
}

/// Applies a saved game's differences onto a freshly parsed `base` scene.
/// Entries referring to entities, variables or elements missing from `base` are skipped and
/// counted in `Restored::skipped`; any other format error fails cleanly with the line number.
pub fn read_save(text: &str, mut base: World) -> Result<Restored, String> {
    let mut header_ok = false;
    let mut scene: Option<String> = None;
    let mut skipped: u32 = 0;

    for (idx, raw) in text.lines().enumerate() {
        let line_num = idx + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let err = |msg: String| format!("line {line_num}: {msg}");

        if !header_ok {
            parse_header(trimmed)?;
            header_ok = true;
            continue;
        }

        // `cond 0|1 <key>` keeps the rest of the line verbatim as the key.
        if let Some(after_cond) = trimmed
            .strip_prefix("cond")
            .filter(|r| r.is_empty() || r.starts_with(char::is_whitespace))
        {
            let rest = after_cond.trim_start();
            let (flag, key) = rest
                .split_once(char::is_whitespace)
                .ok_or_else(|| err("expected 'cond 0|1 <key>'".into()))?;
            let val = match flag {
                "0" => false,
                "1" => true,
                _ => return Err(err(format!("expected '0' or '1' in cond, got '{flag}'"))),
            };
            let key = key.trim();
            if key.is_empty() {
                return Err(err("expected 'cond 0|1 <key>'".into()));
            }
            match base.logic.conds.iter_mut().find(|(k, _)| k == key) {
                Some((_, slot)) => *slot = val,
                None => base.logic.conds.push((key.to_string(), val)),
            }
            continue;
        }

        let tokens = tokenize_line(trimmed).map_err(err)?;
        if tokens.is_empty() {
            continue;
        }

        match tokens[0].as_str() {
            "scene" => {
                if scene.is_some() {
                    return Err(err("duplicate 'scene' line".into()));
                }
                let [_, name] = tokens.as_slice() else {
                    return Err(err("expected 'scene <name>'".into()));
                };
                scene = Some(validate_scene_ref(name).map_err(err)?);
            }
            "tick" => {
                let [_, n] = tokens.as_slice() else {
                    return Err(err("expected 'tick <number>'".into()));
                };
                base.tick = n
                    .parse::<u64>()
                    .map_err(|_| err(format!("invalid tick '{n}'")))?;
            }
            "status" => {
                let [_, s] = tokens.as_slice() else {
                    return Err(err("expected 'status playing|won|lost'".into()));
                };
                base.status = match s.as_str() {
                    "playing" => GameStatus::Playing,
                    "won" => GameStatus::Won,
                    "lost" => GameStatus::Lost,
                    _ => return Err(err(format!("invalid status '{s}'"))),
                };
            }
            "var" => {
                let [_, assign] = tokens.as_slice() else {
                    return Err(err("expected 'var <name>=<number>'".into()));
                };
                let (name, value) = parse_name_value(assign).map_err(err)?;
                match base.vars.iter_mut().find(|v| v.name == name) {
                    Some(v) => v.value = value,
                    None => skipped += 1,
                }
            }
            "carry" => {
                let [_, assign] = tokens.as_slice() else {
                    return Err(err("expected 'carry <name>=<number>'".into()));
                };
                let (name, value) = parse_name_value(assign).map_err(err)?;
                match base.logic.carried.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, v)) => *v = value,
                    None => base.logic.carried.push((name, value)),
                }
            }
            "carry_hp" => {
                let [_, n] = tokens.as_slice() else {
                    return Err(err("expected 'carry_hp <number>'".into()));
                };
                base.logic.carried_hp = Some(
                    n.parse::<u32>()
                        .map_err(|_| err(format!("invalid carry_hp '{n}'")))?,
                );
            }
            "cam" => {
                let [_, id] = tokens.as_slice() else {
                    return Err(err("expected 'cam <id>'".into()));
                };
                let id = plain_id(id).map_err(err)?;
                if base.cam(&id).is_some() {
                    let is_first = base.cams.first().is_some_and(|c| c.id == id);
                    base.logic.camera = if is_first { None } else { Some(id) };
                } else {
                    skipped += 1;
                }
            }
            "gone" => {
                if tokens.len() < 2 {
                    return Err(err("expected 'gone <id>...'".into()));
                }
                for id in &tokens[1..] {
                    match base.entities.iter().position(|e| e.id == *id) {
                        Some(pos) => {
                            base.entities.remove(pos);
                        }
                        None => skipped += 1,
                    }
                }
            }
            "e" => match parse_save_entity(&tokens[1..], &base.elements).map_err(err)? {
                Some(entity) => match base.entities.iter_mut().find(|e| e.id == entity.id) {
                    Some(slot) => *slot = entity,
                    None => base.entities.push(entity),
                },
                None => skipped += 1,
            },
            "s" => {
                if tokens.len() < 3 {
                    return Err(err("expected 's <id> <fields...>'".into()));
                }
                let fields: Vec<StateField> = tokens[2..]
                    .iter()
                    .map(|t| parse_state_field(t))
                    .collect::<Result<_, _>>()
                    .map_err(err)?;
                let Some(entity) = base.get_entity_mut(&tokens[1]) else {
                    skipped += 1;
                    continue;
                };
                for field in fields {
                    match field {
                        StateField::Pos(v) => entity.transform.pos = v,
                        StateField::Spawn(v) => entity.spawn = v,
                        StateField::Vel(v) => entity.physics.velocity = v,
                        StateField::Ground(g) => entity.physics.grounded = g,
                        StateField::Hp(n) => match &mut entity.hp {
                            Some(h) => h.current = n.min(h.max),
                            None => skipped += 1,
                        },
                        StateField::Inv(n) => match &mut entity.hp {
                            Some(h) => h.invuln = n,
                            None => skipped += 1,
                        },
                        StateField::FaceLeft(left) => entity.facing_left = left,
                        StateField::Patrol { progress, forward } => match &mut entity.patrol {
                            Some(p) => {
                                p.progress = progress;
                                p.forward = forward;
                            }
                            None => skipped += 1,
                        },
                    }
                }
            }
            "order" => {
                if tokens.len() < 2 {
                    return Err(err("expected 'order <id>...'".into()));
                }
                let mut remaining = std::mem::take(&mut base.entities);
                let mut ordered = Vec::with_capacity(remaining.len());
                let mut seen: Vec<&str> = Vec::with_capacity(tokens.len() - 1);
                for id in &tokens[1..] {
                    if seen.contains(&id.as_str()) {
                        return Err(err(format!("duplicate entity '{id}' in order")));
                    }
                    seen.push(id.as_str());
                    match remaining.iter().position(|e| e.id == *id) {
                        Some(pos) => ordered.push(remaining.remove(pos)),
                        None => skipped += 1,
                    }
                }
                ordered.extend(remaining);
                base.entities = ordered;
            }
            "touch" => {
                let [_, a, b] = tokens.as_slice() else {
                    return Err(err("expected 'touch <a> <b>'".into()));
                };
                if base.get_entity(a).is_none() || base.get_entity(b).is_none() {
                    skipped += 1;
                    continue;
                }
                let pair = if a <= b {
                    (a.clone(), b.clone())
                } else {
                    (b.clone(), a.clone())
                };
                base.logic.touching.push(pair);
            }
            "held" => {
                if tokens.len() < 2 {
                    return Err(err("expected 'held <action>...'".into()));
                }
                for act in &tokens[1..] {
                    // Saves written before input actions call `interact` "act".
                    let action = if act == "act" {
                        "interact"
                    } else {
                        act.as_str()
                    };
                    validate_var_name(action)
                        .map_err(|_| err(format!("invalid held action '{act}'")))?;
                    if has_action(&base, action) {
                        base.logic.prev_held.insert(action.to_string());
                    } else {
                        skipped += 1;
                    }
                }
            }
            "pending" => {
                if tokens.len() < 2 {
                    return Err(err("expected 'pending <id>...'".into()));
                }
                for id in &tokens[1..] {
                    if !base.logic.pending_dead.contains(id) {
                        base.logic.pending_dead.push(id.clone());
                    }
                }
            }
            other => {
                return Err(err(format!("unknown saved game line '{other}'")));
            }
        }
    }

    if !header_ok {
        return Err("not an Orbit Engine saved game".to_string());
    }
    let scene = scene.ok_or_else(|| "saved game is missing a 'scene' line".to_string())?;
    base.logic.touching.sort();
    base.logic.touching.dedup();
    base.logic.scene = Some(scene);
    Ok(Restored {
        world: base,
        skipped,
    })
}

// ---------------------------------------------------------------------------------------
// Save stores

/// Storage backend for saved game slots (in memory or a folder on disk).
pub trait SaveStore {
    /// Reads the saved game text in `slot`, or `Ok(None)` when the slot is empty.
    fn read(&self, slot: &str) -> Result<Option<String>, String>;
    /// Stores `text` in `slot`, overwriting any previous save in that slot.
    fn write(&mut self, slot: &str, text: &str) -> Result<(), String>;
    /// Saved slot names, sorted alphabetically.
    fn slots(&self) -> Vec<String>;
    /// Removes all saved slots and returns how many were removed.
    fn clear(&mut self) -> Result<usize, String>;
}

/// Saved games held in memory, for tests, `simulate`, and `motor-cli run` without `--saves`.
#[derive(Debug, Clone, Default)]
pub struct MemSaves {
    pub slots: Vec<(String, String)>,
}

impl SaveStore for MemSaves {
    fn read(&self, slot: &str) -> Result<Option<String>, String> {
        let slot = validate_slot(slot)?;
        Ok(self
            .slots
            .iter()
            .find(|(k, _)| k == &slot)
            .map(|(_, v)| v.clone()))
    }

    fn write(&mut self, slot: &str, text: &str) -> Result<(), String> {
        let slot = validate_slot(slot)?;
        match self.slots.iter_mut().find(|(k, _)| k == &slot) {
            Some((_, v)) => *v = text.to_string(),
            None => self.slots.push((slot, text.to_string())),
        }
        Ok(())
    }

    fn slots(&self) -> Vec<String> {
        let mut names: Vec<String> = self.slots.iter().map(|(k, _)| k.clone()).collect();
        names.sort();
        names.dedup();
        names
    }

    fn clear(&mut self) -> Result<usize, String> {
        let count = self.slots.len();
        self.slots.clear();
        Ok(count)
    }
}

/// Saved games stored as `<dir>/<slot>.save` files on disk.
#[derive(Debug, Clone)]
pub struct DirSaves {
    dir: PathBuf,
}

impl DirSaves {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl SaveStore for DirSaves {
    fn read(&self, slot: &str) -> Result<Option<String>, String> {
        let slot = validate_slot(slot)?;
        let path = self.dir.join(format!("{slot}.save"));
        match fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("cannot read {}: {e}", path.display())),
        }
    }

    fn write(&mut self, slot: &str, text: &str) -> Result<(), String> {
        let slot = validate_slot(slot)?;
        fs::create_dir_all(&self.dir)
            .map_err(|e| format!("cannot create {}: {e}", self.dir.display()))?;
        let path = self.dir.join(format!("{slot}.save"));
        let tmp = self.dir.join(format!("{slot}.save.tmp"));
        fs::write(&tmp, text).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        fs::rename(&tmp, &path)
            .inspect_err(|_| {
                let _ = fs::remove_file(&tmp);
            })
            .map_err(|e| format!("cannot save {}: {e}", path.display()))
    }

    fn slots(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let stem = name.strip_suffix(".save")?;
                if !e.path().is_file() {
                    return None;
                }
                validate_slot(stem).ok()
            })
            .collect();
        names.sort();
        names
    }

    fn clear(&mut self) -> Result<usize, String> {
        let entries = match fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(format!("cannot read {}: {e}", self.dir.display())),
        };
        let mut removed = 0usize;
        for entry in entries {
            let entry = entry.map_err(|e| format!("cannot read {}: {e}", self.dir.display()))?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !name.ends_with(".save") {
                continue;
            }
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            fs::remove_file(&path).map_err(|e| format!("cannot remove {}: {e}", path.display()))?;
            removed += 1;
        }
        Ok(removed)
    }
}

/// Sanitizes a game name for use as a single path component: anything outside `[A-Za-z0-9_-]`
/// becomes `_`, and an empty result falls back to `"game"`.
pub(crate) fn sanitize_game_key(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "game".to_string()
    } else {
        cleaned
    }
}

/// User data folder where a game's `.save` files live:
/// `<data_dir>/OrbitEngine/games/<clean game key>/saves`.
pub fn saves_dir_in(data_dir: &Path, game: &str) -> PathBuf {
    data_dir
        .join("OrbitEngine")
        .join("games")
        .join(sanitize_game_key(game))
        .join("saves")
}
