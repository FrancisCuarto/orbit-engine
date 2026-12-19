//! Games made of several scenes: the `proyecto.orbit` file, scene names and the runner that
//! moves the game from one scene to another between ticks.

use crate::logic::validate_var_name;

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

/// Parses `proyecto.orbit`: one `game <name> start=<scene>` line, optional `keep <name>...`
/// lines, `#` comments.
pub fn parse_project(src: &str) -> Result<Project, String> {
    let mut game: Option<(String, String)> = None;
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
                let usage = || err("expected 'game <name> start=<scene>'".into());
                let name = tokens.next().ok_or_else(usage)?;
                let start = tokens
                    .next()
                    .and_then(|t| t.strip_prefix("start="))
                    .ok_or_else(usage)?;
                if tokens.next().is_some() || name.contains('=') {
                    return Err(usage());
                }
                let start = validate_scene_ref(start).map_err(err)?;
                game = Some((name.to_string(), start));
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
    let (name, start) =
        game.ok_or_else(|| format!("{PROJECT_FILE} needs a 'game <name> start=<scene>' line"))?;
    Ok(Project { name, start, keep })
}

/// Canonical text of `proyecto.orbit`.
pub fn serialize_project(p: &Project) -> String {
    let mut out = format!("game {} start={}\n", p.name, p.start);
    if !p.keep.is_empty() {
        out.push_str(&format!("keep {}\n", p.keep.join(" ")));
    }
    out
}
