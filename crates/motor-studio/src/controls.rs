//! Input actions as people read them: Spanish names for actions and keys.

/// How an action reads in Studio: built-ins in Spanish, the scene's own as written.
pub fn action_label(action: &str) -> String {
    match action {
        "left" => "izquierda",
        "right" => "derecha",
        "fwd" => "adelante",
        "back" => "atrás",
        "jump" => "saltar",
        "attack" => "atacar",
        "interact" => "interactuar",
        "pause" => "pausa",
        other => other,
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_actions_read_in_spanish() {
        assert_eq!(action_label("jump"), "saltar");
        assert_eq!(action_label("dash"), "dash");
    }
}
