//! Games made of several scenes: the `proyecto.orbit` file, scene names and the runner that
//! moves the game from one scene to another between ticks.

use std::path::{Path, PathBuf};

use glam::Vec3;

use crate::dsl::parse_dsl_with;
use crate::library::{is_library_file, read_scene_file};
use crate::logic::{format_action, validate_var_name};
use crate::save::{
    read_save, sanitize_game_key, save_scene_of, write_save, MemSaves, Restored, SaveStore,
    AUTOSAVE_SLOT,
};
use crate::sim::{step, InputScript};
use crate::types::{Entity, GameStatus, GotoRequest, InputState, RuleAction, SimEvent, World};
use crate::ui::{button_now, UiItem, UiKind, UiScreen};

/// Name of the project file, in the folder of the game's scenes.
pub const PROJECT_FILE: &str = "proyecto.orbit";

/// `proyecto.orbit`: the game's name, the scene it starts in and what carries over.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Project {
    /// Game name, with `_` instead of spaces.
    pub name: String,
    /// First scene (file stem).
    pub start: String,
    /// Variables kept between scenes; `hp` is the player's health.
    pub keep: Vec<String>,
    /// Save automatically to the `auto` slot on every scene change.
    pub autosave: bool,
}

/// Checks a scene name (the `.dsl` file stem, in the game's folder) and drops a `.dsl` suffix.
/// Only ASCII letters, digits, `_` and `-`: no paths.
pub fn validate_scene_ref(s: &str) -> Result<String, String> {
    let stem = s.strip_suffix(".dsl").unwrap_or(s);
    let ok = !stem.is_empty()
        && stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !ok {
        return Err(format!(
            "invalid scene name '{s}': use the scene file name without folders (letters, digits, _ and -)"
        ));
    }
    Ok(stem.to_string())
}

/// Returns the validated scene name (file stem) for `path`, or `None` if it is not a valid
/// scene name.
pub fn scene_name_for(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    validate_scene_ref(stem).ok()
}

/// Parses `proyecto.orbit`: one `game <name> start=<scene> [autosave]` line, optional
/// `keep <name>...` lines, `#` comments.
pub fn parse_project(src: &str) -> Result<Project, String> {
    let mut game: Option<(String, String, bool)> = None;
    let mut keep: Vec<String> = Vec::new();
    for (i, raw) in src.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let err = |msg: String| format!("{PROJECT_FILE} line {}: {msg}", i + 1);
        let mut tokens = line.split_whitespace();
        match tokens.next() {
            Some("game") => {
                if game.is_some() {
                    return Err(err("only one 'game' line is allowed".into()));
                }
                let usage = || err("expected 'game <name> start=<scene> [autosave]'".into());
                let name = tokens.next().ok_or_else(usage)?;
                let start = tokens
                    .next()
                    .and_then(|t| t.strip_prefix("start="))
                    .ok_or_else(usage)?;
                let autosave = match tokens.next() {
                    None => false,
                    Some("autosave") => true,
                    Some(_) => return Err(usage()),
                };
                if tokens.next().is_some() || name.contains('=') {
                    return Err(usage());
                }
                let start = validate_scene_ref(start).map_err(err)?;
                game = Some((name.to_string(), start, autosave));
            }
            Some("keep") => {
                for name in tokens {
                    if name != "hp" {
                        validate_var_name(name).map_err(err)?;
                    }
                    if !keep.iter().any(|k| k == name) {
                        keep.push(name.to_string());
                    }
                }
            }
            Some(other) => return Err(err(format!("unknown line '{other}', expected game|keep"))),
            None => {}
        }
    }
    let (name, start, autosave) =
        game.ok_or_else(|| format!("{PROJECT_FILE} needs a 'game <name> start=<scene>' line"))?;
    Ok(Project {
        name,
        start,
        keep,
        autosave,
    })
}

/// Canonical text of `proyecto.orbit`.
pub fn serialize_project(p: &Project) -> String {
    let autosave = if p.autosave { " autosave" } else { "" };
    let mut out = format!("game {} start={}{autosave}\n", p.name, p.start);
    if !p.keep.is_empty() {
        out.push_str(&format!("keep {}\n", p.keep.join(" ")));
    }
    out
}

// ---------------------------------------------------------------------------------------
// Runner

/// Where the runner gets the scenes of a game from.
pub trait SceneSource {
    /// The scene's initial world.
    fn load(&self, scene: &str) -> Result<World, String>;
    /// Names kept between scenes (`keep`), `hp` meaning the player's health.
    fn keep(&self) -> &[String];
    /// Whether entering another scene automatically saves to the `auto` slot.
    fn autosave(&self) -> bool {
        false
    }
}

/// Scenes held in memory as DSL text, for tests and tools.
#[derive(Debug, Clone, Default)]
pub struct MemSource {
    /// `(scene name, DSL text)`.
    pub scenes: Vec<(String, String)>,
    pub keep: Vec<String>,
    pub autosave: bool,
}

impl SceneSource for MemSource {
    fn load(&self, scene: &str) -> Result<World, String> {
        let (_, text) = self
            .scenes
            .iter()
            .find(|(n, _)| n == scene)
            .ok_or_else(|| format!("scene '{scene}' not found"))?;
        parse_dsl_with(text, &mut |file| {
            let stem = file.strip_suffix(".dsl").unwrap_or(file);
            self.scenes
                .iter()
                .find(|(n, _)| n == stem)
                .map(|(_, t)| t.clone())
                .ok_or_else(|| format!("{file} not found next to the scene"))
        })
        .map_err(|e| format!("scene '{scene}': {e}"))
    }

    fn keep(&self) -> &[String] {
        &self.keep
    }

    fn autosave(&self) -> bool {
        self.autosave
    }
}

/// The `.dsl` scenes of a folder, plus its `proyecto.orbit` when there is one.
#[derive(Debug, Clone)]
pub struct DirSource {
    dir: PathBuf,
    project: Option<Project>,
}

impl DirSource {
    /// Reads the folder's project file, if any. A broken project file is an error.
    pub fn open(dir: &Path) -> Result<DirSource, String> {
        let file = dir.join(PROJECT_FILE);
        let project = match std::fs::read_to_string(&file) {
            Ok(text) => Some(parse_project(&text)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
        };
        Ok(DirSource {
            dir: dir.to_path_buf(),
            project,
        })
    }

    /// The source for the folder `scene_path` is in.
    pub fn for_scene(scene_path: &Path) -> Result<DirSource, String> {
        let dir = match scene_path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        DirSource::open(dir)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn project(&self) -> Option<&Project> {
        self.project.as_ref()
    }

    /// Names (file stems) of the folder's scenes, sorted.
    pub fn scenes(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let stem = name.strip_suffix(".dsl")?;
                let text = std::fs::read_to_string(e.path()).unwrap_or_default();
                if is_library_file(&name, &text) {
                    return None;
                }
                validate_scene_ref(stem).ok()
            })
            .collect();
        names.sort();
        names
    }
}

impl SceneSource for DirSource {
    fn load(&self, scene: &str) -> Result<World, String> {
        let scene = validate_scene_ref(scene)?;
        let path = self.dir.join(format!("{scene}.dsl"));
        if !path.is_file() {
            return Err(format!("scene '{scene}' not found ({scene}.dsl)"));
        }
        read_scene_file(&path).map_err(|e| format!("scene '{scene}': {e}"))
    }

    fn keep(&self) -> &[String] {
        self.project.as_ref().map_or(&[], |p| &p.keep)
    }

    fn autosave(&self) -> bool {
        self.project.as_ref().is_some_and(|p| p.autosave)
    }
}

/// Clean folder key for `src`: the project name if `proyecto.orbit` exists, or the folder name
/// otherwise, with anything outside `[A-Za-z0-9_-]` replaced by `_` (empty becomes `"game"`).
pub fn game_key(src: &DirSource) -> String {
    let raw = match src.project() {
        Some(p) => p.name.as_str(),
        None => src.dir().file_name().and_then(|n| n.to_str()).unwrap_or(""),
    };
    sanitize_game_key(raw)
}

fn is_player(e: &Entity) -> bool {
    e.controller.is_some()
}

fn is_menu(world: &World) -> bool {
    !world.entities.iter().any(is_player)
        && world
            .ui
            .iter()
            .any(|u| u.screen == UiScreen::Game && matches!(u.kind, UiKind::Button { .. }))
}

/// Does the scene change a `goto` asked for this tick, if any. On success the world becomes
/// the new scene (with the kept variables and health) and the result is `SceneChanged`; on
/// failure the world stays as it was and the result is `ActionFailed`. A finished game
/// (won or lost) ignores the request.
pub fn change_scene(world: &mut World, src: &dyn SceneSource) -> Option<SimEvent> {
    change_scene_with(world, src, false)
}

fn change_scene_with(
    world: &mut World,
    src: &dyn SceneSource,
    from_button: bool,
) -> Option<SimEvent> {
    let req = world.logic.goto.take()?;
    if !from_button && world.status != GameStatus::Playing {
        return None;
    }
    let rule = format_action(&RuleAction::Goto {
        scene: req.scene.clone(),
        at: req.at.clone(),
    });
    match next_world(world, &req, src, from_button) {
        Ok(mut next) => {
            next.logic.scene = Some(req.scene.clone());
            *world = next;
            Some(SimEvent::SceneChanged { scene: req.scene })
        }
        Err(msg) => Some(SimEvent::ActionFailed { rule, msg }),
    }
}

fn next_world(
    world: &World,
    req: &GotoRequest,
    src: &dyn SceneSource,
    from_button: bool,
) -> Result<World, String> {
    let mut next = src.load(&req.scene)?;
    let entry = match &req.at {
        Some(id) => Some(
            next.get_entity(id)
                .ok_or_else(|| format!("scene '{}' has no '{id}'", req.scene))?
                .transform
                .pos,
        ),
        None => None,
    };

    for name in src.keep() {
        if name == "hp" {
            let hp = world
                .entities
                .iter()
                .find(|e| is_player(e) && e.hp.is_some())
                .and_then(|e| e.hp)
                .map(|h| h.current)
                .or(world.logic.carried_hp)
                .filter(|&hp| !from_button || hp > 0);
            let Some(hp) = hp else { continue };
            let mut applied = false;
            for e in next.entities.iter_mut().filter(|e| is_player(e)) {
                if let Some(h) = &mut e.hp {
                    h.current = hp.min(h.max);
                    applied = true;
                }
            }
            if !applied {
                next.logic.carried_hp = Some(hp);
            }
            continue;
        }
        let value = world.var(name).map(|v| v.value).or_else(|| {
            world
                .logic
                .carried
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| *v)
        });
        let Some(value) = value else { continue };
        match next.vars.iter_mut().find(|v| &v.name == name) {
            Some(v) => v.value = v.max.map_or(value, |m| value.min(m)),
            None => next.logic.carried.push((name.clone(), value)),
        }
    }

    if let Some(pos) = entry {
        for e in next.entities.iter_mut().filter(|e| is_player(e)) {
            e.transform.pos = pos;
            e.spawn = pos;
            e.physics.velocity = Vec3::ZERO;
        }
    }
    Ok(next)
}

fn save_to_slot(
    world: &World,
    slot: &str,
    src: &dyn SceneSource,
    saves: &mut dyn SaveStore,
) -> Result<(), String> {
    let scene_raw = world
        .logic
        .scene
        .as_deref()
        .ok_or_else(|| "the scene has no file yet: save the scene first".to_string())?;
    let scene = validate_scene_ref(scene_raw)?;
    let base = src.load(&scene)?;
    let mut snapshot = world.clone();
    snapshot.logic.goto = None;
    let text = write_save(&snapshot, &base)?;
    saves.write(slot, &text)
}

fn load_from_slot(
    slot: &str,
    src: &dyn SceneSource,
    saves: &dyn SaveStore,
) -> Result<Restored, String> {
    let Some(text) = saves.read(slot)? else {
        return Err(format!("no saved game in slot {slot}"));
    };
    let scene = save_scene_of(&text)?;
    let base = src.load(&scene)?;
    read_save(&text, base)
}

/// Handles pending between-tick requests in fixed order:
/// 1. `save` (current scene, without any pending `goto`);
/// 2. `load` (replaces the world and discards any pending `goto` on success);
/// 3. `goto` (`change_scene`, only while `Playing`; from [`press_button`], always);
/// 4. `autosave` to slot `auto` when step 3 changed scene, `src.autosave()` is true, and the new
///    scene is not a menu (no player and at least one button on the game screen).
///
/// Steps 1 and 2 run even when the game is over (`Won` or `Lost`). If this tick emitted
/// `Restarted`, step 1 still runs and any pending `load` and `goto` are discarded.
pub fn after_tick(
    world: &mut World,
    src: &dyn SceneSource,
    saves: &mut dyn SaveStore,
) -> Vec<SimEvent> {
    settle(world, src, saves, false)
}

/// Presses a button between two ticks: runs its actions and then the saves, loads and scene changes they ask for.
/// Also when the game is over or paused.
pub fn press_button(
    world: &mut World,
    button: &UiItem,
    src: &dyn SceneSource,
    saves: &mut dyn SaveStore,
) -> Vec<SimEvent> {
    crate::logic_sim::run_button(world, button);
    let mut events = world.events.clone();
    events.extend(settle(world, src, saves, true));
    events
}

fn settle(
    world: &mut World,
    src: &dyn SceneSource,
    saves: &mut dyn SaveStore,
    from_button: bool,
) -> Vec<SimEvent> {
    let mut events = Vec::new();

    if let Some(slot) = world.logic.save.take() {
        match save_to_slot(world, &slot, src, saves) {
            Ok(()) => events.push(SimEvent::GameSaved { slot }),
            Err(msg) => events.push(SimEvent::ActionFailed {
                rule: format_action(&RuleAction::Save(slot)),
                msg,
            }),
        }
    }

    if world.events.contains(&SimEvent::Restarted) {
        world.logic.load = None;
        world.logic.goto = None;
        return events;
    }

    if let Some(slot) = world.logic.load.take() {
        match load_from_slot(&slot, src, saves) {
            Ok(restored) => {
                let scene = restored.world.logic.scene.clone().unwrap_or_default();
                *world = restored.world;
                events.push(SimEvent::GameLoaded {
                    slot,
                    scene,
                    skipped: restored.skipped,
                });
            }
            Err(msg) => events.push(SimEvent::ActionFailed {
                rule: format_action(&RuleAction::Load(slot)),
                msg,
            }),
        }
    }

    let mut changed = false;
    if let Some(ev) = change_scene_with(world, src, from_button) {
        changed = matches!(ev, SimEvent::SceneChanged { .. });
        events.push(ev);
    }

    if changed && src.autosave() && !is_menu(world) {
        let slot = AUTOSAVE_SLOT.to_string();
        match save_to_slot(world, &slot, src, saves) {
            Ok(()) => events.push(SimEvent::GameSaved { slot }),
            Err(msg) => events.push(SimEvent::ActionFailed {
                rule: format_action(&RuleAction::Save(slot)),
                msg,
            }),
        }
    }

    events
}

/// One tick of a running game with `input` held: the simulation and then [`after_tick`].
/// Studio's Play, exported games and scripted runs all advance through here.
pub fn game_tick(
    world: &mut World,
    input: InputState,
    dt: f32,
    src: &dyn SceneSource,
    saves: &mut dyn SaveStore,
) -> Vec<SimEvent> {
    world.input = input;
    step(world, dt);
    let mut events = world.events.clone();
    events.extend(after_tick(world, src, saves));
    events
}

/// Like [`simulate_with_inputs`](crate::simulate_with_inputs), but runs [`after_tick`] after
/// each tick using `src` and `saves`. The input script keeps counting from the start of the run.
pub fn simulate_game_with_saves(
    world: &mut World,
    ticks: u32,
    dt: f32,
    script: &InputScript,
    src: &dyn SceneSource,
    saves: &mut dyn SaveStore,
) -> Vec<SimEvent> {
    let start = world.clone();
    let mut all_events = Vec::new();
    for t in 0..ticks {
        if world.status != GameStatus::Playing && !script.clicks_from(t) {
            break;
        }
        let mut quit = false;
        for id in script.clicks(t) {
            let events = match button_now(world, id).cloned() {
                Ok(button) => press_button(world, &button, src, saves),
                Err(msg) => vec![SimEvent::ActionFailed {
                    rule: format!("click({id})"),
                    msg,
                }],
            };
            let restarted = events.contains(&SimEvent::Restarted);
            quit = events.contains(&SimEvent::Quit);
            all_events.extend(events);
            if restarted {
                *world = start.clone();
            }
            if quit {
                break;
            }
        }
        if quit {
            break;
        }
        if world.status != GameStatus::Playing {
            continue;
        }
        let events = game_tick(world, script.at(t), dt, src, saves);
        let restarted = events.contains(&SimEvent::Restarted);
        let quit = events.contains(&SimEvent::Quit);
        all_events.extend(events);
        if restarted {
            *world = start.clone();
        }
        if quit {
            break;
        }
    }
    world.input = InputState::default();
    all_events
}

/// Like [`simulate_game_with_saves`], with its own fresh in-memory [`MemSaves`] store.
pub fn simulate_game(
    world: &mut World,
    ticks: u32,
    dt: f32,
    script: &InputScript,
    src: &dyn SceneSource,
) -> Vec<SimEvent> {
    let mut saves = MemSaves::default();
    simulate_game_with_saves(world, ticks, dt, script, src, &mut saves)
}

/// Something in a game's folder that will not work as intended.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectIssue {
    /// The project's start scene does not exist.
    MissingStart(String),
    /// A scene file does not parse.
    BrokenScene { scene: String, msg: String },
    /// A rule or button in `from` goes to a scene that does not exist.
    MissingScene { from: String, to: String },
    /// A rule or button in `from` goes to `scene` at an entity it does not have.
    MissingEntry {
        from: String,
        scene: String,
        at: String,
    },
    /// A kept variable no scene declares.
    UnusedKeep(String),
}

/// Checks the folder's scenes against each other: start scene, `goto` targets and entry
/// points, and kept variables. In scene order, then rule order.
pub fn check_project(src: &DirSource) -> Vec<ProjectIssue> {
    let names = src.scenes();
    let worlds: Vec<(String, Result<World, String>)> =
        names.iter().map(|n| (n.clone(), src.load(n))).collect();
    let world_of = |n: &str| {
        worlds
            .iter()
            .find(|(name, _)| name == n)
            .and_then(|(_, w)| w.as_ref().ok())
    };
    let mut issues = Vec::new();
    if let Some(p) = src.project() {
        if !names.contains(&p.start) {
            issues.push(ProjectIssue::MissingStart(p.start.clone()));
        }
    }
    for (name, w) in &worlds {
        let w = match w {
            Ok(w) => w,
            Err(msg) => {
                issues.push(ProjectIssue::BrokenScene {
                    scene: name.clone(),
                    msg: msg.clone(),
                });
                continue;
            }
        };
        for action in w.actions() {
            let RuleAction::Goto { scene, at } = action else {
                continue;
            };
            if !names.contains(scene) {
                issues.push(ProjectIssue::MissingScene {
                    from: name.clone(),
                    to: scene.clone(),
                });
            } else if let (Some(at), Some(target)) = (at, world_of(scene)) {
                if target.get_entity(at).is_none() {
                    issues.push(ProjectIssue::MissingEntry {
                        from: name.clone(),
                        scene: scene.clone(),
                        at: at.clone(),
                    });
                }
            }
        }
    }
    for k in src.keep().iter().filter(|k| *k != "hp") {
        let declared = worlds
            .iter()
            .any(|(_, w)| w.as_ref().is_ok_and(|w| w.var(k).is_some()));
        if !declared {
            issues.push(ProjectIssue::UnusedKeep(k.clone()));
        }
    }
    issues
}
