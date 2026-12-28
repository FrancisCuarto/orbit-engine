//! Core ECS, DSL v0.1 parser/serializer, atomic patch engine, deterministic physics, and symbolic probes.

pub mod algo;
pub mod assets;
pub mod camera;
pub mod dsl;
pub mod element;
pub mod error;
pub mod export_info;
pub mod feedback;
pub mod input;
pub mod library;
pub mod logic;
mod logic_sim;
pub mod patch;
pub mod probe;
pub mod project;
pub mod save;
pub mod sim;
pub mod types;
pub mod ui;

pub use camera::{active_cam, cam_back, cam_is_vertical, format_cam};
pub use dsl::{
    fmt_f32, format_def, format_hex_color, format_hp, format_model, format_sfx, format_shape,
    format_sound, format_sprite, parse_dsl, parse_dsl_with, serialize_dsl, serialize_dsl_filtered,
};
pub use element::{has_overrides, override_tokens, validate_element_name};
pub use error::MotorError;
pub use export_info::{
    parse_export_info, serialize_export_info, ExportInfo, EXPORT_FILE, EXPORT_ICON,
};
pub use input::{
    canonical_key, check_script_actions, effective_bindings, format_input, has_action,
    is_builtin_action, parse_input_tokens, BUILTIN_ACTIONS, KEY_NAMES, STICK_DEADZONE,
};
pub use library::{
    library_file, library_in, parse_library, read_scene_file, serialize_library,
    validate_library_name, write_scene_file, DEFAULT_LIBRARY, ENGLISH_LIBRARY,
};
pub use patch::{apply_patch, apply_patch_sharing_in};
pub use probe::{
    check_overlaps, get_entity_state, inspect_world_summary, probe_spatial, status_str,
};
pub use project::{parse_project, serialize_project, validate_scene_ref, Project, PROJECT_FILE};
pub use save::{
    fmt_exact, read_save, save_scene_of, saves_dir_in, validate_slot, write_save, DirSaves,
    MemSaves, Restored, SaveStore, AUTOSAVE_SLOT, DEFAULT_SLOT, SAVE_VERSION,
};
pub use sim::{simulate, simulate_with_inputs, step, InputScript};
pub use types::*;
pub use ui::{
    button_now, format_ui, screen_of, ui_level, ui_text, validate_ui, UiItem, UiKind, UiPlace,
    UiScreen,
};
