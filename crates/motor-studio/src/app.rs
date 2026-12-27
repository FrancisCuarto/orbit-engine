use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use egui::{Key, Modifiers, PointerButton, Sense, Vec2 as EguiVec2};
use glam::{Vec2, Vec3};
use motor_core::assets::missing_sounds;
use motor_core::feedback::{assets_dir, feedback_dir, INTENT_IR_FILE, PIN_FEEDBACK_FILE};
use motor_core::project::{game_key, scene_name_for, DirSource, MemSource, SceneSource};

use crate::i18n::{self, lang, t, tf, Lang, Tr};
use crate::project_panel::{FolderView, ProjectAction};
use motor_core::{
    effective_bindings, parse_dsl, read_scene_file, saves_dir_in, write_scene_file, DirSaves,
    GameStatus, InputState, MemSaves, SaveStore, SceneMode, SimEvent, World, PROJECT_FILE,
};
use motor_player::{
    actions_from, hud, read_keyboard_and_mouse, Audio, Gamepads, PlayLoop, Pressed, Screen,
    FIXED_DT,
};
use motor_render::{pick_entity, Camera, MotorRenderer};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

use crate::agents_tab::AgentsTab;
use crate::asset_library::{AssetLibrary, FilePicker};
use crate::assistant::controller::Assistant;
use crate::assistant::host::StudioTools;
use crate::assistant::panel::{ui_panel, PanelAction, PanelState};
use crate::assistant::settings::{AssistantSettings, SystemKeys};
use crate::edit::{reload_action, valid_selection, EditSession, ReloadAction};
use crate::elements_tab::{import_into_library, ElementsAction, ElementsTab};
use crate::export_window::{ExportAction, ExportWindow};
use crate::intent_board::IntentBoard;
use crate::projects::Projects;
use crate::projects_screen::{ProjectsAction, ProjectsScreen};
use crate::theme;
use crate::widgets::Listen;

const HOT_RELOAD_INTERVAL: Duration = Duration::from_millis(250);
const DEFAULT_SAVE_NAME: Tr = Tr("scene.dsl", "escena.dsl");

/// Where "Guardar como" suggests saving a new scene.
fn default_save_path() -> String {
    crate::workdir::work_dir()
        .unwrap_or_default()
        .join(DEFAULT_SAVE_NAME.get())
        .display()
        .to_string()
}
const ASSISTANT_BUSY: Tr = Tr(
    "Wait for the assistant to finish (or press Stop).",
    "Espera a que el asistente termine (o pulsa Detener).",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Escena,
    Elementos,
    Ideas,
    Agentes,
    Ayuda,
}

impl Tab {
    const ALL: [Tab; 5] = [
        Tab::Escena,
        Tab::Elementos,
        Tab::Ideas,
        Tab::Agentes,
        Tab::Ayuda,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Escena => t("Scene", "Escena"),
            Tab::Elementos => t("Elements", "Elementos"),
            Tab::Ideas => "Ideas",
            Tab::Agentes => t("Agents", "Agentes"),
            Tab::Ayuda => t("Help", "Ayuda"),
        }
    }
}

/// Where to go once the unsaved changes are settled.
#[derive(Debug, Clone, PartialEq)]
enum Next {
    Scene(PathBuf),
    /// The list of projects.
    Projects,
}

pub struct StudioState {
    /// The games of this computer.
    projects: Projects,
    /// The list of projects, while it is shown instead of the editor.
    projects_screen: Option<ProjectsScreen>,
    session: EditSession,
    selected: Option<String>,
    tab: Tab,
    camera: Camera,
    /// The editing camera, kept while Play moves the view; Reset brings it back.
    edit_camera: Option<Camera>,
    playing: bool,
    /// The running game's loop, the same one an exported game uses.
    play: PlayLoop,
    audio: Audio,
    last_frame_time: Instant,
    scene_path: Option<PathBuf>,
    /// The scene's folder: the other scenes of the game and its `proyecto.orbit`.
    folder: Option<FolderView>,
    /// Where Play saves and loads games (memory in tests, user data folder otherwise).
    saves: Box<dyn SaveStore>,
    /// Cached list of saved slot names, refreshed when saves or the folder change.
    saved_slots: Vec<String>,
    /// Where the person wanted to go while there were unsaved edits.
    pending_open: Option<Next>,
    last_mtime: Option<SystemTime>,
    last_poll: Instant,
    scene_status: String,
    intent_board: IntentBoard,
    desired_viewport_px: [u32; 2],
    /// Input actions held this frame, fed to `world.input` while playing.
    input: InputState,
    /// Where the scene view was drawn last frame, for mouse buttons in Play.
    view_rect: Option<egui::Rect>,
    /// Keys and buttons down this frame (Play and "Controles" read them).
    pressed: Pressed,
    gamepads: Gamepads,
    /// Path typed in the "Guardar como" window, when it is open.
    save_dialog: Option<String>,
    /// The "Abrir escena" window, when it is open.
    open_dialog: Option<OpenDialog>,
    /// The "Exportar juego" window, when it is open.
    export_window: Option<ExportWindow>,
    /// The scene file changed on disk while there were unsaved edits.
    reload_prompt: bool,
    /// The window was asked to close while there were unsaved edits.
    confirm_exit: bool,
    exit_requested: bool,
    /// PNG files of the scene's `assets/` folder.
    assets: AssetLibrary,
    elements_tab: ElementsTab,
    /// Sprite files the renderer could not draw in the last frame.
    missing_assets: Vec<String>,
    /// Sounds of the scene being played that cannot be heard.
    missing_sounds: Vec<String>,
    last_asset_refresh: Instant,
    assistant: Assistant,
    /// The side panel in Escena is open.
    assistant_open: bool,
    assistant_panel: PanelState,
    agents_tab: AgentsTab,
    ai_settings: AssistantSettings,
    /// Where the AI connections are saved; `None` in tests.
    ai_settings_path: Option<PathBuf>,
    keys: SystemKeys,
}

struct OpenDialog {
    path: String,
    picker: FilePicker,
}

/// The assistant's view of Studio: captures use the Studio camera and renderer.
struct GpuTools<'a> {
    renderer: &'a mut MotorRenderer,
    camera: &'a Camera,
    folder: Option<&'a DirSource>,
    scene_path: Option<&'a Path>,
    assets_dir: Option<PathBuf>,
    feedback_dir: Option<PathBuf>,
}

impl StudioTools for GpuTools<'_> {
    fn capture(&mut self, world: &World, camera: Option<&str>) -> Result<Vec<u8>, String> {
        let view = match camera {
            Some(id) => motor_render::camera_of(world, id, 800.0 / 600.0)?,
            None => *self.camera,
        };
        self.renderer.set_assets_dir(self.assets_dir.clone());
        self.renderer.set_highlight(None);
        self.renderer
            .render_offscreen_png(world, &view, 800, 600)
            .map_err(|e| e.to_string())
    }

    fn assets_dir(&self) -> Option<PathBuf> {
        self.assets_dir.clone()
    }

    fn feedback_dir(&self) -> Option<PathBuf> {
        self.feedback_dir.clone()
    }

    fn scenes(&self) -> Option<&dyn SceneSource> {
        self.folder.map(|f| f as &dyn SceneSource)
    }

    fn scene_name(&self) -> Option<String> {
        self.scene_path.and_then(scene_name_for)
    }
}

pub struct StudioApp {
    gpu: Option<Screen>,
    state: StudioState,
}

impl StudioApp {
    pub fn new(cli_scene_path: Option<PathBuf>) -> Self {
        let mut world = demo_world();
        let mut last_mtime = None;
        let mut scene_status = demo_status();

        if let Some(path) = &cli_scene_path {
            match load_world_from_file(path) {
                Ok((loaded, mtime)) => {
                    world = loaded;
                    last_mtime = mtime;
                    scene_status = tf!("Loaded: {}", "Cargado: {}", path.display());
                }
                Err(err) => {
                    scene_status = format!("Error ({}): {err}", path.display());
                }
            }
        }

        let camera = Camera::for_mode(world.config.mode);
        let mut assets = AssetLibrary::default();
        assets.set_dir(scene_assets_dir(cli_scene_path.as_deref()));
        let mut audio = Audio::default();
        audio.set_dir(assets.dir().map(Path::to_path_buf));

        // Tests never read or write the person's real settings.
        let ai_settings_path = if cfg!(test) {
            None
        } else {
            AssistantSettings::default_path()
        };
        let ai_settings = ai_settings_path
            .as_deref()
            .map(AssistantSettings::load)
            .unwrap_or_default();

        let projects = Projects::open_default();
        let mut app = Self {
            gpu: None,
            state: StudioState {
                projects_screen: cli_scene_path
                    .is_none()
                    .then(|| ProjectsScreen::new(&projects)),
                projects,
                session: EditSession::new(world),
                selected: None,
                tab: Tab::Escena,
                camera,
                edit_camera: None,
                playing: false,
                play: PlayLoop::default(),
                audio,
                last_frame_time: Instant::now(),
                folder: None,
                saves: Box::new(MemSaves::default()),
                saved_slots: Vec::new(),
                pending_open: None,
                scene_path: cli_scene_path,
                last_mtime,
                last_poll: Instant::now(),
                scene_status,
                intent_board: IntentBoard::new(),
                desired_viewport_px: [800, 600],
                input: InputState::default(),
                view_rect: None,
                pressed: Pressed::default(),
                gamepads: Gamepads::default(),
                save_dialog: None,
                open_dialog: None,
                export_window: None,
                reload_prompt: false,
                confirm_exit: false,
                exit_requested: false,
                assets,
                elements_tab: ElementsTab::default(),
                missing_assets: Vec::new(),
                missing_sounds: Vec::new(),
                last_asset_refresh: Instant::now(),
                assistant: Assistant::new(),
                assistant_open: false,
                assistant_panel: PanelState::default(),
                agents_tab: AgentsTab::default(),
                ai_settings,
                ai_settings_path,
                keys: SystemKeys::new(),
            },
        };
        app.state.refresh_folder();
        if app.state.last_mtime.is_some() {
            app.state.remember_project();
        }
        app
    }

    fn render_frame(&mut self) {
        // Edits made by the running reply must not be replaced from disk under its feet.
        if !self.state.assistant.is_busy() {
            self.state.poll_hot_reload();
        }

        let now = Instant::now();
        let dt = now.duration_since(self.state.last_frame_time).as_secs_f32();
        self.state.last_frame_time = now;

        if self.state.playing {
            self.state.advance_play(dt);
        }

        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        let mut tools = GpuTools {
            renderer: &mut gpu.renderer,
            camera: &self.state.camera,
            folder: self.state.folder.as_ref().map(|f| &f.source),
            scene_path: self.state.scene_path.as_deref(),
            assets_dir: self.state.assets.dir().map(Path::to_path_buf),
            feedback_dir: self
                .state
                .scene_path
                .as_deref()
                .map(|path| feedback_dir(Some(path))),
        };
        self.state
            .assistant
            .pump(&mut self.state.session, &mut tools);

        // Render 2D/3D world into the offscreen viewport texture
        let renderer = &mut gpu.renderer;
        renderer.set_assets_dir(self.state.assets.dir().map(Path::to_path_buf));
        if self.state.last_asset_refresh.elapsed() >= HOT_RELOAD_INTERVAL {
            renderer.refresh_assets();
            self.state.last_asset_refresh = Instant::now();
        }
        renderer.set_highlight(self.state.selected.as_deref());
        gpu.draw_world(
            self.state.session.world(),
            &self.state.camera,
            self.state.desired_viewport_px,
        );
        self.state.missing_assets = gpu.renderer.missing_assets();

        let state = &mut self.state;
        gpu.draw_ui(theme::CANVAS, |ctx, viewport| state.build_ui(ctx, viewport));
    }
}

impl StudioState {
    /// True (with a message saying why) while the assistant is writing a reply.
    fn blocked_by_assistant(&mut self) -> bool {
        let busy = self.assistant.is_busy();
        if busy {
            self.scene_status = ASSISTANT_BUSY.get().to_string();
        }
        busy
    }

    fn save_ai_settings(&mut self) {
        if let Some(path) = &self.ai_settings_path {
            if let Err(err) = self.ai_settings.save(path) {
                self.scene_status = tf!(
                    "Could not save the AI settings: {err}",
                    "No se pudo guardar la configuración de IA: {err}"
                );
            }
        }
    }

    fn feedback_path(&self, file: &str) -> PathBuf {
        feedback_dir(self.scene_path.as_deref()).join(file)
    }

    /// Reads the keys, mouse buttons (over the scene view) and gamepad buttons down and turns
    /// them into the scene's input actions, unless a text field has keyboard focus.
    fn capture_input(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            self.pressed = Pressed::default();
            self.input = InputState::default();
            return;
        }
        let over_view = self
            .view_rect
            .is_some_and(|r| ctx.input(|i| i.pointer.hover_pos().is_some_and(|p| r.contains(p))));
        self.pressed = ctx.input(|i| read_keyboard_and_mouse(i, over_view));
        self.gamepads.read(&mut self.pressed);
        self.input = actions_from(&effective_bindings(self.session.world()), &self.pressed);
    }

    /// Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y / Ctrl+S, ignored while a text field has focus.
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        // Redo first: `consume_key(COMMAND, Z)` would also match Ctrl+Shift+Z.
        let redo = ctx.input_mut(|i| {
            i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || i.consume_key(Modifiers::COMMAND, Key::Y)
        });
        let undo = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z));
        let save = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S));
        if redo {
            self.redo();
        }
        if undo {
            self.undo();
        }
        if save {
            self.save();
        }
    }

    fn undo(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        if self.session.undo() {
            self.scene_status = t("Undone", "Deshecho").to_string();
        }
    }

    fn redo(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        if self.session.redo() {
            self.scene_status = t("Redone", "Rehecho").to_string();
        }
    }

    fn begin_play_session(&mut self) {
        let fresh = !self.session.is_play_session();
        self.session.start_play();
        if fresh {
            self.session.world_mut().logic.scene =
                self.scene_path.as_deref().and_then(scene_name_for);
            self.check_sounds();
            self.stop_listening();
        }
    }

    /// Stops the sound being heard with ▶, so it does not cover the game's.
    fn stop_listening(&mut self) {
        if let Some(file) = self.audio.listening().map(str::to_string) {
            self.audio.listen(&file, 1.0);
        }
    }

    /// Forgets the game that was being played, silences it and gives back the editing view.
    fn end_run(&mut self) {
        self.play = PlayLoop::default();
        if let Some(camera) = self.edit_camera.take() {
            self.camera = camera;
        }
        self.audio.stop();
        self.missing_sounds.clear();
    }

    /// Images, models and sounds that the scene names and cannot be used.
    fn missing_files(&self) -> Vec<String> {
        [self.missing_assets.as_slice(), &self.missing_sounds].concat()
    }

    /// Looks for the sounds of the scene that starts to be played.
    fn check_sounds(&mut self) {
        // Without a folder, all of them.
        let dir = self.assets.dir().unwrap_or(Path::new(""));
        self.missing_sounds = missing_sounds(self.session.world(), dir);
    }

    fn play_pause(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        if self.playing {
            self.playing = false;
            self.audio.set_paused(true);
        } else {
            self.begin_play_session();
            self.playing = true;
        }
    }

    fn step_once(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        self.begin_play_session();
        self.playing = false;
        self.audio.set_paused(true);
        self.run_play(None);
        if self.session.is_play_session() {
            self.move_camera(FIXED_DT);
        }
    }

    /// Plays `dt` seconds of the game.
    fn advance_play(&mut self, dt: f32) {
        self.run_play(Some(dt));
        if self.session.is_play_session() {
            self.move_camera(dt);
        }
    }

    /// Shows the game from its own camera. The first time, keeps the view it had for editing.
    fn move_camera(&mut self, dt: f32) {
        let [w, h] = self.desired_viewport_px;
        let aspect = w as f32 / h.max(1) as f32;
        let before = self.camera;
        let world = self.session.world();
        if self.play.move_camera(world, &mut self.camera, aspect, dt) {
            self.edit_camera.get_or_insert(before);
        }
    }

    /// Runs `dt` seconds of the game, or a single tick, and tells what happened.
    fn run_play(&mut self, dt: Option<f32>) {
        let no_folder = MemSource::default();
        let src: &dyn SceneSource = match &self.folder {
            Some(folder) => &folder.source,
            None => &no_folder,
        };
        let world = self.session.world_mut();
        // No scene yet means Play never left the open scene, which may have been saved during Play.
        if world.logic.scene.is_none() {
            world.logic.scene = self.scene_path.as_deref().and_then(scene_name_for);
        }
        let saves = self.saves.as_mut();
        let events = match dt {
            Some(dt) => self.play.advance(world, dt, &self.input, src, saves),
            None => self.play.tick(world, &self.input, src, saves),
        };
        self.tell_play_events(&events);
        if dt.is_some() && self.session.is_play_session() {
            self.audio.set_paused(false);
            self.audio.frame(self.session.world(), &events);
        }
    }

    /// Shows the saves, loads, scene changes and failures of Play in the status bar.
    fn tell_play_events(&mut self, events: &[SimEvent]) {
        let dirty = self.session.is_dirty();
        let has_file = self.scene_path.is_some();
        let has_folder = self.folder.is_some();
        let mut messages = Vec::new();
        let mut scene_changed = false;
        let mut restarted = false;
        let mut quit = false;
        let mut saves_changed = false;
        let mut used_disk_scene = false;

        for ev in events {
            match ev {
                SimEvent::GameSaved { slot } => {
                    messages.push(tf!(
                        "Game saved (slot {slot})",
                        "Partida guardada (ranura {slot})"
                    ));
                    saves_changed = true;
                    used_disk_scene = true;
                }
                SimEvent::GameLoaded {
                    slot,
                    scene,
                    skipped,
                } => {
                    let msg = match skipped {
                        0 => tf!("Game loaded (slot {slot}, scene {scene})", "Partida cargada (ranura {slot}, escena {scene})"),
                        1 => tf!(
                            "Game loaded (slot {slot}, scene {scene}; skipped 1 item that is no longer in the scene)", "Partida cargada (ranura {slot}, escena {scene}; se omitió 1 dato que ya no está en la escena)"
                        ),
                        n => tf!(
                            "Game loaded (slot {slot}, scene {scene}; skipped {n} items that are no longer in the scene)", "Partida cargada (ranura {slot}, escena {scene}; se omitieron {n} datos que ya no están en la escena)"
                        ),
                    };
                    messages.push(msg);
                    scene_changed = true;
                    used_disk_scene = true;
                }
                SimEvent::SceneChanged { scene } => {
                    messages.push(tf!("Now in scene {scene}", "Ahora en la escena {scene}"));
                    scene_changed = true;
                }
                SimEvent::Restarted => {
                    messages
                        .push(t("The game started again", "El juego empezó de nuevo").to_string());
                    scene_changed = true;
                    restarted = true;
                }
                SimEvent::Quit => {
                    messages.push(
                        t(
                            "The game closed (\"quit the game\" action)",
                            "El juego se cerró (acción «salir del juego»)",
                        )
                        .to_string(),
                    );
                    quit = true;
                }
                SimEvent::ActionFailed { rule, msg } => {
                    messages.extend(format_play_failure(rule, msg, has_file, has_folder));
                }
                _ => {}
            }
        }

        if quit {
            self.reset();
        } else {
            if restarted {
                self.audio.stop();
            }
            if scene_changed {
                self.check_sounds();
            }
        }
        if saves_changed {
            self.saved_slots = self.saves.slots();
        }
        if !messages.is_empty() {
            let mut text = messages.join(" · ");
            if dirty && used_disk_scene {
                text.push_str(t(
                    " (using the scene saved on disk: save to include your latest changes)",
                    " (con la escena guardada en disco: guarda para incluir tus últimos cambios)",
                ));
            }
            self.scene_status = text;
        }
    }

    fn match_camera_to_scene(&mut self) {
        let mode = self.session.world().config.mode;
        if self.camera.mode != mode {
            self.camera = Camera::for_mode(mode);
        }
    }

    /// "Probar juego": a Play session from the game's start scene. The open scene stays what
    /// is edited and saved; Reset comes back to it.
    fn play_game(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        let Some(folder) = self.folder.as_ref().map(|f| &f.source) else {
            return;
        };
        let Some(start) = folder.project().map(|p| p.start.clone()) else {
            return;
        };
        match folder.load(&start) {
            Ok(mut world) => {
                world.logic.scene = Some(start.clone());
                self.session.start_play();
                *self.session.world_mut() = world;
                self.end_run();
                self.playing = true;
                self.check_sounds();
                self.stop_listening();
                self.move_camera(0.0);
                self.scene_status = tf!(
                    "Playing the game from scene {start}",
                    "Probando el juego desde la escena {start}"
                );
            }
            Err(e) => {
                self.scene_status = tf!(
                    "Could not open the start scene {start}: {e}",
                    "No se pudo abrir la escena de inicio {start}: {e}"
                );
            }
        }
    }

    /// Goes to another scene or to the list, asking first when there are unsaved edits.
    fn leave_scene(&mut self, next: Next) {
        if self.session.is_dirty() {
            self.pending_open = Some(next);
        } else {
            self.go_to(next);
        }
    }

    fn go_to(&mut self, next: Next) {
        match next {
            Next::Scene(path) => {
                self.open_scene(path);
            }
            Next::Projects => self.show_projects(),
        }
    }

    /// Closes the scene and shows the list of projects.
    fn show_projects(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        self.show_world(demo_world(), None, None);
        self.scene_status = demo_status();
        self.tab = Tab::Escena;
        self.save_dialog = None;
        self.open_dialog = None;
        self.projects_screen = Some(ProjectsScreen::new(&self.projects));
    }

    /// The open scene's game goes to the top of the list of projects.
    fn remember_project(&mut self) {
        if let Some(folder) = &self.folder {
            if folder.source.project().is_some() {
                self.projects.opened(folder.source.dir());
            }
        }
    }

    fn projects_ui(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("projects_top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(t("Projects", "Proyectos"));
                ui.weak(crate::VERSION);
                self.language_menu(ui);
            });
        });
        let Some(screen) = &mut self.projects_screen else {
            return;
        };
        match screen.ui(ctx, &mut self.projects) {
            Some(ProjectsAction::Open(path)) => {
                self.open_scene(path);
            }
            Some(ProjectsAction::OpenFile) => self.show_open_dialog(),
            Some(ProjectsAction::Demo) => {
                self.projects_screen = None;
                self.open_dialog = None;
            }
            None => {}
        }
        self.open_window(ctx);
    }

    fn pending_open_window(&mut self, ctx: &egui::Context) {
        let Some(next) = self.pending_open.clone() else {
            return;
        };
        let mut choice = None;
        egui::Window::new(t("Unsaved changes", "Cambios sin guardar"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(t(
                    "This scene has unsaved changes.",
                    "Tienes cambios sin guardar en esta escena.",
                ));
                let (save, discard) = match next {
                    Next::Scene(_) => (
                        t("Save and open", "Guardar y abrir"),
                        t("Open without saving", "Abrir sin guardar"),
                    ),
                    Next::Projects => (
                        t("Save and go to projects", "Guardar e ir a proyectos"),
                        t("Go without saving", "Ir sin guardar"),
                    ),
                };
                ui.horizontal(|ui| {
                    if ui.button(save).clicked() {
                        choice = Some(true);
                    }
                    if ui.button(discard).clicked() {
                        choice = Some(false);
                    }
                    if ui.button(t("Cancel", "Cancelar")).clicked() {
                        self.pending_open = None;
                    }
                });
            });
        match choice {
            Some(true) => {
                self.save();
                self.pending_open = None;
                // Leave only if the save went through.
                if !self.session.is_dirty() {
                    self.go_to(next);
                }
            }
            Some(false) => {
                self.pending_open = None;
                self.go_to(next);
            }
            None => {}
        }
    }

    /// Re-reads the scene's folder (its scenes and `proyecto.orbit`) and its save store.
    fn refresh_folder(&mut self) {
        self.folder = match self.scene_path.as_deref().map(DirSource::for_scene) {
            Some(Ok(folder)) => Some(FolderView::read(folder)),
            Some(Err(e)) => {
                self.scene_status = tf!(
                    "The file {PROJECT_FILE} has an error: {e}",
                    "El archivo {PROJECT_FILE} tiene un error: {e}"
                );
                None
            }
            None => None,
        };
        self.saves = make_saves(self.folder.as_ref());
        self.saved_slots = self.saves.slots();
    }

    fn clear_saves(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        match self.saves.clear() {
            Ok(0) => {
                self.scene_status =
                    t("There were no saved games", "No había partidas guardadas").to_string()
            }
            Ok(1) => {
                self.scene_status =
                    t("Deleted 1 saved game", "Se borró 1 partida guardada").to_string()
            }
            Ok(n) => {
                self.scene_status = tf!(
                    "Deleted {n} saved games",
                    "Se borraron {n} partidas guardadas"
                )
            }
            Err(e) => {
                self.scene_status = tf!(
                    "Could not delete the saved games: {e}",
                    "No se pudieron borrar las partidas guardadas: {e}"
                );
            }
        }
        self.saved_slots = self.saves.slots();
    }

    fn reset(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        self.playing = false;
        self.end_run();
        self.session.reset_play();
        self.match_camera_to_scene();
        self.scene_status = t(
            "Scene restored to how it was before Play",
            "Escena restaurada a como estaba antes de Play",
        )
        .to_string();
    }

    /// Ctrl+S: writes to the open file, or asks for a path.
    fn save(&mut self) {
        match self.scene_path.clone() {
            Some(path) => self.save_to(path),
            None => self.save_dialog = Some(default_save_path()),
        }
    }

    fn save_to(&mut self, path: PathBuf) {
        match write_scene_file(&path, self.session.scene_to_save()) {
            Ok(()) => {
                self.session.mark_saved();
                // Our own write must not look like an external change.
                self.last_mtime = file_mtime(&path);
                self.scene_status = tf!("Saved: {}", "Guardado: {}", path.display());
                self.set_assets_dir(Some(&path));
                if self.session.is_play_session() {
                    self.check_sounds();
                }
                self.scene_path = Some(path);
                self.refresh_folder();
            }
            Err(err) => {
                self.scene_status = save_error_text(&path, &err);
            }
        }
    }

    /// Uses the images, models and sounds next to `scene`.
    fn set_assets_dir(&mut self, scene: Option<&Path>) {
        self.assets.set_dir(scene_assets_dir(scene));
        self.audio.set_dir(self.assets.dir().map(Path::to_path_buf));
    }

    /// Opens another scene file. On failure the current scene (and its unsaved edits) stays.
    fn open_scene(&mut self, path: PathBuf) -> bool {
        if self.blocked_by_assistant() {
            return false;
        }
        match load_world_from_file(&path) {
            Ok((loaded, mtime)) => {
                self.scene_status = tf!("Loaded: {}", "Cargado: {}", path.display());
                self.show_world(loaded, Some(path), mtime);
                self.remember_project();
                self.projects_screen = None;
                self.open_dialog = None;
                true
            }
            Err(err) => {
                self.scene_status = tf!(
                    "Could not open {}: {err}",
                    "No se pudo abrir {}: {err}",
                    path.display()
                );
                if let Some(screen) = &mut self.projects_screen {
                    screen.message = self.scene_status.clone();
                }
                false
            }
        }
    }

    /// Starts editing `world`, which is in `path` (nowhere for the demo scene).
    fn show_world(&mut self, world: World, path: Option<PathBuf>, mtime: Option<SystemTime>) {
        self.session.replace_world(world);
        self.last_mtime = mtime;
        self.playing = false;
        self.end_run();
        self.camera = Camera::for_mode(self.session.world().config.mode);
        self.reload_prompt = false;
        self.selected = None;
        self.elements_tab = ElementsTab::default();
        self.missing_assets.clear();
        self.set_assets_dir(path.as_deref());
        self.scene_path = path;
        self.export_window = None; // it was about the other game
        self.refresh_folder();
        self.assistant.new_conversation(&mut self.session);
    }

    fn reload_scene_from_disk(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        let Some(path) = self.scene_path.clone() else {
            return;
        };
        match load_world_from_file(&path) {
            Ok((loaded, mtime)) => {
                self.session.replace_world(loaded);
                self.last_mtime = mtime;
                self.playing = false;
                self.end_run();
                self.reload_prompt = false;
                self.match_camera_to_scene();
                self.scene_status = tf!("Reloaded: {}", "Recargado: {}", path.display());
                self.assistant.new_conversation(&mut self.session);
            }
            Err(err) => {
                self.scene_status = tf!("Error in the file: {err}", "Error en el archivo: {err}");
            }
        }
    }

    /// Keeps the in-memory edits and stops asking about the current version on disk.
    fn keep_local_changes(&mut self) {
        if let Some(path) = &self.scene_path {
            self.last_mtime = file_mtime(path);
        }
        self.reload_prompt = false;
    }

    fn poll_hot_reload(&mut self) {
        if self.reload_prompt {
            return;
        }
        let Some(path) = &self.scene_path else {
            return;
        };
        let now = Instant::now();
        if now.duration_since(self.last_poll) < HOT_RELOAD_INTERVAL {
            return;
        }
        self.last_poll = now;

        let Some(mtime) = file_mtime(path) else {
            return;
        };
        let disk_changed = self.last_mtime != Some(mtime);
        match reload_action(disk_changed, self.session.is_dirty()) {
            ReloadAction::Nothing => {}
            ReloadAction::Reload => self.reload_scene_from_disk(),
            ReloadAction::AskUser => self.reload_prompt = true,
        }
    }

    fn toggle_mode(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        let world = self.session.world();
        let next = match world.config.mode {
            SceneMode::D2 => "3d",
            SceneMode::D3 => "2d",
        };
        let patch = format!("scene {} mode={next}", world.config.name);
        match self.session.apply(&patch) {
            Ok(_) => self.camera = Camera::for_mode(self.session.world().config.mode),
            // Every camera is checked again with the new mode, and the error names the first.
            Err(err) => {
                self.scene_status = match err.strip_prefix("cam '").and_then(|e| e.split_once('\'')) {
                    Some((cam, _)) => tf!(
                        "Cannot switch between 2D and 3D: the camera {cam} has settings that only work here. Delete it, or create it again afterwards",
                        "No se puede cambiar entre 2D y 3D: la cámara {cam} tiene ajustes que solo valen aquí. Bórrala o créala de nuevo después"
                    ),
                    None => err,
                }
            }
        }
    }

    /// Moves the editing view to where the camera `id` sees the scene from.
    fn look_from(&mut self, id: &str) {
        let [w, h] = self.desired_viewport_px;
        match motor_render::camera_of(self.session.world(), id, w as f32 / h.max(1) as f32) {
            Ok(view) => self.camera = view,
            Err(err) => self.scene_status = err,
        }
    }

    fn build_ui(&mut self, ctx: &egui::Context, viewport_tex_id: egui::TextureId) {
        if self.projects_screen.is_some() {
            self.projects_ui(ctx);
            return;
        }
        self.capture_input(ctx);
        if self.playing && !ctx.wants_keyboard_input() {
            swallow_activation_keys(ctx);
        }
        self.handle_shortcuts(ctx);
        self.selected = valid_selection(self.session.world(), self.selected.as_deref());

        if self.agents_tab.poll(&mut self.ai_settings, &mut self.keys) {
            self.save_ai_settings();
        }
        if let Some((program, kind)) = self.assistant.take_account_problem() {
            self.agents_tab.accounts.problem(program, kind);
        }

        self.toolbar(ctx);
        if self.reload_prompt && !self.assistant.is_busy() {
            self.reload_banner(ctx);
        }
        self.status_bar(ctx);
        self.import_dropped_files(ctx);

        let spawn_at = match self.camera.mode {
            SceneMode::D3 => self.camera.target,
            SceneMode::D2 => Vec3::new(self.camera.pan.x, self.camera.pan.y, 0.0),
        };
        let playing = self.audio.listening().map(str::to_string);
        let asked = Cell::new(None);
        let listen = Listen {
            playing: playing.as_deref(),
            asked: &asked,
        };
        match self.tab {
            Tab::Escena => {
                self.assets.poll();
                let pin_path = self.feedback_path(PIN_FEEDBACK_FILE);
                let idle = !self.assistant.is_busy();
                egui::SidePanel::left("scene_panel")
                    .default_width(320.0)
                    .min_width(260.0)
                    .show(ctx, |ui| {
                        if !idle {
                            ui.disable();
                        }
                        let current = self
                            .scene_path
                            .as_deref()
                            .and_then(Path::file_stem)
                            .and_then(|s| s.to_str())
                            .map(str::to_string);
                        let env = crate::scene_panel::PanelEnv {
                            pin_path: &pin_path,
                            spawn_at,
                            files: self.assets.files(),
                            folder: self.folder.as_ref(),
                            current: current.as_deref(),
                            pressed: &self.pressed,
                            saved: &self.saved_slots,
                            listen: &listen,
                            view: &self.camera,
                        };
                        let mut project_action = None;
                        let mut look_from = None;
                        if let Some(element) = crate::scene_panel::ui(
                            ui,
                            &mut self.session,
                            &mut self.selected,
                            &mut self.scene_status,
                            &env,
                            &mut project_action,
                            &mut look_from,
                        ) {
                            self.elements_tab.selected = Some(element);
                            self.tab = Tab::Elementos;
                        }
                        if let Some(id) = look_from {
                            self.look_from(&id);
                        }
                        match project_action {
                            Some(ProjectAction::Open(path)) => self.leave_scene(Next::Scene(path)),
                            Some(ProjectAction::Changed) => self.refresh_folder(),
                            Some(ProjectAction::ClearSaves) => self.clear_saves(),
                            None => {}
                        }
                    });
                if self.assistant_open {
                    self.assistant_side_panel(ctx);
                }
                self.viewport(ctx, viewport_tex_id);
            }
            Tab::Elementos => {
                let action = egui::CentralPanel::default()
                    .show(ctx, |ui| {
                        if self.assistant.is_busy() {
                            ui.disable();
                        }
                        let current = self
                            .scene_path
                            .as_deref()
                            .and_then(Path::file_stem)
                            .and_then(|s| s.to_str());
                        self.elements_tab.ui(
                            ui,
                            &mut self.session,
                            &mut self.assets,
                            &mut self.scene_status,
                            spawn_at,
                            (self.folder.as_ref(), current),
                            &listen,
                        )
                    })
                    .inner;
                match action {
                    ElementsAction::None => {}
                    ElementsAction::GoToScene { select } => {
                        self.tab = Tab::Escena;
                        self.selected = Some(select);
                    }
                    ElementsAction::AskSaveFirst => {
                        self.save_dialog = Some(default_save_path());
                    }
                }
            }
            Tab::Ideas => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let ir_path = self.feedback_path(INTENT_IR_FILE);
                    self.intent_board.ui(ui, &ir_path);
                });
            }
            Tab::Agentes => {
                let changed = egui::CentralPanel::default()
                    .show(ctx, |ui| {
                        let notice = self.keys.notice().map(str::to_string);
                        self.agents_tab.ui(
                            ui,
                            &mut self.ai_settings,
                            &mut self.keys,
                            notice.as_deref(),
                        )
                    })
                    .inner;
                if changed {
                    self.save_ai_settings();
                }
            }
            Tab::Ayuda => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, crate::help_tab::ui);
                });
            }
        }

        if let Some((file, vol)) = asked.take() {
            self.audio.listen(&file, vol);
        }

        self.save_window(ctx);
        self.pending_open_window(ctx);
        self.open_window(ctx);
        self.show_export_window(ctx);
        self.exit_window(ctx);
    }

    fn assistant_side_panel(&mut self, ctx: &egui::Context) {
        let action = egui::SidePanel::right("assistant_panel")
            .default_width(320.0)
            .min_width(260.0)
            .show(ctx, |ui| {
                ui_panel(
                    ui,
                    &mut self.assistant_panel,
                    &mut self.assistant,
                    &mut self.session,
                    &mut self.ai_settings,
                    &self.keys,
                    &self.agents_tab.models,
                )
            })
            .inner;
        match action {
            PanelAction::None => {}
            PanelAction::OpenAgents => self.tab = Tab::Agentes,
            PanelAction::SettingsChanged => self.save_ai_settings(),
        }
    }

    /// Files dropped on the window go to `assets/` (where the platform supports it).
    fn import_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty()
            && !import_into_library(&dropped, &mut self.assets, &mut self.scene_status)
        {
            self.save_dialog = Some(default_save_path());
        }
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let idle = !self.assistant.is_busy();
                if ui
                    .add_enabled(idle, egui::Button::new(t("Projects", "Proyectos")))
                    .on_hover_text(t(
                        "Back to the list of projects",
                        "Volver a la lista de proyectos",
                    ))
                    .on_disabled_hover_text(ASSISTANT_BUSY.get())
                    .clicked()
                {
                    self.leave_scene(Next::Projects);
                }
                ui.separator();
                for tab in Tab::ALL {
                    if ui.selectable_label(self.tab == tab, tab.label()).clicked() {
                        self.tab = tab;
                    }
                }
                ui.separator();

                let play_label = if self.playing {
                    t("⏸ Pause", "⏸ Pausa")
                } else {
                    "▶ Play"
                };
                if ui
                    .add_enabled(idle, egui::Button::new(play_label))
                    .on_hover_text(t("Try the game", "Probar el juego"))
                    .on_disabled_hover_text(ASSISTANT_BUSY.get())
                    .clicked()
                {
                    self.play_pause();
                }
                if ui
                    .add_enabled(idle, egui::Button::new(t("⏭ Step", "⏭ Paso")))
                    .on_hover_text(t("Advance one instant", "Avanzar un instante"))
                    .on_disabled_hover_text(ASSISTANT_BUSY.get())
                    .clicked()
                {
                    self.step_once();
                }
                if ui
                    .add_enabled(
                        idle && self.session.is_play_session(),
                        egui::Button::new("⟲ Reset"),
                    )
                    .on_hover_text(t(
                        "Go back to the scene as it was before Play",
                        "Volver a la escena de antes de Play",
                    ))
                    .clicked()
                {
                    self.reset();
                }
                if self
                    .folder
                    .as_ref()
                    .is_some_and(|f| f.source.project().is_some())
                    && ui
                        .add_enabled(idle, egui::Button::new(t("▶ Play game", "▶ Probar juego")))
                        .on_hover_text(t(
                            "Play from the game's start scene",
                            "Jugar desde la escena de inicio del juego",
                        ))
                        .on_disabled_hover_text(ASSISTANT_BUSY.get())
                        .clicked()
                {
                    self.play_game();
                }
                ui.separator();

                if ui
                    .add_enabled(
                        idle && self.session.can_undo(),
                        egui::Button::new(t("↩ Undo", "↩ Deshacer")),
                    )
                    .on_hover_text(t("Undo (Ctrl+Z)", "Deshacer (Ctrl+Z)"))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(
                        idle && self.session.can_redo(),
                        egui::Button::new(t("↪ Redo", "↪ Rehacer")),
                    )
                    .on_hover_text(t("Redo (Ctrl+Shift+Z)", "Rehacer (Ctrl+Shift+Z)"))
                    .clicked()
                {
                    self.redo();
                }
                if ui
                    .add_enabled(idle, egui::Button::new(t("📂 Open…", "📂 Abrir…")))
                    .on_hover_text(t("Open another scene (.dsl)", "Abrir otra escena (.dsl)"))
                    .on_disabled_hover_text(ASSISTANT_BUSY.get())
                    .clicked()
                {
                    self.show_open_dialog();
                }
                let save_label = if self.session.is_dirty() {
                    t("💾 Save*", "💾 Guardar*")
                } else {
                    t("💾 Save", "💾 Guardar")
                };
                if ui
                    .button(save_label)
                    .on_hover_text(t("Save (Ctrl+S)", "Guardar (Ctrl+S)"))
                    .clicked()
                {
                    self.save();
                }
                if ui
                    .add_enabled(
                        idle,
                        egui::Button::new(t("📦 Export game…", "📦 Exportar juego…")),
                    )
                    .on_hover_text(t(
                        "Make a file that anyone can open and play",
                        "Crear un archivo que cualquiera pueda abrir y jugar",
                    ))
                    .on_disabled_hover_text(ASSISTANT_BUSY.get())
                    .clicked()
                {
                    self.open_export_window();
                }
                ui.separator();

                let mode_label = match self.session.world().config.mode {
                    SceneMode::D2 => t("View: 2D", "Vista: 2D"),
                    SceneMode::D3 => t("View: 3D", "Vista: 3D"),
                };
                if ui
                    .add_enabled(
                        idle && self.session.can_edit(),
                        egui::Button::new(mode_label),
                    )
                    .on_hover_text(t("Switch between 2D and 3D", "Cambiar entre 2D y 3D"))
                    .clicked()
                {
                    self.toggle_mode();
                }

                if ui
                    .selectable_label(self.assistant_open, t("Assistant", "Asistente"))
                    .on_hover_text(t("Ask an AI for changes", "Pedirle cambios a una IA"))
                    .clicked()
                {
                    // From another tab the button always shows the panel.
                    self.assistant_open = self.tab != Tab::Escena || !self.assistant_open;
                    self.tab = Tab::Escena;
                }

                self.language_menu(ui);

                match self.session.world().status {
                    GameStatus::Playing => {}
                    GameStatus::Won => {
                        ui.colored_label(
                            theme::SUCCESS,
                            t("You won! (Reset)", "¡Ganaste! (Reset)"),
                        );
                    }
                    GameStatus::Lost => {
                        ui.colored_label(theme::DANGER, t("You lost (Reset)", "Perdiste (Reset)"));
                    }
                }
            });
        });
    }

    /// Each language is listed under its own name, so anyone can find theirs.
    fn language_menu(&mut self, ui: &mut egui::Ui) {
        let name = |lang| match lang {
            Lang::En => "English",
            Lang::Es => "Español",
        };
        let mut chosen = lang();
        egui::ComboBox::from_id_salt("language")
            .selected_text(name(chosen))
            .width(80.0)
            .show_ui(ui, |ui| {
                for option in [Lang::En, Lang::Es] {
                    ui.selectable_value(&mut chosen, option, name(option));
                }
            });
        if chosen != lang() {
            self.scene_status = match i18n::choose(chosen) {
                Ok(()) => t("Studio is now in English", "Studio ahora está en español").to_string(),
                Err(err) => tf!(
                    "Could not remember the language: {err}",
                    "No se pudo recordar el idioma: {err}"
                ),
            };
        }
    }

    fn reload_banner(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("reload_banner").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(
                    theme::WARNING,
                    t(
                        "⚠ The file changed on disk and you have unsaved changes.",
                        "⚠ El archivo cambió en disco y tienes cambios sin guardar.",
                    ),
                );
                if ui
                    .button(t("Reload", "Recargar"))
                    .on_hover_text(t("Discards your changes", "Descarta tus cambios"))
                    .clicked()
                {
                    self.reload_scene_from_disk();
                }
                if ui
                    .button(t("Keep my changes", "Mantener mis cambios"))
                    .clicked()
                {
                    self.keep_local_changes();
                }
            });
        });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let world = self.session.world();
                let mode = if self.session.is_play_session() {
                    t("Playing", "Jugando")
                } else {
                    t("Editing", "Editando")
                };
                ui.label(mode);
                ui.separator();
                ui.label(format!("tick {}", world.tick));
                ui.separator();
                ui.label(match world.entities.len() {
                    1 => t("1 entity", "1 entidad").to_string(),
                    n => tf!("{n} entities", "{n} entidades"),
                });
                ui.separator();
                let game = crate::rules_panel::play_status(world);
                if !game.is_empty() {
                    ui.label(egui::RichText::new(game).strong());
                    ui.separator();
                }
                ui.small(t(
                    "WASD/arrows + Space to play, E to interact",
                    "WASD/flechas + Espacio para jugar, E para interactuar",
                ));
                ui.separator();
                if let Some(warning) = missing_assets_label(&self.missing_files()) {
                    ui.colored_label(theme::WARNING, warning).on_hover_text(t(
                        "What lacks its image or model is drawn with its shape and color; a missing sound is not heard",
                        "Lo que no tiene su imagen o modelo se ve con su figura y color; un sonido que falta no se oye",
                    ));
                    ui.separator();
                }
                if let Some(file) = self.audio.listening().map(str::to_string) {
                    // Always at hand, wherever its ▶ is.
                    let button = ui.small_button(format!("⏸ {file}"));
                    if button.on_hover_text(t("Stop", "Parar")).clicked() {
                        self.audio.listen(&file, 1.0);
                    }
                    ui.separator();
                }
                ui.label(&self.scene_status);
            });
        });
    }

    fn viewport(&mut self, ctx: &egui::Context, viewport_tex_id: egui::TextureId) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let avail = ui.available_size();
            let ppp = ctx.pixels_per_point();
            let px_w = (avail.x * ppp).round().max(64.0) as u32;
            let px_h = (avail.y * ppp).round().max(64.0) as u32;
            self.desired_viewport_px = [px_w, px_h];

            let image_size = EguiVec2::new(avail.x.max(64.0), avail.y.max(64.0));
            let response = ui.add(
                egui::Image::new((viewport_tex_id, image_size)).sense(Sense::click_and_drag()),
            );
            self.view_rect = Some(response.rect);
            if self.session.is_play_session() {
                hud::draw(
                    ui.painter(),
                    response.rect,
                    &hud::hud(self.session.world()),
                    &hud::EndTexts {
                        won: t("You won!", "¡Ganaste!"),
                        lost: t("You lost", "Perdiste"),
                        again: t(
                            "Press Reset to play again",
                            "Pulsa Reset para volver a jugar",
                        ),
                    },
                );
            }

            if self.playing && response.dragged_by(PointerButton::Secondary) {
                let drag = response.drag_delta();
                self.play
                    .turn(self.session.world(), Vec2::new(drag.x, drag.y));
            }

            // The scene's own cameras decide the view while the game runs.
            let free = !self.playing || self.session.world().cams.is_empty();

            // Camera orbit / pan on drag
            if free && response.dragged() {
                let delta = response.drag_delta();
                match self.camera.mode {
                    SceneMode::D3 => {
                        self.camera.orbit(-delta.x * 0.008, delta.y * 0.008);
                    }
                    SceneMode::D2 => {
                        let units_per_px = 10.0 / (image_size.y * self.camera.zoom).max(1.0);
                        self.camera.pan += Vec2::new(-delta.x, delta.y) * units_per_px;
                    }
                }
            }

            // Camera zoom on scroll over viewport
            if free && response.hovered() {
                let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() > 0.0 {
                    let factor = (1.0 + scroll_y * 0.002).clamp(0.75, 1.35);
                    self.camera.zoom_by(factor);
                }
            }

            // Click (without drag) selects the entity under the cursor; empty space deselects.
            if response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let rect = response.rect;
                    self.selected = pick_entity(
                        self.session.world(),
                        &self.camera,
                        pos.x - rect.min.x,
                        pos.y - rect.min.y,
                        rect.width(),
                        rect.height(),
                    );
                }
            }
        });
    }

    fn save_window(&mut self, ctx: &egui::Context) {
        let Some(path_text) = &mut self.save_dialog else {
            return;
        };
        let mut save = false;
        let mut cancel = false;
        egui::Window::new(t("Save as", "Guardar como"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(t(
                    "Path of the scene file (.dsl):",
                    "Ruta del archivo de escena (.dsl):",
                ));
                let resp = ui.add(egui::TextEdit::singleline(path_text).desired_width(320.0));
                if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    save = true;
                }
                ui.horizontal(|ui| {
                    save |= ui.button(t("Save", "Guardar")).clicked();
                    cancel = ui.button(t("Cancel", "Cancelar")).clicked();
                });
            });
        if cancel {
            self.save_dialog = None;
        } else if save {
            let text = path_text.trim().to_string();
            if text.is_empty() {
                self.scene_status =
                    t("Type a path to save to", "Escribe una ruta para guardar").to_string();
            } else {
                self.save_dialog = None;
                self.save_to(PathBuf::from(text));
            }
        }
    }

    fn show_open_dialog(&mut self) {
        if self.blocked_by_assistant() {
            return;
        }
        if self.open_dialog.is_some() {
            return;
        }
        let folder = self
            .scene_path
            .as_deref()
            .and_then(Path::parent)
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .or_else(crate::workdir::work_dir)
            .map(|dir| format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR))
            .unwrap_or_default();
        self.open_dialog = Some(OpenDialog {
            path: folder,
            picker: FilePicker::default(),
        });
    }

    fn open_window(&mut self, ctx: &egui::Context) {
        let dirty = self.session.is_dirty();
        let start_dir = self.scene_path.as_deref().and_then(Path::parent);
        let start_dir = start_dir
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .or_else(crate::workdir::work_dir);
        let Some(dialog) = &mut self.open_dialog else {
            return;
        };
        let mut open = false;
        let mut cancel = false;
        if let Some(files) = dialog.picker.poll() {
            if let Some(file) = files.into_iter().next() {
                dialog.path = file.display().to_string();
                // Picking a file is the choice; ask again only when edits would be lost.
                open = !dirty;
            }
        }
        egui::Window::new(t("Open scene", "Abrir escena"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(t("Scene file (.dsl):", "Archivo de escena (.dsl):"));
                ui.horizontal(|ui| {
                    let resp =
                        ui.add(egui::TextEdit::singleline(&mut dialog.path).desired_width(320.0));
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        open = true;
                    }
                    if ui
                        .add_enabled(!dialog.picker.is_open(), egui::Button::new(t("Browse…", "Buscar…")))
                        .clicked()
                    {
                        dialog.picker.open_scene_file(start_dir.clone());
                    }
                });
                if dirty {
                    ui.colored_label(
                        theme::WARNING,
                        t("You have unsaved changes: they will be lost if you open another scene.", "Tienes cambios sin guardar: se perderán si abres otra escena."),
                    );
                }
                ui.horizontal(|ui| {
                    let label = if dirty { t("Open without saving", "Abrir sin guardar") } else { t("Open", "Abrir") };
                    open |= ui.button(label).clicked();
                    cancel = ui.button(t("Cancel", "Cancelar")).clicked();
                });
            });
        if cancel {
            self.open_dialog = None;
        } else if open {
            let text = dialog.path.trim().to_string();
            if text.is_empty() {
                self.scene_status = t(
                    "Type the scene's path or press Browse…",
                    "Escribe la ruta de la escena o pulsa Buscar…",
                )
                .to_string();
            } else {
                self.open_scene(PathBuf::from(text));
            }
        }
    }

    fn open_export_window(&mut self) {
        let Some(scene) = self.scene_path.clone() else {
            self.scene_status = t(
                "Save the scene first, then export the game",
                "Guarda la escena primero y luego exporta el juego",
            )
            .to_string();
            self.save();
            return;
        };
        let dir = scene
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let project = dir.join(PROJECT_FILE);
        let out = crate::workdir::work_dir()
            .unwrap_or_else(|| dir.to_path_buf())
            .join(t("Exported games", "Juegos exportados"));
        let game = if project.is_file() { project } else { scene };
        self.export_window = Some(ExportWindow::new(game, &out));
    }

    fn show_export_window(&mut self, ctx: &egui::Context) {
        let dirty = self.session.is_dirty();
        let busy = self.assistant.is_busy().then(|| ASSISTANT_BUSY.get());
        let Some(window) = &mut self.export_window else {
            return;
        };
        match window.ui(ctx, dirty, busy) {
            Some(ExportAction::Close) => self.export_window = None,
            Some(ExportAction::SaveAndExport { replace }) => self.save_and_export(replace),
            None => {}
        }
    }

    fn save_and_export(&mut self, replace: bool) {
        self.save();
        let Some(window) = &mut self.export_window else {
            return;
        };
        if self.session.is_dirty() {
            window.not_saved(self.scene_status.clone());
        } else {
            window.start(replace);
        }
    }

    fn exit_window(&mut self, ctx: &egui::Context) {
        if !self.confirm_exit {
            return;
        }
        egui::Window::new(t("Unsaved changes", "Cambios sin guardar"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(t(
                    "You have unsaved changes. What do you want to do?",
                    "Tienes cambios sin guardar. ¿Qué quieres hacer?",
                ));
                ui.horizontal(|ui| {
                    if ui.button(t("Save and quit", "Guardar y salir")).clicked() {
                        self.confirm_exit = false;
                        self.save();
                        // Exit only if the save went through (no dialog pending, nothing dirty).
                        self.exit_requested =
                            self.save_dialog.is_none() && !self.session.is_dirty();
                    }
                    if ui
                        .button(t("Quit without saving", "Salir sin guardar"))
                        .clicked()
                    {
                        self.exit_requested = true;
                    }
                    if ui.button(t("Cancel", "Cancelar")).clicked() {
                        self.confirm_exit = false;
                    }
                });
            });
    }
}

impl ApplicationHandler for StudioApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }

        let attrs = Window::default_attributes()
            .with_title("Orbit Engine Studio")
            .with_window_icon(window_icon())
            .with_inner_size(LogicalSize::new(1280.0, 760.0));
        // The desktop matches the window with `orbit-engine.desktop` by this name.
        #[cfg(target_os = "linux")]
        let attrs = {
            use winit::platform::{wayland, x11};
            let attrs = wayland::WindowAttributesExtWayland::with_name(attrs, "orbit-engine", "");
            x11::WindowAttributesExtX11::with_name(attrs, "orbit-engine", "orbit-engine")
        };
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));

        let gpu = Screen::open(window).unwrap_or_else(|err| panic!("{err}"));
        theme::apply(gpu.egui_ctx());
        self.gpu = Some(gpu);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let Some(gpu) = self.gpu.as_mut() {
            let resp = gpu.on_window_event(&event);
            if resp.repaint {
                gpu.window.request_redraw();
            }
            if resp.consumed {
                return;
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                // Closes the reply's undo step first, so its edits count as unsaved changes.
                self.state.assistant.stop(&mut self.state.session);
                if self.state.session.is_dirty() {
                    self.state.confirm_exit = true;
                } else {
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(new_size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.resize(new_size);
                }
            }
            WindowEvent::RedrawRequested => {
                self.render_frame();
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        motor_agent::stop_all_programs();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.exit_requested {
            event_loop.exit();
            return;
        }
        if let Some(gpu) = &self.gpu {
            gpu.window.request_redraw();
        }
    }
}

/// The `assets/` folder next to the scene file, if there is one.
fn scene_assets_dir(scene_path: Option<&Path>) -> Option<PathBuf> {
    scene_path.map(|p| assets_dir(Some(p)))
}

fn make_saves(folder: Option<&FolderView>) -> Box<dyn SaveStore> {
    if cfg!(test) {
        return Box::new(MemSaves::default());
    }
    if let (Some(folder), Some(data)) = (folder, dirs::data_dir()) {
        return Box::new(DirSaves::new(saves_dir_in(
            &data,
            &game_key(&folder.source),
        )));
    }
    Box::new(MemSaves::default())
}

/// Why a save, load or scene change of Play failed. `None` for the failures of other actions,
/// which are for whoever debugs the rules.
fn format_play_failure(rule: &str, msg: &str, has_file: bool, has_folder: bool) -> Option<String> {
    let text = if rule == "save" || rule.starts_with("save(") {
        // A saved scene has no game scene name only when its file name is not a valid one.
        if msg.contains("save the scene first") && has_file {
            t("Rename the scene file (only unaccented letters, numbers, _ or -) so the game can be saved", "Cambia el nombre del archivo de la escena (solo letras sin acentos, números, _ o -) para poder guardar la partida").to_string()
        } else if !has_folder || msg.contains("save the scene first") {
            t(
                "Save the scene first so the game can be saved",
                "Guarda la escena para poder guardar la partida",
            )
            .to_string()
        } else {
            tf!(
                "Could not save the game: {msg}",
                "No se pudo guardar la partida: {msg}"
            )
        }
    } else if rule == "load" || rule.starts_with("load(") {
        if !has_folder {
            t(
                "Save the scene first so a game can be loaded",
                "Guarda la escena para poder cargar la partida",
            )
            .to_string()
        } else if let Some(slot) = msg.strip_prefix("no saved game in slot ") {
            tf!(
                "There is no saved game in slot {slot}",
                "No hay ninguna partida guardada en la ranura {slot}"
            )
        } else {
            tf!(
                "Could not load the game: {msg}",
                "No se pudo cargar la partida: {msg}"
            )
        }
    } else {
        let scene = rule.strip_prefix("goto(")?.split([' ', ')']).next()?;
        if has_folder {
            tf!(
                "Could not go to scene {scene}: {msg}",
                "No se pudo ir a la escena {scene}: {msg}"
            )
        } else {
            tf!(
                "Save the scene first to go to scene {scene} (a game's scenes live in the same folder)",
                "Guarda la escena para poder ir a la escena {scene} (las escenas de un juego van en la misma carpeta)"
            )
        }
    };
    Some(text)
}

/// Status-bar warning for files that could not be drawn or heard.
fn missing_assets_label(missing: &[String]) -> Option<String> {
    match missing {
        [] => None,
        [one] => Some(tf!("⚠ Missing assets/{one}", "⚠ Falta assets/{one}")),
        [first, ..] => Some(tf!(
            "⚠ Missing {} files (assets/{first}, …)",
            "⚠ Faltan {} archivos (assets/{first}, …)",
            missing.len()
        )),
    }
}

/// Why a save failed, said simply. A scene element named like one already in the shared
/// elements file gets its own advice.
fn save_error_text(path: &Path, err: &str) -> String {
    if let Some(name) = err
        .strip_prefix("element '")
        .and_then(|rest| rest.split('\'').next())
        .filter(|_| err.contains("is already in"))
    {
        return tf!(
            "Could not save: there is already a shared element called “{name}”. In Elements, share yours to replace it, or rename it.", "No se pudo guardar: ya hay un elemento compartido «{name}». En Elementos, compártelo para reemplazar al compartido o cámbiale el nombre."
        );
    }
    tf!(
        "Could not save {}: {err}",
        "No se pudo guardar {}: {err}",
        path.display()
    )
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

fn load_world_from_file(path: &Path) -> Result<(World, Option<SystemTime>), String> {
    let world = read_scene_file(path)?;
    let mtime = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
    Ok((world, mtime))
}

fn window_icon() -> Option<winit::window::Icon> {
    const PNG: &[u8] = include_bytes!("../../../packaging/assets/orbit-engine-256.png");
    let image = image::load_from_memory(PNG).ok()?.into_rgba8();
    let (w, h) = image.dimensions();
    winit::window::Icon::from_rgba(image.into_raw(), w, h).ok()
}

fn demo_status() -> String {
    t(
        "Demo scene (no file)",
        "Escena de demostración (sin archivo)",
    )
    .to_string()
}

fn demo_world() -> World {
    const DEMO: &str = "scene studio_demo mode=3d bg=#121218
e ground @box(10,0.5,6) at(0,-1.5,0) col(#384052) +static +col +ground
e player @box(0.9,1.2,0.9) at(-2.5,1.2,0) col(#40a6f2) +dyn +col +ctrl_basic +player
e obstacle @box(0.8,0.8,0.8) at(0,-0.5,0) col(#f2594d) +col +patrol(0,-0.5,-1.5..0,-0.5,1.5 v=1.5) +hazard
e goal @sphere(0.55) at(3,-0.4,0) col(#f2d140) +col +goal
on goal -> win
on hazard -> respawn
on oob -> respawn
";
    parse_dsl(DEMO).expect("built-in demo scene is valid DSL")
}

/// While playing, Space/Enter are game keys: drop their press events so a focused button
/// (e.g. ▶ Play) isn't activated. `key_down` still reports them for the controller.
fn swallow_activation_keys(ctx: &egui::Context) {
    ctx.input_mut(|i| {
        i.events.retain(|ev| {
            !matches!(
                ev,
                egui::Event::Key {
                    key: Key::Space | Key::Enter,
                    pressed: true,
                    ..
                }
            )
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    /// Frame 1 focuses a button; frame 2 presses `key`. Returns (clicked, key_down).
    fn press_on_focused_button(key: Key, swallow: bool) -> (bool, bool) {
        let ctx = egui::Context::default();
        let button_id = egui::Id::new("play_button");
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.push_id(button_id, |ui| ui.button("▶ Play").request_focus());
            });
        });
        let mut clicked = false;
        let mut down = false;
        let raw = egui::RawInput {
            events: vec![press(key)],
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            if swallow {
                swallow_activation_keys(ctx);
            }
            down = ctx.input(|i| i.key_down(key));
            egui::CentralPanel::default().show(ctx, |ui| {
                clicked = ui
                    .push_id(button_id, |ui| ui.button("▶ Play").clicked())
                    .inner;
            });
        });
        (clicked, down)
    }

    fn scene_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aif-open-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn opening_a_scene_replaces_the_current_one() {
        let dir = scene_dir("ok");
        let first = dir.join("primera.dsl");
        let second_dir = dir.join("otra");
        std::fs::create_dir_all(&second_dir).unwrap();
        let second = second_dir.join("segunda.dsl");
        std::fs::write(&first, "scene a mode=2d\ne uno @rect(1,1) at(0,0)\n").unwrap();
        std::fs::write(&second, "scene b mode=3d\ne dos @box(1,1,1) at(1,2,3)\n").unwrap();

        let mut state = StudioApp::new(Some(first)).state;
        state.session.apply("e extra @rect(1,1) at(2,0)").unwrap();
        state.selected = Some("extra".to_string());

        assert!(state.open_scene(second.clone()));

        let world = state.session.world();
        assert!(world.entities.iter().any(|e| e.id == "dos"));
        assert!(!world.entities.iter().any(|e| e.id == "uno"));
        assert_eq!(world.config.mode, SceneMode::D3);
        assert_eq!(state.scene_path.as_deref(), Some(second.as_path()));
        assert!(
            !state.session.can_undo(),
            "history belongs to the previous scene"
        );
        assert!(!state.session.is_dirty());
        assert_eq!(state.selected, None);
        assert_eq!(
            state.assets.dir(),
            Some(second_dir.join("assets").as_path())
        );
        assert!(state.scene_status.contains("segunda.dsl"));
    }

    #[test]
    fn opening_a_broken_scene_keeps_the_current_one() {
        let dir = scene_dir("bad");
        let good = dir.join("buena.dsl");
        let bad = dir.join("rota.dsl");
        std::fs::write(&good, "scene a mode=2d\ne uno @rect(1,1) at(0,0)\n").unwrap();
        std::fs::write(&bad, "esto no es una escena\n").unwrap();

        let mut state = StudioApp::new(Some(good.clone())).state;
        state.session.apply("e extra @rect(1,1) at(2,0)").unwrap();

        assert!(!state.open_scene(bad));
        assert!(!state.open_scene(dir.join("no-existe.dsl")));

        assert_eq!(state.scene_path.as_deref(), Some(good.as_path()));
        assert!(state
            .session
            .world()
            .entities
            .iter()
            .any(|e| e.id == "extra"));
        assert!(
            state.session.is_dirty(),
            "unsaved edits survive a failed open"
        );
        assert!(state.scene_status.starts_with("No se pudo abrir"));
    }

    #[test]
    fn play_follows_goto_and_reset_comes_back() {
        let dir = scene_dir("goto");
        let a = dir.join("a.dsl");
        std::fs::write(&a, "scene a mode=2d\non start -> goto(b)\n").unwrap();
        std::fs::write(
            dir.join("b.dsl"),
            "scene b mode=3d\ne dos @box(1,1,1) at(0,0,0)\n",
        )
        .unwrap();
        let mut state = StudioApp::new(Some(a.clone())).state;
        state.play_pause();
        state.advance_play(FIXED_DT * 1.5);
        assert_eq!(state.session.world().config.name, "b");
        assert_eq!(state.scene_status, "Ahora en la escena b");
        assert_eq!(state.camera.mode, SceneMode::D3);
        assert_eq!(state.session.scene_to_save().config.name, "a");
        state.reset();
        assert_eq!(state.session.world().config.name, "a");
        assert_eq!(state.camera.mode, SceneMode::D2);
        assert_eq!(state.scene_path.as_deref(), Some(a.as_path()));
    }

    /// A second of a tone, 16 bits and 24000 Hz.
    fn tone_wav() -> Vec<u8> {
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        wav.extend(24000u32.to_le_bytes());
        wav.extend(48000u32.to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend(48000u32.to_le_bytes());
        wav.extend(
            (0..24000).flat_map(|i| (((i as f32 * 0.1).sin() * 9000.0) as i16).to_le_bytes()),
        );
        wav
    }

    /// Studio with `scene` open, next to `assets/a.wav`, and what it would play.
    fn listening(name: &str, scene: &str) -> (StudioState, PathBuf, impl Iterator<Item = f32>) {
        let dir = scene_dir(name);
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("assets/a.wav"), tone_wav()).unwrap();
        let path = dir.join("a.dsl");
        std::fs::write(&path, scene).unwrap();
        let mut state = StudioApp::new(Some(path.clone())).state;
        let (audio, heard) = Audio::offline();
        state.audio = audio;
        state
            .audio
            .set_dir(state.assets.dir().map(Path::to_path_buf));
        (state, path, heard)
    }

    /// Whether anything sounds in the next 50 ms. A change takes a moment: 20 ms are skipped.
    fn sounds(heard: &mut impl Iterator<Item = f32>) -> bool {
        heard.skip(1920).take(4800).any(|s| s.abs() > 0.01)
    }

    #[test]
    fn play_sounds_and_reset_silences() {
        let scene = "scene a mode=2d music=a.wav\n";
        let (mut state, path, mut heard) = listening("sound-play", scene);
        let other = path.with_file_name("b.dsl");
        std::fs::write(&other, "scene b mode=2d\n").unwrap();
        assert!(!sounds(&mut heard), "editing is silent");
        state.play_pause();
        state.advance_play(FIXED_DT);
        assert!(sounds(&mut heard));
        state.play_pause();
        assert!(!sounds(&mut heard), "paused");
        state.play_pause();
        state.advance_play(FIXED_DT);
        assert!(sounds(&mut heard), "goes on");
        state.reset();
        assert!(!sounds(&mut heard), "reset");

        state.play_pause();
        state.advance_play(FIXED_DT);
        assert!(sounds(&mut heard));
        state.reload_scene_from_disk();
        assert!(!sounds(&mut heard), "reloaded");

        state.play_pause();
        state.advance_play(FIXED_DT);
        assert!(sounds(&mut heard));
        assert!(state.open_scene(other));
        assert!(!sounds(&mut heard), "another scene");
    }

    #[test]
    fn step_is_silent() {
        let scene = "scene a mode=2d\non start -> sound(a.wav)\n";
        let (mut state, _, mut heard) = listening("sound-step", scene);
        state.step_once();
        assert!(!sounds(&mut heard));

        let scene = "scene a mode=2d music=a.wav\n";
        let (mut state, _, mut heard) = listening("sound-step-play", scene);
        state.play_pause();
        state.advance_play(FIXED_DT);
        assert!(sounds(&mut heard));
        state.step_once();
        assert!(!sounds(&mut heard));
    }

    #[test]
    fn play_warns_about_missing_sounds() {
        let scene = "scene a mode=2d\non start -> sound(nada.ogg)\n";
        let (mut state, _, _heard) = listening("sound-missing", scene);
        state.play_pause();
        assert_eq!(
            missing_assets_label(&state.missing_files()).as_deref(),
            Some("⚠ Falta assets/nada.ogg")
        );
        state.missing_assets = vec!["a.png".to_string()];
        assert_eq!(
            missing_assets_label(&state.missing_files()).as_deref(),
            Some("⚠ Faltan 2 archivos (assets/a.png, …)")
        );
        state.reset();
        assert_eq!(state.missing_files(), ["a.png"]);

        // Also those of a scene the game goes to.
        let scene = "scene a mode=2d\non start -> goto(b)\n";
        let (mut state, path, _heard) = listening("sound-missing-goto", scene);
        let b = "scene b mode=2d music=otra.ogg\n";
        std::fs::write(path.with_file_name("b.dsl"), b).unwrap();
        state.play_pause();
        assert_eq!(state.missing_files(), [""; 0]);
        state.advance_play(FIXED_DT * 1.5);
        assert_eq!(state.missing_files(), ["otra.ogg"]);
    }

    /// Clicks what says `label` in the next frames.
    fn click(state: &mut StudioState, ctx: &egui::Context, label: &str) {
        fn find(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, label)),
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            }
        }
        let mut frame = |events| {
            let screen = egui::vec2(1600.0, 2000.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| state.build_ui(ctx, egui::TextureId::default()))
        };
        frame(vec![]);
        let shapes = frame(vec![]).shapes;
        let pos = shapes.iter().find_map(|s| find(&s.shape, label));
        let pos = pos.unwrap_or_else(|| panic!("no {label:?} on screen"));
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos)]);
        frame(vec![button(true)]);
        frame(vec![button(false)]);
    }

    #[test]
    fn listen_button_asks_the_app() {
        let (mut state, _, mut heard) = listening("listen", "scene a mode=2d\n");
        let ctx = egui::Context::default();
        state.tab = Tab::Elementos;
        click(&mut state, &ctx, "▶");
        assert_eq!(state.audio.listening(), Some("a.wav"));
        assert!(sounds(&mut heard));
        assert!(!state.session.is_dirty() && !state.session.can_undo());
        click(&mut state, &ctx, "⏸");
        assert_eq!(state.audio.listening(), None);

        // Playing the game stops it; it can be heard again, and its ⏸ is always at hand.
        click(&mut state, &ctx, "▶");
        state.play_pause();
        assert_eq!(state.audio.listening(), None);
        click(&mut state, &ctx, "▶");
        assert_eq!(state.audio.listening(), Some("a.wav"));
        state.tab = Tab::Escena;
        click(&mut state, &ctx, "⏸ a.wav");
        assert_eq!(state.audio.listening(), None);

        // The scene's music, too.
        state.reset();
        state.session.apply("scene music=a.wav vol=0.5").unwrap();
        state.play_pause();
        click(&mut state, &ctx, "▶");
        assert_eq!(state.audio.listening(), Some("a.wav"));
        click(&mut state, &ctx, "⏸");
        assert_eq!(state.audio.listening(), None);
    }

    #[test]
    fn play_camera_follows_the_player_and_reset_restores_it() {
        let dir = scene_dir("follow");
        let a = dir.join("a.dsl");
        std::fs::write(
            &a,
            "scene a mode=2d\ne suelo @rect(200,1) at(100,-0.5) +static +col\n\
             e h @rect(1,1) at(50,0.5) +dyn +col +ctrl_basic\n",
        )
        .unwrap();
        let mut state = StudioApp::new(Some(a)).state;
        let before = state.camera;
        state.play_pause();
        state.advance_play(FIXED_DT * 1.5);
        assert!(
            (state.camera.pan.x - 50.0).abs() < 0.01,
            "{:?}",
            state.camera.pan
        );
        state.reset();
        assert_eq!(state.camera, before);
    }

    /// Studio with a 3D scene seen by a camera that follows `h`, moved a little for editing.
    fn camera_scene(name: &str, extra: &str) -> (StudioState, Camera) {
        let dir = scene_dir(name);
        let a = dir.join("a.dsl");
        let text = format!(
            "scene a mode=3d\ncam a follow=h dist=10\ncam b at(0,3,9)\ne h @box(1,1,1) at(2,0,3)\n{extra}"
        );
        std::fs::write(&a, text).unwrap();
        std::fs::write(dir.join("b.dsl"), "scene b mode=3d\n").unwrap();
        std::fs::write(dir.join(PROJECT_FILE), "game J start=b\n").unwrap();
        let mut state = StudioApp::new(Some(a)).state;
        state.camera.orbit(0.3, 0.1);
        let before = state.camera;
        (state, before)
    }

    #[test]
    fn play_and_step_use_the_scene_camera_and_reset_restores_the_view() {
        let (mut state, before) = camera_scene("cam3d", "");
        state.step_once();
        assert_eq!(state.camera.target, Vec3::new(2.0, 1.0, 3.0));
        state.reset();
        assert_eq!(state.camera, before);
        state.play_pause();
        state.advance_play(FIXED_DT * 1.5);
        assert_eq!(state.camera.target, Vec3::new(2.0, 1.0, 3.0));
        state.reset();
        assert_eq!(state.camera, before);
    }

    #[test]
    fn quit_in_play_is_reset() {
        let (mut state, before) = camera_scene("quit-reset", "on timer(0.05) -> quit\n");

        // With Play: moves to the scene camera, then `quit` resets back to the editing view.
        state.play_pause();
        state.advance_play(FIXED_DT);
        assert!(state.session.is_play_session());
        assert_ne!(state.camera, before);
        for _ in 0..3 {
            if state.playing {
                state.advance_play(FIXED_DT);
            }
        }
        assert!(!state.playing);
        assert!(!state.session.is_play_session());
        assert_eq!(state.camera, before);
        assert_eq!(
            state.scene_status,
            "El juego se cerró (acción «salir del juego»)"
        );

        // With Step: moves to the scene camera, then `quit` resets back to the editing view.
        state.step_once();
        assert!(state.session.is_play_session());
        assert_ne!(state.camera, before);
        state.step_once();
        assert!(state.session.is_play_session());
        state.step_once();
        assert!(!state.playing);
        assert!(!state.session.is_play_session());
        assert_eq!(state.camera, before);
        assert_eq!(
            state.scene_status,
            "El juego se cerró (acción «salir del juego»)"
        );
    }

    #[test]
    fn restart_in_play_keeps_the_session() {
        let mut state = StudioApp::new(None).state;
        state.scene_path = None;
        state.refresh_folder();
        state
            .session
            .apply(
                "var monedas=0\n\
                 e extra @box(1,1,1) at(2,0,0)\n\
                 on timer(0.05) -> add(monedas 5)\n\
                 on timer(0.1) -> restart",
            )
            .unwrap();
        let edited = state.session.world().clone();
        assert!(state.session.is_dirty());

        state.play_pause();
        for _ in 0..4 {
            state.advance_play(FIXED_DT);
        }
        assert_eq!(state.session.world().var("monedas").unwrap().value, 5.0);

        for _ in 0..3 {
            state.advance_play(FIXED_DT);
        }
        assert!(state.playing);
        assert!(state.session.is_play_session());
        assert_eq!(state.session.world().var("monedas").unwrap().value, 0.0);
        assert!(state.session.world().get_entity("extra").is_some());
        assert_eq!(state.scene_status, "El juego empezó de nuevo");

        // After restarting, Reset still returns the unsaved edited scene.
        for _ in 0..3 {
            state.advance_play(FIXED_DT);
        }
        assert_eq!(state.session.world().var("monedas").unwrap().value, 5.0);
        state.reset();
        assert!(!state.session.is_play_session());
        assert_eq!(*state.session.world(), edited);
        assert!(state.session.is_dirty());
    }

    #[test]
    fn leaving_a_camera_scene_keeps_the_editing_view_for_reset() {
        // At once: the first scene was never seen.
        let (mut state, before) = camera_scene("cam-leave", "on start -> goto(b)\n");
        state.step_once();
        assert_eq!(state.session.world().config.name, "b");
        assert_eq!(state.camera, Camera::default_3d());
        state.reset();
        assert_eq!(state.camera, before);
    }

    #[test]
    fn use_current_view_moves_a_fixed_camera() {
        crate::i18n::set_lang(Lang::Es);
        let (mut state, before) = camera_scene("cam-current", "");
        let world = state.session.world().clone();
        let ctx = egui::Context::default();
        ctx.memory_mut(|m| m.set_everything_is_visible(true));
        click(&mut state, &ctx, "Usar la vista actual");
        let now = state.session.world();
        assert_eq!(now.cams[0], world.cams[0]);
        assert_eq!(now.cams.len(), 2);
        let seen = motor_render::camera_of(now, "b", 1.0).unwrap();
        assert!(seen.eye.distance(before.eye) < 1e-3, "{seen:?}");
        assert!(seen.target.distance(before.target) < 1e-3, "{seen:?}");
        assert!(state.session.undo());
        assert_eq!(*state.session.world(), world);
    }

    #[test]
    fn look_from_a_camera_moves_only_the_editing_view() {
        let (mut state, _) = camera_scene("cam-look", "");
        let world = state.session.world().clone();
        state.look_from("b");
        assert_eq!(state.camera.eye, Vec3::new(0.0, 3.0, 9.0));
        assert_eq!(*state.session.world(), world);
        assert!(!state.session.is_dirty());
    }

    #[test]
    fn changing_2d_3d_with_cameras_explains_why() {
        crate::i18n::set_lang(Lang::Es);
        let (mut state, before) = camera_scene("cam-toggle", "");
        state.toggle_mode();
        assert_eq!(state.session.world().config.mode, SceneMode::D3);
        assert_eq!(state.camera, before);
        assert_eq!(
            state.scene_status,
            "No se puede cambiar entre 2D y 3D: la cámara a tiene ajustes que solo valen aquí. \
             Bórrala o créala de nuevo después"
        );
    }

    #[test]
    fn play_3d_without_cameras_keeps_the_editing_view() {
        let dir = scene_dir("nocam3d");
        let a = dir.join("a.dsl");
        std::fs::write(
            &a,
            "scene a mode=3d\ne h @box(1,1,1) at(0,0,0) +ctrl_basic\n",
        )
        .unwrap();
        let mut state = StudioApp::new(Some(a)).state;
        state.camera.orbit(0.3, 0.1);
        let before = state.camera;
        state.play_pause();
        for _ in 0..60 {
            state.advance_play(FIXED_DT);
        }
        assert_eq!(state.camera, before);
    }

    #[test]
    fn opening_reloading_or_playing_again_during_play_forgets_the_game_view() {
        let (mut state, before) = camera_scene("cam-reload", "on timer(0.05) -> camera(b 5)\n");
        let path = state.scene_path.clone().unwrap();
        let play = |state: &mut StudioState| {
            state.play_pause();
            state.advance_play(FIXED_DT * 1.5);
            // At once, whatever was going on in the game before.
            assert_eq!(state.camera.target, Vec3::new(2.0, 1.0, 3.0));
            for _ in 0..9 {
                state.advance_play(FIXED_DT);
            }
            assert!(state.edit_camera.is_some());
            assert_ne!(
                state.camera.target,
                Vec3::new(2.0, 1.0, 3.0),
                "on its way to b"
            );
        };
        play(&mut state);
        state.reload_scene_from_disk();
        assert_eq!(state.camera, before);
        assert!(state.edit_camera.is_none());

        play(&mut state);
        assert!(state.open_scene(path));
        assert_eq!(state.camera, Camera::default_3d());
        assert!(state.edit_camera.is_none());

        state.camera = before;
        play(&mut state);
        state.play_game();
        assert_eq!(state.camera, before);
    }

    #[test]
    fn reloading_while_play_is_in_a_scene_of_the_other_mode() {
        let (mut state, before) = camera_scene("cam-modes", "on start -> goto(b)\n");
        let path = state.scene_path.clone().unwrap();
        std::fs::write(path.with_file_name("b.dsl"), "scene b mode=2d\n").unwrap();
        state.step_once();
        assert_eq!(state.camera.mode, SceneMode::D2);
        state.reload_scene_from_disk();
        assert_eq!(state.camera, before);

        state.step_once();
        std::fs::write(&path, "scene a mode=2d\n").unwrap();
        state.reload_scene_from_disk();
        assert_eq!(state.camera.mode, SceneMode::D2);
    }

    #[test]
    fn play_reports_a_goto_that_cannot_happen() {
        let dir = scene_dir("goto-bad");
        let a = dir.join("a.dsl");
        std::fs::write(&a, "scene a mode=2d\non start -> goto(nada)\n").unwrap();
        let mut state = StudioApp::new(Some(a)).state;
        state.play_pause();
        state.advance_play(FIXED_DT * 1.5);
        assert_eq!(state.session.world().config.name, "a");
        assert!(
            state
                .scene_status
                .starts_with("No se pudo ir a la escena nada"),
            "{}",
            state.scene_status
        );

        // A scene without a file cannot reach the others.
        let mut state = StudioApp::new(None).state;
        state.scene_path = None;
        state.folder = None;
        state.session.apply("on start -> goto(b)").unwrap();
        state.play_pause();
        state.advance_play(FIXED_DT * 1.5);
        assert!(
            state.scene_status.contains("Guarda la escena"),
            "{}",
            state.scene_status
        );
    }

    #[test]
    fn play_game_starts_from_the_start_scene() {
        let dir = scene_dir("probar");
        let a = dir.join("a.dsl");
        std::fs::write(&a, "scene a mode=2d\n").unwrap();
        std::fs::write(dir.join("b.dsl"), "scene b mode=3d\n").unwrap();
        std::fs::write(dir.join("proyecto.orbit"), "game J start=b\n").unwrap();
        let mut state = StudioApp::new(Some(a.clone())).state;
        assert!(state.folder.as_ref().unwrap().source.project().is_some());
        state.play_game();
        assert!(state.playing);
        assert_eq!(state.session.world().config.name, "b");
        assert_eq!(state.session.scene_to_save().config.name, "a");
        assert_eq!(state.scene_path.as_deref(), Some(a.as_path()));
        assert_eq!(state.camera.mode, SceneMode::D3);
        state.reset();
        assert_eq!(state.session.world().config.name, "a");

        // A start scene that does not exist says so and leaves the scene alone.
        std::fs::write(dir.join("proyecto.orbit"), "game J start=zz\n").unwrap();
        state.refresh_folder();
        state.play_game();
        assert!(!state.playing && !state.session.is_play_session());
        assert!(state.scene_status.contains("zz"), "{}", state.scene_status);
    }

    #[test]
    fn tabs_in_order() {
        let labels: Vec<&str> = Tab::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(labels, ["Escena", "Elementos", "Ideas", "Agentes", "Ayuda"]);
    }

    #[test]
    fn toolbar_actions_wait_for_the_assistant() {
        let dir = scene_dir("busy");
        let first = dir.join("primera.dsl");
        let second = dir.join("segunda.dsl");
        std::fs::write(&first, "scene a mode=2d\ne uno @rect(1,1) at(0,0)\n").unwrap();
        std::fs::write(&second, "scene b mode=2d\ne dos @rect(1,1) at(0,0)\n").unwrap();
        let mut state = StudioApp::new(Some(first.clone())).state;
        state.session.apply("e extra @rect(1,1) at(2,0)").unwrap();

        let (server, conn) = crate::assistant::panel::tests::slow_connection("a");
        state
            .assistant
            .send("hola", &conn, None, &mut state.session)
            .unwrap();
        assert!(state.assistant.is_busy());

        state.play_pause();
        state.step_once();
        assert!(!state.playing && !state.session.is_play_session());
        assert!(state.scene_status.contains("asistente"));

        state.scene_status.clear();
        assert!(!state.open_scene(second.clone()));
        state.reload_scene_from_disk();
        state.undo();
        state.toggle_mode();
        state.show_open_dialog();
        assert_eq!(state.scene_path.as_deref(), Some(first.as_path()));
        assert!(state.open_dialog.is_none());
        assert_eq!(state.session.world().config.mode, SceneMode::D2);
        assert!(state
            .session
            .world()
            .entities
            .iter()
            .any(|e| e.id == "extra"));
        assert!(state.scene_status.contains("asistente"));

        state.assistant.stop(&mut state.session);
        assert!(state.open_scene(second));
        assert!(
            state.assistant.chat().is_empty(),
            "another scene starts a new conversation"
        );
        drop(server);
    }

    #[test]
    fn missing_assets_label_cases() {
        assert_eq!(missing_assets_label(&[]), None);
        assert_eq!(
            missing_assets_label(&["a.png".to_string()]).as_deref(),
            Some("⚠ Falta assets/a.png")
        );
        assert_eq!(
            missing_assets_label(&["a.png".to_string(), "b.png".to_string()]).as_deref(),
            Some("⚠ Faltan 2 archivos (assets/a.png, …)")
        );
    }

    #[test]
    fn focused_button_reacts_to_space_without_swallow() {
        // Documents the egui behavior the fix guards against.
        assert_eq!(press_on_focused_button(Key::Space, false), (true, true));
    }

    #[test]
    fn space_during_play_does_not_activate_focused_button() {
        let (clicked, down) = press_on_focused_button(Key::Space, true);
        assert!(
            !clicked,
            "Space must not press the focused button while playing"
        );
        assert!(down, "the controller still sees Space held down");
        assert!(!press_on_focused_button(Key::Enter, true).0);
    }

    #[test]
    fn save_writes_library_and_reopen_matches() {
        let dir = scene_dir("libsave");
        let a = dir.join("a.dsl");
        std::fs::write(&a, "scene a mode=2d bg=#121218\ndef moneda @circle(0.3)\n").unwrap();
        let mut state = StudioApp::new(Some(a.clone())).state;
        state.session.apply("share moneda").unwrap();
        state.save_to(a.clone());
        assert_eq!(
            std::fs::read_to_string(dir.join("elementos.dsl")).unwrap(),
            "def moneda @circle(0.3)\n"
        );
        let saved = state.session.scene_to_save().clone();
        assert!(state.open_scene(a.clone()));
        assert_eq!(state.session.world(), &saved);
        assert_eq!(state.folder.as_ref().unwrap().shared.len(), 1);
    }

    #[test]
    fn sharing_in_english_names_the_file_in_english_and_keeps_an_existing_one() {
        crate::i18n::set_lang(Lang::En);
        let scene = "scene a mode=2d\ndef coin @circle(0.3)\n";
        // (file the game already has, its text, where the coin goes)
        for (name, old, text, expected) in [
            ("en-new", None, "", "elements.dsl"),
            (
                "en-old",
                Some("elementos.dsl"),
                "def key @rect(1,1)\n",
                "elementos.dsl",
            ),
            (
                "en-has",
                Some("elements.dsl"),
                "def key @rect(1,1)\n",
                "elements.dsl",
            ),
            (
                "en-scene",
                Some("elements.dsl"),
                "scene elements\n",
                "elementos.dsl",
            ),
        ] {
            let dir = scene_dir(name);
            let a = dir.join("a.dsl");
            std::fs::write(&a, scene).unwrap();
            if let Some(old) = old {
                std::fs::write(dir.join(old), text).unwrap();
            }
            let mut state = StudioApp::new(Some(a.clone())).state;
            state.session.apply("share coin").unwrap();
            state.save_to(a.clone());
            assert!(
                state.scene_status.starts_with("Saved"),
                "{}",
                state.scene_status
            );
            let saved = std::fs::read_to_string(dir.join(expected)).unwrap();
            assert!(saved.contains("def coin"), "{name}: {saved}");
            assert_eq!(
                saved.contains("def key"),
                text.contains("def key"),
                "{name}"
            );
            assert!(std::fs::read_to_string(&a)
                .unwrap()
                .contains(&format!("use {expected}")));
            assert!(state.open_scene(a), "{name}: {}", state.scene_status);
            assert!(!state.folder.as_ref().unwrap().shared.is_empty(), "{name}");
        }
    }

    #[test]
    fn a_scene_saved_into_a_game_uses_its_shared_file() {
        // The game got its file after the scene shared an element, or the scene had no folder.
        for (lang, theirs, ours) in [
            (Lang::En, "elementos.dsl", "elements.dsl"),
            (Lang::Es, "elements.dsl", "elementos.dsl"),
        ] {
            crate::i18n::set_lang(lang);
            let dir = scene_dir(&format!("into-{theirs}"));
            let mut state = StudioApp::new(None).state;
            state
                .session
                .apply("def coin @circle(0.3)\nshare coin")
                .unwrap();
            std::fs::write(dir.join(theirs), "def key @rect(1,1)\n").unwrap();
            let a = dir.join("a.dsl");
            for _ in 0..2 {
                state.save_to(a.clone());
                let saved = std::fs::read_to_string(dir.join(theirs)).unwrap();
                assert!(saved.contains("def key") && saved.contains("def coin"));
                assert!(!dir.join(ours).exists());
            }
            assert!(state.open_scene(a), "{}", state.scene_status);
        }
        // A scene that takes the name itself.
        crate::i18n::set_lang(Lang::En);
        let dir = scene_dir("named-elements");
        let mut state = StudioApp::new(None).state;
        state
            .session
            .apply("def coin @circle(0.3)\nshare coin")
            .unwrap();
        state.save_to(dir.join("elements.dsl"));
        assert!(state.open_scene(dir.join("elements.dsl")));
        assert!(state.session.world().element("coin").unwrap().shared);
    }

    #[test]
    fn save_error_for_a_clashing_element_gives_advice() {
        let path = Path::new("a.dsl");
        let text = save_error_text(
            path,
            "element 'llave' is already in elementos.dsl: share it (share llave) to replace that one, or rename it",
        );
        assert!(text.contains("«llave»"), "{text}");
        assert!(text.contains("compártelo"), "{text}");
        assert!(save_error_text(path, "disk full").contains("disk full"));
    }

    #[test]
    fn play_saves_and_loads() {
        let dir = scene_dir("save-load");
        let a = dir.join("a.dsl");
        std::fs::write(
            &a,
            "scene a mode=2d\non timer(0.1) -> save\non timer(0.5) -> load\n",
        )
        .unwrap();
        let mut state = StudioApp::new(Some(a.clone())).state;
        state.play_pause();
        for _ in 0..40 {
            state.advance_play(FIXED_DT);
        }
        assert!(
            state.scene_status.starts_with("Partida cargada"),
            "{}",
            state.scene_status
        );
        assert_eq!(state.saves.slots(), ["1"]);

        // Reset restores the pre-Play scene and keeps saved games intact.
        state.reset();
        assert_eq!(state.session.world().config.name, "a");
        assert_eq!(state.session.world().tick, 0);
        assert_eq!(state.saves.slots(), ["1"]);
    }

    #[test]
    fn play_keeps_scene_after_pause_and_step() {
        let dir = scene_dir("pause-step");
        let a = dir.join("a.dsl");
        std::fs::write(&a, "scene a mode=2d\non start -> goto(b)\n").unwrap();
        std::fs::write(dir.join("b.dsl"), "scene b mode=2d\non start -> save\n").unwrap();

        let mut state = StudioApp::new(Some(a)).state;
        state.play_pause();
        state.advance_play(FIXED_DT * 1.5);
        assert_eq!(state.session.world().config.name, "b");
        assert_eq!(state.session.world().logic.scene.as_deref(), Some("b"));

        // Pause and resume must not overwrite logic.scene with the open scene.
        state.play_pause();
        assert!(!state.playing);
        state.play_pause();
        assert!(state.playing);
        assert_eq!(state.session.world().logic.scene.as_deref(), Some("b"));

        // Stepping once runs b's `on start -> save` while keeping logic.scene == Some("b").
        state.step_once();
        assert_eq!(state.session.world().logic.scene.as_deref(), Some("b"));
        let saved = state
            .saves
            .read("1")
            .unwrap()
            .expect("slot 1 should be saved");
        assert_eq!(motor_core::save_scene_of(&saved), Ok("b".to_string()));
    }

    /// A rule about something already destroyed does nothing: no message for the player.
    #[test]
    fn play_says_nothing_about_other_failed_actions() {
        let mut state = StudioApp::new(None).state;
        state
            .session
            .apply("e x @box(1,1,1) at(0,9,0)\non start -> destroy(x), hurt(x)")
            .unwrap();
        let before = state.scene_status.clone();
        state.step_once();
        let events = &state.session.world().events;
        assert!(
            events
                .iter()
                .any(|e| matches!(e, SimEvent::ActionFailed { .. })),
            "{events:?}"
        );
        assert_eq!(state.scene_status, before);
    }

    #[test]
    fn play_without_file_cannot_save() {
        let mut state = StudioApp::new(None).state;
        state.scene_path = None;
        state.refresh_folder();
        state.session.apply("on start -> save").unwrap();
        state.step_once();
        assert!(
            state
                .scene_status
                .contains("Guarda la escena para poder guardar la partida"),
            "{}",
            state.scene_status
        );
    }

    #[test]
    fn play_with_bad_file_name_asks_to_rename() {
        let dir = scene_dir("bad-name");
        let a = dir.join("nivel 1.dsl");
        std::fs::write(&a, "scene a mode=2d\non start -> save\n").unwrap();
        let mut state = StudioApp::new(Some(a)).state;
        state.step_once();
        assert!(
            state.scene_status.contains("Cambia el nombre del archivo"),
            "{}",
            state.scene_status
        );
    }

    #[test]
    fn saving_the_scene_during_play_lets_the_game_save() {
        let dir = scene_dir("save-during-play");
        let mut state = StudioApp::new(None).state;
        state.session.apply("on timer(0.05) -> save").unwrap();
        state.step_once();
        state.save_to(dir.join("escena.dsl"));
        for _ in 0..5 {
            state.step_once();
        }
        assert_eq!(
            state.scene_status, "Partida guardada (ranura 1)",
            "{}",
            state.scene_status
        );
    }

    #[test]
    fn play_save_load_messages_dirty_autosave_and_clear() {
        let dir = scene_dir("save-msgs");
        let a = dir.join("a.dsl");
        std::fs::write(
            &a,
            "scene a mode=2d\non start -> load\non timer(0.1) -> save\non timer(0.2) -> goto(b)\n",
        )
        .unwrap();
        std::fs::write(dir.join("b.dsl"), "scene b mode=3d\n").unwrap();
        std::fs::write(dir.join(PROJECT_FILE), "game J start=a autosave\n").unwrap();

        let mut state = StudioApp::new(Some(a)).state;
        // Missing save on load reports clearly.
        state.step_once();
        assert_eq!(
            state.scene_status,
            "No hay ninguna partida guardada en la ranura 1"
        );

        // Unsaved edits warn on save.
        state.reset();
        state.session.apply("e extra @rect(1,1) at(2,0)").unwrap();
        state.play_pause();
        for _ in 0..6 {
            state.advance_play(FIXED_DT);
        }
        assert!(
            state
                .scene_status
                .starts_with("Partida guardada (ranura 1)"),
            "{}",
            state.scene_status
        );
        assert!(
            state.scene_status.contains(
                "(con la escena guardada en disco: guarda para incluir tus últimos cambios)"
            ),
            "{}",
            state.scene_status
        );

        // Entering b triggers autosave ("auto") and matches 3D camera.
        for _ in 0..6 {
            state.advance_play(FIXED_DT);
        }
        assert_eq!(state.session.world().config.name, "b");
        assert_eq!(state.camera.mode, SceneMode::D3);
        assert_eq!(state.saves.slots(), ["1", "auto"]);
        assert_eq!(state.saved_slots, ["1", "auto"]);

        // Clearing saves removes both and reports the count.
        state.clear_saves();
        assert_eq!(state.scene_status, "Se borraron 2 partidas guardadas");
        assert!(state.saves.slots().is_empty());
        assert!(state.saved_slots.is_empty());

        // Broken save file reports load error cleanly.
        state.reset();
        state.saves.write("1", "basura").unwrap();
        state.step_once();
        assert!(
            state
                .scene_status
                .starts_with("No se pudo cargar la partida:"),
            "{}",
            state.scene_status
        );
    }

    #[test]
    fn play_game_sets_start_scene_and_matches_camera_on_load() {
        let dir = scene_dir("probar-save");
        let a = dir.join("a.dsl");
        std::fs::write(&a, "scene a mode=2d\n").unwrap();
        std::fs::write(dir.join("b.dsl"), "scene b mode=3d\non start -> save\n").unwrap();
        std::fs::write(dir.join("c.dsl"), "scene c mode=2d\non start -> load\n").unwrap();
        std::fs::write(dir.join(PROJECT_FILE), "game J start=b\n").unwrap();

        let mut state = StudioApp::new(Some(a)).state;
        state.play_game();
        assert_eq!(state.session.world().logic.scene.as_deref(), Some("b"));
        state.advance_play(FIXED_DT * 1.5);
        let saved = state.saves.read("1").unwrap().unwrap();
        assert_eq!(motor_core::save_scene_of(&saved), Ok("b".to_string()));

        // Loading a 3D save from a 2D scene switches the camera to 3D.
        state.reset();
        assert!(state.open_scene(dir.join("c.dsl")));
        state.saves.write("1", &saved).unwrap();
        assert_eq!(state.camera.mode, SceneMode::D2);
        state.step_once();
        assert_eq!(state.session.world().config.name, "b");
        assert_eq!(state.camera.mode, SceneMode::D3);
        assert_eq!(state.scene_status, "Partida cargada (ranura 1, escena b)");
    }

    #[test]
    fn save_load_ui_texts_render_with_egui_font() {
        let dir = scene_dir("ui-glyphs");
        let a = dir.join("a.dsl");
        std::fs::write(&a, "scene a mode=2d\n").unwrap();
        std::fs::write(dir.join(PROJECT_FILE), "game J start=a autosave\n").unwrap();
        let folder = FolderView::read(DirSource::open(&dir).unwrap());
        let world = parse_dsl("scene a mode=2d\n").unwrap();
        let saved = vec!["1".to_string(), "auto".to_string()];

        let texts = [
            "Partida guardada (ranura 1)",
            "Partida cargada (ranura 1, escena nivel2)",
            "Partida cargada (ranura 1, escena nivel2; se omitió 1 dato que ya no está en la escena)",
            "Partida cargada (ranura 1, escena nivel2; se omitieron 2 datos que ya no están en la escena)",
            "No hay ninguna partida guardada en la ranura 1",
            "No se pudo guardar la partida: fallo",
            "No se pudo cargar la partida: fallo",
            "(con la escena guardada en disco: guarda para incluir tus últimos cambios)",
            "Guarda la escena para poder guardar la partida",
            "Guarda la escena para poder cargar la partida",
            "Cambia el nombre del archivo de la escena (solo letras sin acentos, números, _ o -) para poder guardar la partida",
            "Guardar la partida al cambiar de escena",
            "Partidas guardadas: 1, auto",
            "Todavía no hay partidas guardadas",
            "Borrar partidas guardadas",
            "No había partidas guardadas",
            "Se borró 1 partida guardada",
            "Se borraron 2 partidas guardadas",
            "Ahora en la escena nivel2 · Partida guardada (ranura auto)",
            "▶ Play y ▶ Probar juego · ⟲ Reset · «Escenas del juego»",
            "cambiar de cámara",
            "temblar la cámara",
            "cambiar a la cámara faro",
            "cambiar a la cámara faro en 2 s",
            "temblar la cámara 0.3 s",
            "Elige una cámara",
            "0 = corte directo; más de 0 = transición suave en segundos",
            "Importa un sonido .ogg o .wav en la pestaña Elementos",
            "No hay sonidos en assets/",
            "Música · ▶ Escuchar · ⏸ Parar · volumen 50 %",
            "Sonidos · Al saltar · Al caer al suelo · Al perder vida",
            "Al empezar: reproducir a.wav (50 %)",
            "Elige un sonido",
            "empezar de nuevo",
            "salir del juego",
            "El juego empezó de nuevo",
            "El juego se cerró (acción «salir del juego»)",
        ];

        for with_theme in [false, true] {
            let ctx = egui::Context::default();
            if with_theme {
                theme::apply(&ctx);
            }
            let mut status = String::new();
            let _ = ctx.run(Default::default(), |ctx| {
                let font = egui::FontId::proportional(14.0);
                ctx.fonts(|f| {
                    for text in texts {
                        assert!(
                            f.has_glyphs(&font, text),
                            "missing glyph in {text:?} (with_theme={with_theme})"
                        );
                    }
                });
                egui::CentralPanel::default().show(ctx, |ui| {
                    crate::project_panel::ui(
                        ui,
                        &world,
                        Some(&folder),
                        Some("a"),
                        &saved,
                        &mut status,
                    );
                    crate::help_tab::ui(ui);
                });
            });
        }
    }

    #[test]
    fn scene_tab_finds_models_and_counts_one_entity() {
        let dir = scene_dir("first-look");
        let a = dir.join("a.dsl");
        std::fs::write(&a, "scene a mode=2d\ne hero @rect(1,1) at(0,0)\n").unwrap();
        std::fs::create_dir(dir.join("assets")).unwrap();
        std::fs::write(dir.join("assets/boat.glb"), b"any").unwrap();
        crate::i18n::set_lang(Lang::En);
        let mut state = StudioApp::new(Some(a)).state;
        let frame = egui::Context::default().run(Default::default(), |ctx| {
            state.build_ui(ctx, egui::TextureId::default())
        });
        assert_eq!(state.assets.files().len(), 1);
        let mut found = Vec::new();
        frame
            .shapes
            .iter()
            .for_each(|s| texts(&s.shape, &mut found));
        assert!(found.iter().any(|t| t == "1 entity"), "{found:?}");
    }

    /// Every text of one frame.
    fn texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
            egui::Shape::Text(text) => out.push(text.galley.text().to_string()),
            _ => {}
        }
    }

    fn looks_spanish(text: &str) -> bool {
        const WORDS: [&str; 24] = [
            "de", "la", "el", "los", "las", "para", "con", "sin", "que", "un", "una", "al", "del",
            "en", "se", "por", "tu", "es", "guardar", "borrar", "escena", "cancelar", "jugador",
            "regla",
        ];
        text.contains(['á', 'é', 'í', 'ó', 'ú', 'ñ', '¿', '¡', '«'])
            || text
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| WORDS.contains(&w.to_lowercase().as_str()))
    }

    #[test]
    fn every_tab_is_fully_in_english() {
        let dir = scene_dir("english");
        let a = dir.join("a.dsl");
        std::fs::write(
            &a,
            "scene a mode=2d music=a.wav vol=0.5\nvar coins=0 max=3\ncam main follow=hero\ndef coin @circle(0.3) sfx(land=a.wav vol=0.5)\n\
             def hero @rect(1,1) +dyn +col +ctrl_basic +hp(3) sfx(jump=a.wav)\n\
             e hero :hero at(0,0)\ne c1 :coin at(1,0)\n\
             on start -> save, load, goto(b at=door)\non touch(hero :coin) -> destroy(other), add(coins 1)\n\
             on interact(hero +npc) -> hurt(self), heal(self 2), respawn\n\
             on var(coins>=3) -> win\non timer(5) -> lose\non every(2) -> spawn(:coin at(1,1))\n\
             on dead(hero) -> set(coins 0), p(hero -col), restart\non goal -> win, camera(main)\n\
             on hazard -> respawn(hero), camera(main 2), shake(0.3)\n\
             on oob -> respawn, sound(a.wav vol=0.5)\non press(jump) -> add(coins -1), quit\n",
        )
        .unwrap();
        std::fs::create_dir(dir.join("assets")).unwrap();
        std::fs::write(dir.join("assets/a.wav"), tone_wav()).unwrap();
        std::fs::write(dir.join("b.dsl"), "scene b mode=2d\n").unwrap();
        std::fs::write(
            dir.join(PROJECT_FILE),
            "game J start=a autosave\nkeep coins hp\n",
        )
        .unwrap();

        crate::i18n::set_lang(Lang::En);
        let mut state = StudioApp::new(Some(a)).state;
        assert_eq!(
            state.session.world().rules.len(),
            11,
            "{}",
            state.scene_status
        );
        state.selected = Some("hero".to_string());
        state.elements_tab.selected = Some("coin".to_string());
        state.assistant_open = true;
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        // Closed sections open too.
        ctx.memory_mut(|m| m.set_everything_is_visible(true));
        state.open_export_window();
        // The tabs, and last the list of projects.
        for tab in Tab::ALL.map(Some).into_iter().chain([None]) {
            match tab {
                Some(tab) => state.tab = tab,
                None => state.projects_screen = Some(ProjectsScreen::new(&state.projects)),
            }
            assert_english(&mut state, &ctx, &format!("{tab:?}"));
        }

        // What only 3D scenes show.
        let (mut state, _) = camera_scene("english-3d", "");
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        ctx.memory_mut(|m| m.set_everything_is_visible(true));
        assert_english(&mut state, &ctx, "3D cameras");
    }

    /// Draws Studio and checks that every text on screen can be drawn and is not in Spanish.
    fn assert_english(state: &mut StudioState, ctx: &egui::Context, tab: &str) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 4000.0),
            )),
            ..Default::default()
        };
        let mut found = Vec::new();
        // The first frame only measures.
        for _ in 0..2 {
            let frame = ctx.run(input.clone(), |ctx| {
                state.build_ui(ctx, egui::TextureId::default())
            });
            found.clear();
            frame
                .shapes
                .iter()
                .for_each(|s| texts(&s.shape, &mut found));
        }
        assert!(found.len() > 10, "{tab}: {found:?}");
        for text in found {
            ctx.fonts(|f| {
                let font = egui::FontId::proportional(14.0);
                assert!(
                    f.has_glyphs(&font, &text),
                    "{tab}: missing glyph in {text:?}"
                );
            });
            // The language menu names each language in itself.
            assert!(
                text == "Español" || !looks_spanish(&text),
                "{tab}: {text:?}"
            );
            if std::env::var_os("SHOW_TEXTS").is_some() {
                println!("{text}");
            }
        }
    }

    #[test]
    fn the_list_opens_games_and_comes_back() {
        let dir = scene_dir("list");
        let a = dir.join("a.dsl");
        std::fs::write(&a, "scene a mode=2d\n").unwrap();
        std::fs::write(dir.join("b.dsl"), "scene b mode=2d\n").unwrap();
        std::fs::write(dir.join(PROJECT_FILE), "game J start=a\n").unwrap();

        // With a file, straight to it.
        let mut state = StudioApp::new(Some(a.clone())).state;
        assert!(state.projects_screen.is_none());
        assert_eq!(state.projects.rows("").len(), 1);

        // Without one, the list; a scene that can't be read leaves it there, with the reason.
        let mut list = StudioApp::new(None).state;
        assert!(!list.open_scene(dir.join("nada.dsl")));
        assert!(!list.projects_screen.as_ref().unwrap().message.is_empty());
        list.show_open_dialog();
        assert!(list.open_scene(a.clone()));
        assert!(list.projects_screen.is_none());
        assert!(list.open_dialog.is_none(), "it was about the list");
        assert_eq!(list.projects.rows("").len(), 1);

        // Unsaved changes: it asks, and only leaves when told to.
        state.session.apply("e nueva @rect(1,1) at(0,0)").unwrap();
        state.leave_scene(Next::Projects);
        assert_eq!(state.pending_open, Some(Next::Projects));
        assert!(state.projects_screen.is_none());
        assert_eq!(state.scene_path.as_ref(), Some(&a));
        state.pending_open = None;
        state.save();
        state.leave_scene(Next::Projects);
        assert!(state.projects_screen.is_some());
        assert_eq!(state.scene_path, None);
        assert!(!state.session.is_dirty());
        assert!(std::fs::read_to_string(&a).unwrap().contains("nueva"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn exporting_saves_first_and_makes_the_game() {
        use std::time::Duration;
        let dir = scene_dir("export");
        let a = dir.join("a.dsl");
        let mut state = StudioApp::new(None).state;
        state.scene_path = None;
        state.open_export_window();
        assert!(state.export_window.is_none());
        assert!(
            state.save_dialog.is_some(),
            "a scene without a file is saved first"
        );

        std::fs::write(&a, "scene a mode=2d\n").unwrap();
        let players = dir.join("players");
        for file in ["motor-player", "LICENSES.txt"] {
            std::fs::create_dir_all(players.join("linux")).unwrap();
            std::fs::write(players.join("linux").join(file), "x").unwrap();
        }
        let mut state = StudioApp::new(Some(a.clone())).state;
        state.open_export_window();
        assert!(state.open_scene(a.clone()));
        assert!(state.export_window.is_none(), "it was about the other game");

        state.session.apply("e nueva @rect(1,1) at(0,0)").unwrap();
        state.open_export_window();
        let window = state.export_window.as_mut().unwrap();
        window.for_tests(motor_export::Target::Linux, players);
        state.scene_path = Some(dir.clone()); // a folder: it can't be saved there
        state.save_and_export(false);
        assert!(state.session.is_dirty());
        assert!(!dir.join("Juegos exportados").exists());

        state.scene_path = Some(a.clone());
        state.save_and_export(false);
        assert!(!state.session.is_dirty());
        assert!(std::fs::read_to_string(&a).unwrap().contains("nueva"));
        for _ in 0..500 {
            let window = state.export_window.as_mut().unwrap();
            window.poll();
            if let Some(result) = &window.result {
                let done = result.as_ref().unwrap();
                assert_eq!(done.zip, dir.join("Juegos exportados").join("a-Linux.zip"));
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the export never ended");
    }
}
