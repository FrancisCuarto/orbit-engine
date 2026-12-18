use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Compact spatial feedback pin attached to an entity in the viewport.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinFeedback {
    pub entity_id: String,
    pub pos: [f32; 3],
    pub note: String,
}

#[derive(Debug, Error)]
pub enum PinFeedbackError {
    #[error("failed to serialize pin feedback: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("failed to write pin feedback file: {0}")]
    Io(#[from] std::io::Error),
}

impl PinFeedback {
    /// Creates a new `PinFeedback` with positions rounded to 3 decimal places to keep JSON compact.
    pub fn new(entity_id: impl Into<String>, pos: [f32; 3], note: impl Into<String>) -> Self {
        Self {
            entity_id: entity_id.into(),
            pos: [round3(pos[0]), round3(pos[1]), round3(pos[2])],
            note: note.into(),
        }
    }

    /// Serializes to compact single-line JSON (<100 tokens for typical notes).
    #[cfg(test)]
    pub fn to_compact_json(&self) -> Result<String, PinFeedbackError> {
        Ok(serde_json::to_string(self)?)
    }

    /// Appends this pin to the JSON array at `path` (creating it if missing; a legacy
    /// single-object file is upgraded to an array). Returns the number of pins stored.
    pub fn append_to_file(&self, path: impl AsRef<Path>) -> Result<usize, PinFeedbackError> {
        let path = path.as_ref();
        let mut pins: Vec<PinFeedback> = match std::fs::read_to_string(path) {
            Ok(text) if !text.trim().is_empty() => serde_json::from_str(&text)
                .or_else(|_| serde_json::from_str::<PinFeedback>(&text).map(|p| vec![p]))?,
            Ok(_) => Vec::new(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e.into()),
        };
        pins.push(self.clone());
        std::fs::write(path, serde_json::to_string(&pins)?)?;
        Ok(pins.len())
    }
}

fn round3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_json_serialization_is_minimal_and_roundtrips() {
        let pin = PinFeedback::new("player_1", [1.25, 3.5, -2.0], "Move platform higher");
        let json = pin.to_compact_json().expect("serialize");

        assert!(!json.contains('\n'), "JSON must be single-line compact");
        assert!(!json.contains(": "), "JSON must not have pretty spacing");
        assert!(
            json.len() < 120,
            "JSON should be compact, got {} bytes",
            json.len()
        );

        // Approximate token count (whitespace/punctuation split) is well below 100.
        let approx_tokens = json
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|s| !s.is_empty())
            .count();
        assert!(
            approx_tokens < 30,
            "expected <30 tokens, got {approx_tokens}"
        );

        let decoded: PinFeedback = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(decoded, pin);
    }

    #[test]
    fn append_accumulates_pins_and_upgrades_legacy_file() {
        let dir = std::env::temp_dir().join(format!("orbit_engine_pins_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pin_feedback.json");
        let first = PinFeedback::new("a", [0.0, 1.0, 0.0], "uno");
        std::fs::write(&path, first.to_compact_json().unwrap()).unwrap();

        let second = PinFeedback::new("b", [1.0, 0.0, 0.0], "dos");
        assert_eq!(second.append_to_file(&path).unwrap(), 2);

        let stored: Vec<PinFeedback> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(stored, vec![first, second]);
        std::fs::remove_dir_all(&dir).ok();
    }
}
