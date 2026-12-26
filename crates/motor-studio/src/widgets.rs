//! Inspector widgets shared by the Escena and Elementos tabs.

use std::cell::Cell;
use std::hash::Hash;

use egui::RichText;
use glam::{Vec2, Vec3};
use motor_core::assets::{validate_sound_path, AssetKind};
use motor_core::{ModelFit, ModelRef, Sfx, Shape, Sprite};

use crate::asset_library::{guess_frames, AssetInfo};
use crate::i18n::t;
use crate::patches::{validate_tag, MIN_SIZE};

pub const MAX_SIZE: f32 = 1000.0;

/// How a widget change should be recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    None,
    /// Continuous edit (dragging, color picker): collapsed into one undo step on release.
    Preview,
    /// Discrete edit (checkbox, button, menu): its own undo step.
    Apply,
}

/// Continuous widget edits are previews; everything is committed on mouse release.
pub fn classify(resp: &egui::Response) -> Change {
    if resp.changed() {
        Change::Preview
    } else {
        Change::None
    }
}

pub fn vec3_editor(ui: &mut egui::Ui, v: &mut Vec3, speed: f64, min: Option<f32>) -> Change {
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

pub fn shape_editor(ui: &mut egui::Ui, shape: &mut Shape) -> Change {
    match shape {
        Shape::Box { size } => vec3_editor(ui, size, 0.05, Some(MIN_SIZE)),
        Shape::Rect { size } => vec2_editor(ui, size),
        Shape::Sphere { radius } | Shape::Circle { radius } => classify(
            &ui.add(
                egui::DragValue::new(radius)
                    .speed(0.02)
                    .range(MIN_SIZE..=MAX_SIZE)
                    .prefix(t("radius ", "radio ")),
            ),
        ),
    }
}

pub fn vec2_editor(ui: &mut egui::Ui, v: &mut Vec2) -> Change {
    ui.horizontal(|ui| {
        let a = ui.add(
            egui::DragValue::new(&mut v.x)
                .speed(0.05)
                .range(MIN_SIZE..=MAX_SIZE)
                .prefix(t("width ", "ancho ")),
        );
        let b = ui.add(
            egui::DragValue::new(&mut v.y)
                .speed(0.05)
                .range(MIN_SIZE..=MAX_SIZE)
                .prefix(t("height ", "alto ")),
        );
        classify(&a).max(classify(&b))
    })
    .inner
}

/// Image picker: "(ninguna)" or one of the PNGs in `assets/`, plus frames and speed.
/// Picking another file applies at once; dragging frames/speed is a preview.
pub fn sprite_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    current: Option<&Sprite>,
    files: &[AssetInfo],
) -> (Change, Option<Sprite>) {
    let mut change = Change::None;
    let mut result = current.cloned();
    let shown = current.map_or(t("(none)", "(ninguna)"), |s| s.file.as_str());
    egui::ComboBox::from_id_salt((id_salt, "sprite_file"))
        .selected_text(shown)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.is_none(), t("(none)", "(ninguna)"))
                .clicked()
                && current.is_some()
            {
                result = None;
                change = Change::Apply;
            }
            let images = files
                .iter()
                .filter(|f| f.kind == AssetKind::Image && f.is_valid());
            for f in images {
                let is_current = current.is_some_and(|s| s.file == f.file);
                if ui.selectable_label(is_current, &f.file).clicked() && !is_current {
                    result = Some(Sprite {
                        frames: guess_frames(f.width, f.height),
                        fps: current.map_or(Sprite::DEFAULT_FPS, |s| s.fps),
                        tile: current.map_or(0.0, |s| s.tile),
                        parallax: current.map_or(1.0, |s| s.parallax),
                        ..Sprite::still(f.file.clone())
                    });
                    change = Change::Apply;
                }
            }
            if !files.iter().any(|f| f.kind == AssetKind::Image) {
                ui.weak(t("No images in assets/", "No hay imágenes en assets/"));
            }
        });
    if change == Change::None {
        if let Some(sprite) = &mut result {
            ui.horizontal(|ui| {
                let frames = ui.add(
                    egui::DragValue::new(&mut sprite.frames)
                        .range(1..=64)
                        .prefix(t("frames ", "cuadros ")),
                );
                let fps = ui.add(
                    egui::DragValue::new(&mut sprite.fps)
                        .speed(0.2)
                        .range(1.0..=60.0)
                        .prefix(t("speed ", "velocidad "))
                        .suffix(" /s"),
                );
                change = classify(&frames).max(classify(&fps));
            });
        }
    }
    (change, result)
}

/// Picks the entity's 3D model (`.glb` in `assets/`) and how it fits the body.
pub fn model_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    current: Option<&ModelRef>,
    files: &[AssetInfo],
) -> (Change, Option<ModelRef>) {
    let mut change = Change::None;
    let mut result = current.cloned();
    let shown = current.map_or(t("(none)", "(ninguno)"), |m| m.file.as_str());
    egui::ComboBox::from_id_salt((id_salt, "model_file"))
        .selected_text(shown)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(current.is_none(), t("(none)", "(ninguno)"))
                .clicked()
                && current.is_some()
            {
                result = None;
                change = Change::Apply;
            }
            let models = files
                .iter()
                .filter(|f| f.kind == AssetKind::Model && f.is_valid());
            for f in models {
                let is_current = current.is_some_and(|m| m.file == f.file);
                if ui.selectable_label(is_current, &f.file).clicked() && !is_current {
                    result = Some(ModelRef {
                        file: f.file.clone(),
                        fit: current.map_or(ModelFit::Contain, |m| m.fit),
                    });
                    change = Change::Apply;
                }
            }
            if !files.iter().any(|f| f.kind == AssetKind::Model) {
                ui.weak(t(
                    "No 3D models (.glb) in assets/",
                    "No hay modelos 3D (.glb) en assets/",
                ));
            }
        });
    if change == Change::None {
        if let Some(model) = &mut result {
            let label = |fit: ModelFit| match fit {
                ModelFit::Contain => t("Inside the body", "Dentro del cuerpo"),
                ModelFit::Stretch => t("Stretched to the body", "Estirado al cuerpo"),
                ModelFit::None => t("Original size", "Tamaño original"),
            };
            egui::ComboBox::from_id_salt((id_salt, "model_fit"))
                .selected_text(label(model.fit))
                .show_ui(ui, |ui| {
                    for fit in [ModelFit::Contain, ModelFit::Stretch, ModelFit::None] {
                        if ui.selectable_label(model.fit == fit, label(fit)).clicked()
                            && model.fit != fit
                        {
                            model.fit = fit;
                            change = Change::Apply;
                        }
                    }
                });
        }
    }
    (change, result)
}

/// What the ▶ buttons need: the file being heard, and the one just asked for.
pub struct Listen<'a> {
    pub playing: Option<&'a str>,
    pub asked: &'a Cell<Option<(String, f32)>>,
}

/// ▶ (or ⏸ while it plays) for one sound.
pub fn listen_button(ui: &mut egui::Ui, file: &str, vol: f32, listen: &Listen) {
    let playing = listen.playing == Some(file);
    let (icon, hint) = if playing {
        ("⏸", t("Stop", "Parar"))
    } else {
        ("▶", t("Listen", "Escuchar"))
    };
    if ui.small_button(icon).on_hover_text(hint).clicked() {
        listen.asked.set(Some((file.to_string(), vol)));
    }
}

/// A list with "(ninguno)" and the sounds in `assets/`, and its ▶, which works while the list is
/// not `enabled`. `Some` when another one was picked.
pub fn sound_picker(
    ui: &mut egui::Ui,
    enabled: bool,
    salt: impl Hash,
    current: Option<&str>,
    vol: f32,
    files: &[AssetInfo],
    listen: &Listen,
) -> Option<Option<String>> {
    let mut picked = None;
    ui.horizontal(|ui| {
        let none = t("(none)", "(ninguno)");
        let list = egui::ComboBox::from_id_salt((salt, "sound_file"))
            .selected_text(current.unwrap_or(none));
        ui.add_enabled_ui(enabled, |ui| {
            list.show_ui(ui, |ui| {
                if ui.selectable_label(current.is_none(), none).clicked() && current.is_some() {
                    picked = Some(None);
                }
                let mut sounds = files
                    .iter()
                    .filter(|f| f.is_valid() && validate_sound_path(&f.file).is_ok())
                    .peekable();
                if sounds.peek().is_none() {
                    ui.weak(t("No sounds in assets/", "No hay sonidos en assets/"));
                }
                for f in sounds {
                    let is_current = current == Some(f.file.as_str());
                    if ui.selectable_label(is_current, &f.file).clicked() && !is_current {
                        picked = Some(Some(f.file.clone()));
                    }
                }
            });
        });
        if let Some(file) = current {
            listen_button(ui, file, vol, listen);
        }
    });
    picked
}

/// Volume as a percentage.
pub fn volume_slider(ui: &mut egui::Ui, vol: &mut f32) -> Change {
    let mut percent = (*vol * 100.0).round();
    let slider = egui::Slider::new(&mut percent, 0.0..=100.0)
        .integer()
        .suffix(" %")
        .text(t("volume", "volumen"));
    let change = classify(&ui.add(slider));
    if change != Change::None {
        *vol = percent / 100.0;
    }
    change
}

/// Which automatic sounds make sense for something with these components.
#[derive(Clone, Copy)]
pub struct SfxFor {
    /// Controlled by the player, with gravity.
    pub jump: bool,
    /// With gravity.
    pub land: bool,
    /// With health.
    pub hurt: bool,
}

/// A "Sounds" row of an inspector grid: the ones it makes by itself, with one volume. Nothing when
/// none makes sense and it has none.
pub fn sfx_editor(
    ui: &mut egui::Ui,
    salt: &str,
    current: Option<&Sfx>,
    shown: SfxFor,
    files: &[AssetInfo],
    listen: &Listen,
) -> (Change, Option<Sfx>) {
    let mut change = Change::None;
    let mut sfx = current.cloned().unwrap_or(Sfx {
        jump: None,
        land: None,
        hurt: None,
        vol: 1.0,
    });
    let vol = sfx.vol;
    let mut rows = vec![
        (t("When jumping", "Al saltar"), shown.jump, &mut sfx.jump),
        (
            t("When landing", "Al caer al suelo"),
            shown.land,
            &mut sfx.land,
        ),
        (
            t("When losing health", "Al perder vida"),
            shown.hurt,
            &mut sfx.hurt,
        ),
    ];
    rows.retain(|(_, fits, file)| *fits || file.is_some());
    if rows.is_empty() {
        return (change, None);
    }
    ui.label(t("Sounds", "Sonidos"));
    ui.vertical(|ui| {
        for (label, _, file) in rows {
            ui.weak(label);
            if let Some(picked) =
                sound_picker(ui, true, (salt, label), file.as_deref(), vol, files, listen)
            {
                *file = picked;
                change = Change::Apply;
            }
        }
        if current.is_some() && change == Change::None {
            change = volume_slider(ui, &mut sfx.vol);
        }
    });
    ui.end_row();
    let any = sfx.jump.is_some() || sfx.land.is_some() || sfx.hurt.is_some();
    (change, any.then_some(sfx))
}

/// The four behavior checkboxes. Returns the component that changed (`static`, `dyn`,
/// `col` or `ctrl_basic`) and its new value.
pub fn behavior_editor(
    ui: &mut egui::Ui,
    [is_static, is_dynamic, has_collider, controller]: [bool; 4],
) -> Option<(&'static str, bool)> {
    let mut changed = None;
    for (comp, label, on, hint) in [
        (
            "static",
            t("Fixed", "Fijo"),
            is_static,
            t("Never moves", "No se mueve nunca"),
        ),
        (
            "dyn",
            t("With gravity", "Con gravedad"),
            is_dynamic,
            t("Falls and can be pushed", "Cae y se puede empujar"),
        ),
        (
            "col",
            t("Solid", "Sólido"),
            has_collider,
            t("Other things collide with it", "Otras cosas chocan con él"),
        ),
        (
            "ctrl_basic",
            t("Controlled by the player", "Controlado por el jugador"),
            controller,
            t(
                "Moves with WASD/arrows and jumps with Space",
                "Se mueve con WASD/flechas y salta con Espacio",
            ),
        ),
    ] {
        let mut value = on;
        if ui.checkbox(&mut value, label).on_hover_text(hint).changed() {
            changed = Some((comp, value));
        }
    }
    changed
}

/// Tag chips with × plus a field to add one. Returns `(tag, true)` to add or
/// `(tag, false)` to remove; invalid input is reported in `status`.
pub fn tag_list_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    tags: &[String],
    status: &mut String,
) -> Option<(String, bool)> {
    let mut result = None;
    ui.label(RichText::new(t("Tags", "Etiquetas")).strong());
    ui.horizontal_wrapped(|ui| {
        for tag in tags {
            if ui
                .button(format!("{tag} ×"))
                .on_hover_text(t("Remove tag", "Quitar etiqueta"))
                .clicked()
            {
                result = Some((tag.clone(), false));
            }
        }
    });
    let tag_id = ui.id().with(("new_tag", id_salt));
    let mut new_tag: String = ui.data_mut(|d| d.get_temp(tag_id).unwrap_or_default());
    ui.horizontal(|ui| {
        let resp = ui.add(
            egui::TextEdit::singleline(&mut new_tag)
                .hint_text(t("goal, hazard, enemy…", "goal, hazard, enemigo…"))
                .desired_width(150.0),
        );
        let submit = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button(t("Add", "Añadir")).clicked() || submit {
            match validate_tag(&new_tag) {
                Ok(tag) => {
                    result = Some((tag.to_string(), true));
                    new_tag.clear();
                }
                Err(err) => *status = err,
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(tag_id, new_tag));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::parse_dsl;

    /// The rows of "Sonidos" for entity `h` of `scene`.
    fn rows(scene: &str) -> Vec<String> {
        let world = parse_dsl(&format!("scene a mode=2d\n{scene}")).unwrap();
        let e = world.get_entity("h").unwrap();
        let shown = SfxFor {
            jump: e.controller.is_some() && e.physics.is_dynamic,
            land: e.physics.is_dynamic,
            hurt: e.hp.is_some(),
        };
        let asked = Cell::new(None);
        let listen = Listen {
            playing: None,
            asked: &asked,
        };
        let frame = egui::Context::default().run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let (change, sfx) = sfx_editor(ui, "h", e.sfx.as_ref(), shown, &[], &listen);
                assert_eq!((change, sfx.as_ref()), (Change::None, e.sfx.as_ref()));
            });
        });
        let mut found = Vec::new();
        for s in frame.shapes {
            if let egui::Shape::Text(text) = s.shape {
                found.push(text.galley.text().to_string());
            }
        }
        found.retain(|t| t.starts_with("Al ") || t == "Sonidos" || t == "volumen");
        found
    }

    #[test]
    fn sfx_editor_shows_what_fits() {
        assert_eq!(rows("e h @rect(1,1) at(0,0) +static +col"), [""; 0]);
        assert_eq!(
            rows("e h @rect(1,1) at(0,0) +dyn +col"),
            ["Sonidos", "Al caer al suelo"]
        );
        assert_eq!(
            rows("e h @rect(1,1) at(0,0) +dyn +col +ctrl_basic +hp(3)"),
            ["Sonidos", "Al saltar", "Al caer al suelo", "Al perder vida"]
        );
        assert_eq!(
            rows("e h @rect(1,1) at(0,0) sfx(hurt=a.wav) +static"),
            ["Sonidos", "Al perder vida", "volumen"]
        );
    }
}
