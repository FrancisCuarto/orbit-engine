//! One short line per tool the AI used, in words a person who does not program understands.

use motor_agent::ToolOutcome;
use serde_json::Value;

use crate::i18n::{t, tf};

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
        "apply_patch" if outcome.is_error => problem(t(
            "A change did not work; the AI is fixing it",
            "Un cambio no funcionó; la IA lo corrige",
        )),
        "apply_patch" => {
            let parts = patch_parts(input["patch_str"].as_str().unwrap_or(""));
            let text = if parts.is_empty() {
                t("Changed the scene", "Cambió la escena").to_string()
            } else {
                tf!(
                    "Changed the scene: {}",
                    "Cambió la escena: {}",
                    parts.join(", ")
                )
            };
            ActionLine {
                text,
                kind: ActionKind::Change,
            }
        }
        "simulate" if outcome.is_error => problem(t(
            "A test of the level did not work; the AI is fixing it",
            "Una prueba del nivel no funcionó; la IA lo corrige",
        )),
        "simulate" => {
            let result = if outcome.text.contains("status=won") {
                t("it can be won", "se gana")
            } else if outcome.text.contains("status=lost") {
                t("it ends in a loss", "se pierde")
            } else {
                t("it does not end", "no termina")
            };
            read(tf!(
                "Tested the level: {result}",
                "Probó el nivel: {result}"
            ))
        }
        "get_dsl_slice" => read(t("Read the scene", "Leyó la escena").into()),
        "capture_frame" => read(t("Looked at the scene", "Miró la escena").into()),
        "get_entity" => read(tf!(
            "Looked at {}",
            "Miró {}",
            input["id"]
                .as_str()
                .unwrap_or(t("an element", "un elemento"))
        )),
        "probe_spatial" => read(t("Checked positions", "Revisó posiciones").into()),
        "list_assets" => read(
            t(
                "Checked the images and models",
                "Revisó las imágenes y modelos",
            )
            .into(),
        ),
        "make_model" if outcome.is_error => problem(t(
            "A 3D model did not come out right; the AI is fixing it",
            "Un modelo 3D no salió; la IA lo corrige",
        )),
        "make_model" if input.get("code").is_none() => read(
            t(
                "Read how to make 3D models",
                "Leyó cómo se hacen modelos 3D",
            )
            .into(),
        ),
        "make_model" => ActionLine {
            text: tf!(
                "Made the 3D model {}",
                "Creó el modelo 3D {}",
                input["name"].as_str().unwrap_or(t("new", "nuevo"))
            ),
            kind: ActionKind::Change,
        },
        "get_feedback" => read(t("Read your notes", "Leyó tus notas").into()),
        _ => problem(t(
            "The AI asked for a tool that does not exist",
            "La IA pidió una herramienta que no existe",
        )),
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
                Some(element) => tf!(
                    "deleted the element {element}",
                    "borró el elemento {element}"
                ),
                None => tf!("deleted {id}", "borró {id}"),
            },
            (Some("scene"), _) => t("scene settings", "ajustes de la escena").to_string(),
            (Some("on"), _) => t("game rules", "reglas del juego").to_string(),
            _ => continue,
        };
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    parts
}
