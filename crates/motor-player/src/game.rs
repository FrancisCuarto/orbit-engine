//! The window of an exported game.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Align2, Color32, FontId, Sense};
use motor_core::{
    effective_bindings, GameStatus, InputState, SaveStore, SceneMode, SimEvent, World,
};
use motor_player::{
    actions_from, hud, read_keyboard_and_mouse, Gamepads, PlayLoop, Pressed, Screen,
};
use motor_render::Camera;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Fullscreen, Icon, Window, WindowId};

use crate::menu::{just_pressed, Choice, Menu, END, PAUSE};
use crate::{t, GameFiles};

/// How long a message such as "Game saved" stays.
const MESSAGE_TIME: Duration = Duration::from_millis(2500);
/// The end menu ignores the keys the player was still pressing when the game ended.
const END_DELAY: Duration = Duration::from_millis(700);

/// Opens the window and plays until the player quits.
pub fn play(files: GameFiles, saves: Box<dyn SaveStore>, dir: &Path) -> Result<(), String> {
    let world = files.first_world()?;
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        screen: None,
        error: None,
        icon: window_icon(&dir.join(motor_core::EXPORT_ICON)),
        assets: dir.join("assets"),
        game: Game::new(files, saves, world),
        last_frame: Instant::now(),
    };
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

fn window_icon(png: &Path) -> Option<Icon> {
    let image = image::open(png).ok()?.into_rgba8();
    let (w, h) = image.dimensions();
    Icon::from_rgba(image.into_raw(), w, h).ok()
}

struct App {
    screen: Option<Screen>,
    error: Option<String>,
    icon: Option<Icon>,
    assets: PathBuf,
    game: Game,
    last_frame: Instant,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(&self.game.files.info.title)
            .with_window_icon(self.icon.take())
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let opened = event_loop
            .create_window(attrs)
            .map_err(|e| e.to_string())
            .and_then(|window| Screen::open(Arc::new(window)));
        match opened {
            Ok(mut screen) => {
                screen.egui_ctx().set_fonts(hud::fonts());
                screen.egui_ctx().set_theme(egui::Theme::Dark);
                screen.renderer.set_assets_dir(Some(self.assets.clone()));
                self.last_frame = Instant::now();
                self.screen = Some(screen);
            }
            Err(e) => {
                self.error = Some(format!(
                    "{}\n\n{e}",
                    t(
                        "The graphics card could not be used. Update its drivers and try again.",
                        "No se pudo usar la tarjeta gráfica. Actualiza sus controladores y \
                         prueba otra vez.",
                    )
                ));
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(screen) = &mut self.screen else {
            return;
        };
        let _ = screen.on_window_event(&event);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => screen.resize(size),
            WindowEvent::RedrawRequested => {
                let dt = self.last_frame.elapsed().as_secs_f32();
                self.last_frame = Instant::now();
                let size = screen.window.inner_size();
                let size = [size.width, size.height];
                self.game
                    .advance(dt, size[0] as f32 / size[1].max(1) as f32);
                screen.draw_world(&self.game.world, &self.game.camera, size);
                screen.draw_ui(Color32::BLACK, |ctx, view| self.game.ui(ctx, view));
                if std::mem::take(&mut self.game.toggle_full_screen) {
                    let mode = (!self.game.full_screen).then_some(Fullscreen::Borderless(None));
                    screen.window.set_fullscreen(mode);
                }
                // The system can change it too (the green button on macOS).
                self.game.full_screen = screen.window.fullscreen().is_some();
                if self.game.quit {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(screen) = &self.screen {
            screen.window.request_redraw();
        }
    }
}

struct Game {
    files: GameFiles,
    saves: Box<dyn SaveStore>,
    world: World,
    play: PlayLoop,
    camera: Camera,
    input: InputState,
    pressed: Pressed,
    gamepads: Gamepads,
    pause: Option<Menu>,
    end: Option<(Menu, Instant)>,
    message: Option<(&'static str, Instant)>,
    full_screen: bool,
    toggle_full_screen: bool,
    quit: bool,
}

impl Game {
    fn new(files: GameFiles, saves: Box<dyn SaveStore>, world: World) -> Self {
        Self {
            camera: Camera::for_mode(world.config.mode),
            files,
            saves,
            world,
            play: PlayLoop::default(),
            input: InputState::default(),
            pressed: Pressed::default(),
            gamepads: Gamepads::default(),
            pause: None,
            end: None,
            message: None,
            full_screen: false,
            toggle_full_screen: false,
            quit: false,
        }
    }

    /// Plays `dt` seconds, unless the pause menu is open.
    fn advance(&mut self, dt: f32, aspect: f32) {
        if self.pause.is_some() {
            return;
        }
        let events = self.play.advance(
            &mut self.world,
            dt,
            &self.input,
            &self.files.source,
            self.saves.as_mut(),
        );
        for event in &events {
            if let Some(text) = message(event) {
                self.message = Some((text, Instant::now()));
            }
        }
        if self.camera.mode != self.world.config.mode {
            self.camera = Camera::for_mode(self.world.config.mode);
        }
        self.play
            .follow_player(&self.world, &mut self.camera, aspect, dt);
        if self.world.status == GameStatus::Playing {
            self.end = None;
        } else if self.end.is_none() {
            self.end = Some((Menu::new(END), Instant::now()));
        }
    }

    fn restart(&mut self) {
        // The scene was read when the game started: it can only fail if its files were touched.
        if let Ok(world) = self.files.first_world() {
            self.camera = Camera::for_mode(world.config.mode);
            self.world = world;
            self.play = PlayLoop::default();
            self.end = None;
        }
    }

    fn choose(&mut self, choice: Choice) {
        match choice {
            Choice::Continue => self.pause = None,
            Choice::FullScreen => self.toggle_full_screen = true,
            Choice::Restart => {
                self.pause = None;
                self.restart();
            }
            Choice::Quit => self.quit = true,
        }
    }

    /// Reads the keys, the mouse and the gamepads, for the game or for the open menu.
    fn read_input(&mut self, ctx: &egui::Context) {
        let mut pressed = ctx.input(|i| read_keyboard_and_mouse(i, true));
        self.gamepads.read(&mut pressed);
        let just = just_pressed(&pressed, &self.pressed);
        self.pressed = pressed;

        let alt_enter = self.pressed.0.contains("Alt") && just.contains("Enter");
        if just.contains("F11") || alt_enter {
            self.toggle_full_screen = true;
        } else if just.contains("Escape") || just.contains("PadStart") {
            // There is always a way out, whatever the game uses these keys for.
            self.pause = match self.pause {
                Some(_) => None,
                None => Some(Menu::new(PAUSE)),
            };
        } else {
            let choice = match (&mut self.pause, &mut self.end) {
                (Some(menu), _) => menu.keys(&just),
                (None, Some((menu, since))) if since.elapsed() > END_DELAY => menu.keys(&just),
                _ => None,
            };
            if let Some(choice) = choice {
                self.choose(choice);
            }
        }
        self.input = if self.pause.is_some() {
            InputState::default()
        } else {
            actions_from(&effective_bindings(&self.world), &self.pressed)
        };
    }

    fn ui(&mut self, ctx: &egui::Context, view: egui::TextureId) {
        self.read_input(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let size = ui.available_size();
                let image = egui::Image::new((view, size)).sense(Sense::click_and_drag());
                let response = ui.add(image);
                if self.camera.mode == SceneMode::D3 && self.pause.is_none() {
                    // As in Studio's Play: drag to turn the camera, wheel to get closer.
                    let drag = response.drag_delta();
                    self.camera.orbit(-drag.x * 0.008, drag.y * 0.008);
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    self.camera
                        .zoom_by((1.0 + scroll * 0.002).clamp(0.75, 1.35));
                }
                let texts = hud::EndTexts {
                    won: t("You won!", "¡Ganaste!"),
                    lost: t("You lost", "Perdiste"),
                    again: t("Thanks for playing", "Gracias por jugar"),
                };
                let painter = ui.painter();
                hud::draw(painter, response.rect, &hud::hud(&self.world), &texts);
                self.message = self.message.filter(|(_, at)| at.elapsed() < MESSAGE_TIME);
                if let Some((text, _)) = self.message {
                    let at = response.rect.center_bottom() - egui::vec2(0.0, 40.0);
                    let font = FontId::proportional(18.0);
                    let galley = painter.layout_no_wrap(text.into(), font, Color32::WHITE);
                    let rect = Align2::CENTER_CENTER.anchor_size(at, galley.size());
                    painter.rect_filled(rect.expand(10.0), 8.0, Color32::from_black_alpha(180));
                    painter.galley(rect.min, galley, Color32::WHITE);
                }
            });

        let full_screen = self.full_screen;
        let paused = self.pause.is_some();
        let label = |choice| match choice {
            Choice::Continue => t("Continue", "Continuar"),
            Choice::FullScreen if full_screen => t("Leave full screen", "Ver en una ventana"),
            Choice::FullScreen => t("Full screen", "Pantalla completa"),
            Choice::Restart if paused => t("Start again", "Empezar de nuevo"),
            Choice::Restart => t("Play again", "Jugar otra vez"),
            Choice::Quit => t("Quit", "Salir"),
        };
        let clicked = match (&mut self.pause, &mut self.end) {
            (Some(menu), _) => menu.ui(ctx, 0.0, label),
            (None, Some((menu, _))) => menu.ui(ctx, 130.0, label),
            _ => None,
        };
        if let Some(choice) = clicked {
            self.choose(choice);
        }
        // The menu has its own keys: don't let egui press a clicked button again with Space.
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
    }
}

/// What the player is told about saves and loads.
fn message(event: &SimEvent) -> Option<&'static str> {
    Some(match event {
        SimEvent::GameSaved { .. } => t("Game saved", "Partida guardada"),
        SimEvent::GameLoaded { .. } => t("Game loaded", "Partida cargada"),
        SimEvent::ActionFailed { rule, msg } if rule.starts_with("load") => {
            if msg.starts_with("no saved game") {
                t(
                    "There is no saved game yet",
                    "Todavía no hay ninguna partida guardada",
                )
            } else {
                t(
                    "The saved game could not be loaded",
                    "No se pudo cargar la partida",
                )
            }
        }
        SimEvent::ActionFailed { rule, .. } if rule == "save" || rule.starts_with("save(") => t(
            "The game could not be saved",
            "No se pudo guardar la partida",
        ),
        _ => return None,
    })
}
