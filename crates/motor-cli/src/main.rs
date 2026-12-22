mod mcp;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use motor_core::project::{
    scene_name_for, simulate_game_with_saves, DirSource, MemSource, SceneSource,
};
use motor_core::{
    check_script_actions, inspect_world_summary, probe_spatial, read_scene_file, DirSaves,
    InputScript, MemSaves, SaveStore, PROJECT_FILE,
};

const DEFAULT_DT: f32 = 1.0 / 60.0;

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
    let events = simulate_game_with_saves(&mut world, ticks, DEFAULT_DT, &script, src, saves);
    println!("{}", inspect_world_summary(&world));
    println!(
        "{}",
        motor_tools::format_sim_summary(&world, ticks, DEFAULT_DT, &events)
    );
    println!("{}", probe_spatial(&world));
    ExitCode::SUCCESS
}
