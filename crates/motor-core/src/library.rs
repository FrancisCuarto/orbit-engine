//! Shared elements: a scene's `use <file>.dsl` file holds `def` lines that every scene of a
//! game can use.

use std::path::Path;

use crate::dsl::{format_def, parse_def_tokens, parse_dsl_with, serialize_dsl, tokenize_line};
use crate::types::{ElementDef, World};

/// The file name Studio and the `share` patch use when a scene has no shared elements yet.
pub const DEFAULT_LIBRARY: &str = "elementos.dsl";

/// The default name in Studio in English.
pub const ENGLISH_LIBRARY: &str = "elements.dsl";

/// The shared elements file a game's folder already has, if it has one of the default names.
pub fn library_in(dir: &Path) -> Option<&'static str> {
    [DEFAULT_LIBRARY, ENGLISH_LIBRARY]
        .into_iter()
        .find(|name| has_library(dir, name))
}

fn has_library(dir: &Path, name: &str) -> bool {
    let path = dir.join(name);
    path.is_file() && is_library_file(name, &std::fs::read_to_string(path).unwrap_or_default())
}

/// Checks a shared elements file name: letters, digits, `_` and `-`, ending in `.dsl`, with
/// no folders.
pub fn validate_library_name(file: &str) -> Result<(), String> {
    let stem = file
        .strip_suffix(".dsl")
        .ok_or_else(|| format!("'{file}': the shared elements file must end in .dsl"))?;
    if stem.is_empty()
        || !stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(format!(
            "'{file}': use a file next to the scene, with letters, digits, '_' or '-'"
        ));
    }
    Ok(())
}

/// Parses a shared elements file: only `def` lines and `#` comments. The elements come back
/// marked `shared`.
pub fn parse_library(file: &str, text: &str) -> Result<Vec<ElementDef>, String> {
    let mut defs: Vec<ElementDef> = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |msg: String| format!("{file} line {}: {msg}", idx + 1);
        let tokens = tokenize_line(line).map_err(at)?;
        if tokens.first().map(String::as_str) != Some("def") {
            return Err(at(format!("{file} can only have 'def' lines")));
        }
        let mut def = parse_def_tokens(&tokens[1..]).map_err(at)?;
        if defs.iter().any(|d| d.name == def.name) {
            return Err(at(format!("element '{}' defined twice", def.name)));
        }
        def.shared = true;
        defs.push(def);
    }
    Ok(defs)
}

/// The text of the scene's shared elements file: one `def` line per shared element, in
/// order. `None` when the scene has no `use` line.
pub fn serialize_library(world: &World) -> Option<String> {
    world.library.as_ref()?;
    Some(
        world
            .elements
            .iter()
            .filter(|d| d.shared)
            .map(|d| format_def(d) + "\n")
            .collect(),
    )
}

/// Whether a `.dsl` file is a shared elements file rather than a scene: the default name,
/// `elements.dsl` unless it starts like a scene, or a file with only `def` lines.
pub fn is_library_file(name: &str, text: &str) -> bool {
    if name == DEFAULT_LIBRARY {
        return true;
    }
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .peekable();
    if name == ENGLISH_LIBRARY {
        return lines
            .peek()
            .is_none_or(|l| l.split_whitespace().next() != Some("scene"));
    }
    lines.peek().is_some() && lines.all(|l| l.starts_with("def "))
}

fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// Reads a scene file and, if it has a `use` line, its shared elements file from the same
/// folder.
pub fn read_scene_file(path: &Path) -> Result<World, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let dir = folder_of(path);
    parse_dsl_with(&text, &mut |file| {
        std::fs::read_to_string(dir.join(file)).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                format!("{file} not found next to the scene")
            } else {
                format!("cannot read {file}: {e}")
            }
        })
    })
    .map_err(|e| e.to_string())
}

/// The shared elements file to write next to the scene at `path`: the one it was read with, or,
/// if it has just started sharing, the one the game has or a new one (never a scene's name).
pub fn library_file<'a>(path: &Path, world: &'a World) -> Option<&'a str> {
    let lib = world.library.as_ref()?;
    if !lib.new {
        return Some(&lib.file);
    }
    let dir = folder_of(path);
    let taken = dir.join(&lib.file).exists()
        || path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(&lib.file));
    Some(library_in(dir).unwrap_or(if taken { DEFAULT_LIBRARY } else { &lib.file }))
}

/// Writes a scene file and, if it has shared elements, their file next to it. The shared file
/// keeps the elements other scenes put there (unless this scene deleted them); when both have
/// an element with the same name, this scene's version wins.
pub fn write_scene_file(path: &Path, world: &World) -> Result<(), String> {
    let mut world = world.clone();
    if let Some(file) = library_file(path, &world).map(str::to_string) {
        world.library.as_mut().unwrap().file = file;
    }
    let world = &world;
    if let Some(lib) = &world.library {
        let lib_path = folder_of(path).join(&lib.file);
        let mut text = serialize_library(world).unwrap_or_default();
        match std::fs::read_to_string(&lib_path) {
            Ok(old) => {
                let old = parse_library(&lib.file, &old)
                    .map_err(|e| format!("cannot update {}: {e}", lib.file))?;
                for def in old {
                    match world.element(&def.name) {
                        Some(d) if d.shared => {}
                        Some(_) => {
                            return Err(format!(
                                "element '{}' is already in {}: share it (share {}) to replace \
                                 that one, or rename it",
                                def.name, lib.file, def.name
                            ))
                        }
                        None if lib.removed.contains(&def.name) => {}
                        None => {
                            text.push_str(&format_def(&def));
                            text.push('\n');
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot read {}: {e}", lib.file)),
        }
        std::fs::write(&lib_path, text).map_err(|e| format!("cannot write {}: {e}", lib.file))?;
    }
    let mut text = serialize_dsl(world);
    text.push('\n');
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
