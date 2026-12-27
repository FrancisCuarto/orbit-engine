// No console window behind Studio on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod accounts;
mod agents_tab;
mod app;
mod asset_library;
mod assistant;
mod cameras_panel;
mod controls;
mod controls_panel;
mod edit;
mod elements_tab;
mod export_window;
mod help_tab;
mod i18n;
mod intent_board;
mod music_panel;
mod patches;
mod pin_feedback;
mod project_panel;
mod projects;
mod projects_screen;
mod rules_panel;
mod scene_panel;
mod templates;
mod theme;
mod widgets;
mod workdir;

use std::path::PathBuf;

use winit::event_loop::{ControlFlow, EventLoop};

use crate::app::StudioApp;
use crate::i18n::tf;

const VERSION: &str = concat!("Orbit Engine Studio ", env!("CARGO_PKG_VERSION"));

/// Studio opened from an icon has no terminal: without this, a crash (say, no graphics driver)
/// would just make it vanish.
fn show_crashes() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        print(info);
        if std::thread::current().name() == Some("main") {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Orbit Engine Studio")
                .set_description(tf!(
                    "Orbit Engine Studio had a problem and is going to close.\n\nIf this happens when you open it, update your graphics card drivers and try again.\n\nDetails: {info}", "Orbit Engine Studio tuvo un problema y se va a cerrar.\n\nSi pasa al abrirlo, actualiza los controladores de tu tarjeta gráfica y prueba otra vez.\n\nDetalle: {info}"
                ))
                .show();
        }
    }));
}

fn main() {
    i18n::init();
    show_crashes();
    workdir::install_examples();
    let cli_scene_path = std::env::args_os().nth(1).map(PathBuf::from);
    let event_loop = EventLoop::new().expect("failed to create winit event loop");
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = StudioApp::new(cli_scene_path);
    event_loop.run_app(&mut app).expect("event loop error");
}
