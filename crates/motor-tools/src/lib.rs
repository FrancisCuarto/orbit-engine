//! Tools an AI uses to work on an Orbit Engine scene, shared by the MCP server and the
//! Studio assistant so both describe the DSL the same way.

mod defs;
mod exec;
pub mod mcp;
mod model;

pub use defs::{tool_defs, ToolDef, ToolSet};
pub use exec::{
    apply_patch, base64_encode, format_sim_summary, get_dsl_slice, get_entity, list_assets,
    missing_sounds_note, play_script, probe, project_info, read_feedback, require_str, simulate,
    SimReport, DEFAULT_DT,
};
pub use model::{find_sculta, make_model, ModelMade};
