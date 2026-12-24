//! Input: which physical keys, mouse and gamepad buttons are down, and the actions they hold
//! according to the scene's `input` lines.

use std::collections::BTreeSet;

use egui::{Key, PointerButton};
use gilrs::{Axis, Button, Gilrs};
use motor_core::{InputState, KEY_NAMES, STICK_DEADZONE};

/// Physical keys and buttons down this frame, by their DSL names (`Space`, `MouseLeft`, `PadA`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pressed(pub BTreeSet<&'static str>);

/// The actions held by `pressed`, given every action's keys (`effective_bindings`).
pub fn actions_from(bindings: &[(String, Vec<String>)], pressed: &Pressed) -> InputState {
    let mut input = InputState::default();
    for (action, keys) in bindings {
        if keys.iter().any(|k| pressed.0.contains(k.as_str())) {
            input.press(action);
        }
    }
    input
}

/// The egui key of a keyboard key name (`Shift`, `Ctrl` and `Alt` are modifiers, not keys).
fn egui_key(name: &str) -> Option<Key> {
    Some(match name {
        "Space" => Key::Space,
        "Enter" => Key::Enter,
        "Escape" => Key::Escape,
        "Tab" => Key::Tab,
        "Backspace" => Key::Backspace,
        "Up" => Key::ArrowUp,
        "Down" => Key::ArrowDown,
        "Left" => Key::ArrowLeft,
        "Right" => Key::ArrowRight,
        // Letters, digits and F1–F12 share egui's names.
        other => return Key::from_name(other),
    })
}

/// The keyboard keys and (with the pointer over the scene view) mouse buttons down now.
pub fn read_keyboard_and_mouse(i: &egui::InputState, pointer_over_view: bool) -> Pressed {
    let mut pressed = Pressed::default();
    for name in KEY_NAMES.iter().copied() {
        let down = match name {
            "Shift" => i.modifiers.shift,
            "Ctrl" => i.modifiers.ctrl,
            "Alt" => i.modifiers.alt,
            "MouseLeft" => pointer_over_view && i.pointer.button_down(PointerButton::Primary),
            "MouseRight" => pointer_over_view && i.pointer.button_down(PointerButton::Secondary),
            "MouseMiddle" => pointer_over_view && i.pointer.button_down(PointerButton::Middle),
            other => egui_key(other).is_some_and(|k| i.key_down(k)),
        };
        if down {
            pressed.0.insert(name);
        }
    }
    pressed
}

/// Gamepad buttons in DSL names, Xbox positions (`PadA` is the bottom face button).
const PAD_BUTTONS: [(Button, &str); 14] = [
    (Button::South, "PadA"),
    (Button::East, "PadB"),
    (Button::West, "PadX"),
    (Button::North, "PadY"),
    (Button::LeftTrigger, "PadLB"),
    (Button::RightTrigger, "PadRB"),
    (Button::LeftTrigger2, "PadLT"),
    (Button::RightTrigger2, "PadRT"),
    (Button::Start, "PadStart"),
    (Button::Select, "PadSelect"),
    (Button::DPadUp, "PadUp"),
    (Button::DPadDown, "PadDown"),
    (Button::DPadLeft, "PadLeft"),
    (Button::DPadRight, "PadRight"),
];

/// The pad keys down for these buttons and left stick position (`x` right, `y` up, −1..1).
fn pad_keys(is_down: impl Fn(Button) -> bool, x: f32, y: f32) -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = PAD_BUTTONS
        .iter()
        .filter(|(b, _)| is_down(*b))
        .map(|(_, name)| *name)
        .collect();
    for (on, name) in [
        (x <= -STICK_DEADZONE, "StickLeft"),
        (x >= STICK_DEADZONE, "StickRight"),
        (y >= STICK_DEADZONE, "StickUp"),
        (y <= -STICK_DEADZONE, "StickDown"),
    ] {
        if on {
            keys.push(name);
        }
    }
    keys
}

/// Connected gamepads. Without gamepad support on this computer it simply reads nothing.
pub struct Gamepads {
    gilrs: Option<Gilrs>,
}

impl Default for Gamepads {
    fn default() -> Self {
        Self {
            gilrs: Gilrs::new().ok(),
        }
    }
}

impl Gamepads {
    /// Adds the buttons and stick directions held on any connected gamepad to `pressed`.
    pub fn read(&mut self, pressed: &mut Pressed) {
        let Some(gilrs) = &mut self.gilrs else {
            return;
        };
        while gilrs.next_event().is_some() {}
        for (_, pad) in gilrs.gamepads() {
            let keys = pad_keys(
                |b| pad.is_pressed(b),
                pad.value(Axis::LeftStickX),
                pad.value(Axis::LeftStickY),
            );
            pressed.0.extend(keys);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::{effective_bindings, parse_dsl};

    fn pressed(keys: &[&'static str]) -> Pressed {
        Pressed(keys.iter().copied().collect())
    }

    #[test]
    fn actions_from_uses_scene_bindings() {
        let world = parse_dsl("scene s\ninput jump=Enter\ninput dash=Shift,PadB").unwrap();
        let b = effective_bindings(&world);
        assert!(actions_from(&b, &pressed(&["Enter"])).is_held("jump"));
        assert!(actions_from(&b, &pressed(&["Space"])).is_idle());
        let both = actions_from(&b, &pressed(&["PadB", "A", "StickLeft"]));
        assert_eq!(
            both.held.iter().map(String::as_str).collect::<Vec<_>>(),
            ["dash", "left"]
        );
    }

    #[test]
    fn pad_buttons_and_stick_use_dsl_names() {
        let keys = pad_keys(|b| b == Button::South || b == Button::Start, -0.7, 0.3);
        assert_eq!(keys, ["PadA", "PadStart", "StickLeft"]);
        // Inside the deadzone the stick holds nothing.
        assert!(pad_keys(|_| false, 0.49, -0.49).is_empty());
        assert_eq!(pad_keys(|_| false, 0.5, -0.5), ["StickRight", "StickDown"]);
        for (_, name) in PAD_BUTTONS {
            assert!(KEY_NAMES.contains(&name), "{name}");
        }
    }

    #[test]
    fn every_keyboard_key_maps_to_egui() {
        for name in KEY_NAMES {
            let special = ["Shift", "Ctrl", "Alt"].contains(name)
                || name.starts_with("Mouse")
                || name.starts_with("Pad")
                || name.starts_with("Stick");
            assert!(special || egui_key(name).is_some(), "{name}");
        }
    }
}
