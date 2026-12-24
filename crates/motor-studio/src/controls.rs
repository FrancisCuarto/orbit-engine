//! How input actions, keys and buttons read in Studio.

use crate::i18n::{t, tf};

/// How an action reads in Studio: built-ins in words, the scene's own as written.
pub fn action_label(action: &str) -> String {
    match action {
        "left" => t("left", "izquierda"),
        "right" => t("right", "derecha"),
        "fwd" => t("forward", "adelante"),
        "back" => t("back", "atrás"),
        "jump" => t("jump", "saltar"),
        "attack" => t("attack", "atacar"),
        "interact" => t("interact", "interactuar"),
        "pause" => t("pause", "pausa"),
        other => other,
    }
    .to_string()
}

/// How a key reads in Studio: "Espacio", "Clic izquierdo", "Mando A", "Palanca ←".
pub fn key_label(key: &str) -> String {
    let fixed = match key {
        "Space" => t("Space", "Espacio"),
        "Enter" => t("Enter", "Intro"),
        "Escape" => "Esc",
        "Tab" => "Tab",
        "Backspace" => t("Backspace", "Borrar"),
        "Shift" => t("Shift", "Mayús"),
        "Ctrl" => "Ctrl",
        "Alt" => "Alt",
        "Up" => "↑",
        "Down" => "↓",
        "Left" => "←",
        "Right" => "→",
        "MouseLeft" => t("Left click", "Clic izquierdo"),
        "MouseRight" => t("Right click", "Clic derecho"),
        "MouseMiddle" => t("Middle click", "Clic central"),
        "PadStart" => t("Gamepad Start", "Mando Start"),
        "PadSelect" => t("Gamepad Select", "Mando Select"),
        "PadUp" => t("Gamepad ↑", "Mando ↑"),
        "PadDown" => t("Gamepad ↓", "Mando ↓"),
        "PadLeft" => t("Gamepad ←", "Mando ←"),
        "PadRight" => t("Gamepad →", "Mando →"),
        "StickUp" => t("Stick ↑", "Palanca ↑"),
        "StickDown" => t("Stick ↓", "Palanca ↓"),
        "StickLeft" => t("Stick ←", "Palanca ←"),
        "StickRight" => t("Stick →", "Palanca →"),
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_string();
    }
    match key.strip_prefix("Pad") {
        Some(button) => tf!("Gamepad {button}", "Mando {button}"),
        None => key.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::KEY_NAMES;

    #[test]
    fn labels_are_spanish() {
        assert_eq!(action_label("jump"), "saltar");
        assert_eq!(action_label("dash"), "dash");
        assert_eq!(key_label("Space"), "Espacio");
        assert_eq!(key_label("PadA"), "Mando A");
        assert_eq!(key_label("PadLT"), "Mando LT");
        assert_eq!(key_label("MouseLeft"), "Clic izquierdo");
        assert_eq!(key_label("StickLeft"), "Palanca ←");
        assert_eq!(key_label("J"), "J");
        assert_eq!(key_label("F5"), "F5");
    }

    #[test]
    fn every_key_name_has_a_label() {
        for name in KEY_NAMES {
            assert!(!key_label(name).is_empty(), "{name}");
        }
    }
}
