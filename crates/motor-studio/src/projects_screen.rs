//! The list of projects: what Studio shows when it opens without a file.

use std::path::{Path, PathBuf};

use egui::{Align, Key, Layout, RichText, Sense, UiBuilder, WidgetInfo, WidgetType};
use motor_core::project::DirSource;
use motor_core::{SceneMode, PROJECT_FILE};

use crate::asset_library::FilePicker;
use crate::i18n::{t, tf};
use crate::project_panel::{create_scene, game_name};
use crate::projects::{canonical, now, Entry, Projects, Search};
use crate::theme;

/// What the screen asks Studio to do.
#[derive(Debug, PartialEq)]
pub enum ProjectsAction {
    /// Open this scene.
    Open(PathBuf),
    /// Show the window to open any scene file.
    OpenFile,
    /// Go to the editor with the demo scene.
    Demo,
}

#[derive(Clone, Copy, PartialEq)]
enum Picking {
    AddFolder,
    NewGameFolder,
}

/// The "New project" window.
struct NewGame {
    name: String,
    mode: SceneMode,
    folder: Option<PathBuf>,
    problem: Option<String>,
}

pub struct ProjectsScreen {
    query: String,
    selected: Option<PathBuf>,
    search: Option<Search>,
    new_game: Option<NewGame>,
    picker: FilePicker,
    picking: Picking,
    /// The folder of the examples that came with Studio and its scenes, by name.
    examples: Option<(PathBuf, Vec<(String, PathBuf)>)>,
    /// What went wrong or was just done.
    pub message: String,
    first_frame: bool,
}

impl ProjectsScreen {
    pub fn new(projects: &Projects) -> Self {
        Self {
            query: String::new(),
            selected: None,
            search: Some(projects.search(false)),
            new_game: None,
            picker: FilePicker::default(),
            picking: Picking::AddFolder,
            examples: crate::workdir::examples()
                .and_then(|d| canonical(&d))
                .map(|dir| {
                    let scenes = example_scenes(&dir);
                    (dir, scenes)
                }),
            message: String::new(),
            first_frame: true,
        }
    }

    fn poll(&mut self, projects: &mut Projects) {
        if self.search.as_ref().is_some_and(|s| !projects.take(s)) {
            self.search = None;
        }
        let Some(dir) = self.picker.poll().and_then(|f| f.into_iter().next()) else {
            return;
        };
        match self.picking {
            Picking::NewGameFolder => {
                if let Some(new) = &mut self.new_game {
                    new.folder = Some(dir);
                }
            }
            Picking::AddFolder => {
                self.message = if projects.add_folder(&dir) {
                    tf!("Added: {}", "Agregada: {}", dir.display())
                } else {
                    self.search = Some(projects.search(true));
                    tf!(
                        "Looking for projects in {}. If one is missing, open one of its scenes with Open scene…",
                        "Buscando proyectos en {}. Si falta alguno, abre una de sus escenas con Abrir escena…",
                        dir.display()
                    )
                };
            }
        }
    }

    pub fn ui(&mut self, ctx: &egui::Context, projects: &mut Projects) -> Option<ProjectsAction> {
        self.poll(projects);
        let mut action = None;
        egui::TopBottomPanel::bottom("projects_status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.search.is_some() {
                    ui.spinner();
                    ui.label(t("Looking for projects…", "Buscando proyectos…"));
                }
                ui.label(&self.message);
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.new_game.is_some() {
                ui.disable();
            }
            action = self.top(ui, projects);
            ui.add_space(6.0);

            let examples = self.examples.as_ref().map(|(dir, _)| dir.clone());
            let rows: Vec<Entry> = projects
                .rows(&self.query)
                .into_iter()
                // The examples have their own section until they are opened.
                .filter(|e| {
                    e.opened.is_some() || examples.as_ref().is_none_or(|x| !e.path.starts_with(x))
                })
                .cloned()
                .collect();
            if !rows.iter().any(|e| Some(&e.path) == self.selected.as_ref()) {
                self.selected = rows.first().map(|e| e.path.clone());
            }
            let search_box = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text(t("Search by name or folder", "Buscar por nombre o carpeta"))
                    .desired_width(f32::INFINITY),
            );
            if std::mem::take(&mut self.first_frame) {
                search_box.request_focus();
            }
            let (enter, down) =
                ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::ArrowDown)));
            // From the search box, the arrow goes to the list and Enter opens what is selected.
            let mut open = enter && search_box.lost_focus() && self.new_game.is_none();
            let to_list = down && search_box.has_focus();
            ui.add_space(6.0);

            egui::TopBottomPanel::bottom("projects_buttons")
                .show_separator_line(false)
                .show_inside(ui, |ui| {
                    ui.add_space(6.0);
                    let row = rows
                        .iter()
                        .find(|e| Some(&e.path) == self.selected.as_ref());
                    ui.horizontal(|ui| {
                        let can_open = row.is_some_and(|e| !e.missing && !e.broken);
                        open |= ui
                            .add_enabled(can_open, egui::Button::new(t("Open", "Abrir")))
                            .clicked();
                        if ui
                            .add_enabled(
                                row.is_some(),
                                egui::Button::new(t("Remove from the list", "Quitar de la lista")),
                            )
                            .on_hover_text(t(
                                "Only hides it here: its files are not deleted",
                                "Solo la oculta aquí: no borra sus archivos",
                            ))
                            .clicked()
                        {
                            if let Some(e) = row {
                                projects.remove(&e.path);
                                self.message = tf!(
                                    "{} is no longer in the list. Its files are still in {}",
                                    "{} ya no está en la lista. Sus archivos siguen en {}",
                                    e.name,
                                    e.path.display()
                                );
                                if e.missing {
                                    self.message = tf!(
                                        "{} is no longer in the list",
                                        "{} ya no está en la lista",
                                        e.name
                                    );
                                }
                            }
                        }
                    });
                    if let Some(scene) = self.examples_ui(ui) {
                        action = Some(ProjectsAction::Open(scene));
                    }
                });

            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    if rows.is_empty() {
                        self.empty(ui);
                    }
                    for e in &rows {
                        let selected = self.selected.as_ref() == Some(&e.path);
                        let resp = row_ui(ui, e, selected);
                        if to_list && selected {
                            resp.request_focus();
                        }
                        if resp.gained_focus() {
                            resp.scroll_to_me(None);
                        }
                        if resp.clicked() || resp.gained_focus() {
                            self.selected = Some(e.path.clone());
                            resp.request_focus();
                        }
                        // egui also calls Enter and Space on the focused row a click.
                        if resp.double_clicked() || (enter && resp.has_focus()) {
                            open = true;
                        }
                    }
                });
            if open {
                let row = rows
                    .iter()
                    .find(|e| Some(&e.path) == self.selected.as_ref());
                match row.map(|e| start_scene(&e.path)) {
                    Some(Ok(scene)) => action = Some(ProjectsAction::Open(scene)),
                    Some(Err(e)) => self.message = e,
                    None => {}
                }
            }
        });
        if let Some(scene) = self.new_game_window(ctx) {
            action = Some(ProjectsAction::Open(scene));
        }
        action
    }

    fn top(&mut self, ui: &mut egui::Ui, projects: &mut Projects) -> Option<ProjectsAction> {
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button(t("New project…", "Nuevo proyecto…")).clicked() {
                self.new_game = Some(NewGame {
                    name: String::new(),
                    mode: SceneMode::D2,
                    folder: crate::workdir::work_dir(),
                    problem: None,
                });
            }
            if ui
                .button(t("Open scene…", "Abrir escena…"))
                .on_hover_text(t(
                    "Any scene file (.dsl), even if it is not in a project",
                    "Cualquier archivo de escena (.dsl), aunque no esté en un proyecto",
                ))
                .clicked()
            {
                action = Some(ProjectsAction::OpenFile);
            }
            if ui
                .add_enabled(
                    !self.picker.is_open(),
                    egui::Button::new(t("Add folder…", "Agregar carpeta…")),
                )
                .on_hover_text(t(
                    "A project's folder, or one with projects inside",
                    "La carpeta de un proyecto, o una que tenga proyectos dentro",
                ))
                .clicked()
            {
                self.picking = Picking::AddFolder;
                self.picker.open_folder();
            }
            if ui
                .add_enabled(
                    self.search.is_none(),
                    egui::Button::new(t("Search again", "Volver a buscar")),
                )
                .on_hover_text(t(
                    "Looks for projects in your folder and your disks. Nothing leaves this computer.",
                    "Busca proyectos en tu carpeta personal y tus discos. Nada sale de esta computadora.",
                ))
                .clicked()
            {
                self.message.clear();
                self.search = Some(projects.search(true));
            }
            if ui
                .button(t("Demo scene", "Escena de demostración"))
                .clicked()
            {
                action = Some(ProjectsAction::Demo);
            }
        });
        if cfg!(target_os = "macos") && !projects.everywhere() {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(t("Search in more places", "Buscar en más lugares"))
                    .clicked()
                {
                    projects.search_everywhere();
                    self.search = Some(projects.search(true));
                }
                ui.label(
                    RichText::new(t(
                        "Desktop, Documents, Downloads and external disks. macOS will ask for your permission.",
                        "Escritorio, Documentos, Descargas y discos externos. macOS te pedirá permiso.",
                    ))
                    .weak(),
                );
            });
        }
        action
    }

    fn empty(&self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.label(
            RichText::new(if !self.query.trim().is_empty() {
                t(
                    "No project has that name or folder.",
                    "Ningún proyecto tiene ese nombre o carpeta.",
                )
            } else if self.search.is_some() {
                t(
                    "Projects will appear here as they are found.",
                    "Los proyectos aparecerán aquí a medida que se encuentren.",
                )
            } else {
                t(
                    "There are no projects yet. Create one with New project… or try an example.",
                    "Todavía no hay proyectos. Crea uno con Nuevo proyecto… o prueba un ejemplo.",
                )
            })
            .weak(),
        );
    }

    fn examples_ui(&self, ui: &mut egui::Ui) -> Option<PathBuf> {
        let (_, scenes) = self.examples.as_ref()?;
        let mut open = None;
        ui.add_space(4.0);
        ui.label(
            RichText::new(t(
                "Examples to try and change:",
                "Ejemplos para probar y cambiar:",
            ))
            .weak(),
        );
        ui.horizontal_wrapped(|ui| {
            for (name, scene) in scenes {
                if ui.button(name).clicked() {
                    open = Some(scene.clone());
                }
            }
        });
        open
    }

    /// Returns the first scene of the game that was created.
    fn new_game_window(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        let new = self.new_game.as_mut()?;
        let mut created = None;
        let mut close = false;
        egui::Window::new(t("New project", "Nuevo proyecto"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(480.0);
                let mut create = false;
                ui.horizontal(|ui| {
                    ui.label(t("Game name:", "Nombre del juego:"));
                    let resp = ui.text_edit_singleline(&mut new.name);
                    create = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                });
                ui.horizontal(|ui| {
                    ui.radio_value(&mut new.mode, SceneMode::D2, "2D");
                    ui.radio_value(&mut new.mode, SceneMode::D3, "3D");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Inside the folder:", "Dentro de la carpeta:"));
                    if let Some(folder) = &new.folder {
                        ui.label(folder.display().to_string());
                    }
                    if ui
                        .add_enabled(
                            !self.picker.is_open(),
                            egui::Button::new(t("Choose…", "Elegir…")),
                        )
                        .clicked()
                    {
                        self.picking = Picking::NewGameFolder;
                        self.picker.open_folder();
                    }
                });
                if let Some(problem) = &new.problem {
                    ui.colored_label(theme::DANGER, problem);
                }
                ui.horizontal(|ui| {
                    let ready = !new.name.trim().is_empty() && new.folder.is_some();
                    let button = egui::Button::new(t("Create", "Crear"));
                    create |= ui.add_enabled(ready, button).clicked();
                    if let (true, true, Some(folder)) = (create, ready, &new.folder) {
                        match create_game(folder, &new.name, new.mode) {
                            Ok(scene) => created = Some(scene),
                            Err(e) => new.problem = Some(e),
                        }
                    }
                    close = ui.button(t("Cancel", "Cancelar")).clicked();
                });
            });
        if close || created.is_some() {
            self.new_game = None;
        }
        created
    }
}

/// A project: name and date above, folder and problems below.
fn row_ui(ui: &mut egui::Ui, e: &Entry, selected: bool) -> egui::Response {
    let problem = if e.missing {
        Some(t(
            "The folder is not there: it was moved, deleted or its disk is not connected",
            "La carpeta no está: se movió, se borró o su disco no está conectado",
        ))
    } else if e.broken {
        Some(t(
            "Its proyecto.orbit file is damaged",
            "Su archivo proyecto.orbit está dañado",
        ))
    } else {
        None
    };
    ui.push_id(&e.path, |ui| {
        let size = egui::vec2(ui.available_width(), 46.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        resp.widget_info(|| {
            let text = format!(
                "{}, {}. {}",
                e.name,
                e.path.display(),
                problem.unwrap_or("")
            );
            WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, text)
        });
        let look = ui.style().interact_selectable(&resp, selected);
        if selected || resp.hovered() || resp.has_focus() {
            ui.painter().rect(
                rect,
                look.corner_radius,
                look.weak_bg_fill,
                look.bg_stroke,
                egui::StrokeKind::Inside,
            );
        }
        // Text that could be selected would take the clicks.
        let label = |ui: &mut egui::Ui, text: RichText| {
            ui.add(egui::Label::new(text).selectable(false).truncate());
        };
        let inside = rect.shrink2(egui::vec2(8.0, 4.0));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(inside));
        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
            if !e.missing {
                label(ui, RichText::new(when(e.modified, now())).weak());
            }
            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                label(ui, RichText::new(&e.name).strong());
                ui.horizontal(|ui| {
                    if let Some(problem) = problem {
                        ui.add(
                            egui::Label::new(RichText::new(problem).color(theme::WARNING))
                                .selectable(false),
                        );
                    }
                    label(ui, RichText::new(e.path.display().to_string()).weak());
                });
            });
        });
        resp
    })
    .inner
}

/// How long ago something changed; the date when it was over a month ago.
fn when(seconds: u64, now: u64) -> String {
    let minutes = now.saturating_sub(seconds) / 60;
    match minutes {
        0..=1 => t("now", "ahora").to_string(),
        2..=59 => tf!("{minutes} min ago", "hace {minutes} min"),
        60..=1439 => tf!("{} h ago", "hace {} h", minutes / 60),
        1440..=2879 => t("1 day ago", "hace 1 día").to_string(),
        2880..=43199 => tf!("{} days ago", "hace {} días", minutes / 1440),
        // shortcut: the date is UTC's, so it can be a day off, use a date library if it matters
        _ => date(seconds / 86400),
    }
}

/// `2026-12-25` for a number of days since 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn date(days: u64) -> String {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{day:02}")
}

/// The scene the game in `dir` starts in.
fn start_scene(dir: &Path) -> Result<PathBuf, String> {
    let source = DirSource::open(dir).map_err(|e| {
        tf!(
            "This project can't be opened, its {PROJECT_FILE} file has an error: {e}",
            "No se puede abrir este proyecto, su archivo {PROJECT_FILE} tiene un error: {e}"
        )
    })?;
    match source.project() {
        Some(p) => Ok(dir.join(format!("{}.dsl", p.start))),
        None => Err(tf!(
            "There is no longer a project in {}",
            "Ya no hay un proyecto en {}",
            dir.display()
        )),
    }
}

/// The scenes to open from the examples folder: where each game starts, and the loose scenes.
fn example_scenes(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut folders: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.push(dir.to_path_buf());
    for folder in folders {
        let Ok(source) = DirSource::open(&folder) else {
            continue;
        };
        if let Some(p) = source.project() {
            let scene = folder.join(format!("{}.dsl", p.start));
            found.push((p.name.replace('_', " "), scene));
            continue;
        }
        let scenes = source.scenes();
        for scene in &scenes {
            let name = if folder == dir || scenes.len() > 1 {
                scene.replace('_', " ")
            } else {
                game_name(&folder).replace('_', " ")
            };
            found.push((name, folder.join(format!("{scene}.dsl"))));
        }
    }
    // The two versions of Nova have the same name.
    let names: Vec<String> = found.iter().map(|(name, _)| name.clone()).collect();
    for (name, scene) in &mut found {
        if names.iter().filter(|n| *n == name).count() > 1 {
            let folder = scene.parent().and_then(Path::file_name);
            *name = format!("{name} ({})", folder.unwrap_or_default().to_string_lossy());
        }
    }
    found.sort();
    found
}

/// Creates the folder of a new game in `parent`, with an empty first scene.
fn create_game(parent: &Path, name: &str, mode: SceneMode) -> Result<PathBuf, String> {
    let dir = parent.join(motor_export::file_name(name));
    let failed = |e: std::io::Error| {
        tf!(
            "Could not create the folder {}: {e}",
            "No se pudo crear la carpeta {}: {e}",
            dir.display()
        )
    };
    std::fs::create_dir_all(parent).map_err(failed)?;
    std::fs::create_dir(&dir).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            tf!(
                "There is already a folder {}. Use another name.",
                "Ya existe la carpeta {}. Usa otro nombre.",
                dir.display()
            )
        } else {
            failed(e)
        }
    })?;
    create_scene(&dir, t("start", "inicio"), mode, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{set_lang, Lang};

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("orbit-screen-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        canonical(&dir).unwrap()
    }

    #[test]
    fn dates_are_easy_to_read() {
        let now = 1_800_000_000;
        let ago = |seconds: u64| when(now - seconds, now);
        assert_eq!(ago(30), "ahora");
        assert_eq!(ago(5 * 60), "hace 5 min");
        assert_eq!(ago(3 * 3600), "hace 3 h");
        assert_eq!(ago(30 * 3600), "hace 1 día");
        assert_eq!(ago(12 * 86400), "hace 12 días");
        assert_eq!(when(1_709_164_800, now), "2024-02-29");
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(when(now + 500, now), "ahora");
    }

    #[test]
    fn a_new_game_is_a_project_and_never_replaces_a_folder() {
        let root = temp("new");
        let scene = create_game(&root, "Mi juego", SceneMode::D2).unwrap();
        assert_eq!(scene, root.join("Mi juego").join("inicio.dsl"));
        assert_eq!(start_scene(&root.join("Mi juego")), Ok(scene.clone()));
        motor_core::read_scene_file(&scene).unwrap();
        let again = create_game(&root, "Mi juego", SceneMode::D3).unwrap_err();
        assert!(again.contains("Ya existe la carpeta"), "{again}");
        assert!(start_scene(&root).unwrap_err().contains("Ya no hay"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn examples_are_the_real_ones() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let scenes = example_scenes(&dir);
        let has = |name: &str, file: &str| {
            scenes
                .iter()
                .any(|(n, p)| n == name && p.ends_with(file) && p.is_file())
        };
        assert!(has("minigame", "minigame.dsl"), "{scenes:?}");
        assert!(has("sprites", "sprites/escena.dsl"), "{scenes:?}");
        assert!(has("monedas", "logica/monedas.dsl"), "{scenes:?}");
        assert!(scenes
            .iter()
            .any(|(_, p)| p.ends_with("nova-es/inicio.dsl")));
        assert!(!scenes.iter().any(|(_, p)| p.ends_with("elementos.dsl")));
    }

    fn frame(
        ctx: &egui::Context,
        screen: &mut ProjectsScreen,
        projects: &mut Projects,
        events: Vec<egui::Event>,
    ) -> Option<ProjectsAction> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 700.0),
            )),
            events,
            ..Default::default()
        };
        let mut action = None;
        let _ = ctx.run(input, |ctx| action = screen.ui(ctx, projects));
        action
    }

    fn key(key: Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn the_keyboard_searches_and_opens() {
        for lang in [Lang::Es, Lang::En] {
            set_lang(lang);
            let root = temp(if lang == Lang::Es { "keys" } else { "keys-en" });
            let mut projects = Projects::default();
            let one = create_game(&root, "Uno", SceneMode::D2).unwrap();
            let two = create_game(&root, "Dos", SceneMode::D2).unwrap();
            for scene in [&one, &two] {
                assert!(projects.add_folder(scene.parent().unwrap()));
            }
            let order: Vec<PathBuf> = projects.rows("").iter().map(|e| e.path.clone()).collect();
            let scene_of = |dir: &Path| start_scene(dir).unwrap();

            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut screen = ProjectsScreen::new(&projects);
            let mut press = |events| frame(&ctx, &mut screen, &mut projects, events);
            press(vec![]);
            press(vec![]);
            // Down to the list, down again to the second row, Enter.
            press(vec![key(Key::ArrowDown)]);
            press(vec![]);
            press(vec![key(Key::ArrowDown)]);
            press(vec![]);
            let open = press(vec![key(Key::Enter)]);
            assert_eq!(open, Some(ProjectsAction::Open(scene_of(&order[1]))));

            // The cursor starts in the search box: type and Enter.
            let ctx = egui::Context::default();
            theme::apply(&ctx);
            let mut screen = ProjectsScreen::new(&projects);
            let mut press = |events| frame(&ctx, &mut screen, &mut projects, events);
            press(vec![]);
            press(vec![egui::Event::Text("uno".into())]);
            press(vec![]);
            let open = press(vec![key(Key::Enter)]);
            assert_eq!(open, Some(ProjectsAction::Open(one)));
            std::fs::remove_dir_all(&root).unwrap();
        }
    }
}
