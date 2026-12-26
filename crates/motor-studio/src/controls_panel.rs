//! "Controles" in the Escena panel: the keys, mouse and gamepad buttons of each input action.
//! "+" waits for the next key or button and adds it; every change is an `input` patch, so it
//! can be undone.

use egui::RichText;
use motor_core::logic::validate_var_name;
use motor_core::{effective_bindings, is_builtin_action, RuleEvent, World};
use motor_player::Pressed;

use crate::controls::{action_label, key_label};
use crate::edit::EditSession;
use crate::i18n::{t, tf};
use crate::patches::set_input;

/// Waiting for a key for `action`. `held` are the keys that were already down, which only
/// count once released and pressed again.
#[derive(Debug, Clone, Default)]
struct Capture {
    action: String,
    held: Vec<String>,
}

impl Capture {
    fn new(action: &str, pressed: &Pressed) -> Self {
        Self {
            action: action.to_string(),
            held: pressed.0.iter().map(|k| k.to_string()).collect(),
        }
    }

    /// The first key pressed since the capture started, if any.
    fn step(&mut self, pressed: &Pressed) -> Option<&'static str> {
        self.held.retain(|k| pressed.0.contains(k.as_str()));
        pressed
            .0
            .iter()
            .copied()
            .find(|k| !self.held.iter().any(|h| h == k))
    }
}

fn keys_of(world: &World, action: &str) -> Vec<String> {
    effective_bindings(world)
        .into_iter()
        .find(|(a, _)| a == action)
        .map(|(_, k)| k)
        .unwrap_or_default()
}

/// The patch that adds `key` to `action` (creating the action), or `None` if it has it.
fn add_key_patch(world: &World, action: &str, key: &str) -> Option<String> {
    let mut keys = keys_of(world, action);
    if keys.iter().any(|k| k == key) {
        return None;
    }
    keys.push(key.to_string());
    Some(set_input(action, &keys))
}

fn remove_key_patch(world: &World, action: &str, key: &str) -> String {
    let keys: Vec<String> = keys_of(world, action)
        .into_iter()
        .filter(|k| k != key)
        .collect();
    set_input(action, &keys)
}

/// Why `name` cannot be a new action, in Spanish, or `None` if it can.
fn new_action_error(name: &str, world: &World) -> Option<String> {
    if name.is_empty() {
        return Some(
            t(
                "Type a name for the action",
                "Escribe un nombre para la acción",
            )
            .to_string(),
        );
    }
    if validate_var_name(name).is_err() {
        return Some(
            t(
                "Use letters, numbers and _, not starting with a number",
                "Usa letras, números y _, sin empezar por un número",
            )
            .to_string(),
        );
    }
    if effective_bindings(world).iter().any(|(a, _)| a == name) {
        return Some(tf!(
            "The action '{}' already exists",
            "Ya existe la acción '{}'",
            action_label(name)
        ));
    }
    None
}

fn used_by_rule(world: &World, action: &str) -> bool {
    world
        .rules
        .iter()
        .any(|r| r.event == RuleEvent::Press(action.to_string()))
}

pub fn ui(ui: &mut egui::Ui, session: &mut EditSession, status: &mut String, pressed: &Pressed) {
    let capture_id = egui::Id::new("controls_capture");
    let name_id = egui::Id::new("controls_new_name");
    let mut capture: Option<Capture> = ui.data(|d| d.get_temp(capture_id));
    let mut new_name: String = ui.data(|d| d.get_temp(name_id)).unwrap_or_default();
    let mut patch: Option<String> = None;

    ui.label(RichText::new(t("Controls", "Controles")).strong());
    ui.label(
        RichText::new(t(
            "The keys, mouse and gamepad buttons for each player action.",
            "Las teclas, el ratón y el mando de cada acción del jugador.",
        ))
        .weak(),
    );
    ui.add_enabled_ui(session.can_edit(), |ui| {
        let world = session.world();
        let mut rows = effective_bindings(world);
        if let Some(c) = &capture {
            if !rows.iter().any(|(a, _)| *a == c.action) {
                rows.push((c.action.clone(), Vec::new()));
            }
        }
        for (action, keys) in &rows {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(action_label(action)).strong());
                for key in keys {
                    let text = if keys.len() > 1 {
                        format!("{} ×", key_label(key))
                    } else {
                        key_label(key)
                    };
                    let button = ui.small_button(text);
                    if keys.len() > 1 && button.on_hover_text(t("Remove this key", "Quitar esta tecla")).clicked() {
                        patch = Some(remove_key_patch(world, action, key));
                    }
                }
                let waiting = capture.as_ref().is_some_and(|c| c.action == *action);
                if waiting {
                    if ui.small_button(t("Cancel", "Cancelar")).clicked() {
                        capture = None;
                    }
                } else if ui
                    .small_button("+")
                    .on_hover_text(t("Add a key or a button", "Añadir una tecla o un botón"))
                    .clicked()
                {
                    capture = Some(Capture::new(action, pressed));
                }
                let changed = world.inputs.iter().any(|b| b.action == *action);
                if is_builtin_action(action) {
                    if changed
                        && ui
                            .small_button(t("Restore", "Restablecer"))
                            .on_hover_text(t("Go back to the default keys", "Volver a las teclas de siempre"))
                            .clicked()
                    {
                        patch = Some(set_input(action, &[]));
                    }
                } else if changed
                    && ui
                        .small_button(t("Delete", "Borrar"))
                        .on_hover_text(t("Delete this action", "Borrar esta acción"))
                        .clicked()
                {
                    if used_by_rule(world, action) {
                        *status = tf!(
                            "A rule uses the action '{action}': delete or change that rule first.", "La acción '{action}' la usa una regla: borra o cambia esa regla primero."
                        );
                    } else {
                        patch = Some(set_input(action, &[]));
                    }
                }
            });
            if capture.as_ref().is_some_and(|c| c.action == *action) {
                ui.label(
                    RichText::new(
                        t("Press a key or a gamepad button, or click on the scene…", "Pulsa una tecla o un botón del mando, o haz clic sobre la escena…"),
                    )
                    .italics(),
                );
            }
        }

        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut new_name)
                    .hint_text(t("new action, e.g. run", "nueva acción, p. ej. correr"))
                    .desired_width(150.0),
            );
            if ui.button(t("Add action", "Añadir acción")).clicked() {
                match new_action_error(new_name.trim(), world) {
                    Some(err) => *status = err,
                    None => {
                        capture = Some(Capture::new(new_name.trim(), pressed));
                        new_name.clear();
                    }
                }
            }
        });
    });

    if let Some(c) = &mut capture {
        ui.ctx().request_repaint();
        if let Some(key) = c.step(pressed) {
            patch = add_key_patch(session.world(), &c.action, key);
            capture = None;
        }
    }
    if let Some(p) = patch {
        if let Err(err) = session.apply(&p) {
            *status = err;
        }
    }
    ui.data_mut(|d| {
        match capture {
            Some(c) => d.insert_temp(capture_id, c),
            None => d.remove::<Capture>(capture_id),
        }
        d.insert_temp(name_id, new_name);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::parse_dsl;

    fn pressed(keys: &[&'static str]) -> Pressed {
        Pressed(keys.iter().copied().collect())
    }

    #[test]
    fn capture_waits_for_a_new_press() {
        // The click on "+" is still down when the capture starts: it does not count.
        let mut c = Capture::new("jump", &pressed(&["MouseLeft"]));
        assert_eq!(c.step(&pressed(&["MouseLeft"])), None);
        assert_eq!(c.step(&pressed(&[])), None);
        assert_eq!(c.step(&pressed(&["PadB"])), Some("PadB"));
        // A held key counts again after it is released.
        let mut c = Capture::new("jump", &pressed(&["J"]));
        assert_eq!(c.step(&pressed(&["J"])), None);
        assert_eq!(c.step(&pressed(&[])), None);
        assert_eq!(c.step(&pressed(&["J"])), Some("J"));
    }

    #[test]
    fn adding_and_removing_keys() {
        let world = parse_dsl("scene t\ninput dash=Shift").unwrap();
        assert_eq!(
            add_key_patch(&world, "jump", "W").unwrap(),
            "input jump=Space,PadA,W"
        );
        assert_eq!(add_key_patch(&world, "jump", "Space"), None);
        assert_eq!(
            add_key_patch(&world, "correr", "R").unwrap(),
            "input correr=R"
        );
        assert_eq!(
            remove_key_patch(&world, "attack", "MouseLeft"),
            "input attack=J,PadX"
        );
        assert_eq!(remove_key_patch(&world, "dash", "Shift"), "input dash=");
    }

    #[test]
    fn new_action_names_are_checked_in_spanish() {
        let world = parse_dsl("scene t\ninput dash=Shift").unwrap();
        assert_eq!(new_action_error("correr", &world), None);
        assert!(new_action_error("", &world).unwrap().contains("nombre"));
        assert!(new_action_error("2x", &world).unwrap().contains("letras"));
        assert_eq!(
            new_action_error("jump", &world).unwrap(),
            "Ya existe la acción 'saltar'"
        );
        assert!(new_action_error("dash", &world).is_some());
    }

    #[test]
    fn rules_block_deleting_their_action() {
        let world =
            parse_dsl("scene t\nvar n=0\ninput dash=Shift\non press(dash) -> add(n 1)").unwrap();
        assert!(used_by_rule(&world, "dash"));
        assert!(!used_by_rule(&world, "jump"));
    }
}
