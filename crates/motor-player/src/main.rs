//! An exported game. It plays the project in the `data` folder next to it (inside the `.app` on
//! macOS), exactly as Studio's Play does.
//!
//! `--headless --ticks N --inputs "0-90:right"` plays without a window and prints what
//! `motor-cli run` prints for the same game. `--data` and `--saves` use other folders.

// No console window behind the game on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod game;
mod menu;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use motor_core::project::{DirSource, SceneSource};
use motor_core::{
    check_script_actions, parse_export_info, saves_dir_in, DirSaves, ExportInfo, InputScript,
    MemSaves, SaveStore, World, EXPORT_FILE,
};

/// A text in the language of the computer: Spanish, or English for any other.
pub fn t(en: &'static str, es: &'static str) -> &'static str {
    use std::sync::OnceLock;
    static SPANISH: OnceLock<bool> = OnceLock::new();
    let spanish = SPANISH.get_or_init(|| {
        sys_locale::get_locale().is_some_and(|l| l.split(['-', '_', '.']).next() == Some("es"))
    });
    if *spanish {
        es
    } else {
        en
    }
}

/// The game in a `data` folder.
pub struct GameFiles {
    pub info: ExportInfo,
    pub source: DirSource,
    pub start: String,
}

impl GameFiles {
    fn open(dir: &Path) -> Result<GameFiles, String> {
        let info = std::fs::read_to_string(dir.join(EXPORT_FILE)).map_err(|_| {
            t(
                "The game's files are missing. If you opened it from inside the .zip, \
                 extract the whole .zip first and open the game from the new folder.",
                "Faltan los archivos del juego. Si lo abriste desde dentro del .zip, \
                 descomprime primero todo el .zip y abre el juego desde la carpeta nueva.",
            )
            .to_string()
        })?;
        let info = parse_export_info(&info).map_err(damaged)?;
        let source = DirSource::open(dir).map_err(damaged)?;
        let start = source.project().map(|p| p.start.clone());
        let start = start.ok_or_else(|| damaged("proyecto.orbit".into()))?;
        Ok(GameFiles {
            info,
            source,
            start,
        })
    }

    /// The start scene, as it is when the game begins.
    pub fn first_world(&self) -> Result<World, String> {
        let mut world = self.source.load(&self.start).map_err(damaged)?;
        world.logic.scene = Some(self.start.clone());
        Ok(world)
    }

    /// Where the player's saved games go. The title counts too: someone who copies the folder of
    /// a game to start another one copies its id, and one game must never overwrite the other's.
    fn saves(&self) -> Box<dyn SaveStore> {
        let key = format!("{}-{}", self.info.title, self.info.id);
        match dirs::data_dir() {
            Some(data) => Box::new(DirSaves::new(saves_dir_in(&data, &key))),
            None => Box::new(MemSaves::default()),
        }
    }
}

/// Files that the exporter wrote well and can't be read now.
fn damaged(detail: String) -> String {
    format!(
        "{}\n\n{detail}",
        t(
            "The game's files are damaged or incomplete. Extract the .zip again, \
             or download it again.",
            "Los archivos del juego están dañados o incompletos. Vuelve a descomprimir \
             el .zip, o descárgalo otra vez.",
        )
    )
}

#[derive(Default)]
struct Args {
    headless: bool,
    ticks: u32,
    inputs: InputScript,
    data: Option<PathBuf>,
    saves: Option<PathBuf>,
}

fn parse_args(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Args, String> {
    let mut parsed = Args {
        ticks: 600,
        ..Args::default()
    };
    while let Some(arg) = args.next() {
        let name = arg.to_string_lossy().into_owned();
        let mut value = || args.next().ok_or(format!("{name} needs a value"));
        match name.as_str() {
            "--headless" => parsed.headless = true,
            "--ticks" => {
                parsed.ticks = value()?
                    .to_string_lossy()
                    .parse()
                    .map_err(|e| format!("--ticks: {e}"))?;
            }
            "--inputs" => parsed.inputs = InputScript::parse(&value()?.to_string_lossy())?,
            "--data" => parsed.data = Some(value()?.into()),
            "--saves" => parsed.saves = Some(value()?.into()),
            // Systems may add their own arguments when a program is opened with a double click.
            _ => {}
        }
    }
    Ok(parsed)
}

/// The `data` folder: next to the program, or in the resources of the `.app`.
fn default_data_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().unwrap_or(Path::new("."));
    let in_app = dir.join("../Resources/data");
    if in_app.is_dir() {
        in_app
    } else {
        dir.join("data")
    }
}

fn play_headless(files: &GameFiles, args: Args) -> Result<(), String> {
    let mut world = files.first_world()?;
    check_script_actions(&world, &args.inputs)?;
    let mut saves: Box<dyn SaveStore> = match args.saves {
        Some(dir) => Box::new(DirSaves::new(dir)),
        None => Box::new(MemSaves::default()),
    };
    print!(
        "{}",
        motor_tools::play_script(
            &mut world,
            args.ticks,
            &args.inputs,
            &files.source,
            saves.as_mut()
        )
    );
    Ok(())
}

/// A game opened with a double click has no terminal: say in a window why it can't start.
fn show_error(text: &str) {
    eprintln!("{text}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(t("The game can't start", "El juego no se puede abrir"))
        .set_description(text)
        .show();
}

fn main() -> ExitCode {
    let args = match parse_args(std::env::args_os().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let headless = args.headless;
    let dir = args.data.clone().unwrap_or_else(default_data_dir);
    let played = GameFiles::open(&dir).and_then(|files| {
        if headless {
            return play_headless(&files, args);
        }
        let saves = match args.saves {
            Some(dir) => Box::new(DirSaves::new(dir)),
            None => files.saves(),
        };
        game::play(files, saves, &dir)
    });
    match played {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if headless => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
        Err(e) => {
            show_error(&e);
            ExitCode::FAILURE
        }
    }
}
