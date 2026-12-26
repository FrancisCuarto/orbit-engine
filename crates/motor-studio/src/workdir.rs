//! The person's own folder for games, `Documents/Orbit Engine`. An installed Studio starts in
//! a folder it may not write to (Program Files, `/`), so new scenes go here by default.

use std::path::{Path, PathBuf};

use crate::i18n::t;

const FOLDER: &str = "Orbit Engine";

/// `Documents/Orbit Engine`, created if missing.
pub fn work_dir() -> Option<PathBuf> {
    // Tests never touch the person's real folders.
    if cfg!(test) {
        return None;
    }
    let dir = dirs::document_dir().or_else(dirs::home_dir)?.join(FOLDER);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// Copies the examples that came with the installer to `Documents/Orbit Engine/Examples`
/// (`Ejemplos` in Spanish), where they can be edited. Examples already there are the person's: they are never overwritten.
pub fn install_examples() {
    let Some(from) = std::env::current_exe().ok().and_then(|e| bundled(&e)) else {
        return;
    };
    if let Some(dir) = work_dir() {
        if let Err(err) = copy_missing(&from, &examples_dir(&dir)) {
            eprintln!("could not copy the examples: {err}");
        }
    }
}

/// The person's copy of the examples, if there is one.
pub fn examples() -> Option<PathBuf> {
    work_dir()
        .map(|dir| examples_dir(&dir))
        .filter(|p| p.is_dir())
}

/// Whichever examples folder is already there, so changing the language does not add another.
fn examples_dir(dir: &Path) -> PathBuf {
    ["Examples", "Ejemplos"]
        .iter()
        .map(|name| dir.join(name))
        .find(|p| p.is_dir())
        .unwrap_or_else(|| dir.join(t("Examples", "Ejemplos")))
}

/// The examples folder of an installed Studio (Windows, macOS bundle, Linux), if any.
fn bundled(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    [
        "examples",
        "../Resources/examples",
        "../share/orbit-engine/examples",
    ]
    .iter()
    .map(|rel| dir.join(rel))
    .find(|p| p.join("nova").is_dir())
}

fn copy_missing(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if target.exists() {
            continue;
        }
        if entry.file_type()?.is_dir() {
            copy_missing(&entry.path(), &target)?;
        } else {
            // Contents only: installed files can be read-only and the copies must be editable.
            std::fs::write(&target, std::fs::read(entry.path())?)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_are_found_and_copied_without_overwriting() {
        let root = std::env::temp_dir().join(format!("orbit_workdir_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let shipped = root.join("usr/share/orbit-engine/examples");
        std::fs::create_dir_all(shipped.join("nova/assets")).unwrap();
        std::fs::create_dir_all(root.join("usr/bin")).unwrap();
        std::fs::write(shipped.join("nova/inicio.dsl"), "scene inicio").unwrap();
        std::fs::write(shipped.join("nova/assets/a.png"), "png").unwrap();
        std::fs::write(shipped.join("minigame.dsl"), "scene mini").unwrap();

        let found = bundled(&root.join("usr/bin/motor-studio")).unwrap();
        assert_eq!(bundled(&root.join("motor-studio")), None);

        // The first folder follows the language; later the one already there is kept.
        let docs = root.join("empty");
        assert_eq!(examples_dir(&docs), docs.join("Ejemplos"));
        std::fs::create_dir_all(docs.join("Examples")).unwrap();
        assert_eq!(examples_dir(&docs), docs.join("Examples"));

        let mine = root.join("docs/Ejemplos");
        std::fs::create_dir_all(mine.join("nova")).unwrap();
        std::fs::write(mine.join("nova/inicio.dsl"), "my edits").unwrap();
        copy_missing(&found, &mine).unwrap();
        let read = |rel: &str| std::fs::read_to_string(mine.join(rel)).ok();
        assert_eq!(read("minigame.dsl").as_deref(), Some("scene mini"));
        assert_eq!(read("nova/inicio.dsl").as_deref(), Some("my edits"));
        // The person's `nova` folder is left alone, even with files missing.
        assert_eq!(read("nova/assets/a.png"), None);

        std::fs::remove_dir_all(&root).unwrap();
    }
}
