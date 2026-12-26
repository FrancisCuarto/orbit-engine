mod mcp;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use motor_core::project::{scene_name_for, DirSource, MemSource, SceneSource};
use motor_core::{
    check_script_actions, read_scene_file, DirSaves, InputScript, MemSaves, SaveStore, EXPORT_FILE,
    PROJECT_FILE,
};
use motor_export::{export, players_dir, Export, ExportError, Target};

#[derive(Debug, Parser)]
#[command(
    name = "motor-cli",
    version,
    about = "Orbit Engine — AI-First 2D/3D Engine CLI & MCP server"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Start the stdio JSON-RPC 2.0 MCP server (default if no subcommand is given)
    Mcp,
    /// Load a .dsl scene, simulate N ticks, and print summary, events, and spatial probe
    Run {
        /// Path to the .dsl scene file, or to proyecto.orbit to play from the start scene
        file: PathBuf,
        /// Number of simulation ticks to run
        #[arg(long, default_value_t = 600)]
        ticks: u32,
        /// Scripted input, e.g. "0-90:right,40-42:right+jump" (keys: left|right|fwd|back|jump|act)
        #[arg(long)]
        inputs: Option<String>,
        /// Folder for persistent .save files (in-memory by default)
        #[arg(long)]
        saves: Option<PathBuf>,
    },
    /// Export a game that opens with a double click, without Orbit Engine
    Export {
        /// proyecto.orbit, or a scene of the game
        game: PathBuf,
        /// windows, macos or linux (default: this computer's system)
        #[arg(long)]
        target: Option<String>,
        /// Folder to leave the .zip in
        #[arg(long, default_value = ".")]
        out: PathBuf,
        /// The game's name (default: the last one used, or the project's)
        #[arg(long)]
        title: Option<String>,
        /// PNG image for the icon (default: the last one used, or Orbit Engine's)
        #[arg(long)]
        icon: Option<PathBuf>,
        /// Replace an earlier export of the same game
        #[arg(long)]
        replace: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command.unwrap_or(Commands::Mcp) {
        Commands::Mcp => {
            let mut server = mcp::McpServer::new();
            if let Err(e) = server.run_stdio() {
                eprintln!("mcp server error: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Commands::Run {
            file,
            ticks,
            inputs,
            saves,
        } => run_scene(&file, ticks, inputs.as_deref(), saves.as_deref()),
        Commands::Export {
            game,
            target,
            out,
            title,
            icon,
            replace,
        } => {
            let target = match target {
                None => Target::host(),
                Some(name) => match Target::ALL
                    .into_iter()
                    .find(|t| t.name().eq_ignore_ascii_case(&name))
                {
                    Some(target) => target,
                    None => {
                        eprintln!("unknown --target '{name}': use windows, macos or linux");
                        return ExitCode::FAILURE;
                    }
                },
            };
            export_game(&Export {
                game,
                title,
                icon,
                target,
                out,
                replace,
                players: players_dir(),
            })
        }
    }
}

fn export_game(request: &Export) -> ExitCode {
    match export(request) {
        Ok(done) => {
            println!("{}", done.zip.display());
            if let Some(folder) = done.folder {
                println!("{}", folder.display());
            }
            if !done.remembered {
                eprintln!(
                    "warning: could not write {EXPORT_FILE} next to the scenes; the next version \
                     of the game will not find its players' saved games"
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            let hint = match e {
                ExportError::Exists(_) => " (use --replace to replace it)",
                _ => "",
            };
            eprintln!("not exported: {e}{hint}");
            ExitCode::FAILURE
        }
    }
}

fn run_scene(file: &Path, ticks: u32, inputs: Option<&str>, saves_dir: Option<&Path>) -> ExitCode {
    let script = match inputs.map(InputScript::parse).transpose() {
        Ok(s) => s.unwrap_or_default(),
        Err(e) => {
            eprintln!("invalid --inputs: {e}");
            return ExitCode::FAILURE;
        }
    };

    // A project file plays its start scene; a scene finds the rest of the game in its folder.
    let is_project = file.file_name().is_some_and(|n| n == PROJECT_FILE);
    // A broken project file stops only `run proyecto.orbit`: a scene still plays on its own.
    let folder = if is_project {
        match DirSource::open(file.parent().unwrap_or(Path::new("."))) {
            Ok(f) => Some(f),
            Err(e) => {
                eprintln!("failed to read the project: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        match DirSource::for_scene(file) {
            Ok(f) => Some(f),
            Err(e) => {
                eprintln!("warning: {e}; goto to other scenes will fail");
                None
            }
        }
    };
    let file = &match folder.as_ref().and_then(DirSource::project) {
        Some(p) if is_project => folder
            .as_ref()
            .unwrap()
            .dir()
            .join(format!("{}.dsl", p.start)),
        _ => file.to_path_buf(),
    };

    let mut world = match read_scene_file(file) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("failed to load '{}': {e}", file.display());
            return ExitCode::FAILURE;
        }
    };
    world.logic.scene = scene_name_for(file);

    if let Err(e) = check_script_actions(&world, &script) {
        eprintln!("invalid --inputs: {e}");
        return ExitCode::FAILURE;
    }

    let no_folder = MemSource::default();
    let src: &dyn SceneSource = match &folder {
        Some(f) => f,
        None => &no_folder,
    };
    let mut mem_saves = MemSaves::default();
    let mut dir_saves = saves_dir.map(|d| DirSaves::new(d.to_path_buf()));
    let saves: &mut dyn SaveStore = match &mut dir_saves {
        Some(ds) => ds,
        None => &mut mem_saves,
    };
    print!(
        "{}",
        motor_tools::play_script(&mut world, ticks, &script, src, saves)
    );
    ExitCode::SUCCESS
}
