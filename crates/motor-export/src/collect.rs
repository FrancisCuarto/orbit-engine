//! Which files of the project the game needs. Only what is listed here ever leaves the project's
//! folder: ideas, notes for the AI and settings are not in the list.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use motor_core::assets::asset_refs;
use motor_core::project::{scene_name_for, DirSource, SceneSource};
use motor_core::{
    serialize_export_info, serialize_project, ExportInfo, Project, RuleAction, World, EXPORT_FILE,
    PROJECT_FILE,
};

use crate::clean::clean;
use crate::ExportError;

pub fn folder_of(game: &Path) -> &Path {
    match game.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    }
}

/// The files of the game's `data` folder: path (with `/`) and content.
pub fn game_files(
    game: &Path,
    info: &ExportInfo,
) -> Result<BTreeMap<String, Vec<u8>>, ExportError> {
    let dir = folder_of(game);
    let source = DirSource::open(dir).map_err(ExportError::BrokenProject)?;
    let names = file_names(dir);
    let (project, scenes) = match source.project() {
        Some(project) => {
            for file in names.iter().filter(|n| n.ends_with(".dsl")) {
                if scene_name_for(Path::new(file)).is_none() {
                    return Err(ExportError::BadSceneName(file.clone()));
                }
            }
            let mut scenes = BTreeMap::new();
            for name in source.scenes() {
                let world = load(&source, &name)?;
                scenes.insert(name, world);
            }
            (project.clone(), scenes)
        }
        None => {
            let file = game.file_name().unwrap_or_default().to_string_lossy();
            let start =
                scene_name_for(game).ok_or_else(|| ExportError::BadSceneName(file.into()))?;
            let project = Project {
                name: "game".into(),
                start: start.clone(),
                ..Project::default()
            };
            (project, reachable(&source, &names, start)?)
        }
    };
    if !scenes.contains_key(&project.start) {
        return Err(ExportError::NoStart(project.start));
    }
    for (from, world) in &scenes {
        if let Some(to) = gotos(world).find(|to| !scenes.contains_key(*to)) {
            return Err(ExportError::MissingScene {
                from: from.clone(),
                to: to.clone(),
            });
        }
    }

    let mut files = BTreeMap::new();
    let mut used = BTreeMap::new();
    let libraries: BTreeSet<_> = scenes
        .values()
        .filter_map(|w| w.library.as_ref().map(|l| l.file.clone()))
        .collect();
    let scene_files = scenes.keys().map(|name| format!("{name}.dsl"));
    for file in scene_files.chain(libraries.iter().cloned()) {
        if !names.contains(&file) {
            return Err(missing(file, "the game".into(), &names));
        }
        let text = without_comments(&read_text(&dir.join(&file))?);
        for asset in asset_refs(&text) {
            used.entry(asset).or_insert_with(|| file.clone());
        }
        files.insert(file, text.into_bytes());
    }
    for (asset, used_in) in used {
        let bytes = read_asset(&dir.join("assets"), &asset, used_in)?;
        files.insert(format!("assets/{asset}"), clean(&asset, bytes));
    }
    files.insert(PROJECT_FILE.into(), serialize_project(&project).into());
    files.insert(EXPORT_FILE.into(), serialize_export_info(info).into());

    let mut seen: BTreeMap<String, &String> = BTreeMap::new();
    for file in files.keys() {
        if let Some(other) = seen.insert(file.to_lowercase(), file) {
            return Err(ExportError::SameName(other.clone(), file.clone()));
        }
    }
    Ok(files)
}

/// The names in a folder exactly as they are: Windows and macOS open `A.png` as `a.png`, but the
/// exported game may run on Linux.
fn file_names(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

fn load(source: &DirSource, scene: &str) -> Result<World, ExportError> {
    source.load(scene).map_err(|msg| ExportError::BrokenScene {
        scene: scene.to_string(),
        msg: msg
            .strip_prefix(&format!("scene '{scene}': "))
            .unwrap_or(&msg)
            .to_string(),
    })
}

fn gotos(world: &World) -> impl Iterator<Item = &String> {
    let actions = world.rules.iter().flat_map(|rule| &rule.actions);
    actions.filter_map(|action| match action {
        RuleAction::Goto { scene, .. } => Some(scene),
        _ => None,
    })
}

/// Without a project file, the game is the scene and the ones its rules lead to: the folder may
/// hold scenes of other games.
fn reachable(
    source: &DirSource,
    names: &BTreeSet<String>,
    start: String,
) -> Result<BTreeMap<String, World>, ExportError> {
    let mut scenes = BTreeMap::new();
    let mut pending = vec![start];
    while let Some(name) = pending.pop() {
        if scenes.contains_key(&name) || !names.contains(&format!("{name}.dsl")) {
            continue;
        }
        let world = load(source, &name)?;
        pending.extend(gotos(&world).cloned());
        scenes.insert(name, world);
    }
    Ok(scenes)
}

fn read_text(path: &Path) -> Result<String, ExportError> {
    fs::read_to_string(path).map_err(|e| ExportError::CannotRead {
        path: path.to_path_buf(),
        msg: e.to_string(),
    })
}

/// The same scene without the comments of whoever wrote it. The rest of the text stays as it is.
fn without_comments(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(|line| [line, "\n"])
        .collect()
}

fn missing(file: String, used_in: String, names: &BTreeSet<String>) -> ExportError {
    let lower = file.to_lowercase();
    match names.iter().find(|n| n.to_lowercase() == lower) {
        Some(found) => ExportError::OtherCase {
            found: found.clone(),
            file,
            used_in,
        },
        None => ExportError::MissingFile { file, used_in },
    }
}

fn read_asset(assets: &Path, asset: &str, used_in: String) -> Result<Vec<u8>, ExportError> {
    let mut path = assets.to_path_buf();
    for part in asset.split('/') {
        let names = file_names(&path);
        if !names.contains(part) {
            return Err(match missing(part.into(), used_in, &names) {
                ExportError::MissingFile { used_in, .. } => ExportError::MissingFile {
                    file: asset.to_string(),
                    used_in,
                },
                other => other,
            });
        }
        path.push(part);
    }
    fs::read(&path).map_err(|e| ExportError::CannotRead {
        path,
        msg: e.to_string(),
    })
}
