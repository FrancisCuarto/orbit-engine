//! What each tool does to a `World`. Hosts (MCP server, Studio) add what needs them:
//! files, the GPU for captures, the undo history.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use motor_core::assets::{list_assets as list_asset_files, missing_sounds, AssetInfo, AssetKind};
use motor_core::feedback::{INTENT_IR_FILE, PIN_FEEDBACK_FILE};
use motor_core::logic::format_action;
use motor_core::project::{
    check_project, simulate_game, simulate_game_with_saves, DirSource, ProjectIssue, SceneSource,
};
use motor_core::{
    check_script_actions, fmt_f32, get_entity_state, inspect_world_summary, probe_spatial,
    serialize_dsl_filtered, simulate_with_inputs, status_str, GameStatus, InputScript, RuleAction,
    SaveStore, SceneMode, SimEvent, World,
};
use serde_json::Value;

/// Default simulation step (60 ticks per second).
pub const DEFAULT_DT: f32 = 1.0 / 60.0;

/// Result of `simulate`: the final status plus the text the model reads.
#[derive(Debug, Clone, PartialEq)]
pub struct SimReport {
    pub status: GameStatus,
    pub ticks: u32,
    pub text: String,
}

/// `get_dsl_slice`: DSL lines of the scene, optionally filtered by substring.
pub fn get_dsl_slice(world: &World, args: &Value) -> String {
    let filter = args.get("filter").and_then(Value::as_str);
    serialize_dsl_filtered(world, filter)
}

/// `apply_patch`: atomic patch; on error the world is unchanged.
pub fn apply_patch(world: &mut World, args: &Value) -> Result<String, String> {
    let patch = require_str(args, "patch_str")?;
    motor_core::apply_patch(world, patch).map_err(|e| format!("patch error: {e}"))
}

/// Most input scripts one `simulate` call may try.
pub const MAX_TRIES: usize = 20;

/// `simulate`: play-tests a copy of `world` (the scene never changes). With `tries`, runs each
/// input script from the same start and returns one short line per try; `status` is then the
/// first try's. With `src` (the game's folder), `goto` moves to other scenes and `save`/`load`
/// use a fresh in-memory store per try (falling back to `scene` when `world.logic.scene` is unset).
pub fn simulate(
    world: &World,
    args: &Value,
    src: Option<&dyn SceneSource>,
    scene: Option<&str>,
) -> Result<SimReport, String> {
    let ticks_u64 = args
        .get("ticks")
        .and_then(Value::as_u64)
        .ok_or_else(|| "missing or invalid integer 'ticks'".to_string())?;
    let ticks = u32::try_from(ticks_u64)
        .map_err(|_| format!("'ticks' out of range for u32: {ticks_u64}"))?;
    let dt = args
        .get("dt")
        .and_then(Value::as_f64)
        .map(|v| v as f32)
        .unwrap_or(DEFAULT_DT);

    if let Some(tries) = args.get("tries") {
        let tries = tries
            .as_array()
            .filter(|t| !t.is_empty())
            .ok_or_else(|| "'tries' must be a non-empty array of input strings".to_string())?;
        if tries.len() > MAX_TRIES {
            return Err(format!("at most {MAX_TRIES} tries per call"));
        }
        let mut lines = Vec::with_capacity(tries.len());
        let mut first = None;
        for (i, input) in tries.iter().enumerate() {
            let n = i + 1;
            let input = input
                .as_str()
                .ok_or_else(|| format!("'tries' item {n} is not a string"))?;
            let script = parse_script(input, world).map_err(|e| format!("try{n}: {e}"))?;
            let mut copy = copy_with_scene(world, scene);
            let events = play(&mut copy, ticks, dt, &script, src);
            first.get_or_insert(copy.status);
            let label = if input.trim().is_empty() {
                "none"
            } else {
                input.trim()
            };
            lines.push(format!(
                "try{n} [{label}] status={} tick={} events: {}{}{}",
                status_str(copy.status),
                copy.tick,
                summarize_events(&events, false),
                player_states(&copy),
                unfollowed(&copy)
            ));
        }
        return Ok(SimReport {
            status: first.unwrap_or(GameStatus::Playing),
            ticks,
            text: lines.join("\n"),
        });
    }

    let script = match args.get("inputs").and_then(Value::as_str) {
        Some(src) => parse_script(src, world)?,
        None => InputScript::default(),
    };
    let mut copy = copy_with_scene(world, scene);
    let events = play(&mut copy, ticks, dt, &script, src);
    Ok(SimReport {
        status: copy.status,
        ticks,
        text: format!(
            "{}{}{}",
            format_sim_summary(&copy, ticks, dt, &events),
            player_states(&copy),
            unfollowed(&copy)
        ),
    })
}

/// `; missing sounds: a.ogg, b.wav`, or nothing. Hosts that know the scene's `assets/` folder add
/// it to what `simulate` says: an agent cannot hear that a sound is not there.
pub fn missing_sounds_note(world: &World, assets_dir: Option<&Path>) -> String {
    let missing = assets_dir.map_or(Vec::new(), |dir| missing_sounds(world, dir));
    if missing.is_empty() {
        String::new()
    } else {
        format!("; missing sounds: {}", missing.join(", "))
    }
}

fn copy_with_scene(world: &World, scene: Option<&str>) -> World {
    let mut copy = world.clone();
    if copy.logic.scene.is_none() {
        copy.logic.scene = scene.map(str::to_string);
    }
    copy
}

fn play(
    world: &mut World,
    ticks: u32,
    dt: f32,
    script: &InputScript,
    src: Option<&dyn SceneSource>,
) -> Vec<SimEvent> {
    match src {
        Some(src) => simulate_game(world, ticks, dt, script, src),
        None => simulate_with_inputs(world, ticks, dt, script),
    }
}

/// Requests that could not happen because the host has no folder for the game.
fn unfollowed(world: &World) -> String {
    let mut actions = Vec::new();
    if let Some(g) = &world.logic.goto {
        actions.push(RuleAction::Goto {
            scene: g.scene.clone(),
            at: g.at.clone(),
        });
    }
    if let Some(slot) = &world.logic.save {
        actions.push(RuleAction::Save(slot.clone()));
    }
    if let Some(slot) = &world.logic.load {
        actions.push(RuleAction::Load(slot.clone()));
    }
    actions
        .iter()
        .map(|a| {
            format!(
                "; {} not followed: save the scene in the game's folder first",
                format_action(a)
            )
        })
        .collect()
}

/// One line about the game the folder belongs to, for `load_scene`; `None` without a
/// `proyecto.orbit`. Lists the scenes and any problems between them.
pub fn project_info(src: &DirSource) -> Option<String> {
    let p = src.project()?;
    let mut line = format!(
        "project {} start={} keep={} scenes={}",
        p.name,
        p.start,
        p.keep.join(","),
        src.scenes().join(",")
    );
    let issues: Vec<String> = check_project(src).iter().map(issue_text).collect();
    if !issues.is_empty() {
        line.push_str(&format!("; warn: {}", issues.join("; ")));
    }
    Some(line)
}

fn issue_text(i: &ProjectIssue) -> String {
    match i {
        ProjectIssue::MissingStart(s) => format!("start {s}: no scene"),
        ProjectIssue::BrokenScene { scene, msg } => format!("{scene}: {msg}"),
        ProjectIssue::MissingScene { from, to } => format!("{from} goto({to}): no scene"),
        ProjectIssue::MissingEntry { from, scene, at } => {
            format!("{from} goto({scene} at={at}): no entity")
        }
        ProjectIssue::UnusedKeep(k) => format!("keep {k}: no scene declares it"),
    }
}

/// Parses an input script and checks its actions against the scene it starts in.
fn parse_script(src: &str, world: &World) -> Result<InputScript, String> {
    let script = InputScript::parse(src).map_err(|e| format!("inputs error: {e}"))?;
    check_script_actions(world, &script).map_err(|e| format!("inputs error: {e}"))?;
    Ok(script)
}

/// `; end: <id> pos=(x,y[,z]) grounded=..` for each player-controlled entity.
fn player_states(world: &World) -> String {
    let parts: Vec<String> = world
        .entities
        .iter()
        .filter(|e| e.controller.is_some())
        .map(|e| {
            let p = e.transform.pos;
            let pos = match world.config.mode {
                SceneMode::D2 => format!("{},{}", fmt_f32(p.x), fmt_f32(p.y)),
                SceneMode::D3 => format!("{},{},{}", fmt_f32(p.x), fmt_f32(p.y), fmt_f32(p.z)),
            };
            format!("{} pos=({pos}) grounded={}", e.id, e.physics.grounded)
        })
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("; end: {}", parts.join(", "))
    }
}

/// `get_entity`: compact state of one entity.
pub fn get_entity(world: &World, args: &Value) -> Result<String, String> {
    let id = require_str(args, "id")?;
    get_entity_state(world, id).ok_or_else(|| format!("entity '{id}' not found"))
}

/// `probe_spatial`: overlaps, out-of-bounds entities and positions.
pub fn probe(world: &World) -> String {
    probe_spatial(world)
}

/// `list_assets`: a count line, then `<file> <w>x<h>` (or `invalid PNG`), a model's size or
/// a sound's length per file.
pub fn list_assets(dir: &Path) -> String {
    format_asset_list(&dir.display().to_string(), &list_asset_files(dir))
}

/// `get_feedback`: viewport pins and Intent Board lines saved in `dir`; `clear` deletes them.
pub fn read_feedback(dir: &Path, clear: bool) -> Result<String, String> {
    let pin_path = dir.join(PIN_FEEDBACK_FILE);
    let ir_path = dir.join(INTENT_IR_FILE);

    let mut out = Vec::new();
    match fs::read_to_string(&pin_path) {
        Ok(text) if !text.trim().is_empty() => {
            let parsed: Value = serde_json::from_str(&text)
                .map_err(|e| format!("invalid {}: {e}", pin_path.display()))?;
            let pins = match parsed {
                Value::Array(items) => items,
                single => vec![single],
            };
            for pin in &pins {
                out.push(format_pin(pin));
            }
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("io error reading '{}': {e}", pin_path.display())),
    }
    match fs::read_to_string(&ir_path) {
        Ok(text) => out.extend(
            text.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string),
        ),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("io error reading '{}': {e}", ir_path.display())),
    }

    if clear {
        for path in [&pin_path, &ir_path] {
            if let Err(e) = fs::remove_file(path) {
                if e.kind() != io::ErrorKind::NotFound {
                    return Err(format!("io error removing '{}': {e}", path.display()));
                }
            }
        }
    }

    if out.is_empty() {
        Ok("feedback: none".to_string())
    } else {
        Ok(out.join("\n"))
    }
}

/// Plays `ticks` ticks of a game with scripted input and describes how it ends. `motor-cli run`
/// and an exported game with `--headless` print exactly this, so they can be compared.
pub fn play_script(
    world: &mut World,
    ticks: u32,
    script: &InputScript,
    src: &dyn SceneSource,
    saves: &mut dyn SaveStore,
) -> String {
    let events = simulate_game_with_saves(world, ticks, DEFAULT_DT, script, src, saves);
    format!(
        "{}\n{}\n{}\n",
        inspect_world_summary(world),
        format_sim_summary(world, ticks, DEFAULT_DT, &events),
        probe_spatial(world)
    )
}

/// Formats a compact, deduplicated summary of simulation ticks and emitted events.
pub fn format_sim_summary(world: &World, ticks: u32, dt: f32, events: &[SimEvent]) -> String {
    format!(
        "sim: +{ticks} ticks (tick={}, dt={dt:.4}) status={} events({}): {}",
        world.tick,
        status_str(world.status),
        events.len(),
        summarize_events(events, true)
    )
}

/// Deduplicated events with counts; overlaps only when `overlaps` is set.
fn summarize_events(events: &[SimEvent], overlaps: bool) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    // Each variable shows only its last value.
    let last_var = |i: usize, name: &str| {
        !events[i + 1..]
            .iter()
            .any(|e| matches!(e, SimEvent::VarChanged { name: n, .. } if n == name))
    };
    for (i, ev) in events.iter().enumerate() {
        let key = match ev {
            SimEvent::Overlap { .. } if !overlaps => continue,
            SimEvent::Overlap { a, b } => format!("overlap({a}<->{b})"),
            SimEvent::GoalReached { entity, goal } => format!("goal({entity}->{goal})"),
            SimEvent::HazardHit { entity, hazard } => format!("hazard({entity}->{hazard})"),
            SimEvent::OutOfBounds { entity } => format!("oob({entity})"),
            SimEvent::Respawned { entity } => format!("respawn({entity})"),
            SimEvent::GameOver { status } => format!("gameover({})", status_str(*status)),
            // Touches are what rules react to; their effects are listed instead.
            SimEvent::Touch { .. } => continue,
            SimEvent::Interact { a, b } => format!("interact({a}->{b})"),
            SimEvent::VarChanged { name, .. } if !last_var(i, name) => continue,
            SimEvent::VarChanged { name, value } => format!("var({name}={})", fmt_f32(*value)),
            SimEvent::Destroyed { entity } => format!("destroyed({entity})"),
            SimEvent::Spawned { entity } => format!("spawned({entity})"),
            SimEvent::Hurt { entity, hp, max } => format!("hurt({entity} {hp}/{max})"),
            SimEvent::Dead { entity } => format!("dead({entity})"),
            SimEvent::ActionFailed { rule, msg } => format!("failed({rule}: {msg})"),
            SimEvent::SceneChanged { scene } => format!("scene({scene})"),
            SimEvent::GameSaved { slot } => format!("saved({slot})"),
            SimEvent::GameLoaded {
                slot,
                scene,
                skipped: 0,
            } => format!("loaded({slot} {scene})"),
            SimEvent::GameLoaded {
                slot,
                scene,
                skipped,
            } => format!("loaded({slot} {scene} skipped={skipped})"),
            SimEvent::CameraChanged { camera, .. } => format!("camera({camera})"),
            SimEvent::Shake { seconds } => format!("shake({})", fmt_f32(*seconds)),
            SimEvent::Sound { file, .. } => format!("sound({file})"),
            SimEvent::Restarted => "restart".to_string(),
            SimEvent::Quit => "quit".to_string(),
            SimEvent::Clicked { button } => format!("click({button})"),
        };
        *counts.entry(key).or_insert(0) += 1;
    }

    if counts.is_empty() {
        return "none".to_string();
    }
    counts
        .into_iter()
        .map(|(k, c)| if c > 1 { format!("{k}x{c}") } else { k })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Standard base64 (RFC 4648, with padding), for PNG captures.
pub fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Reads a required string argument.
pub fn require_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing or invalid string '{key}'"))
}

fn format_pin(pin: &Value) -> String {
    let id = pin.get("entity_id").and_then(Value::as_str).unwrap_or("?");
    let note = pin.get("note").and_then(Value::as_str).unwrap_or("");
    let pos = pin
        .get("pos")
        .and_then(Value::as_array)
        .map(|p| {
            p.iter()
                .map(|v| {
                    v.as_f64()
                        .map_or("?".to_string(), |f| format!("{}", f as f32))
                })
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();
    format!("PIN {id} ({pos}): {note}")
}

fn format_asset_list(dir: &str, assets: &[AssetInfo]) -> String {
    if assets.is_empty() {
        return format!(
            "assets in {dir}: 0 (add PNG images, .glb models or .ogg/.wav sounds there)"
        );
    }
    let mut lines = vec![format!("assets in {dir}: {}", assets.len())];
    for a in assets {
        lines.push(match (a.kind, &a.model) {
            (AssetKind::Image, _) if a.is_valid() => format!("{} {}x{}", a.file, a.width, a.height),
            (AssetKind::Image, _) => format!("{} invalid PNG", a.file),
            (AssetKind::Model, Some(m)) => {
                let [x, y, z] = m.size.map(|v| (v * 100.0).round() / 100.0);
                let clips = if m.animations > 0 {
                    format!(", {} clips", m.animations)
                } else {
                    String::new()
                };
                format!("{} model {} meshes{clips}, {x}x{y}x{z}", a.file, m.meshes)
            }
            (AssetKind::Model, None) => format!("{} invalid GLB", a.file),
            (AssetKind::Sound, _) => match a.seconds {
                Some(s) => format!(
                    "{} sound {}s",
                    a.file,
                    fmt_f32(((s * 10.0).round() / 10.0).max(0.1))
                ),
                None => format!("{} invalid sound", a.file),
            },
        });
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (input, expected) in cases {
            assert_eq!(base64_encode(input.as_bytes()), expected);
        }
    }
}
