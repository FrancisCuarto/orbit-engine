//! The "Export game" window: name, icon, system and folder, and what happened.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use motor_export::{export, players_dir, suggested, Export, ExportError, Exported, Target};

use crate::asset_library::{open_in_file_manager, FilePicker};
use crate::i18n::{t, tf};
use crate::theme;

/// What the window asks Studio to do.
#[derive(Debug, PartialEq)]
pub enum ExportAction {
    /// Save the scene and then call [`ExportWindow::start`].
    SaveAndExport {
        replace: bool,
    },
    Close,
}

#[derive(Clone, Copy, PartialEq)]
enum Picking {
    Icon,
    Folder,
}

pub struct ExportWindow {
    game: PathBuf,
    title: String,
    icon: Option<PathBuf>,
    /// The icon was chosen now, not the one kept from the last time.
    new_icon: bool,
    target: Target,
    out: String,
    players: PathBuf,
    picker: FilePicker,
    picking: Picking,
    running: Option<Receiver<Result<Exported, ExportError>>>,
    pub result: Option<Result<Exported, ExportError>>,
    /// Something else that went wrong: saving the scene, or opening the game.
    problem: Option<String>,
}

impl ExportWindow {
    /// `game` is a scene or `proyecto.orbit`; `out` is where games are left by default.
    pub fn new(game: PathBuf, out: &Path) -> Self {
        let (title, icon) = suggested(&game);
        Self {
            game,
            title,
            icon,
            new_icon: false,
            target: Target::host(),
            out: out.display().to_string(),
            players: players_dir(),
            picker: FilePicker::default(),
            picking: Picking::Icon,
            running: None,
            result: None,
            problem: None,
        }
    }

    /// Nothing was exported because the scene could not be saved.
    pub fn not_saved(&mut self, why: String) {
        self.result = None;
        self.problem = Some(why);
    }

    /// Exports off the UI thread; `ui` shows the result.
    pub fn start(&mut self, replace: bool) {
        if self.running.is_some() {
            return;
        }
        self.result = None;
        self.problem = None;
        let request = Export {
            game: self.game.clone(),
            title: Some(self.title.clone()),
            icon: self.icon.clone().filter(|_| self.new_icon),
            target: self.target,
            out: PathBuf::from(self.out.trim()),
            replace,
            players: self.players.clone(),
        };
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(export(&request));
        });
        self.running = Some(rx);
    }

    #[cfg(test)]
    pub fn for_tests(&mut self, target: Target, players: PathBuf) {
        self.target = target;
        self.players = players;
    }

    pub fn poll(&mut self) {
        if let Some(chosen) = self
            .picker
            .poll()
            .and_then(|files| files.into_iter().next())
        {
            self.result = None;
            match self.picking {
                Picking::Icon => {
                    self.icon = Some(chosen);
                    self.new_icon = true;
                }
                Picking::Folder => self.out = chosen.display().to_string(),
            }
        }
        if let Some(result) = self.running.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.result = Some(result);
            self.running = None;
        }
    }

    /// `unsaved`: the open scene has changes that are not in its file.
    /// `busy`: why it can't be exported now, if the assistant is changing the scene.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        unsaved: bool,
        busy: Option<&str>,
    ) -> Option<ExportAction> {
        self.poll();
        let mut action = None;
        egui::Window::new(t("Export game", "Exportar juego"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(480.0);
                ui.label(t(
                    "Makes a .zip that anyone can open with a double click, without Orbit Engine.",
                    "Crea un .zip que cualquiera puede abrir con doble clic, sin Orbit Engine.",
                ));
                ui.add_space(6.0);
                ui.add_enabled_ui(self.running.is_none(), |ui| self.form(ui));
                ui.add_space(6.0);
                if unsaved {
                    ui.colored_label(
                        theme::WARNING,
                        t(
                            "There are unsaved changes: they are saved before exporting.",
                            "Hay cambios sin guardar: se guardan antes de exportar.",
                        ),
                    );
                }
                if let Some(why) = busy {
                    ui.colored_label(theme::WARNING, why);
                }
                self.outcome(ui);
                ui.horizontal(|ui| {
                    if self.running.is_some() {
                        ui.spinner();
                        ui.label(t("Exporting…", "Exportando…"));
                        return;
                    }
                    let exists = matches!(self.result, Some(Err(ExportError::Exists(_))));
                    let label = match (exists, unsaved) {
                        (true, _) => t("Replace it", "Reemplazarla"),
                        (_, true) => t("Save and export", "Guardar y exportar"),
                        _ => t("Export", "Exportar"),
                    };
                    // With the folder dialog open, the folder is about to change.
                    let ready = busy.is_none()
                        && !self.picker.is_open()
                        && self.target.is_available(&self.players)
                        && !self.title.trim().is_empty()
                        && !self.out.trim().is_empty();
                    if ui.add_enabled(ready, egui::Button::new(label)).clicked() {
                        if unsaved {
                            action = Some(ExportAction::SaveAndExport { replace: exists });
                        } else {
                            self.start(exists);
                        }
                    }
                    if ui.button(t("Close", "Cerrar")).clicked() {
                        action = Some(ExportAction::Close);
                    }
                });
            });
        action
    }

    fn form(&mut self, ui: &mut egui::Ui) {
        let before = (self.title.clone(), self.target, self.out.clone());
        egui::Grid::new("export_form")
            .num_columns(2)
            .spacing([10.0, 8.0])
            .show(ui, |ui| {
                ui.label(t("Name", "Nombre"));
                ui.add(egui::TextEdit::singleline(&mut self.title).desired_width(300.0));
                ui.end_row();

                ui.label(t("Icon", "Icono"));
                ui.horizontal(|ui| {
                    let name = match &self.icon {
                        Some(path) => path.file_name().unwrap_or_default().to_string_lossy(),
                        None => t("Orbit Engine's", "El de Orbit Engine").into(),
                    };
                    ui.label(name);
                    let choose = egui::Button::new(t("Choose a PNG…", "Elegir un PNG…"));
                    if ui.add_enabled(!self.picker.is_open(), choose).clicked() {
                        self.picking = Picking::Icon;
                        self.picker.open_icon();
                    }
                });
                ui.end_row();

                ui.label(t("System", "Sistema"));
                ui.horizontal(|ui| {
                    for target in Target::ALL {
                        let available = target.is_available(&self.players);
                        ui.add_enabled_ui(available, |ui| {
                            ui.selectable_value(&mut self.target, target, target.name())
                                .on_disabled_hover_text(no_player(target));
                        });
                    }
                });
                ui.end_row();

                ui.label(t("Folder", "Carpeta"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.out).desired_width(300.0));
                    let browse = egui::Button::new(t("Browse…", "Buscar…"));
                    if ui.add_enabled(!self.picker.is_open(), browse).clicked() {
                        self.picking = Picking::Folder;
                        self.picker.open_folder();
                    }
                });
                ui.end_row();
            });
        for target in Target::ALL {
            if !target.is_available(&self.players) {
                ui.small(no_player(target));
            }
        }
        // An answer about another name, system or folder would mislead.
        if before != (self.title.clone(), self.target, self.out.clone()) {
            self.result = None;
        }
    }

    fn outcome(&mut self, ui: &mut egui::Ui) {
        if let Some(problem) = &self.problem {
            ui.colored_label(theme::DANGER, problem);
        }
        match &self.result {
            Some(Ok(done)) => {
                let file = done.zip.file_name().unwrap_or_default().to_string_lossy();
                ui.colored_label(theme::SUCCESS, tf!("Done: {file}", "Listo: {file}"));
                ui.label(t(
                    "Send that file to whoever is going to play.",
                    "Envía ese archivo a quien vaya a jugar.",
                ));
                if let Some(warning) = first_time(self.target) {
                    ui.label(warning);
                }
                if !done.remembered {
                    ui.colored_label(
                        theme::WARNING,
                        t(
                            "The game's folder cannot be written to, so its next version will not find the players' saved games.",
                            "No se puede escribir en la carpeta del juego: la próxima versión no encontrará las partidas guardadas de los jugadores.",
                        ),
                    );
                }
                ui.horizontal(|ui| {
                    if let Some(program) = &done.program {
                        if ui.button(t("Try the game", "Probar el juego")).clicked() {
                            self.problem = run(program).err().map(|err| {
                                tf!(
                                    "The game could not be opened from here. Open it from its folder. ({err})",
                                    "No se pudo abrir el juego desde aquí. Ábrelo desde su carpeta. ({err})"
                                )
                            });
                        }
                    }
                    if ui
                        .button(t("Open the folder", "Abrir la carpeta"))
                        .clicked()
                    {
                        let _ = open_in_file_manager(done.zip.parent().unwrap_or(Path::new(".")));
                    }
                });
                ui.add_space(6.0);
            }
            Some(Err(error)) => {
                ui.colored_label(theme::DANGER, error_text(error));
                ui.add_space(6.0);
            }
            None => {}
        }
    }
}

fn run(program: &Path) -> std::io::Result<()> {
    let mut command = if cfg!(target_os = "macos") {
        let mut open = std::process::Command::new("open");
        open.arg(program);
        open
    } else {
        std::process::Command::new(program)
    };
    command.spawn().map(|_| ())
}

fn no_player(target: Target) -> String {
    let system = target.name();
    tf!(
        "This installation cannot export for {system}: a piece is missing. Install Orbit Engine again from its website.",
        "Esta instalación no puede exportar para {system}: le falta una pieza. Vuelve a instalar Orbit Engine desde su web."
    )
}

/// What the player's computer says the first time, because games are not signed.
fn first_time(target: Target) -> Option<&'static str> {
    match target {
        Target::Windows => Some(t(
            "The first time, Windows warns that it does not know the program: More info > Run anyway. With Smart App Control on, it does not open.",
            "La primera vez, Windows avisa de que no conoce el programa: Más información > Ejecutar de todas formas. Con el Control inteligente de aplicaciones activado, no se abre.",
        )),
        Target::Macos => Some(t(
            "The first time, macOS does not open it: System Settings > Privacy & Security > Open Anyway. The file explains it to the player.",
            "La primera vez, macOS no lo abre: Ajustes del Sistema > Privacidad y seguridad > Abrir igualmente. El archivo se lo explica a quien juegue.",
        )),
        Target::Linux => None,
    }
}

/// What went wrong and what to do.
fn error_text(error: &ExportError) -> String {
    use ExportError::*;
    match error {
        BadTitle => t("Write the game's name.", "Escribe el nombre del juego.").to_string(),
        BrokenProject(msg) => tf!(
            "The game's project file has an error: {msg}",
            "El archivo del proyecto tiene un error: {msg}"
        ),
        NoStart(scene) => tf!(
            "The game starts in the scene {scene}, which does not exist. Choose another start scene in \"Game scenes\".",
            "El juego empieza en la escena {scene}, que no existe. Elige otra escena de inicio en «Escenas del juego»."
        ),
        BadSceneName(file) => tf!(
            "Rename the scene file \"{file}\": use only unaccented letters, numbers, _ or -.",
            "Cambia el nombre del archivo de escena «{file}»: usa solo letras sin acentos, números, _ o -."
        ),
        BrokenScene { scene, msg } => tf!(
            "The scene {scene} has an error. Open it and fix it. ({msg})",
            "La escena {scene} tiene un error. Ábrela y corrígelo. ({msg})"
        ),
        MissingScene { from, to } => tf!(
            "A rule or button in scene {from} goes to scene {to}, which does not exist. Change it.",
            "Una regla o un botón de la escena {from} va a la escena {to}, que no existe. Cámbialo."
        ),
        MissingFile { file, used_in } => tf!(
            "{file} is missing: {used_in} uses it. Put it back in the assets folder or choose another one.",
            "Falta {file}: lo usa {used_in}. Vuelve a ponerlo en la carpeta assets o elige otro."
        ),
        OtherCase {
            file,
            found,
            used_in,
        } => tf!(
            "{used_in} uses {file}, but the file is called {found}. Use the same capital letters in both: on some computers they are different files.",
            "{used_in} usa {file}, pero el archivo se llama {found}. Usa las mismas mayúsculas en los dos: en algunas computadoras son archivos distintos."
        ),
        SameName(a, b) => tf!(
            "{a} and {b} differ only in capital letters. Rename one: on some computers they are the same file.",
            "{a} y {b} solo se diferencian en las mayúsculas. Cambia el nombre de uno: en algunas computadoras son el mismo archivo."
        ),
        Outside(file) => tf!(
            "{file} is a link to something outside the game's folder. Copy the real file there.",
            "{file} es un enlace a algo que está fuera de la carpeta del juego. Copia ahí el archivo de verdad."
        ),
        BadFileName(file) => tf!(
            "Windows does not accept the name {file}. Rename it with letters, numbers, _ or -.",
            "Windows no acepta el nombre {file}. Cámbialo usando letras, números, _ o -."
        ),
        KeptAside(path) => tf!(
            "The game could not be exported, and the version you already had could not go back to its place. It is safe in {}.",
            "No se pudo exportar el juego, y la versión que ya tenías no pudo volver a su sitio. Está a salvo en {}.",
            path.display()
        ),
        BadIcon(path) => tf!(
            "{} cannot be used as the icon. Choose a PNG image.",
            "{} no sirve como icono. Elige una imagen PNG.",
            path.display()
        ),
        NoPlayer(target) => no_player(*target),
        BrokenPlayer { target, msg } => tf!(
            "The piece for {} is damaged. Install Orbit Engine again. ({msg})",
            "La pieza para {} está dañada. Vuelve a instalar Orbit Engine. ({msg})",
            target.name()
        ),
        CannotRead { path, msg } => tf!(
            "{} cannot be read. ({msg})",
            "No se puede leer {}. ({msg})",
            path.display()
        ),
        CannotWrite { path, msg } => tf!(
            "It cannot be saved in {}. Choose another folder, or check that there is free space. ({msg})",
            "No se puede guardar en {}. Elige otra carpeta, o mira si queda espacio libre. ({msg})",
            path.display()
        ),
        Exists(path) => tf!(
            "You already exported this game here: {}. Replace that version?",
            "Ya exportaste este juego aquí: {}. ¿Reemplazar esa versión?",
            path.file_name().unwrap_or_default().to_string_lossy()
        ),
        NotOurs(path) => tf!(
            "{} is already there and Orbit Engine did not make it, so it is not touched. Choose another name or folder.",
            "{} ya está ahí y no lo hizo Orbit Engine, así que no se toca. Elige otro nombre u otra carpeta.",
            path.display()
        ),
        InUse { path, msg } => tf!(
            "{} cannot be replaced. Close the game if it is open and try again. ({msg})",
            "No se puede reemplazar {}. Cierra el juego si está abierto y prueba otra vez. ({msg})",
            path.display()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{set_lang, Lang};

    #[test]
    fn missing_scene_error_mentions_rule_or_button() {
        let err = ExportError::MissingScene {
            from: "menu".into(),
            to: "nivel1".into(),
        };
        set_lang(Lang::Es);
        assert_eq!(
            error_text(&err),
            "Una regla o un botón de la escena menu va a la escena nivel1, que no existe. Cámbialo."
        );
        set_lang(Lang::En);
        assert!(
            error_text(&err).contains("rule or button"),
            "{}",
            error_text(&err)
        );
        set_lang(Lang::Es);
    }
}
