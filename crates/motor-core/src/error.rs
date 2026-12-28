use thiserror::Error;

/// Concise, LLM-friendly error type for `motor-core`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MotorError {
    #[error("line {line}: {msg}")]
    ParseError { line: usize, msg: String },

    #[error("entity '{0}' already exists")]
    DuplicateEntity(String),

    #[error("entity '{0}' not found")]
    EntityNotFound(String),

    #[error("patch line {line}: {msg}")]
    InvalidPatch { line: usize, msg: String },

    #[error("invalid hex color '{0}', expected #rrggbb")]
    InvalidColor(String),

    #[error("invalid number '{0}'")]
    InvalidNumber(String),

    #[error("element '{0}' not found")]
    ElementNotFound(String),

    #[error("{0}")]
    RuleError(String),

    #[error("unknown command '{0}', expected scene|var|cam|ui|def|e|p|d|on")]
    UnknownCommand(String),
}
