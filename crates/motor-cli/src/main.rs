mod mcp;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use motor_core::project::{simulate_game, DirSource, MemSource, SceneSource};
use motor_core::{inspect_world_summary, parse_dsl, probe_spatial, InputScript, PROJECT_FILE};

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
        } => run_scene(&file, ticks, inputs.as_deref()),
    }
}

fn run_scene(file: &Path, ticks: u32, inputs: Option<&str>) -> ExitCode {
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

    let dsl = match fs::read_to_string(file) {
        Ok(content) => content,
        Err(e) => {
            eprintln!("failed to read '{}': {e}", file.display());
            return ExitCode::FAILURE;
        }
    };

    let mut world = match parse_dsl(&dsl) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("failed to parse '{}': {e}", file.display());
            return ExitCode::FAILURE;
        }
    };

    let no_folder = MemSource::default();
    let src: &dyn SceneSource = match &folder {
        Some(f) => f,
        None => &no_folder,
    };
    let events = simulate_game(&mut world, ticks, DEFAULT_DT, &script, src);
    println!("{}", inspect_world_summary(&world));
    println!(
        "{}",
        motor_tools::format_sim_summary(&world, ticks, DEFAULT_DT, &events)
    );
    println!("{}", probe_spatial(&world));
    ExitCode::SUCCESS
}
