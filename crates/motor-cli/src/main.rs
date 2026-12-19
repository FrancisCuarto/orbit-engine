mod mcp;

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use motor_core::{
    inspect_world_summary, parse_dsl, probe_spatial, simulate_with_inputs, InputScript,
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
        /// Path to the .dsl scene file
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

fn run_scene(file: &PathBuf, ticks: u32, inputs: Option<&str>) -> ExitCode {
    let script = match inputs.map(InputScript::parse).transpose() {
        Ok(s) => s.unwrap_or_default(),
        Err(e) => {
            eprintln!("invalid --inputs: {e}");
            return ExitCode::FAILURE;
        }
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

    let events = simulate_with_inputs(&mut world, ticks, DEFAULT_DT, &script);
    println!("{}", inspect_world_summary(&world));
    println!(
        "{}",
        motor_tools::format_sim_summary(&world, ticks, DEFAULT_DT, &events)
    );
    println!("{}", probe_spatial(&world));
    ExitCode::SUCCESS
}
