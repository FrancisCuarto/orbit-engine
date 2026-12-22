//! What can go wrong when talking to a provider, and how to say it to a person.

use std::time::Duration;

/// The language of the messages people read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Es,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    InvalidKey,
    NoCredit,
    RateLimited,
    Overloaded,
    Network,
    ModelNotFound,
    NoToolSupport,
    ContextTooLong,
    Refused,
    Truncated,
    Other,
}

/// A failed request. `details` is for support ("Copiar detalles") and never holds the key:
/// every error that may echo a request goes through [`AgentError::redact`].
#[derive(Debug, Clone, thiserror::Error)]
#[error("{provider}: {kind:?}: {details}")]
pub struct AgentError {
    pub kind: ErrorKind,
    /// The name the person sees ("Claude", "Ollama", or the connection's own name).
    pub provider: String,
    /// The provider runs on this computer or local network.
    pub local: bool,
    pub status: Option<u16>,
    pub retry_after: Option<Duration>,
    details: String,
}

impl AgentError {
    pub fn new(kind: ErrorKind, provider: &str, details: impl Into<String>) -> Self {
        Self {
            kind,
            provider: provider.to_string(),
            local: false,
            status: None,
            retry_after: None,
            details: details.into(),
        }
    }

    pub fn with_status(mut self, status: u16) -> Self {
        self.status = Some(status);
        self
    }

    pub fn with_retry_after(mut self, wait: Option<Duration>) -> Self {
        self.retry_after = wait;
        self
    }

    pub fn with_local(mut self, local: bool) -> Self {
        self.local = local;
        self
    }

    /// Technical details for support.
    pub fn details(&self) -> &str {
        &self.details
    }

    /// Worth trying again after a wait.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self.kind,
            ErrorKind::RateLimited | ErrorKind::Overloaded | ErrorKind::Network
        )
    }

    /// Removes every copy of `secret` from the details.
    pub fn redact(mut self, secret: &str) -> Self {
        let secret = secret.trim();
        if !secret.is_empty() {
            self.details = self.details.replace(secret, "[hidden key]");
        }
        self
    }

    /// What the person reads in Studio.
    pub fn user_message(&self, lang: Lang) -> String {
        let (en, es) = match self.kind {
            ErrorKind::InvalidKey => (
                "The key does not work. Check it in Agents.",
                "La clave no funciona. Revísala en Agentes.",
            ),
            ErrorKind::NoCredit => (
                "Your {p} account has no credit. Add some on its website and try again.",
                "Tu cuenta de {p} no tiene saldo. Recárgala en su página y vuelve a intentarlo.",
            ),
            ErrorKind::RateLimited | ErrorKind::Overloaded => (
                "{p} is very busy. Try again in a while.",
                "{p} está muy ocupado. Prueba en un rato.",
            ),
            ErrorKind::Network if self.local => (
                "No connection to {p}. Is {p} open?",
                "No hay conexión con {p}. ¿Está abierto {p}?",
            ),
            ErrorKind::Network => (
                "No connection to {p}. Check your internet.",
                "No hay conexión con {p}. Revisa internet.",
            ),
            ErrorKind::ModelNotFound => (
                "That model is not available for your key. Choose another one.",
                "Ese modelo no está disponible para tu clave. Elige otro.",
            ),
            ErrorKind::NoToolSupport => (
                "That model cannot edit the scene. Choose another one.",
                "Ese modelo no puede editar la escena. Elige otro.",
            ),
            ErrorKind::ContextTooLong => (
                "The conversation is too long. Start a new one.",
                "La conversación es muy larga. Empieza una nueva.",
            ),
            ErrorKind::Refused => (
                "The AI did not want to do this. Try asking in another way.",
                "La IA no quiso hacer esto. Prueba a pedirlo de otra forma.",
            ),
            ErrorKind::Truncated => (
                "The reply was cut short. Try asking for something shorter.",
                "La respuesta quedó cortada. Prueba a pedir algo más corto.",
            ),
            ErrorKind::Other => (
                "Something went wrong talking to {p}. You can copy the details for support.",
                "Algo salió mal al hablar con {p}. Puedes copiar los detalles para soporte.",
            ),
        };
        match lang {
            Lang::En => en,
            Lang::Es => es,
        }
        .replace("{p}", &self.provider)
    }
}
