//! Shared elements: a scene's `use <file>.dsl` file holds `def` lines that every scene of a
//! game can use.

use crate::dsl::{format_def, parse_def_tokens, tokenize_line};
use crate::types::{ElementDef, World};

/// The file name Studio and the `share` patch use when a scene has no shared elements yet.
pub const DEFAULT_LIBRARY: &str = "elementos.dsl";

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
