//! "Escena" side panel: entity list, inspector and game rules. Every edit becomes a DSL
//! patch applied through [`EditSession`], so it can be undone.

use std::path::Path;

use egui::{Color32, RichText};
use glam::{Vec2, Vec3};
use motor_core::{Entity, Patrol, RuleAction, RuleEvent, Shape};

use crate::edit::EditSession;
use crate::patches::{
    color_patch, component_patch, delete_patch, patrol_patch, pos_patch, rot_patch, rule_patch,
    shape_patch, tag_patch, MIN_SIZE,
};
use crate::pin_feedback::PinFeedback;
use crate::templates::{next_free_id, EntityTemplate};

const MAX_SIZE: f32 = 1000.0;

/// How a widget change should be recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Change {
    None,
    /// Continuous edit (dragging, color picker): collapsed into one undo step on release.
    Preview,
    /// Discrete edit (checkbox, button, menu): its own undo step.
    Apply,
}

/// Side panel content for the Escena tab.
///
/// `spawn_at` is where new entities appear (the point the camera looks at).
pub fn ui(
    ui: &mut egui::Ui,
    session: &mut EditSession,
    selected: &mut Option<String>,
    status: &mut String,
    pin_path: &Path,
    spawn_at: Vec3,
) {
    // Continuous edits end when the mouse button is released.
    if !ui.input(|i| i.pointer.any_down()) {
        session.commit_preview();
    }

    entity_list(ui, session, selected, status, spawn_at);
    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("inspector_scroll")
        .show(ui, |ui| {
            inspector(ui, session, selected, status, pin_path);
            ui.separator();
            rules(ui, session, status);
        });
}

fn entity_list(
    ui: &mut egui::Ui,
    session: &mut EditSession,
    selected: &mut Option<String>,
    status: &mut String,
    spawn_at: Vec3,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Entidades").strong());
        ui.add_enabled_ui(session.can_edit(), |ui| {
            ui.menu_button("➕ Añadir", |ui| {
                for template in EntityTemplate::ALL {
                    if ui.button(template.label()).clicked() {
                        let id = next_free_id(session.world(), template.id_prefix());
                        match session.apply(&template.add_patch(&id, spawn_at)) {
                            Ok(_) => {
                                *status = format!("Añadido: {id}");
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
            .hint_text("🔍 Buscar por nombre o etiqueta")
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
                let label = format!("{}  {}", kind_icon(entity), entity.id);
                if ui.selectable_label(is_selected, label).clicked() {
                    *selected = Some(entity.id.clone());
                }
            }
        });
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
    pin_path: &Path,
) {
    ui.label(RichText::new("Inspector").strong());
    let Some(id) = selected.clone() else {
        ui.weak("Haz clic en una entidad para editarla.");
        return;
    };
    let Some(entity) = session.world().get_entity(&id).cloned() else {
        *selected = None;
        return;
    };

    ui.horizontal(|ui| {
        ui.label(RichText::new(&entity.id).monospace().strong());
        ui.weak(shape_name(&entity.shape));
    });
    if !session.can_edit() {
        ui.colored_label(
            Color32::from_rgb(240, 190, 80),
            "Pulsa ⟲ Reset para editar.",
        );
    }

    let mut edits: Vec<(Change, String)> = Vec::new();
    let mut delete = false;

    ui.add_enabled_ui(session.can_edit(), |ui| {
        egui::Grid::new("inspector_grid")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Tamaño");
                let mut shape = entity.shape;
                let c = shape_editor(ui, &mut shape);
                if c != Change::None {
                    edits.push((c, shape_patch(&id, &shape)));
                }
                ui.end_row();

                ui.label("Posición");
                let mut pos = entity.transform.pos;
                let c = vec3_editor(ui, &mut pos, 0.05, None);
                if c != Change::None {
                    edits.push((c, pos_patch(&id, pos)));
                }
                ui.end_row();

                ui.label("Rotación°");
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
        ui.label(RichText::new("Comportamiento").strong());
        let p = &entity.physics;
        for (comp, label, on, hint) in [
            ("static", "Fijo", p.is_static, "No se mueve nunca"),
            (
                "dyn",
                "Con gravedad",
                p.is_dynamic,
                "Cae y se puede empujar",
            ),
            ("col", "Sólido", p.has_collider, "Otras cosas chocan con él"),
            (
                "ctrl_basic",
                "Controlado por el jugador",
                entity.controller.is_some(),
                "Se mueve con WASD/flechas y salta con Espacio",
            ),
        ] {
            let mut value = on;
            if ui.checkbox(&mut value, label).on_hover_text(hint).changed() {
                edits.push((Change::Apply, component_patch(&id, comp, value)));
            }
        }

        let mut has_patrol = entity.patrol.is_some();
        if ui
            .checkbox(&mut has_patrol, "Patrulla (va y viene)")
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
                    ui.label("Desde");
                    let a = vec3_editor(ui, &mut patrol.start, 0.05, None);
                    ui.end_row();
                    ui.label("Hasta");
                    let b = vec3_editor(ui, &mut patrol.end, 0.05, None);
                    ui.end_row();
                    ui.label("Velocidad");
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
        ui.label(RichText::new("Etiquetas").strong());
        ui.horizontal_wrapped(|ui| {
            for tag in &entity.tags {
                if ui
                    .button(format!("{tag} ✕"))
                    .on_hover_text("Quitar etiqueta")
                    .clicked()
                {
                    match tag_patch(&id, tag, false) {
                        Ok(patch) => edits.push((Change::Apply, patch)),
                        Err(err) => *status = err,
                    }
                }
            }
        });
        let tag_id = ui.id().with(("new_tag", &id));
        let mut new_tag: String = ui.data_mut(|d| d.get_temp(tag_id).unwrap_or_default());
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut new_tag)
                    .hint_text("goal, hazard, enemigo…")
                    .desired_width(150.0),
            );
            let submit = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Añadir").clicked() || submit {
                match tag_patch(&id, &new_tag, true) {
                    Ok(patch) => {
                        edits.push((Change::Apply, patch));
                        new_tag.clear();
                    }
                    Err(err) => *status = err,
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(tag_id, new_tag));

        ui.add_space(4.0);
        if ui
            .button(RichText::new("🗑 Borrar entidad").color(Color32::from_rgb(240, 110, 100)))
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
        match session.apply(&delete_patch(&id)) {
            Ok(_) => {
                *status = format!("Borrado: {id} (Ctrl+Z para deshacer)");
                *selected = None;
            }
            Err(err) => *status = err,
        }
    }
}

fn pin_note(ui: &mut egui::Ui, entity: &Entity, status: &mut String, pin_path: &Path) {
    ui.label(RichText::new("📌 Nota para la IA").strong());
    let note_id = ui.id().with(("pin_note", &entity.id));
    let mut note: String = ui.data_mut(|d| d.get_temp(note_id).unwrap_or_default());
    ui.add(
        egui::TextEdit::multiline(&mut note)
            .hint_text("Ej.: que esta plataforma vaya más rápido")
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    if ui
        .add_enabled(!note.trim().is_empty(), egui::Button::new("Guardar nota"))
        .clicked()
    {
        let p = entity.transform.pos;
        let pin = PinFeedback::new(&entity.id, [p.x, p.y, p.z], note.trim());
        match pin.append_to_file(pin_path) {
            Ok(count) => {
                *status = format!("Nota guardada ({count} en {})", pin_path.display());
                note.clear();
            }
            Err(err) => *status = format!("No se pudo guardar la nota: {err}"),
        }
    }
    ui.data_mut(|d| d.insert_temp(note_id, note));
}

fn rules(ui: &mut egui::Ui, session: &mut EditSession, status: &mut String) {
    ui.label(RichText::new("Reglas del juego").strong());
    let mut patches = Vec::new();
    ui.add_enabled_ui(session.can_edit(), |ui| {
        egui::Grid::new("rules_grid").num_columns(2).show(ui, |ui| {
            for (event, label) in [
                (RuleEvent::Goal, "Al tocar la meta"),
                (RuleEvent::Hazard, "Al tocar un peligro"),
                (RuleEvent::Oob, "Al caerse"),
            ] {
                ui.label(label);
                let current = session.world().rule_for(event);
                let mut choice = current;
                egui::ComboBox::from_id_salt(("rule", label))
                    .selected_text(action_label(choice))
                    .show_ui(ui, |ui| {
                        for option in [
                            None,
                            Some(RuleAction::Win),
                            Some(RuleAction::Lose),
                            Some(RuleAction::Respawn),
                        ] {
                            ui.selectable_value(&mut choice, option, action_label(option));
                        }
                    });
                if choice != current {
                    patches.push(rule_patch(event, choice));
                }
                ui.end_row();
            }
        });
    });
    for patch in patches {
        if let Err(err) = session.apply(&patch) {
            *status = err;
        }
    }
}

fn action_label(action: Option<RuleAction>) -> &'static str {
    match action {
        None => "nada",
        Some(RuleAction::Win) => "ganar",
        Some(RuleAction::Lose) => "perder",
        Some(RuleAction::Respawn) => "reaparecer",
    }
}

fn shape_name(shape: &Shape) -> &'static str {
    match shape {
        Shape::Box { .. } => "caja",
        Shape::Sphere { .. } => "esfera",
        Shape::Rect { .. } => "rectángulo",
        Shape::Circle { .. } => "círculo",
    }
}

/// Continuous widget edits are previews; everything is committed on mouse release.
fn classify(resp: &egui::Response) -> Change {
    if resp.changed() {
        Change::Preview
    } else {
        Change::None
    }
}

fn vec3_editor(ui: &mut egui::Ui, v: &mut Vec3, speed: f64, min: Option<f32>) -> Change {
    ui.horizontal(|ui| {
        let mut change = Change::None;
        for (axis, value) in ["x", "y", "z"]
            .into_iter()
            .zip([&mut v.x, &mut v.y, &mut v.z])
        {
            let mut drag = egui::DragValue::new(value)
                .speed(speed)
                .prefix(format!("{axis} "));
            if let Some(min) = min {
                drag = drag.range(min..=MAX_SIZE);
            }
            change = change.max(classify(&ui.add(drag)));
        }
        change
    })
    .inner
}

fn shape_editor(ui: &mut egui::Ui, shape: &mut Shape) -> Change {
    match shape {
        Shape::Box { size } => vec3_editor(ui, size, 0.05, Some(MIN_SIZE)),
        Shape::Rect { size } => vec2_editor(ui, size),
        Shape::Sphere { radius } | Shape::Circle { radius } => classify(
            &ui.add(
                egui::DragValue::new(radius)
                    .speed(0.02)
                    .range(MIN_SIZE..=MAX_SIZE)
                    .prefix("radio "),
            ),
        ),
    }
}

fn vec2_editor(ui: &mut egui::Ui, v: &mut Vec2) -> Change {
    ui.horizontal(|ui| {
        let a = ui.add(
            egui::DragValue::new(&mut v.x)
                .speed(0.05)
                .range(MIN_SIZE..=MAX_SIZE)
                .prefix("ancho "),
        );
        let b = ui.add(
            egui::DragValue::new(&mut v.y)
                .speed(0.05)
                .range(MIN_SIZE..=MAX_SIZE)
                .prefix("alto "),
        );
        classify(&a).max(classify(&b))
    })
    .inner
}
