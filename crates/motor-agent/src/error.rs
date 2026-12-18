//! What can go wrong when talking to a provider, and how to say it to a person.

use std::time::Duration;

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
            self.details = self.details.replace(secret, "[clave oculta]");
        }
        self
    }

    /// What the person reads in Studio.
    pub fn user_message(&self) -> String {
        let p = &self.provider;
        match self.kind {
            ErrorKind::InvalidKey => "La clave no funciona. Revísala en Agentes.".into(),
            ErrorKind::NoCredit => format!(
                "Tu cuenta de {p} no tiene saldo. Recárgala en su página y vuelve a intentarlo."
            ),
            ErrorKind::RateLimited | ErrorKind::Overloaded => {
                format!("{p} está muy ocupado. Prueba en un rato.")
            }
            ErrorKind::Network if self.local => {
                format!("No hay conexión con {p}. ¿Está abierto {p}?")
            }
            ErrorKind::Network => format!("No hay conexión con {p}. Revisa internet."),
            ErrorKind::ModelNotFound => {
                "Ese modelo no está disponible para tu clave. Elige otro.".into()
            }
            ErrorKind::NoToolSupport => "Ese modelo no puede editar la escena. Elige otro.".into(),
            ErrorKind::ContextTooLong => "La conversación es muy larga. Empieza una nueva.".into(),
            ErrorKind::Refused => {
                "La IA no quiso hacer esto. Prueba a pedirlo de otra forma.".into()
            }
            ErrorKind::Truncated => {
                "La respuesta quedó cortada. Prueba a pedir algo más corto.".into()
            }
            ErrorKind::Other => format!(
                "Algo salió mal al hablar con {p}. Puedes copiar los detalles para soporte."
            ),
        }
    }
}
