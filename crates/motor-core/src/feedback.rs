//! Shared file conventions for the human → AI feedback loop (Studio writes, MCP reads).

use std::path::{Path, PathBuf};

/// JSON array of `{"entity_id","pos","note"}` pins written by Studio's Play & Pin viewport.
pub const PIN_FEEDBACK_FILE: &str = "pin_feedback.json";
/// Intent Board IR (`CARD ...` / `LINK ...` lines) exported by Studio.
pub const INTENT_IR_FILE: &str = "intent.ir.txt";

/// Folder (next to the scene file) holding the PNG images referenced by `img(...)`.
pub const ASSETS_DIR: &str = "assets";

/// Directory where feedback files live: next to the scene file if there is one,
/// otherwise the current working directory.
pub fn feedback_dir(scene_path: Option<&Path>) -> PathBuf {
    scene_path
        .and_then(Path::parent)
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The scene's `assets/` folder: next to the scene file, or `./assets` without one.
pub fn assets_dir(scene_path: Option<&Path>) -> PathBuf {
    feedback_dir(scene_path).join(ASSETS_DIR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_dir_uses_scene_parent_or_cwd() {
        assert_eq!(
            feedback_dir(Some(Path::new("levels/a.dsl"))),
            PathBuf::from("levels")
        );
        assert_eq!(feedback_dir(Some(Path::new("a.dsl"))), PathBuf::from("."));
        assert_eq!(feedback_dir(None), PathBuf::from("."));
    }
}
