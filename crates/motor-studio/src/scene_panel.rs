//! "Escena" side panel: entity list, inspector and game rules. Every edit becomes a DSL
//! patch applied through [`EditSession`], so it can be undone.

use std::path::Path;

use egui::RichText;
use glam::Vec3;
use motor_core::{has_overrides, Entity, Patrol, Shape};
use motor_player::Pressed;
use motor_render::Camera;

use crate::asset_library::AssetInfo;
use crate::edit::EditSession;
use crate::i18n::{t, tf};
use crate::patches::{
    color_patch, component_patch, delete_patch, fit_body_patch, hp_patch, instance_patch,
    link_patch, model_patch, patrol_patch, pos_patch, rot_patch, sfx_patch, shape_patch,
    sprite_patch, tag_patch,
};
use crate::pin_feedback::PinFeedback;
use crate::project_panel::{FolderView, ProjectAction};
use crate::templates::{next_free_id, EntityTemplate};
use crate::theme;
use crate::widgets::{
    behavior_editor, classify, model_editor, sfx_editor, shape_editor, sprite_editor,
    tag_list_editor, vec3_editor, Change, Listen, SfxFor,
};

/// What the Escena side panel needs from the app besides the scene.
pub struct PanelEnv<'a> {
    /// Where the "Ver en Elementos" pin file lives.
    pub pin_path: &'a Path,
    /// Where new entities appear (the point the camera looks at).
    pub spawn_at: Vec3,
    /// The images, models and sounds in `assets/`.
    pub files: &'a [AssetInfo],
    /// The game's folder, when the scene has a file.
    pub folder: Option<&'a FolderView>,
    /// The open scene's name (its file name without `.dsl`).
    pub current: Option<&'a str>,
    /// Keys and buttons down now, for "+" in Controles.
    pub pressed: &'a Pressed,
    /// Saved game slots currently stored for this game.
    pub saved: &'a [String],
    pub listen: &'a Listen<'a>,
    /// What the view shows, for new still cameras.
    pub view: &'a Camera,
}

/// Side panel content for the Escena tab. Returns the element to show when the user asks to
/// see it; `project` gets what "Escenas del juego" asks the app to do,
/// and `look_from` the camera to see the scene from.
pub fn ui(
    ui: &mut egui::Ui,
    session: &mut EditSession,
    selected: &mut Option<String>,
    status: &mut String,
    env: &PanelEnv,
    project: &mut Option<ProjectAction>,
    look_from: &mut Option<String>,
) -> Option<String> {
    // Continuous edits end when the mouse button is released.
    if !ui.input(|i| i.pointer.any_down()) {
        session.commit_preview();
    }

    entity_list(ui, session, selected, status, env.spawn_at);
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("inspector_scroll")
        .show(ui, |ui| {
            let show_element = inspector(ui, session, selected, status, env);
            ui.separator();
            let scenes = env.folder.map_or(&[][..], |f| &f.scenes[..]);
            crate::rules_panel::ui(ui, session, status, scenes, env.files, env.listen);
            ui.separator();
            crate::controls_panel::ui(ui, session, status, env.pressed);
            ui.separator();
            *look_from = crate::cameras_panel::ui(ui, session, status, env.view);
            ui.separator();
            crate::music_panel::ui(ui, session, status, env.files, env.listen);
            ui.separator();
            *project = crate::project_panel::ui(
                ui,
                session.world(),
                env.folder,
                env.current,
                env.saved,
                status,
            );
            show_element
        })
        .inner
}

fn entity_list(
    ui: &mut egui::Ui,
    session: &mut EditSession,
    selected: &mut Option<String>,
    status: &mut String,
    spawn_at: Vec3,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(t("Entities", "Entidades")).strong());
        ui.add_enabled_ui(session.can_edit(), |ui| {
            ui.menu_button(t("➕ Add", "➕ Añadir"), |ui| {
                let elements: Vec<String> = session
                    .world()
                    .elements
                    .iter()
                    .map(|d| d.name.clone())
                    .collect();
                if !elements.is_empty() {
                    ui.label(RichText::new(t("Game elements", "Elementos del juego")).weak());
                    for name in elements {
                        if ui.button(&name).clicked() {
                            let id = next_free_id(session.world(), &name);
                            match session.apply(&instance_patch(&id, &name, spawn_at)) {
                                Ok(_) => {
                                    *status = tf!("Added: {id}", "Añadido: {id}");
                                    *selected = Some(id);
                                }
                                Err(err) => *status = err,
                            }
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    ui.label(RichText::new(t("Basic pieces", "Piezas básicas")).weak());
                }
                for template in EntityTemplate::ALL {
                    if ui.button(template.label()).clicked() {
                        let id = next_free_id(session.world(), template.id_prefix());
                        match session.apply(&template.add_patch(&id, spawn_at)) {
                            Ok(_) => {
                                *status = tf!("Added: {id}", "Añadido: {id}");
                                *selected = Some(id);
                            }
                            Err(err) => *status = err,
                        }
                        ui.close_menu();
                    }
                }
            });
        });
    });

    let filter_id = ui.id().with("entity_filter");
    let mut filter: String = ui.data_mut(|d| d.get_temp(filter_id).unwrap_or_default());
    ui.add(
        egui::TextEdit::singleline(&mut filter)
            .hint_text(t(
                "🔍 Search by name or tag",
                "🔍 Buscar por nombre o etiqueta",
            ))
            .desired_width(f32::INFINITY),
    );
    ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
    let needle = filter.trim().to_lowercase();

    egui::ScrollArea::vertical()
        .id_salt("entity_list_scroll")
        .max_height(180.0)
        .show(ui, |ui| {
            for entity in &session.world().entities {
                let matches = needle.is_empty()
                    || entity.id.to_lowercase().contains(&needle)
                    || entity
                        .tags
                        .iter()
                        .any(|t| t.to_lowercase().contains(&needle));
                if !matches {
                    continue;
                }
                let is_selected = selected.as_deref() == Some(entity.id.as_str());
                if ui
                    .selectable_label(is_selected, entity_list_label(entity))
                    .clicked()
                {
                    *selected = Some(entity.id.clone());
                }
            }
        });
}

/// List row text: kind icon and id, plus the element for copies (`🎮  p1 · heroe`).
pub fn entity_list_label(e: &Entity) -> String {
    match &e.element {
        Some(element) => format!("{}  {} · {element}", kind_icon(e), e.id),
        None => format!("{}  {}", kind_icon(e), e.id),
    }
}

fn kind_icon(e: &Entity) -> &'static str {
    if e.controller.is_some() {
        "🎮"
    } else if e.has_tag("goal") {
        "🏁"
    } else if e.has_tag("hazard") {
        "⚠"
    } else if e.patrol.is_some() {
        "↔"
    } else {
        match e.shape {
            Shape::Box { .. } | Shape::Rect { .. } => "▪",
            Shape::Sphere { .. } | Shape::Circle { .. } => "●",
        }
    }
}

fn inspector(
    ui: &mut egui::Ui,
    session: &mut EditSession,
    selected: &mut Option<String>,
    status: &mut String,
    env: &PanelEnv,
) -> Option<String> {
    let (pin_path, files) = (env.pin_path, env.files);
    ui.label(RichText::new("Inspector").strong());
    let Some(id) = selected.clone() else {
        ui.weak(t(
            "Click an entity to edit it.",
            "Haz clic en una entidad para editarla.",
        ));
        return None;
    };
    let Some(entity) = session.world().get_entity(&id).cloned() else {
        *selected = None;
        return None;
    };
    let mut show_element = None;

    ui.horizontal(|ui| {
        ui.label(RichText::new(&entity.id).monospace().strong());
        ui.weak(shape_name(&entity.shape));
    });
    if !session.can_edit() {
        ui.colored_label(
            theme::WARNING,
            t("Press ⟲ Reset to edit.", "Pulsa ⟲ Reset para editar."),
        );
    }

    let mut edits: Vec<(Change, String)> = Vec::new();
    let mut delete = false;

    if let Some(def) = entity
        .element
        .as_deref()
        .and_then(|n| session.world().element(n))
    {
        ui.horizontal_wrapped(|ui| {
            ui.label(tf!("Copy of “{}”", "Copia de «{}»", def.name));
            if ui
                .button(t("See element", "Ver elemento"))
                .on_hover_text(t(
                    "Open the element in the Elements tab",
                    "Abrir el elemento en la pestaña Elementos",
                ))
                .clicked()
            {
                show_element = Some(def.name.clone());
            }
            let differs = has_overrides(def, &entity);
            if ui
                .add_enabled(
                    differs && session.can_edit(),
                    egui::Button::new(t("Same as the element", "Igual que el elemento")),
                )
                .on_hover_text(t(
                    "Remove this copy's own settings",
                    "Quitar los ajustes propios de esta copia",
                ))
                .clicked()
            {
                edits.push((Change::Apply, link_patch(&id, &def.name)));
            }
        });
    }

    ui.add_enabled_ui(session.can_edit(), |ui| {
        egui::Grid::new("inspector_grid")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label(t("Image", "Imagen"));
                ui.vertical(|ui| {
                    let (c, sprite) = sprite_editor(ui, &id, entity.sprite.as_ref(), files);
                    if c != Change::None {
                        edits.push((c, sprite_patch(&id, sprite.as_ref())));
                    }
                });
                ui.end_row();

                ui.label(t("3D model", "Modelo 3D"));
                ui.vertical(|ui| {
                    let (c, model) = model_editor(ui, &id, entity.model.as_ref(), files);
                    if c != Change::None {
                        edits.push((c, model_patch(&id, model.as_ref())));
                    }
                    let size = entity.model.as_ref().and_then(|m| {
                        files
                            .iter()
                            .find(|f| f.file == m.file)
                            .and_then(|f| f.model.as_ref())
                            .map(|info| info.size)
                    });
                    if let Some(patch) = size.and_then(|s| fit_body_patch(&id, &entity.shape, s)) {
                        if ui
                            .button(t("Fit the body to the model", "Ajustar el cuerpo al modelo"))
                            .on_hover_text(
                                t("Gives the body (what collides and rests on things) the model's proportions, keeping its height", "Da al cuerpo (con el que choca y se apoya) las proporciones del modelo, sin cambiar su altura"),
                            )
                            .clicked()
                        {
                            edits.push((Change::Apply, patch));
                        }
                    }
                });
                ui.end_row();

                let shown = SfxFor {
                    jump: entity.controller.is_some() && entity.physics.is_dynamic,
                    land: entity.physics.is_dynamic,
                    hurt: entity.hp.is_some(),
                };
                let (c, sfx) =
                    sfx_editor(ui, &id, entity.sfx.as_ref(), shown, files, env.listen);
                if c != Change::None {
                    edits.push((c, sfx_patch(&id, sfx.as_ref())));
                }

                ui.label(t("Size", "Tamaño"));
                let mut shape = entity.shape;
                let c = shape_editor(ui, &mut shape);
                if c != Change::None {
                    edits.push((c, shape_patch(&id, &shape)));
                }
                ui.end_row();

                ui.label(t("Position", "Posición"));
                let mut pos = entity.transform.pos;
                let c = vec3_editor(ui, &mut pos, 0.05, None);
                if c != Change::None {
                    edits.push((c, pos_patch(&id, pos)));
                }
                ui.end_row();

                ui.label(t("Rotation°", "Rotación°"));
                let mut rot = entity.transform.rot;
                let c = vec3_editor(ui, &mut rot, 1.0, None);
                if c != Change::None {
                    edits.push((c, rot_patch(&id, rot)));
                }
                ui.end_row();

                ui.label("Color");
                let mut rgb = [entity.color[0], entity.color[1], entity.color[2]];
                if ui.color_edit_button_rgb(&mut rgb).changed() {
                    edits.push((
                        Change::Preview,
                        color_patch(&id, [rgb[0], rgb[1], rgb[2], 1.0]),
                    ));
                }
                ui.end_row();
            });

        ui.add_space(4.0);
        ui.label(RichText::new(t("Behavior", "Comportamiento")).strong());
        let p = &entity.physics;
        if let Some((comp, value)) = behavior_editor(
            ui,
            [
                p.is_static,
                p.is_dynamic,
                p.has_collider,
                entity.controller.is_some(),
            ],
        ) {
            edits.push((Change::Apply, component_patch(&id, comp, value)));
        }

        let mut has_hp = entity.hp.is_some();
        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut has_hp, t("Health", "Vida"))
                .on_hover_text(t("It can take damage; hazards take away 1", "Puede recibir daño; los peligros le quitan 1"))
                .changed()
            {
                edits.push((Change::Apply, hp_patch(&id, has_hp.then_some(3))));
            }
            if let Some(h) = entity.hp {
                let mut max = h.max;
                let resp = ui.add(egui::DragValue::new(&mut max).range(1..=999));
                if classify(&resp) != Change::None {
                    edits.push((Change::Preview, hp_patch(&id, Some(max))));
                }
            }
        });

        let mut has_patrol = entity.patrol.is_some();
        if ui
            .checkbox(&mut has_patrol, t("Patrol (back and forth)", "Patrulla (va y viene)"))
            .changed()
        {
            let patch = if has_patrol {
                patrol_patch(
                    &id,
                    &Patrol {
                        start: entity.transform.pos,
                        end: entity.transform.pos + Vec3::new(3.0, 0.0, 0.0),
                        speed: 2.0,
                        progress: 0.0,
                        forward: true,
                    },
                )
            } else {
                component_patch(&id, "patrol", false)
            };
            edits.push((Change::Apply, patch));
        }
        if let Some(mut patrol) = entity.patrol {
            egui::Grid::new("patrol_grid")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(t("From", "Desde"));
                    let a = vec3_editor(ui, &mut patrol.start, 0.05, None);
                    ui.end_row();
                    ui.label(t("To", "Hasta"));
                    let b = vec3_editor(ui, &mut patrol.end, 0.05, None);
                    ui.end_row();
                    ui.label(t("Speed", "Velocidad"));
                    let resp = ui.add(
                        egui::DragValue::new(&mut patrol.speed)
                            .speed(0.05)
                            .range(0.0..=100.0),
                    );
                    let c = a.max(b).max(classify(&resp));
                    if c != Change::None {
                        edits.push((c, patrol_patch(&id, &patrol)));
                    }
                    ui.end_row();
                });
        }

        ui.add_space(4.0);
        if let Some((tag, add)) = tag_list_editor(ui, &id, &entity.tags, status) {
            match tag_patch(&id, &tag, add) {
                Ok(patch) => edits.push((Change::Apply, patch)),
                Err(err) => *status = err,
            }
        }

        ui.add_space(4.0);
        if ui
            .button(RichText::new(t("🗑 Delete entity", "🗑 Borrar entidad")).color(theme::DANGER))
            .clicked()
        {
            delete = true;
        }
    });

    // Notes for the AI stay available during Play: that's when problems show up.
    ui.add_space(6.0);
    pin_note(ui, &entity, status, pin_path);

    for (change, patch) in edits {
        let result = match change {
            Change::Preview => session.preview(&patch),
            Change::Apply => session.apply(&patch),
            Change::None => continue,
        };
        if let Err(err) = result {
            *status = err;
        }
    }
    if delete {
        delete_entity(session, selected, status, &id);
    }
    show_element
}

fn delete_entity(
    session: &mut EditSession,
    selected: &mut Option<String>,
    status: &mut String,
    id: &str,
) {
    if let Some(cam) = crate::cameras_panel::cams_using(session.world(), id).first() {
        *status = tf!(
            "The camera {cam} uses {id}. Change that camera before deleting it",
            "La cámara {cam} usa {id}. Cambia esa cámara antes de borrarlo"
        );
    } else {
        match session.apply(&delete_patch(id)) {
            Ok(_) => {
                *status = tf!(
                    "Deleted: {id} (Ctrl+Z to undo)",
                    "Borrado: {id} (Ctrl+Z para deshacer)"
                );
                *selected = None;
            }
            Err(err) => *status = err,
        }
    }
}

fn pin_note(ui: &mut egui::Ui, entity: &Entity, status: &mut String, pin_path: &Path) {
    ui.label(RichText::new(t("📌 Note for the AI", "📌 Nota para la IA")).strong());
    let note_id = ui.id().with(("pin_note", &entity.id));
    let mut note: String = ui.data_mut(|d| d.get_temp(note_id).unwrap_or_default());
    ui.add(
        egui::TextEdit::multiline(&mut note)
            .hint_text(t(
                "E.g.: make this platform faster",
                "Ej.: que esta plataforma vaya más rápido",
            ))
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    if ui
        .add_enabled(
            !note.trim().is_empty(),
            egui::Button::new(t("Save note", "Guardar nota")),
        )
        .clicked()
    {
        let p = entity.transform.pos;
        let pin = PinFeedback::new(&entity.id, [p.x, p.y, p.z], note.trim());
        match pin.append_to_file(pin_path) {
            Ok(count) => {
                *status = tf!(
                    "Note saved ({count} in {})",
                    "Nota guardada ({count} en {})",
                    pin_path.display()
                );
                note.clear();
            }
            Err(err) => {
                *status = tf!(
                    "Could not save the note: {err}",
                    "No se pudo guardar la nota: {err}"
                )
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(note_id, note));
}

fn shape_name(shape: &Shape) -> &'static str {
    match shape {
        Shape::Box { .. } => t("box", "caja"),
        Shape::Sphere { .. } => t("sphere", "esfera"),
        Shape::Rect { .. } => t("rectangle", "rectángulo"),
        Shape::Circle { .. } => t("circle", "círculo"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::parse_dsl;

    #[test]
    fn deleting_a_followed_entity_explains_why() {
        crate::i18n::set_lang(crate::i18n::Lang::Es);
        let w = parse_dsl(
            "scene t mode=3d\ncam principal follow=jugador\ne jugador @box(1,1,1) at(0,0,0)\n\
             e otro @box(1,1,1) at(3,0,0)",
        )
        .unwrap();
        let mut session = EditSession::new(w);
        let before = session.world().clone();
        let mut selected = Some("jugador".to_string());
        let mut status = String::new();
        delete_entity(&mut session, &mut selected, &mut status, "jugador");
        assert_eq!(*session.world(), before);
        assert!(selected.is_some());
        assert_eq!(
            status,
            "La cámara principal usa jugador. Cambia esa cámara antes de borrarlo"
        );
        delete_entity(&mut session, &mut selected, &mut status, "otro");
        assert_eq!(session.world().entities.len(), 1);
    }

    #[test]
    fn entity_list_label_shows_element() {
        let w = parse_dsl(
            "scene t mode=2d\ndef heroe @rect(1,2) +dyn +ctrl_basic\ne p1 :heroe at(0,1)\ne a @rect(1,1) at(0,0)",
        )
        .unwrap();
        assert_eq!(
            entity_list_label(w.get_entity("p1").unwrap()),
            "🎮  p1 · heroe"
        );
        assert_eq!(entity_list_label(w.get_entity("a").unwrap()), "▪  a");
    }
}
