mod agents_tab;
mod app;
mod asset_library;
mod assistant;
mod controls;
mod controls_panel;
mod edit;
mod elements_tab;
mod help_tab;
mod hud;
mod intent_board;
mod patches;
mod pin_feedback;
mod project_panel;
mod rules_panel;
mod scene_panel;
mod templates;
mod theme;
mod widgets;

use std::path::PathBuf;

use winit::event_loop::{ControlFlow, EventLoop};

use crate::app::StudioApp;

fn main() {
    let cli_scene_path = std::env::args_os().nth(1).map(PathBuf::from);
    let event_loop = EventLoop::new().expect("failed to create winit event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = StudioApp::new(cli_scene_path);
    event_loop.run_app(&mut app).expect("event loop error");
}
