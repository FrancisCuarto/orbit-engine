//! One short line per tool the AI used, in words a person who does not program understands.

use motor_agent::ToolOutcome;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionLine {
    pub text: String,
    pub kind: ActionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    /// The scene changed.
    Change,
    /// The AI looked at or tested something (shown dimmed).
    Read,
    /// A step failed; the AI sees the error and corrects itself.
    Problem,
}

pub fn action_line(name: &str, input: &Value, outcome: &ToolOutcome) -> ActionLine {
    let read = |text: String| ActionLine {
        text,
        kind: ActionKind::Read,
    };
    let problem = |text: &str| ActionLine {
        text: text.to_string(),
        kind: ActionKind::Problem,
    };
    match name {
        "apply_patch" if outcome.is_error => problem("Un cambio no funcionó; la IA lo corrige"),
        "apply_patch" => {
            let parts = patch_parts(input["patch_str"].as_str().unwrap_or(""));
            let text = if parts.is_empty() {
                "Cambió la escena".to_string()
            } else {
                format!("Cambió la escena: {}", parts.join(", "))
            };
            ActionLine {
                text,
                kind: ActionKind::Change,
            }
        }
        "simulate" if outcome.is_error => {
            problem("Una prueba del nivel no funcionó; la IA lo corrige")
        }
        "simulate" => {
            let result = if outcome.text.contains("status=won") {
                "se gana"
            } else if outcome.text.contains("status=lost") {
                "se pierde"
            } else {
                "no termina"
            };
            read(format!("Probó el nivel: {result}"))
        }
        "get_dsl_slice" => read("Leyó la escena".into()),
        "capture_frame" => read("Miró la escena".into()),
        "get_entity" => read(format!(
            "Miró {}",
            input["id"].as_str().unwrap_or("un elemento")
        )),
        "probe_spatial" => read("Revisó posiciones".into()),
        "list_assets" => read("Revisó las imágenes y modelos".into()),
        "make_model" if outcome.is_error => problem("Un modelo 3D no salió; la IA lo corrige"),
        "make_model" if input.get("code").is_none() => read("Leyó cómo se hacen modelos 3D".into()),
        "make_model" => ActionLine {
            text: format!(
                "Creó el modelo 3D {}",
                input["name"].as_str().unwrap_or("nuevo")
            ),
            kind: ActionKind::Change,
        },
        "get_feedback" => read("Leyó tus notas".into()),
        _ => problem("La IA pidió una herramienta que no existe"),
    }
}

/// What a patch touched: ids of added or changed entities, element names, deletions.
fn patch_parts(patch: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for line in patch.lines() {
        let mut tokens = line.split_whitespace();
        let part = match (tokens.next(), tokens.next()) {
            (Some("e" | "p" | "def"), Some(id)) => id.to_string(),
            (Some("d"), Some(id)) => match id.strip_prefix(':') {
                Some(element) => format!("borró el elemento {element}"),
                None => format!("borró {id}"),
            },
            (Some("scene"), _) => "ajustes de la escena".to_string(),
            (Some("on"), _) => "reglas del juego".to_string(),
            _ => continue,
        };
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    parts
}
