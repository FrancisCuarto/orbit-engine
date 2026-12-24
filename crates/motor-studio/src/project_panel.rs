//! "Escenas del juego": the scenes of the game's folder, its start scene and what carries
//! over between scenes. Changes here write `proyecto.orbit` at once; they are not scene edits
//! and are not undone with Deshacer.

use std::path::{Path, PathBuf};

use egui::RichText;
use motor_core::project::{DirSource, ProjectIssue, SceneSource};
use motor_core::{
    library_in, parse_library, parse_project, serialize_project, validate_scene_ref, ElementDef,
    Project, SceneMode, World, DEFAULT_LIBRARY, ENGLISH_LIBRARY, PROJECT_FILE,
};

use crate::i18n::{t, tf};
use crate::theme;

/// What the app has to do after the panel was used.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectAction {
    /// Open another scene (the app asks about unsaved changes first).
    Open(PathBuf),
    /// `proyecto.orbit` or the folder changed: read it again.
    Changed,
    /// Remove all saved games for this game.
    ClearSaves,
}

/// The game's folder as the panel shows it, read when it may have changed (not every frame).
#[derive(Debug, Clone)]
pub struct FolderView {
    pub source: DirSource,
    pub scenes: Vec<String>,
    pub issues: Vec<ProjectIssue>,
    /// The elements of the folder's shared elements file (empty when there is none or it is broken).
    pub shared: Vec<ElementDef>,
}

impl FolderView {
    pub fn read(source: DirSource) -> Self {
        let shared = library_in(source.dir())
            .and_then(|file| {
                let text = std::fs::read_to_string(source.dir().join(file)).ok()?;
                parse_library(file, &text).ok()
            })
            .unwrap_or_default();
        Self {
            scenes: source.scenes(),
            issues: motor_core::project::check_project(&source),
            shared,
            source,
        }
    }
}

/// The file for the shared elements of the game in `dir`: the one it has, or else a new one
/// named in Studio's language (unless a scene already has that name).
pub fn shared_file(dir: Option<&Path>) -> &'static str {
    let new = t(ENGLISH_LIBRARY, DEFAULT_LIBRARY);
    match dir {
        Some(dir) => library_in(dir).unwrap_or(if dir.join(new).exists() {
            DEFAULT_LIBRARY
        } else {
            new
        }),
        None => new,
    }
}

/// The other scenes of the folder that have copies of element `name` (sorted).
pub fn library_users(folder: &FolderView, current: Option<&str>, name: &str) -> Vec<String> {
    folder
        .scenes
        .iter()
        .filter(|s| Some(s.as_str()) != current)
        .filter(|s| {
            folder
                .source
                .load(s)
                .is_ok_and(|w| w.element_use_count(name) > 0)
        })
        .cloned()
        .collect()
}

/// A problem between scenes, said simply.
pub fn issue_text(i: &ProjectIssue) -> String {
    match i {
        ProjectIssue::MissingStart(s) => tf!(
            "The start scene {s} does not exist",
            "La escena de inicio {s} no existe"
        ),
        ProjectIssue::BrokenScene { scene, msg } => {
            tf!(
                "Scene {scene} has an error: {msg}",
                "La escena {scene} tiene un error: {msg}"
            )
        }
        ProjectIssue::MissingScene { from, to } => {
            tf!(
                "A rule in {from} goes to scene {to}, which does not exist",
                "Una regla de {from} va a la escena {to}, que no existe"
            )
        }
        ProjectIssue::MissingEntry { from, scene, at } => {
            tf!(
                "A rule in {from} goes to {scene} at {at}, but that scene has no {at}",
                "Una regla de {from} va a {scene} en {at}, pero esa escena no tiene {at}"
            )
        }
        ProjectIssue::UnusedKeep(k) => tf!(
            "No scene has the variable {k}",
            "Ninguna escena tiene la variable {k}"
        ),
    }
}

/// The text of a new, empty scene; `shared` is the game's shared elements file.
pub fn new_scene_text(name: &str, mode: SceneMode, shared: Option<&str>) -> String {
    let mode = match mode {
        SceneMode::D2 => "2d",
        SceneMode::D3 => "3d",
    };
    let use_line = shared.map_or(String::new(), |file| format!("use {file}\n"));
    format!("scene {name} mode={mode}\n{use_line}")
}

/// A game name from a folder name: spaces become `_`, other symbols are dropped.
pub fn game_name(dir: &Path) -> String {
    let name: String = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('_'),
            c if c.is_alphanumeric() || c == '_' || c == '-' => Some(c),
            _ => None,
        })
        .collect();
    if name.is_empty() {
        t("My_game", "Mi_juego").to_string()
    } else {
        name
    }
}

/// Creates `<name>.dsl` in `dir`, empty, in `mode`. Without a `proyecto.orbit`, creates one
/// whose start is `current` (the open scene) or else the new one.
pub fn create_scene(
    dir: &Path,
    name: &str,
    mode: SceneMode,
    current: Option<&str>,
) -> Result<PathBuf, String> {
    let name = validate_scene_ref(name.trim()).map_err(|_| {
        t(
            "The name can only have unaccented letters, numbers, _ and - (no spaces)",
            "El nombre solo puede tener letras sin acentos, números, _ y - (sin espacios)",
        )
        .to_string()
    })?;
    let path = dir.join(format!("{name}.dsl"));
    if path.exists() {
        return Err(tf!(
            "There is already a scene called {name}",
            "Ya existe una escena llamada {name}"
        ));
    }
    let shared = library_in(dir);
    std::fs::write(&path, new_scene_text(&name, mode, shared)).map_err(|e| {
        tf!(
            "Could not create {name}.dsl: {e}",
            "No se pudo crear {name}.dsl: {e}"
        )
    })?;
    if !dir.join(PROJECT_FILE).exists() {
        let p = Project {
            name: game_name(dir),
            start: current.unwrap_or(&name).to_string(),
            keep: Vec::new(),
            autosave: false,
        };
        write_project(dir, &p)?;
    }
    Ok(path)
}

fn read_project(dir: &Path) -> Result<Project, String> {
    let text = std::fs::read_to_string(dir.join(PROJECT_FILE)).map_err(|e| {
        tf!(
            "Could not read {PROJECT_FILE}: {e}",
            "No se pudo leer {PROJECT_FILE}: {e}"
        )
    })?;
    parse_project(&text).map_err(|e| {
        tf!(
            "{PROJECT_FILE} has an error: {e}",
            "{PROJECT_FILE} tiene un error: {e}"
        )
    })
}

fn write_project(dir: &Path, p: &Project) -> Result<(), String> {
    std::fs::write(dir.join(PROJECT_FILE), serialize_project(p)).map_err(|e| {
        tf!(
            "Could not save {PROJECT_FILE}: {e}",
            "No se pudo guardar {PROJECT_FILE}: {e}"
        )
    })
}

/// Makes `scene` the one the game starts in.
pub fn set_start(dir: &Path, scene: &str) -> Result<(), String> {
    let mut p = read_project(dir)?;
    p.start = scene.to_string();
    write_project(dir, &p)
}

/// Keeps (or stops keeping) `name` between scenes; `hp` is the player's health.
pub fn set_keep(dir: &Path, name: &str, on: bool) -> Result<(), String> {
    let mut p = read_project(dir)?;
    let has = p.keep.iter().any(|k| k == name);
    if on && !has {
        p.keep.push(name.to_string());
    } else if !on && has {
        p.keep.retain(|k| k != name);
    }
    write_project(dir, &p)
}

/// Turns automatic saving on scene change (`autosave` in `proyecto.orbit`) on or off.
pub fn set_autosave(dir: &Path, on: bool) -> Result<(), String> {
    let mut p = read_project(dir)?;
    p.autosave = on;
    write_project(dir, &p)
}

/// Summary line of the game's saved slots for "Escenas del juego".
pub fn saved_slots_text(saved: &[String]) -> String {
    if saved.is_empty() {
        t("No saved games yet", "Todavía no hay partidas guardadas").to_string()
    } else {
        tf!(
            "Saved games: {}",
            "Partidas guardadas: {}",
            saved.join(", ")
        )
    }
}

/// The panel. `current` is the open scene's name (its file name without `.dsl`).
pub fn ui(
    ui: &mut egui::Ui,
    world: &World,
    folder: Option<&FolderView>,
    current: Option<&str>,
    saved: &[String],
    status: &mut String,
) -> Option<ProjectAction> {
    let mut action = None;
    egui::CollapsingHeader::new(t("Game scenes", "Escenas del juego"))
        .default_open(true)
        .show(ui, |ui| {
            let Some(folder) = folder else {
                ui.label(
                    RichText::new(t("Save the scene to be able to add more scenes to the game.", "Guarda la escena para poder añadirle más escenas al juego."))
                        .weak(),
                );
                return;
            };
            let dir = folder.source.dir();
            let project = folder.source.project();
            let report = |r: Result<(), String>, status: &mut String| match r {
                Ok(()) => Some(ProjectAction::Changed),
                Err(e) => {
                    *status = e;
                    None
                }
            };

            if let Some(p) = project {
                ui.label(tf!("Game: {}", "Juego: {}", p.name.replace('_', " ")));
            } else if folder.scenes.len() <= 1 {
                ui.label(RichText::new(t("This game has a single scene.", "Este juego tiene una sola escena.")).weak());
            }

            for name in &folder.scenes {
                let is_start = project.is_some_and(|p| &p.start == name);
                let is_current = current == Some(name.as_str());
                let label = if is_start {
                    tf!("{name} (start)", "{name} (inicio)")
                } else {
                    name.clone()
                };
                let resp = ui
                    .selectable_label(is_current, label)
                    .on_hover_text(if is_current {
                        t("The scene you are editing", "La escena que estás editando")
                    } else {
                        t("Open this scene", "Abrir esta escena")
                    });
                if resp.clicked() && !is_current {
                    action = Some(ProjectAction::Open(dir.join(format!("{name}.dsl"))));
                }
            }

            if let (Some(p), Some(cur)) = (project, current) {
                if p.start != cur
                    && ui
                        .button(t("Use as start", "Usar como inicio"))
                        .on_hover_text(t("The game will start in this scene", "El juego empezará en esta escena"))
                        .clicked()
                {
                    action = report(set_start(dir, cur), status);
                }
            }

            if let Some(p) = project {
                ui.label(RichText::new(t("When the scene changes, keep:", "Al cambiar de escena se conserva:")).weak());
                let mut names: Vec<String> = world.vars.iter().map(|v| v.name.clone()).collect();
                for k in &p.keep {
                    if k != "hp" && !names.contains(k) {
                        names.push(k.clone());
                    }
                }
                for (name, label) in names
                    .iter()
                    .map(|n| (n.as_str(), n.clone()))
                    .chain([("hp", t("the player's health", "la vida del jugador").to_string())])
                {
                    let mut on = p.keep.iter().any(|k| k == name);
                    if ui.checkbox(&mut on, label).changed() {
                        action = report(set_keep(dir, name, on), status);
                    }
                }
                let mut autosave = p.autosave;
                if ui
                    .checkbox(&mut autosave, t("Save the game when the scene changes", "Guardar la partida al cambiar de escena"))
                    .on_hover_text(
                        t("Saves automatically in the auto slot each time you enter another scene", "Guarda automáticamente en la ranura auto cada vez que entras en otra escena"),
                    )
                    .changed()
                {
                    action = report(set_autosave(dir, autosave), status);
                }
            }

            for issue in &folder.issues {
                ui.colored_label(theme::WARNING, issue_text(issue));
            }

            let id = egui::Id::new("new_scene_name");
            let mut draft: Option<String> = ui.data(|d| d.get_temp(id));
            match &mut draft {
                None => {
                    if ui
                        .button(t("New scene…", "Nueva escena…"))
                        .on_hover_text(t("Another level, a room or an ending screen", "Otro nivel, una habitación o una pantalla final"))
                        .clicked()
                    {
                        draft = Some(String::new());
                    }
                }
                Some(text) => {
                    let mut done = false;
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(text)
                                .hint_text(t("level2", "nivel2"))
                                .desired_width(110.0),
                        );
                        if ui.button(t("Create", "Crear")).clicked() {
                            match create_scene(dir, text, world.config.mode, current) {
                                Ok(path) => {
                                    *status = tf!("New scene: {}", "Escena nueva: {}", path.display());
                                    action = Some(ProjectAction::Open(path));
                                    done = true;
                                }
                                Err(e) => *status = e,
                            }
                        }
                        if ui.button(t("Cancel", "Cancelar")).clicked() {
                            done = true;
                        }
                    });
                    if done {
                        draft = None;
                    }
                }
            }
            ui.data_mut(|d| match draft {
                Some(t) => d.insert_temp(id, t),
                None => d.remove::<String>(id),
            });

            ui.add_space(4.0);
            let slots_text = saved_slots_text(saved);
            if saved.is_empty() {
                ui.label(RichText::new(slots_text).weak());
            } else {
                ui.label(slots_text);
            }
            if ui
                .add_enabled(
                    !saved.is_empty(),
                    egui::Button::new(t("Delete saved games", "Borrar partidas guardadas")),
                )
                .on_hover_text(
                    t("Deletes this game's saved games so you can try it from scratch", "Borra las partidas guardadas de este juego para probarlo desde cero"),
                )
                .clicked()
            {
                action = Some(ProjectAction::ClearSaves);
            }
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::parse_dsl;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("orbit-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn issue_texts() {
        assert_eq!(
            issue_text(&ProjectIssue::MissingStart("menu".into())),
            "La escena de inicio menu no existe"
        );
        assert_eq!(
            issue_text(&ProjectIssue::MissingScene {
                from: "nivel1".into(),
                to: "nivel3".into()
            }),
            "Una regla de nivel1 va a la escena nivel3, que no existe"
        );
        assert_eq!(
            issue_text(&ProjectIssue::MissingEntry {
                from: "a".into(),
                scene: "b".into(),
                at: "puerta".into()
            }),
            "Una regla de a va a b en puerta, pero esa escena no tiene puerta"
        );
        assert_eq!(
            issue_text(&ProjectIssue::UnusedKeep("oro".into())),
            "Ninguna escena tiene la variable oro"
        );
        assert!(issue_text(&ProjectIssue::BrokenScene {
            scene: "x".into(),
            msg: "line 2".into()
        })
        .contains("La escena x tiene un error"));
    }

    #[test]
    fn new_scene_text_parses() {
        for mode in [SceneMode::D2, SceneMode::D3] {
            let w = parse_dsl(&new_scene_text("nivel2", mode, None)).unwrap();
            assert_eq!(w.config.name, "nivel2");
            assert_eq!(w.config.mode, mode);
        }
    }

    #[test]
    fn game_names_from_folders() {
        assert_eq!(
            game_name(Path::new("/x/La isla del faro")),
            "La_isla_del_faro"
        );
        assert_eq!(game_name(Path::new("/x/¿?")), "Mi_juego");
    }

    #[test]
    fn create_scene_makes_project_once() {
        let dir = temp_dir("create");
        std::fs::write(dir.join("nivel1.dsl"), "scene nivel1\n").unwrap();
        let path = create_scene(&dir, "nivel2", SceneMode::D3, Some("nivel1")).unwrap();
        assert_eq!(path, dir.join("nivel2.dsl"));
        let p = read_project(&dir).unwrap();
        assert_eq!(p.start, "nivel1");
        assert!(create_scene(&dir, "nivel2", SceneMode::D2, Some("nivel1"))
            .unwrap_err()
            .contains("Ya existe"));
        assert!(create_scene(&dir, "mi nivel", SceneMode::D2, None)
            .unwrap_err()
            .contains("sin espacios"));
        // The project is not overwritten by later scenes.
        set_start(&dir, "nivel2").unwrap();
        create_scene(&dir, "fin", SceneMode::D2, Some("nivel1")).unwrap();
        assert_eq!(read_project(&dir).unwrap().start, "nivel2");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_start_and_keep_roundtrip() {
        let dir = temp_dir("keep");
        std::fs::write(dir.join(PROJECT_FILE), "game J start=a\nkeep monedas\n").unwrap();
        set_keep(&dir, "hp", true).unwrap();
        set_keep(&dir, "monedas", true).unwrap();
        assert_eq!(read_project(&dir).unwrap().keep, ["monedas", "hp"]);
        set_keep(&dir, "monedas", false).unwrap();
        set_start(&dir, "b").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(PROJECT_FILE)).unwrap(),
            "game J start=b\nkeep hp\n"
        );
        std::fs::write(dir.join(PROJECT_FILE), "roto\n").unwrap();
        assert!(set_keep(&dir, "hp", true).unwrap_err().contains("error"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_autosave_roundtrip() {
        let dir = temp_dir("autosave");
        std::fs::write(dir.join(PROJECT_FILE), "game J start=a\nkeep monedas hp\n").unwrap();
        set_autosave(&dir, true).unwrap();
        let p = read_project(&dir).unwrap();
        assert!(p.autosave);
        assert_eq!(p.keep, ["monedas", "hp"]);
        assert_eq!(
            std::fs::read_to_string(dir.join(PROJECT_FILE)).unwrap(),
            "game J start=a autosave\nkeep monedas hp\n"
        );
        set_autosave(&dir, false).unwrap();
        let p = read_project(&dir).unwrap();
        assert!(!p.autosave);
        assert_eq!(p.keep, ["monedas", "hp"]);
        assert_eq!(
            std::fs::read_to_string(dir.join(PROJECT_FILE)).unwrap(),
            "game J start=a\nkeep monedas hp\n"
        );
        std::fs::write(dir.join(PROJECT_FILE), "roto\n").unwrap();
        assert!(set_autosave(&dir, true).unwrap_err().contains("error"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_slots_text_formats_slots() {
        assert_eq!(saved_slots_text(&[]), "Todavía no hay partidas guardadas");
        assert_eq!(
            saved_slots_text(&["1".to_string(), "auto".to_string()]),
            "Partidas guardadas: 1, auto"
        );
    }

    #[test]
    fn library_users_lists_other_scenes() {
        let dir = temp_dir("users");
        std::fs::write(dir.join("elementos.dsl"), "def moneda @circle(0.3)\n").unwrap();
        for (name, copy) in [("nivel1", true), ("nivel2", true), ("nivel3", false)] {
            let e = if copy { "e m :moneda at(0,0)\n" } else { "" };
            std::fs::write(
                dir.join(format!("{name}.dsl")),
                format!("scene {name}\nuse elementos.dsl\n{e}"),
            )
            .unwrap();
        }
        let folder = FolderView::read(DirSource::open(&dir).unwrap());
        assert_eq!(folder.scenes, ["nivel1", "nivel2", "nivel3"]);
        assert_eq!(folder.shared.len(), 1);
        assert_eq!(library_users(&folder, Some("nivel1"), "moneda"), ["nivel2"]);
        assert!(library_users(&folder, Some("nivel1"), "llave").is_empty());
    }

    #[test]
    fn new_scene_uses_library_when_present() {
        let dir = temp_dir("newlib");
        std::fs::write(dir.join("nivel1.dsl"), "scene nivel1\n").unwrap();
        let plain = create_scene(&dir, "a", SceneMode::D2, Some("nivel1")).unwrap();
        assert!(!std::fs::read_to_string(plain).unwrap().contains("use"));
        std::fs::write(dir.join("elementos.dsl"), "def moneda @circle(0.3)\n").unwrap();
        let path = create_scene(&dir, "b", SceneMode::D2, Some("nivel1")).unwrap();
        let w = motor_core::read_scene_file(&path).unwrap();
        assert!(w.element("moneda").unwrap().shared);
        std::fs::rename(dir.join("elementos.dsl"), dir.join("elements.dsl")).unwrap();
        let path = create_scene(&dir, "c", SceneMode::D2, Some("nivel1")).unwrap();
        let w = motor_core::read_scene_file(&path).unwrap();
        assert!(w.element("moneda").unwrap().shared);
        // Without elements it is still not a scene.
        std::fs::write(dir.join("elements.dsl"), "").unwrap();
        assert!(!DirSource::open(&dir)
            .unwrap()
            .scenes()
            .contains(&"elements".to_string()));
    }
}
