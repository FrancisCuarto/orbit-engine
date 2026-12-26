//! Turns a project into a game that another person opens with a double click, without Orbit
//! Engine: a `.zip` with the player of the chosen system (`motor-player`, already built) and the
//! game's files. Works from any system for any other: nothing is compiled.

mod bundle;
mod clean;
mod collect;
mod error;
mod macos;
#[cfg(test)]
mod tests;

use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::{DynamicImage, ImageFormat};
use motor_core::{parse_export_info, serialize_export_info, ExportInfo, EXPORT_FILE, EXPORT_ICON};

pub use bundle::file_name;
pub use error::ExportError;

/// The system a game is exported for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Windows,
    Macos,
    Linux,
}

impl Target {
    pub const ALL: [Target; 3] = [Target::Windows, Target::Macos, Target::Linux];

    /// This computer's system.
    pub fn host() -> Target {
        if cfg!(windows) {
            Target::Windows
        } else if cfg!(target_os = "macos") {
            Target::Macos
        } else {
            Target::Linux
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Target::Windows => "Windows",
            Target::Macos => "macOS",
            Target::Linux => "Linux",
        }
    }

    /// The player's program, inside the folder of players.
    fn program(self) -> &'static str {
        match self {
            Target::Windows => "windows/motor-player.exe",
            Target::Macos => "macos/Player.app/Contents/MacOS/motor-player",
            Target::Linux => "linux/motor-player",
        }
    }

    /// The licence notices of everything inside the player.
    fn licenses(self) -> &'static str {
        match self {
            Target::Windows => "windows/LICENSES.txt",
            Target::Macos => "macos/LICENSES.txt",
            Target::Linux => "linux/LICENSES.txt",
        }
    }

    /// Whether this installation can export for the system.
    pub fn is_available(self, players: &Path) -> bool {
        players.join(self.program()).is_file() && players.join(self.licenses()).is_file()
    }
}

/// The folder with the player of each system, as the installers leave it. `ORBIT_PLAYERS_DIR`
/// says another one.
pub fn players_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("ORBIT_PLAYERS_DIR") {
        return dir.into();
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let exe = exe.canonicalize().unwrap_or(exe);
    let beside = exe.parent().unwrap_or(Path::new("."));
    ["../Resources/players", "../share/orbit-engine/players"]
        .iter()
        .map(|dir| beside.join(dir))
        .find(|dir| dir.is_dir())
        .unwrap_or_else(|| beside.join("players"))
}

/// What the person chose.
#[derive(Debug, Clone)]
pub struct Export {
    /// A scene of the game, or its `proyecto.orbit`.
    pub game: PathBuf,
    /// The name people see. `None`: the one of the last time, or the project's.
    pub title: Option<String>,
    /// A PNG. `None`: the one of the last time, or Orbit Engine's.
    pub icon: Option<PathBuf>,
    pub target: Target,
    /// Where to leave it.
    pub out: PathBuf,
    /// Replace an export of the same game for the same system.
    pub replace: bool,
    /// See [`players_dir`].
    pub players: PathBuf,
}

/// What was made.
#[derive(Debug, Clone, PartialEq)]
pub struct Exported {
    /// The file to give to other people.
    pub zip: PathBuf,
    /// The same, ready to try, when it is for this computer's system.
    pub folder: Option<PathBuf>,
    /// What to open in that folder.
    pub program: Option<PathBuf>,
    /// False when the name, icon and id could not be kept in the project's folder: the next
    /// version would not find the players' saved games.
    pub remembered: bool,
}

/// The name and icon a game would be exported with, to show them before exporting.
pub fn suggested(game: &Path) -> (String, Option<PathBuf>) {
    let dir = collect::folder_of(game);
    let info = fs::read_to_string(dir.join(EXPORT_FILE))
        .ok()
        .and_then(|text| parse_export_info(&text).ok());
    let title = info.map(|i| i.title).unwrap_or_else(|| {
        let project = motor_core::project::DirSource::open(dir).ok();
        let name = project.and_then(|p| p.project().map(|p| p.name.clone()));
        let stem = || {
            game.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into()
        };
        name.unwrap_or_else(stem).replace('_', " ")
    });
    let icon = Some(dir.join(EXPORT_ICON)).filter(|p| p.is_file());
    (title, icon)
}

/// Exports the game. On any error nothing is left behind and a previous export stays as it was.
pub fn export(request: &Export) -> Result<Exported, ExportError> {
    let dir = collect::folder_of(&request.game);
    let (old_title, old_icon) = suggested(&request.game);
    let title = request.title.as_deref().unwrap_or(&old_title);
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() || title.chars().any(char::is_control) {
        return Err(ExportError::BadTitle);
    }
    if !request.target.is_available(&request.players) {
        return Err(ExportError::NoPlayer(request.target));
    }
    let icon = match request.icon.as_deref().or(old_icon.as_deref()) {
        Some(path) => {
            if request.icon.is_none() {
                collect::inside(dir, EXPORT_ICON)?;
            }
            read_icon(path)?
        }
        None => image::load_from_memory(include_bytes!(
            "../../../packaging/assets/orbit-engine-1024.png"
        ))
        .expect("Orbit Engine's icon is a PNG"),
    };
    let info_file = dir.join(EXPORT_FILE);
    let id = match fs::read_to_string(&info_file) {
        Ok(text) => {
            parse_export_info(&text)
                .map_err(ExportError::BrokenProject)?
                .id
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => new_id(),
        // With another id, the players' saved games would be lost.
        Err(e) => {
            return Err(ExportError::CannotRead {
                path: info_file,
                msg: e.to_string(),
            })
        }
    };
    let info = ExportInfo { title, id };

    let files = collect::game_files(&request.game, &info)?;
    let entries = bundle::entries(request.target, &request.players, &info, &icon, files)?;
    let (zip, folder) = bundle::write(request, &info, &entries)?;

    let text = serialize_export_info(&info);
    let kept = fs::read_to_string(&info_file).is_ok_and(|old| old == text)
        || write_here(&info_file, text.as_bytes());
    let icon_kept = request.icon.is_none()
        || write_here(
            &dir.join(EXPORT_ICON),
            &png_bytes(&icon.resize(512, 512, FILTER)),
        );
    Ok(Exported {
        program: folder
            .as_ref()
            .map(|f| f.join(bundle::program_name(request.target, &info))),
        zip,
        folder,
        remembered: kept && icon_kept,
    })
}

const FILTER: image::imageops::FilterType = image::imageops::FilterType::Lanczos3;

/// Reads the icon and makes it square, with transparent sides.
fn read_icon(path: &Path) -> Result<DynamicImage, ExportError> {
    let bad = || ExportError::BadIcon(path.to_path_buf());
    let bytes = fs::read(path).map_err(|_| bad())?;
    let icon = image::load_from_memory_with_format(&bytes, ImageFormat::Png).map_err(|_| bad())?;
    let side = icon.width().max(icon.height());
    let mut square = DynamicImage::new_rgba8(side, side);
    let (x, y) = ((side - icon.width()) / 2, (side - icon.height()) / 2);
    image::imageops::overlay(&mut square, &icon.into_rgba8(), x.into(), y.into());
    Ok(square)
}

fn png_bytes(image: &DynamicImage) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image
        .to_rgba8()
        .write_to(&mut out, ImageFormat::Png)
        .expect("a PNG in memory can always be written");
    out.into_inner()
}

/// Writes a file of the game's folder; never through a link, which may lead anywhere.
fn write_here(path: &Path, bytes: &[u8]) -> bool {
    !path.is_symlink() && fs::write(path, bytes).is_ok()
}

/// Eight hexadecimal digits nobody else has. (`RandomState` is seeded by the system.)
fn new_id() -> String {
    let random = std::collections::hash_map::RandomState::new();
    format!("{:08x}", random.build_hasher().finish() as u32)
}
