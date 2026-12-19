//! "Elementos" tab: reusable game elements, their images, and the scene's `assets/` folder.
//! Every element edit is a `def` patch applied through [`EditSession`], so it can be undone.

use std::path::PathBuf;

use egui::{Color32, RichText};
use glam::{Vec2, Vec3};
use motor_core::{ElementDef, SceneMode, Shape};
use motor_render::sprite::{sprite_frame, sprite_uv_rect, TICKS_PER_SECOND};

use crate::asset_library::{
    element_for_asset, element_for_model, element_name_for_file, import_asset,
    open_in_file_manager, AssetLibrary, FilePicker,
};
use crate::edit::EditSession;
use crate::patches::{
    adopt_library, def_patch, delete_element_patch, instance_patch, new_element_name_error,
    share_element,
};
use crate::project_panel::{library_users, FolderView};
use crate::templates::next_free_id;
use crate::widgets::{
    behavior_editor, model_editor, shape_editor, sprite_editor, tag_list_editor, Change,
};

/// What the app should do after the tab was drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElementsAction {
    None,
    /// A copy was placed: show the Escena tab with it selected.
    GoToScene {
        select: String,
    },
    /// Importing needs a scene file (its folder holds `assets/`): open "Guardar como".
    AskSaveFirst,
}

/// The scene's folder and the open scene's name, for shared elements.
pub type GameFolder<'a> = (Option<&'a FolderView>, Option<&'a str>);

#[derive(Default)]
pub struct ElementsTab {
    /// Element shown in the inspector.
    pub selected: Option<String>,
    new_name: String,
    confirm_delete: Option<String>,
    /// Other scenes with copies of the shared element in `confirm_delete`.
    delete_users: Vec<String>,
    picker: FilePicker,
}

/// Copies PNG images and `.glb` models into the library's `assets/` folder, reporting in `status`.
/// Returns `false` (and asks to save) when the scene has no file yet.
pub fn import_into_library(
    paths: &[PathBuf],
    library: &mut AssetLibrary,
    status: &mut String,
) -> bool {
    let Some(dir) = library.dir().map(|d| d.to_path_buf()) else {
        *status = "Guarda la escena primero: su carpeta tendrá las imágenes y modelos (assets/)"
            .to_string();
        return false;
    };
    let mut imported = Vec::new();
    let mut errors = Vec::new();
    for path in paths {
        match import_asset(path, &dir) {
            Ok(name) => imported.push(name),
            Err(err) => errors.push(err),
        }
    }
    library.rescan();
    *status = match (imported.is_empty(), errors.is_empty()) {
        (true, true) => "No se importó nada".to_string(),
        (false, true) => format!("Importado: {}", imported.join(", ")),
        (true, false) => errors.join(" · "),
        (false, false) => format!(
            "Importado: {} · {}",
            imported.join(", "),
            errors.join(" · ")
        ),
    };
    true
}

impl ElementsTab {
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        session: &mut EditSession,
        library: &mut AssetLibrary,
        status: &mut String,
        spawn_at: Vec3,
        game: GameFolder,
    ) -> ElementsAction {
        let (folder, current) = game;
        // Continuous edits end when the mouse button is released.
        if !ui.input(|i| i.pointer.any_down()) {
            session.commit_preview();
        }
        library.poll();
        let mut action = ElementsAction::None;
        if let Some(files) = self.picker.poll() {
            if !files.is_empty() && !import_into_library(&files, library, status) {
                action = ElementsAction::AskSaveFirst;
            }
        }
        if let Some(name) = &self.selected {
            if session.world().element(name).is_none() {
                self.selected = None;
            }
        }

        egui::SidePanel::left("elements_list")
            .default_width(300.0)
            .min_width(240.0)
            .show_inside(ui, |ui| {
                self.element_list(ui, session, library, status, folder);
                ui.separator();
                if let Some(a) = self.file_list(ui, session, library, status) {
                    action = a;
                }
            });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                if let Some(a) =
                    self.inspector(ui, session, library, status, spawn_at, (folder, current))
                {
                    action = a;
                }
            });
        });
        self.delete_window(ui.ctx(), session, status);
        action
    }

    fn element_list(
        &mut self,
        ui: &mut egui::Ui,
        session: &mut EditSession,
        library: &mut AssetLibrary,
        status: &mut String,
        folder: Option<&FolderView>,
    ) {
        ui.label(RichText::new("Elementos").strong());
        let shared = folder.map_or(&[][..], |f| f.shared.as_slice());
        if session.world().library.is_none() && !shared.is_empty() {
            let label = format!(
                "Usar los elementos compartidos del juego ({})",
                shared.len()
            );
            let button = ui
                .add_enabled(session.can_edit(), egui::Button::new(label))
                .on_hover_text(
                    "Trae a esta escena los elementos que comparten las escenas del juego. \
                     Si aquí hay uno con el mismo nombre, toma la forma del compartido.",
                );
            if button.clicked() {
                match session.apply(&adopt_library(shared)) {
                    Ok(_) => {
                        *status =
                            "Esta escena ya usa los elementos compartidos del juego".to_string()
                    }
                    Err(err) => *status = err,
                }
            }
        }
        let world = session.world();
        let rows: Vec<(ElementDef, usize)> = world
            .elements
            .iter()
            .map(|d| (d.clone(), world.element_use_count(&d.name)))
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("element_list_scroll")
            .max_height(220.0)
            .show(ui, |ui| {
                if rows.is_empty() {
                    ui.weak("Todavía no hay elementos. Crea uno o usa una imagen de abajo.");
                }
                for (def, uses) in &rows {
                    ui.horizontal(|ui| {
                        element_icon(ui, library, def, 18.0);
                        let is_selected = self.selected.as_deref() == Some(def.name.as_str());
                        if ui.selectable_label(is_selected, &def.name).clicked() {
                            self.selected = Some(def.name.clone());
                        }
                        ui.weak(format!("×{uses}"));
                        if def.shared {
                            ui.weak("· compartido");
                        }
                    });
                }
            });

        ui.add_enabled_ui(session.can_edit(), |ui| {
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_name)
                        .hint_text("nombre…")
                        .desired_width(150.0),
                );
                let submit = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button("+ Nuevo").clicked() || submit {
                    let name = self.new_name.trim().to_string();
                    if let Some(err) = new_element_name_error(&name, session.world()) {
                        *status = err;
                    } else {
                        let mut def =
                            ElementDef::new(&name, default_shape(session.world().config.mode));
                        def.has_collider = true;
                        match session.apply(&def_patch(&def)) {
                            Ok(_) => {
                                *status = format!("Creado: {name}");
                                self.selected = Some(name);
                                self.new_name.clear();
                            }
                            Err(err) => *status = err,
                        }
                    }
                }
            });
        });
    }

    fn file_list(
        &mut self,
        ui: &mut egui::Ui,
        session: &mut EditSession,
        library: &mut AssetLibrary,
        status: &mut String,
    ) -> Option<ElementsAction> {
        let mut action = None;
        ui.label(RichText::new("Archivos (assets/)").strong());
        if library.dir().is_none() {
            ui.weak("Guarda la escena para tener una carpeta assets/ junto a ella.");
        }
        let files = library.files().to_vec();
        egui::ScrollArea::vertical()
            .id_salt("asset_files_scroll")
            .max_height(260.0)
            .show(ui, |ui| {
                if library.dir().is_some() && files.is_empty() {
                    ui.weak(
                        "Sin archivos todavía: usa Importar… o copia imágenes PNG o modelos \
                         .glb en la carpeta.",
                    );
                }
                for f in &files {
                    ui.horizontal(|ui| {
                        match library.thumbnail(ui.ctx(), &f.file) {
                            Some(tex) => {
                                ui.add(
                                    egui::Image::new(&tex)
                                        .fit_to_exact_size(egui::vec2(24.0, 24.0)),
                                );
                            }
                            None => {
                                ui.add_space(28.0);
                            }
                        }
                        ui.label(&f.file);
                        if let Some(info) = &f.model {
                            let [x, y, z] = info.size.map(|v| (v * 100.0).round() / 100.0);
                            ui.weak(format!("modelo 3D {x}×{y}×{z}"));
                            let create = ui
                                .add_enabled(
                                    session.can_edit(),
                                    egui::Button::new("Crear elemento"),
                                )
                                .on_hover_text("Nuevo elemento que usa este modelo 3D");
                            if create.clicked() {
                                let world = session.world();
                                let name = element_name_for_file(&f.file, world);
                                let def = element_for_model(f, name.clone(), world.config.mode);
                                match session.apply(&def_patch(&def)) {
                                    Ok(_) => {
                                        *status = format!("Creado: {name}");
                                        self.selected = Some(name);
                                    }
                                    Err(err) => *status = err,
                                }
                            }
                        } else if f.kind == motor_core::assets::AssetKind::Model {
                            ui.colored_label(
                                Color32::from_rgb(240, 190, 80),
                                "⚠ no es un modelo 3D válido",
                            );
                        } else if f.is_valid() {
                            ui.weak(format!("{}×{}", f.width, f.height));
                            let create = ui
                                .add_enabled(
                                    session.can_edit(),
                                    egui::Button::new("Crear elemento"),
                                )
                                .on_hover_text("Nuevo elemento que usa esta imagen");
                            if create.clicked() {
                                let world = session.world();
                                let name = element_name_for_file(&f.file, world);
                                let def = element_for_asset(f, name.clone(), world.config.mode);
                                match session.apply(&def_patch(&def)) {
                                    Ok(_) => {
                                        *status = format!("Creado: {name}");
                                        self.selected = Some(name);
                                    }
                                    Err(err) => *status = err,
                                }
                            }
                        } else {
                            ui.colored_label(
                                Color32::from_rgb(240, 190, 80),
                                "⚠ no es un PNG válido",
                            );
                        }
                    });
                }
            });

        ui.horizontal(|ui| {
            let label = if self.picker.is_open() {
                "Eligiendo…"
            } else {
                "Importar…"
            };
            let import = ui
                .add_enabled(!self.picker.is_open(), egui::Button::new(label))
                .on_hover_text(
                    "Copia imágenes PNG o modelos 3D (.glb) a la carpeta assets/ de la escena",
                );
            if import.clicked() {
                if library.dir().is_some() {
                    self.picker.open();
                } else {
                    *status =
                        "Guarda la escena primero: su carpeta tendrá las imágenes y modelos (assets/)"
                            .to_string();
                    action = Some(ElementsAction::AskSaveFirst);
                }
            }
            if ui
                .button("📂 Carpeta")
                .on_hover_text("Abrir assets/ en el explorador de archivos")
                .clicked()
            {
                match library.dir() {
                    Some(dir) => {
                        if let Err(err) = open_in_file_manager(dir) {
                            *status = format!("No se pudo abrir {}: {err}", dir.display());
                        }
                    }
                    None => {
                        *status = "Guarda la escena primero".to_string();
                        action = Some(ElementsAction::AskSaveFirst);
                    }
                }
            }
        });
        ui.small("También puedes soltar archivos PNG o .glb sobre la ventana.");
        action
    }

    fn inspector(
        &mut self,
        ui: &mut egui::Ui,
        session: &mut EditSession,
        library: &mut AssetLibrary,
        status: &mut String,
        spawn_at: Vec3,
        (folder, current): GameFolder,
    ) -> Option<ElementsAction> {
        let Some(name) = self.selected.clone() else {
            ui.weak("Elige un elemento de la lista o crea uno nuevo.");
            return None;
        };
        let world = session.world();
        let def = world.element(&name).cloned()?;
        let uses = world.element_use_count(&name);

        ui.horizontal(|ui| {
            ui.heading(&name);
            ui.weak(match uses {
                1 => "Usado 1 vez".to_string(),
                n => format!("Usado {n} veces"),
            });
        });
        if def.shared {
            ui.label(
                RichText::new("Compartido con todas las escenas del juego")
                    .color(Color32::from_rgb(120, 200, 140)),
            );
        } else if ui
            .add_enabled(
                session.can_edit(),
                egui::Button::new("Compartir con todas las escenas"),
            )
            .on_hover_text(
                "Lo guarda en elementos.dsl, junto a la escena: las escenas del juego que usan \
                 los elementos compartidos lo tendrán, y un cambio aquí se ve en todas.",
            )
            .clicked()
        {
            match session.apply(&share_element(&name)) {
                Ok(_) => {
                    *status = format!(
                        "«{name}» ahora es compartido. Guarda para que lo vean las otras escenas."
                    )
                }
                Err(err) => *status = err,
            }
        }
        if !session.can_edit() {
            ui.colored_label(
                Color32::from_rgb(240, 190, 80),
                "Pulsa ⟲ Reset para editar.",
            );
        }

        let mut edits: Vec<(Change, ElementDef)> = Vec::new();
        let mut action = None;
        ui.add_enabled_ui(session.can_edit(), |ui| {
            preview(ui, library, &def);
            ui.add_space(6.0);
            egui::Grid::new("element_grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Imagen");
                    ui.vertical(|ui| {
                        let (c, sprite) =
                            sprite_editor(ui, "element", def.sprite.as_ref(), library.files());
                        if c != Change::None {
                            edits.push((
                                c,
                                ElementDef {
                                    sprite,
                                    ..def.clone()
                                },
                            ));
                        }
                    });
                    ui.end_row();

                    ui.label("Modelo 3D");
                    ui.vertical(|ui| {
                        let (c, model) =
                            model_editor(ui, "element", def.model.as_ref(), library.files());
                        if c != Change::None {
                            edits.push((
                                c,
                                ElementDef {
                                    model,
                                    ..def.clone()
                                },
                            ));
                        }
                    });
                    ui.end_row();

                    ui.label("Tamaño");
                    let mut shape = def.shape;
                    let c = shape_editor(ui, &mut shape);
                    if c != Change::None {
                        edits.push((
                            c,
                            ElementDef {
                                shape,
                                ..def.clone()
                            },
                        ));
                    }
                    ui.end_row();

                    ui.label("Color (si no hay imagen)");
                    let mut rgb = [def.color[0], def.color[1], def.color[2]];
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        let color = [rgb[0], rgb[1], rgb[2], 1.0];
                        edits.push((
                            Change::Preview,
                            ElementDef {
                                color,
                                ..def.clone()
                            },
                        ));
                    }
                    ui.end_row();
                });

            ui.add_space(4.0);
            ui.label(RichText::new("Comportamiento").strong());
            if let Some((comp, on)) = behavior_editor(
                ui,
                [
                    def.is_static,
                    def.is_dynamic,
                    def.has_collider,
                    def.controller,
                ],
            ) {
                let mut changed = def.clone();
                match comp {
                    "static" => changed.is_static = on,
                    "dyn" => changed.is_dynamic = on,
                    "col" => changed.has_collider = on,
                    _ => changed.controller = on,
                }
                edits.push((Change::Apply, changed));
            }

            ui.add_space(4.0);
            if let Some((tag, add)) =
                tag_list_editor(ui, &format!("element:{name}"), &def.tags, status)
            {
                let mut changed = def.clone();
                changed.tags.retain(|t| *t != tag);
                if add {
                    changed.tags.push(tag);
                }
                edits.push((Change::Apply, changed));
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .button("Colocar en la escena")
                    .on_hover_text("Agrega una copia donde mira la cámara")
                    .clicked()
                {
                    let id = next_free_id(session.world(), &name);
                    match session.apply(&instance_patch(&id, &name, spawn_at)) {
                        Ok(_) => {
                            *status = format!("Añadido: {id}");
                            action = Some(ElementsAction::GoToScene { select: id });
                        }
                        Err(err) => *status = err,
                    }
                }
                if ui
                    .button(
                        RichText::new("🗑 Borrar elemento").color(Color32::from_rgb(240, 110, 100)),
                    )
                    .clicked()
                {
                    self.delete_users = match (def.shared, folder) {
                        (true, Some(f)) => library_users(f, current, &name),
                        _ => Vec::new(),
                    };
                    self.confirm_delete = Some(name.clone());
                }
            });
        });

        for (change, changed) in edits {
            let patch = def_patch(&changed);
            let result = match change {
                Change::Preview => session.preview(&patch),
                Change::Apply => session.apply(&patch),
                Change::None => continue,
            };
            if let Err(err) = result {
                *status = err;
            }
        }
        action
    }

    fn delete_window(
        &mut self,
        ctx: &egui::Context,
        session: &mut EditSession,
        status: &mut String,
    ) {
        let Some(name) = self.confirm_delete.clone() else {
            return;
        };
        let uses = session.world().element_use_count(&name);
        egui::Window::new("Borrar elemento")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if !self.delete_users.is_empty() {
                    ui.label(format!(
                        "«{name}» es compartido y lo usan también: {}.",
                        self.delete_users.join(", ")
                    ));
                    ui.label("Borra allí sus copias primero.");
                    if ui.button("Cerrar").clicked() {
                        self.confirm_delete = None;
                    }
                    return;
                }
                ui.label(format!("¿Borrar «{name}»?"));
                ui.label(match uses {
                    0 => "No tiene copias en la escena.".to_string(),
                    1 => "La copia queda en la escena como entidad suelta.".to_string(),
                    n => format!("Las {n} copias quedan en la escena como entidades sueltas."),
                });
                ui.horizontal(|ui| {
                    if ui.button("Borrar").clicked() {
                        match session.apply(&delete_element_patch(&name)) {
                            Ok(_) => {
                                *status = format!("Borrado: {name} (Ctrl+Z para deshacer)");
                                self.selected = None;
                            }
                            Err(err) => *status = err,
                        }
                        self.confirm_delete = None;
                    }
                    if ui.button("Cancelar").clicked() {
                        self.confirm_delete = None;
                    }
                });
            });
    }
}

fn default_shape(mode: SceneMode) -> Shape {
    match mode {
        SceneMode::D2 => Shape::Rect { size: Vec2::ONE },
        SceneMode::D3 => Shape::Box { size: Vec3::ONE },
    }
}

/// UV rectangle (egui) of one frame of a horizontal strip.
fn frame_uv(frame: u32, frames: u32) -> egui::Rect {
    let [u0, _, du, _] = sprite_uv_rect(frame, frames, false);
    egui::Rect::from_min_max(egui::pos2(u0, 0.0), egui::pos2(u0 + du, 1.0))
}

/// Small icon: the first frame of the element's image, or a swatch of its color.
fn element_icon(ui: &mut egui::Ui, library: &mut AssetLibrary, def: &ElementDef, size: f32) {
    if let Some(sprite) = &def.sprite {
        if let Some(tex) = library.thumbnail(ui.ctx(), &sprite.file) {
            ui.add(
                egui::Image::new(&tex)
                    .uv(frame_uv(0, sprite.frames))
                    .maintain_aspect_ratio(false)
                    .fit_to_exact_size(egui::vec2(size, size)),
            );
            return;
        }
    }
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(rect, 3.0, to_color32(def.color));
}

/// Animated preview of the element (always playing, unlike the scene while editing).
fn preview(ui: &mut egui::Ui, library: &mut AssetLibrary, def: &ElementDef) {
    const HEIGHT: f32 = 96.0;
    let Some(sprite) = &def.sprite else {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(HEIGHT, HEIGHT), egui::Sense::hover());
        ui.painter().rect_filled(rect, 6.0, to_color32(def.color));
        return;
    };
    match library.thumbnail(ui.ctx(), &sprite.file) {
        Some(tex) => {
            let time = ui.input(|i| i.time);
            let tick = (time * f64::from(TICKS_PER_SECOND)) as u64;
            let frame = sprite_frame(tick, sprite.fps, sprite.frames);
            let [w, h] = tex.size();
            let frame_w = w as f32 / sprite.frames.max(1) as f32;
            let width = (HEIGHT * frame_w / h.max(1) as f32).clamp(8.0, 320.0);
            ui.add(
                egui::Image::new(&tex)
                    .uv(frame_uv(frame, sprite.frames))
                    .maintain_aspect_ratio(false)
                    .fit_to_exact_size(egui::vec2(width, HEIGHT)),
            );
            if sprite.frames > 1 {
                ui.ctx().request_repaint();
            }
        }
        None => {
            ui.colored_label(
                Color32::from_rgb(240, 190, 80),
                format!("⚠ Falta assets/{}", sprite.file),
            );
        }
    }
}

fn to_color32(c: [f32; 4]) -> Color32 {
    let to_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(to_u8(c[0]), to_u8(c[1]), to_u8(c[2]))
}
