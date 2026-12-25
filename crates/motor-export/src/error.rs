use std::path::PathBuf;

use crate::Target;

/// Why a game was not exported. Studio says each one in the person's language.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ExportError {
    #[error("the game needs a name, in one line")]
    BadTitle,
    #[error("{0}")]
    BrokenProject(String),
    #[error("cannot find the scene '{0}', where the game starts")]
    NoStart(String),
    #[error("the scene file '{0}' cannot be part of a game: rename it with unaccented letters, digits, _ or -")]
    BadSceneName(String),
    #[error("scene '{scene}' has an error: {msg}")]
    BrokenScene { scene: String, msg: String },
    #[error("scene '{from}' goes to scene '{to}', which does not exist")]
    MissingScene { from: String, to: String },
    #[error("'{file}' is used in {used_in} and is not in the assets folder")]
    MissingFile { file: String, used_in: String },
    #[error("{used_in} asks for '{file}' but the file is called '{found}': use the same capital letters")]
    OtherCase {
        file: String,
        found: String,
        used_in: String,
    },
    #[error(
        "'{0}' and '{1}' differ only in capital letters: Windows and macOS would keep just one"
    )]
    SameName(String, String),
    #[error("'{0}' is a link to something outside the game's folder: copy the real file there")]
    Outside(String),
    #[error("Windows does not accept the file name '{0}': rename it with letters, digits, _ or -")]
    BadFileName(String),
    #[error("cannot use {} as the icon: it has to be a PNG image", .0.display())]
    BadIcon(PathBuf),
    #[error("this installation cannot export for {}: its player is missing", .0.name())]
    NoPlayer(Target),
    #[error("the {} player of this installation is damaged: {msg}", .target.name())]
    BrokenPlayer { target: Target, msg: String },
    #[error("cannot read {}: {msg}", .path.display())]
    CannotRead { path: PathBuf, msg: String },
    #[error("cannot write in {}: {msg}", .path.display())]
    CannotWrite { path: PathBuf, msg: String },
    #[error("there is already an export: {}", .0.display())]
    Exists(PathBuf),
    #[error("{} was not made by Orbit Engine, so it is not replaced: choose another name or folder", .0.display())]
    NotOurs(PathBuf),
    #[error("the export failed and the earlier one could not go back to its place: it is in {}", .0.display())]
    KeptAside(PathBuf),
    #[error("cannot replace {}: close the game if it is open ({msg})", .path.display())]
    InUse { path: PathBuf, msg: String },
}
