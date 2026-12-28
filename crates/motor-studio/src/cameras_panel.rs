//! "Cámaras" in the Escena panel: the scene's `cam` lines. Every change is a `cam` patch, so it can
//! be undone.

use std::ops::RangeInclusive;

use egui::RichText;
use glam::Vec3;
use motor_core::{Cam, CamAim, CamFollow, CamLook, RuleAction, SceneMode, World};
use motor_render::Camera;

use crate::edit::EditSession;
use crate::i18n::{t, tf};
use crate::patches::{cam_first, cam_line, cam_remove};
use crate::widgets::{classify, vec3_editor, Change};

/// The cameras that follow or look at `entity`.
pub fn cams_using(world: &World, entity: &str) -> Vec<String> {
    world
        .cams
        .iter()
        .filter(|cam| match &cam.aim {
            CamAim::Follow(f) => f.target == entity,
            CamAim::Fixed { look, .. } => matches!(look, CamLook::Entity(id) if id == entity),
        })
        .map(|cam| cam.id.clone())
        .collect()
}

fn used_by_rule(world: &World, id: &str) -> bool {
    world
        .actions()
        .any(|a| matches!(a, RuleAction::Camera { id: used, .. } if used == id))
}

/// What the camera does: "Sigue a jugador · al empezar".
fn sentence(world: &World, cam: &Cam) -> String {
    let what = match &cam.aim {
        CamAim::Follow(f) => tf!("Follows {}", "Sigue a {}", f.target),
        CamAim::Fixed {
            look: CamLook::Entity(id),
            ..
        } => tf!("Still, looking at {id}", "Quieta, mirando a {id}"),
        CamAim::Fixed { .. } => t("Still", "Quieta").to_string(),
    };
    if world.cams.first().is_some_and(|first| first.id == cam.id) {
        tf!("{what} · at the start", "{what} · al empezar")
    } else {
        what
    }
}

fn player(world: &World) -> Option<&str> {
    let player = world.entities.iter().find(|e| e.controller.is_some())?;
    Some(&player.id)
}

/// A camera that stays where `view` is.
fn still_cam(id: &str, view: &Camera) -> Cam {
    match view.mode {
        SceneMode::D2 => Cam {
            zoom: view.zoom,
            ..Cam::fixed(id, view.pan.extend(0.0), CamLook::Point(Vec3::ZERO))
        },
        SceneMode::D3 => Cam {
            fov: view.fov_y.to_degrees(),
            ..Cam::fixed(id, view.eye, CamLook::Point(view.target))
        },
    }
}

/// The camera that "Añadir cámara" creates: it follows the player or, without one, stays where
/// `view` is.
fn new_cam(world: &World, view: &Camera) -> Cam {
    let id = (1..)
        .map(|n| format!("camara_{n}"))
        .find(|id| world.cam(id).is_none())
        .expect("there is always a free number");
    match player(world) {
        Some(player) => Cam::follow(&id, player),
        None => still_cam(&id, view),
    }
}

/// The ranges are those of the scene language, so that every value in a file fits.
fn slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: RangeInclusive<N>,
    label: &str,
) -> Change {
    classify(&ui.add(egui::Slider::new(value, range).text(label)))
}

/// A [`slider`] with more room for the small values.
fn fine_slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    label: &str,
) -> Change {
    let slider = egui::Slider::new(value, range).text(label);
    classify(&ui.add(slider.logarithmic(true).smallest_positive(0.01)))
}

/// The entity (or `other` text) chosen in a list; `None` if it did not change.
fn entity_picker(
    ui: &mut egui::Ui,
    salt: (&str, &str),
    world: &World,
    other: Option<&str>,
    current: &str,
) -> Option<String> {
    let ids = world.entities.iter().map(|e| e.id.as_str());
    let mut chosen = None;
    egui::ComboBox::from_id_salt(salt)
        .selected_text(current)
        .show_ui(ui, |ui| {
            for id in other.into_iter().chain(ids) {
                if ui.selectable_label(id == current, id).clicked() {
                    chosen = Some(id.to_string());
                }
            }
        });
    chosen.filter(|id| id != current)
}

fn settings(ui: &mut egui::Ui, world: &World, cam: &mut Cam, view: &Camera) -> Change {
    let mut change = Change::None;
    let is_3d = world.config.mode == SceneMode::D3;
    let id = cam.id.clone();
    let follows = matches!(cam.aim, CamAim::Follow(_));
    ui.horizontal(|ui| {
        let target = player(world).or(world.entities.first().map(|e| e.id.as_str()));
        let follow = egui::SelectableLabel::new(follows, t("Follows", "Sigue a"));
        if ui.add_enabled(target.is_some(), follow).clicked() && !follows {
            cam.aim = CamAim::Follow(CamFollow::new(target.unwrap_or_default()));
            change = Change::Apply;
        }
        if ui
            .selectable_label(!follows, t("Still", "Quieta"))
            .on_hover_text(t(
                "Stays where the view is now",
                "Se queda donde está la vista ahora",
            ))
            .clicked()
            && follows
        {
            *cam = still_cam(&id, view);
            change = Change::Apply;
        }
    });
    match &mut cam.aim {
        CamAim::Follow(f) => {
            if let Some(target) = entity_picker(ui, ("cam_follow", &id), world, None, &f.target) {
                f.target = target;
                change = Change::Apply;
            }
            if is_3d {
                change = change
                    .max(fine_slider(
                        ui,
                        &mut f.dist,
                        0.5..=500.0,
                        t("Distance", "Distancia"),
                    ))
                    .max(slider(ui, &mut f.yaw, -360..=360, t("Turn", "Giro")))
                    .max(slider(ui, &mut f.pitch, -89..=89, t("Tilt", "Inclinación")));
            }
            change = change
                .max(fine_slider(
                    ui,
                    &mut f.height,
                    -100.0..=100.0,
                    t("Height", "Altura"),
                ))
                .max(fine_slider(
                    ui,
                    &mut f.smooth,
                    0.0..=10.0,
                    t("Smoothness", "Suavidad"),
                ));
            if is_3d {
                let text = t(
                    "The player can turn it with the right button",
                    "El jugador puede girarla con el botón derecho",
                );
                if ui.checkbox(&mut f.orbit, text).changed() {
                    change = Change::Apply;
                }
            }
        }
        CamAim::Fixed { at, look } => {
            ui.label(t("Position", "Posición"));
            if is_3d {
                change = change.max(vec3_editor(ui, at, 0.1, None));
                ui.label(t("Looks at", "Mira a"));
                let point = t("a point", "un punto");
                let current = match look {
                    CamLook::Entity(id) => id.clone(),
                    CamLook::Point(_) => point.to_string(),
                };
                ui.horizontal(|ui| {
                    if let Some(id) =
                        entity_picker(ui, ("cam_look", &id), world, Some(point), &current)
                    {
                        *look = match look {
                            // Where that entity is now.
                            CamLook::Entity(old) if id == point => {
                                let old = world.get_entity(old);
                                CamLook::Point(old.map_or(Vec3::ZERO, |e| e.transform.pos))
                            }
                            _ => CamLook::Entity(id),
                        };
                        change = Change::Apply;
                    }
                    if let CamLook::Point(p) = look {
                        change = change.max(vec3_editor(ui, p, 0.1, None));
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    for (axis, value) in [("x ", &mut at.x), ("y ", &mut at.y)] {
                        let drag = egui::DragValue::new(value).speed(0.1).prefix(axis);
                        change = change.max(classify(&ui.add(drag)));
                    }
                });
            }
        }
    }
    change.max(if is_3d {
        slider(ui, &mut cam.fov, 10.0..=120.0, t("Angle", "Ángulo"))
    } else {
        fine_slider(ui, &mut cam.zoom, 0.05..=100.0, t("Zoom", "Acercamiento"))
    })
}

/// Returns the camera to look from, when the user asks for it. `view` is what Studio shows now.
pub fn ui(
    ui: &mut egui::Ui,
    session: &mut EditSession,
    status: &mut String,
    view: &Camera,
) -> Option<String> {
    let mut look_from = None;
    let mut patch: Option<(Change, String)> = None;

    ui.label(RichText::new(t("Cameras", "Cámaras")).strong());
    ui.add_enabled_ui(session.can_edit(), |ui| {
        let world = session.world();
        if world.cams.is_empty() {
            ui.weak(match world.config.mode {
                SceneMode::D2 => t(
                    "Without cameras, the game is seen following the player.",
                    "Sin cámaras, el juego se ve siguiendo al jugador.",
                ),
                SceneMode::D3 => t(
                    "Without cameras, the game is seen from a still view.",
                    "Sin cámaras, el juego se ve desde una vista quieta.",
                ),
            });
        }
        for cam in &world.cams {
            egui::CollapsingHeader::new(format!("{}: {}", cam.id, sentence(world, cam)))
                .id_salt(("cam", &cam.id))
                .show(ui, |ui| {
                    let mut edited = cam.clone();
                    let mut change = Change::None;
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(t("See from this camera", "Ver desde esta cámara"))
                            .clicked()
                        {
                            look_from = Some(cam.id.clone());
                        }
                        if matches!(cam.aim, CamAim::Fixed { .. })
                            && ui
                                .button(t("Use the current view", "Usar la vista actual"))
                                .clicked()
                        {
                            edited = still_cam(&cam.id, view);
                            change = Change::Apply;
                        }
                        if world.cams[0].id != cam.id
                            && ui
                                .button(t("Use at the start", "Usar al empezar"))
                                .clicked()
                        {
                            patch = Some((Change::Apply, cam_first(world, &cam.id)));
                        }
                        let delete = egui::Button::new(t("Delete", "Borrar"));
                        if ui
                            .add_enabled(!used_by_rule(world, &cam.id), delete)
                            .on_disabled_hover_text(t(
                                "A rule or button uses this camera",
                                "Una regla o un botón usa esta cámara",
                            ))
                            .clicked()
                        {
                            patch = Some((Change::Apply, cam_remove(&cam.id)));
                        }
                    });
                    if change == Change::None {
                        change = settings(ui, world, &mut edited, view);
                    }
                    if change != Change::None {
                        patch = Some((change, cam_line(&edited)));
                    }
                });
        }
        if ui.button(t("➕ Add camera", "➕ Añadir cámara")).clicked() {
            patch = Some((Change::Apply, cam_line(&new_cam(world, view))));
        }
    });

    if let Some((change, patch)) = patch {
        let result = match change {
            Change::Preview => session.preview(&patch),
            _ => session.apply(&patch),
        };
        if let Err(err) = result {
            *status = if err.contains("cannot be the same point") {
                t(
                    "The camera cannot be at the same point it looks at. Move one of them",
                    "La cámara no puede estar en el mismo punto al que mira. Mueve uno de los dos",
                )
                .to_string()
            } else {
                err
            };
        }
    }
    look_from
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{set_lang, Lang};
    use motor_core::{format_cam, parse_dsl};

    #[test]
    fn sentences_read_like_spanish() {
        set_lang(Lang::Es);
        let w = parse_dsl(
            "scene s mode=3d\ncam a follow=jugador\ncam b at(10,6,-4) look=faro\n\
             e jugador @box(1,2,1) at(0,0,0)\ne faro @box(1,4,1) at(5,0,0)",
        )
        .unwrap();
        assert_eq!(sentence(&w, &w.cams[0]), "Sigue a jugador · al empezar");
        assert_eq!(sentence(&w, &w.cams[1]), "Quieta, mirando a faro");
        assert_eq!(cams_using(&w, "faro"), ["b"]);

        let w = parse_dsl("scene s mode=2d\ncam a at(1,0)\ncam b at(0,0)").unwrap();
        assert_eq!(sentence(&w, &w.cams[1]), "Quieta");
    }

    #[test]
    fn new_camera_follows_the_player_or_keeps_the_view() {
        let w = parse_dsl(
            "scene s mode=3d\ne x @box(1,1,1) at(0,0,0)\ne h @box(1,2,1) at(0,0,0) +ctrl_basic",
        )
        .unwrap();
        let mut session = EditSession::new(w);
        let view = Camera::default_3d();
        for name in ["camara_1", "camara_2"] {
            let cam = new_cam(session.world(), &view);
            assert_eq!(format_cam(&cam), format!("cam {name} follow=h"));
            session.apply(&cam_line(&cam)).unwrap();
        }
        assert!(session.undo());
        assert_eq!(session.world().cams.len(), 1);

        // Without a player, what is seen now is what the camera shows.
        for mut view in [Camera::default_3d(), Camera::default_2d()] {
            view.orbit(0.3, 0.1);
            view.pan = glam::Vec2::new(3.0, 4.0);
            view.zoom = 2.0;
            let mut w = World::default();
            w.config.mode = view.mode;
            let mut session = EditSession::new(w);
            session
                .apply(&cam_line(&new_cam(session.world(), &view)))
                .unwrap();
            let seen = motor_render::camera_of(session.world(), "camara_1", 1.5).unwrap();
            if view.mode == SceneMode::D2 {
                assert_eq!((seen.pan, seen.zoom), (view.pan, view.zoom));
            } else {
                assert!(seen.eye.distance(view.eye) < 1e-3);
                assert!(seen.target.distance(view.target) < 1e-3);
            }
        }
    }

    #[test]
    fn cam_first_reorders_in_one_undo_step() {
        let w = parse_dsl(
            "scene s mode=3d\ncam a follow=h\ncam b at(5,5,5) look=h\n\
             e h @box(1,1,1) at(0,0,0)\non start -> camera(b)",
        )
        .unwrap();
        let mut session = EditSession::new(w);
        let ids = |s: &EditSession| -> Vec<String> {
            s.world().cams.iter().map(|c| c.id.clone()).collect()
        };
        session.apply(&cam_first(session.world(), "b")).unwrap();
        assert_eq!(ids(&session), ["b", "a"]);
        assert!(session.undo());
        assert_eq!(ids(&session), ["a", "b"]);
    }

    #[test]
    fn camera_used_by_button_cannot_be_deleted() {
        let w = parse_dsl(
            "scene s mode=3d\ncam a follow=h\ncam b at(5,5,5) look=h\n\
             ui ver button(Ver) -> camera(b)\ne h @box(1,1,1) at(0,0,0)",
        )
        .unwrap();
        assert!(!used_by_rule(&w, "a"));
        assert!(used_by_rule(&w, "b"));
    }

    /// Drawing the section, without touching anything, changes nothing, whatever the values.
    #[test]
    fn drawing_the_cameras_leaves_them_as_they_are() {
        for text in [
            "scene s mode=3d\ncam a follow=h dist=400 height=-90 yaw=350 smooth=9 fov=12.34 orbit\n\
             cam b at(1.2345,2,3) look=h\ncam c at(1,2,3)\ne h @box(1,1,1) at(0,0,0)",
            "scene s mode=2d\ncam a follow=h bounds(-9,-9..9,9) deadzone(2,1) zoom=0.05\n\
             cam b at(1,2) zoom=77\ne h @rect(1,1) at(0,0)",
        ] {
            let mut session = EditSession::new(parse_dsl(text).unwrap());
            let before = session.world().clone();
            let ctx = egui::Context::default();
            ctx.memory_mut(|m| m.set_everything_is_visible(true));
            let view = Camera::for_mode(before.config.mode);
            for _ in 0..3 {
                let _ = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let mut status = String::new();
                        assert!(super::ui(ui, &mut session, &mut status, &view).is_none());
                        assert_eq!(status, "");
                    });
                });
            }
            assert_eq!(*session.world(), before);
        }
    }
}
