//! Saved AI connections and their keys.
//!
//! Connections live in `asistente.json` in the person's settings folder; keys never do. Keys
//! go to the operating system's keychain (Keychain, Credential Manager, Secret Service) or,
//! when there is none, stay in memory until Studio closes.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use motor_agent::{Endpoint, Program, ProviderKind};
use serde::{Deserialize, Serialize};

use crate::i18n::{t, Tr};

/// Keychain service name; the account is the connection id.
const KEYRING_SERVICE: &str = "OrbitEngine";
const NO_KEYCHAIN_NOTICE: Tr = Tr(
    "Your system has no secure keychain: the key will only be kept while Studio is open.",
    "Tu sistema no tiene un llavero seguro: la clave se usará solo mientras Studio esté abierto.",
);

/// The model of an account connection when the program chooses it.
pub const AUTOMATIC: &str = "default";

/// The kinds of connection the person can add.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Preset {
    Claude,
    ChatGpt,
    Gemini,
    OpenRouter,
    Ollama,
    LmStudio,
    Custom,
    /// The person's own Claude Code, signed in with their account.
    ClaudeCode,
    /// The person's own Codex, signed in with their account.
    Codex,
}

impl Preset {
    /// The services in the form for keys and local models.
    pub const ALL: [Preset; 7] = [
        Preset::Claude,
        Preset::ChatGpt,
        Preset::Gemini,
        Preset::OpenRouter,
        Preset::Ollama,
        Preset::LmStudio,
        Preset::Custom,
    ];

    /// What the list of services shows.
    pub fn label(self) -> &'static str {
        match self {
            Preset::Claude => "Claude (Anthropic)",
            Preset::ChatGpt => "ChatGPT (OpenAI)",
            Preset::Gemini => "Gemini (Google)",
            Preset::OpenRouter => "OpenRouter",
            Preset::Ollama => t("Ollama (on your computer)", "Ollama (en tu computadora)"),
            Preset::LmStudio => t(
                "LM Studio (on your computer)",
                "LM Studio (en tu computadora)",
            ),
            Preset::Custom => t("Other, OpenAI-compatible", "Otro compatible con OpenAI"),
            Preset::ClaudeCode => Program::ClaudeCode.name(),
            Preset::Codex => Program::Codex.name(),
        }
    }

    /// The name used in messages ("No hay conexión con Ollama").
    pub fn short_name(self) -> &'static str {
        match self {
            Preset::Claude => "Claude",
            Preset::ChatGpt => "ChatGPT",
            Preset::Gemini => "Gemini",
            Preset::OpenRouter => "OpenRouter",
            Preset::Ollama => "Ollama",
            Preset::LmStudio => "LM Studio",
            Preset::Custom => t("your service", "tu servicio"),
            Preset::ClaudeCode | Preset::Codex => self.label(),
        }
    }

    /// The program behind an account connection; `None` when Studio talks to a service itself.
    pub fn program(self) -> Option<Program> {
        match self {
            Preset::ClaudeCode => Some(Program::ClaudeCode),
            Preset::Codex => Some(Program::Codex),
            _ => None,
        }
    }

    /// The models to choose from in an account connection, by the program's own names.
    pub fn account_models(self) -> &'static [&'static str] {
        match self {
            Preset::ClaudeCode => &[AUTOMATIC, "fable", "opus", "sonnet", "haiku"],
            Preset::Codex => &[AUTOMATIC],
            _ => &[],
        }
    }

    pub fn kind(self) -> ProviderKind {
        match self {
            Preset::Claude => ProviderKind::Anthropic,
            _ => ProviderKind::OpenAi,
        }
    }

    /// Empty for [`Preset::Custom`]: the person types it.
    pub fn base_url(self) -> &'static str {
        match self {
            Preset::Claude => "https://api.anthropic.com",
            Preset::ChatGpt => "https://api.openai.com/v1",
            Preset::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Preset::OpenRouter => "https://openrouter.ai/api/v1",
            Preset::Ollama => "http://localhost:11434/v1",
            Preset::LmStudio => "http://localhost:1234/v1",
            Preset::Custom | Preset::ClaudeCode | Preset::Codex => "",
        }
    }

    /// Where to get a key ("Conseguir clave").
    pub fn key_url(self) -> Option<&'static str> {
        match self {
            Preset::Claude => Some("https://platform.claude.com/settings/keys"),
            Preset::ChatGpt => Some("https://platform.openai.com/api-keys"),
            Preset::Gemini => Some("https://aistudio.google.com/apikey"),
            Preset::OpenRouter => Some("https://openrouter.ai/settings/keys"),
            _ => None,
        }
    }

    /// Local services need no key; a custom one may or may not.
    pub fn needs_key(self) -> bool {
        matches!(
            self,
            Preset::Claude | Preset::ChatGpt | Preset::Gemini | Preset::OpenRouter
        )
    }

    /// "Esta IA puede ver imágenes" starts on for the big cloud services.
    pub fn images_default(self) -> bool {
        self.needs_key()
    }

    pub fn suggested_model(self) -> Option<&'static str> {
        match self {
            Preset::Claude => Some(motor_agent::anthropic::DEFAULT_MODEL),
            _ => None,
        }
    }
}

/// One saved way to reach a model. Holds no key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub preset: Preset,
    /// The person's name for it; also the name used in messages.
    pub label: String,
    /// Of the service. In an account connection it is empty, or where the program is when Studio
    /// cannot find it by itself.
    pub base_url: String,
    pub model: String,
    /// The AI may look at captures of the view.
    pub images: bool,
}

impl Connection {
    /// The connection that uses `program` with the person's account.
    pub fn account(program: Program) -> Self {
        let (id, preset) = match program {
            Program::ClaudeCode => ("account-claude-code", Preset::ClaudeCode),
            Program::Codex => ("account-codex", Preset::Codex),
        };
        Self {
            id: id.to_string(),
            preset,
            label: preset.short_name().to_string(),
            base_url: String::new(),
            model: AUTOMATIC.to_string(),
            images: true,
        }
    }

    /// The model as the person reads it.
    pub fn model_label(&self, model: &str) -> String {
        match model {
            AUTOMATIC if self.preset.program().is_some() => t("Automatic", "Automático").into(),
            _ => model.to_string(),
        }
    }

    /// Where the assistant sends requests, with the key fetched from the key store.
    pub fn endpoint(&self, key: Option<String>) -> Endpoint {
        Endpoint {
            kind: self.preset.kind(),
            provider: self.label.clone(),
            base_url: self.base_url.trim().to_string(),
            model: self.model.trim().to_string(),
            key: key.filter(|k| !k.trim().is_empty()),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AssistantSettings {
    pub connections: Vec<Connection>,
    /// Connections through the person's own programs. Apart from the others so that a Studio
    /// from before they existed can still read those.
    pub accounts: Vec<Connection>,
    /// Id of the connection the assistant uses.
    pub active: Option<String>,
}

impl AssistantSettings {
    /// `<settings folder>/OrbitEngine/asistente.json`.
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|dir| dir.join("OrbitEngine").join("asistente.json"))
    }

    /// Missing or unreadable settings mean "no connections yet"; never fails.
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Writes a temporary file and renames it, so a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, text)?;
        fs::rename(&tmp, path).inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })
    }

    /// Every connection, accounts first.
    pub fn all(&self) -> impl Iterator<Item = &Connection> {
        self.accounts.iter().chain(&self.connections)
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut Connection> {
        let all = self.accounts.iter_mut().chain(&mut self.connections);
        all.into_iter().find(|c| c.id == id)
    }

    pub fn active_connection(&self) -> Option<&Connection> {
        let id = self.active.as_deref()?;
        self.all().find(|c| c.id == id)
    }

    /// Uses `program` with the person's account from now on.
    pub fn use_account(&mut self, program: Program) {
        let account = Connection::account(program);
        self.active = Some(account.id.clone());
        if self.all().all(|c| c.id != account.id) {
            self.accounts.push(account);
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.accounts.retain(|c| c.id != id);
        self.connections.retain(|c| c.id != id);
        if self.active_connection().is_none() {
            let next = self.all().next().map(|c| c.id.clone());
            self.active = next;
        }
    }

    /// An id no saved connection uses yet, like `ollama-2`.
    pub fn new_id(&self, preset: Preset) -> String {
        let stem = format!("{preset:?}").to_lowercase();
        (1..)
            .map(|n| format!("{stem}-{n}"))
            .find(|id| self.connections.iter().all(|c| &c.id != id))
            .expect("an unused id exists")
    }
}

/// Where keys are kept, by connection id.
pub trait KeyStore {
    fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&mut self, id: &str, key: &str) -> Result<(), String>;
    fn delete(&mut self, id: &str) -> Result<(), String>;
    /// Keys survive closing Studio.
    #[allow(dead_code)] // Studio tells the person through `SystemKeys::notice`.
    fn is_persistent(&self) -> bool;
}

/// Keys kept only while Studio runs.
#[derive(Debug, Default)]
pub struct MemoryKeys {
    keys: HashMap<String, String>,
}

impl KeyStore for MemoryKeys {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.keys.get(id).cloned())
    }

    fn set(&mut self, id: &str, key: &str) -> Result<(), String> {
        self.keys.insert(id.to_string(), key.to_string());
        Ok(())
    }

    fn delete(&mut self, id: &str) -> Result<(), String> {
        self.keys.remove(id);
        Ok(())
    }

    fn is_persistent(&self) -> bool {
        false
    }
}

/// A place that stores keys for good (the OS keychain in Studio; a fake in tests).
pub trait KeyBackend {
    fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, key: &str) -> Result<(), String>;
    fn delete(&self, id: &str) -> Result<(), String>;
}

/// The operating system's keychain.
struct OsKeychain;

impl OsKeychain {
    fn entry(id: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(KEYRING_SERVICE, id).map_err(|e| e.to_string())
    }
}

impl KeyBackend for OsKeychain {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        match Self::entry(id)?.get_password() {
            Ok(key) => Ok(Some(key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn set(&self, id: &str, key: &str) -> Result<(), String> {
        Self::entry(id)?
            .set_password(key)
            .map_err(|e| e.to_string())
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        match Self::entry(id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// Keys in the system keychain. If the keychain fails, keys stay in memory for this session
/// and [`SystemKeys::notice`] says so.
pub struct SystemKeys {
    backend: Box<dyn KeyBackend>,
    /// Keys already read or saved this session (and every key once the keychain failed).
    cache: MemoryKeys,
    notice: Option<&'static str>,
}

impl SystemKeys {
    pub fn new() -> Self {
        Self::with_backend(Box::new(OsKeychain))
    }

    pub fn with_backend(backend: Box<dyn KeyBackend>) -> Self {
        Self {
            backend,
            cache: MemoryKeys::default(),
            notice: None,
        }
    }

    /// Set once the keychain failed and keys only last this session.
    pub fn notice(&self) -> Option<&str> {
        self.notice
    }
}

impl KeyStore for SystemKeys {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        if let Some(key) = self.cache.get(id)? {
            return Ok(Some(key));
        }
        if self.notice.is_some() {
            return Ok(None);
        }
        self.backend.get(id)
    }

    fn set(&mut self, id: &str, key: &str) -> Result<(), String> {
        if self.notice.is_none() && self.backend.set(id, key).is_err() {
            self.notice = Some(NO_KEYCHAIN_NOTICE.get());
        }
        self.cache.set(id, key)
    }

    fn delete(&mut self, id: &str) -> Result<(), String> {
        self.cache.delete(id)?;
        if self.notice.is_some() {
            return Ok(());
        }
        self.backend.delete(id)
    }

    fn is_persistent(&self) -> bool {
        self.notice.is_none()
    }
}

/// A pasted key without the usual noise: spaces and line breaks, surrounding quotes, a
/// leading `Bearer `.
pub fn clean_key(raw: &str) -> String {
    let mut key = raw.trim();
    if key.len() >= 7 && key[..7].eq_ignore_ascii_case("bearer ") {
        key = key[7..].trim();
    }
    for quote in ['"', '\'', '`'] {
        if key.len() >= 2 && key.starts_with(quote) && key.ends_with(quote) {
            key = key[1..key.len() - 1].trim();
        }
    }
    key.chars().filter(|c| !c.is_whitespace()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("orbit-assistant-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn claude() -> Connection {
        Connection {
            id: "claude-1".into(),
            preset: Preset::Claude,
            label: "Claude".into(),
            base_url: Preset::Claude.base_url().into(),
            model: "claude-opus-5-5".into(),
            images: true,
        }
    }

    #[test]
    fn settings_round_trip_and_never_contain_keys() {
        let dir = temp_dir("round-trip");
        let path = dir.join("OrbitEngine").join("asistente.json");
        let mut keys = MemoryKeys::default();
        keys.set("claude-1", "sk-secreta-123").unwrap();
        let settings = AssistantSettings {
            connections: vec![claude()],
            accounts: vec![Connection::account(Program::ClaudeCode)],
            active: Some("claude-1".into()),
        };
        settings.save(&path).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("sk-secreta-123"), "{text}");
        assert_eq!(AssistantSettings::load(&path), settings);
        assert_eq!(
            keys.get("claude-1").unwrap().as_deref(),
            Some("sk-secreta-123")
        );
        assert!(!keys.is_persistent());
        // No temporary file is left behind.
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["asistente.json"]);
    }

    #[test]
    fn missing_or_corrupt_settings_load_as_empty() {
        let dir = temp_dir("corrupt");
        assert_eq!(
            AssistantSettings::load(&dir.join("nope.json")),
            AssistantSettings::default()
        );
        let bad = dir.join("bad.json");
        std::fs::write(&bad, "{ esto no es json").unwrap();
        assert_eq!(AssistantSettings::load(&bad), AssistantSettings::default());
        std::fs::write(&bad, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(AssistantSettings::load(&bad), AssistantSettings::default());
    }

    #[test]
    fn an_older_studio_still_reads_the_other_connections() {
        let mut settings = AssistantSettings {
            connections: vec![claude()],
            ..Default::default()
        };
        settings.use_account(Program::Codex);
        settings.use_account(Program::ClaudeCode);
        settings.use_account(Program::ClaudeCode);
        assert_eq!(settings.accounts.len(), 2);
        assert_eq!(
            settings.active_connection().unwrap().preset,
            Preset::ClaudeCode
        );
        let saved = serde_json::to_value(&settings).unwrap();
        assert_eq!(saved["connections"].as_array().unwrap().len(), 1);
        assert_eq!(saved["connections"][0]["preset"], "Claude");

        settings.remove("account-claude-code");
        assert_eq!(settings.active.as_deref(), Some("account-codex"));
    }

    #[test]
    fn clean_key_trims_paste_noise() {
        assert_eq!(clean_key("  sk-ant-abc123 \n"), "sk-ant-abc123");
        assert_eq!(clean_key("\"sk-abc\""), "sk-abc");
        assert_eq!(clean_key("'sk-abc'\r\n"), "sk-abc");
        assert_eq!(clean_key("Bearer sk-abc"), "sk-abc");
        assert_eq!(clean_key("bearer  \"sk-abc\" "), "sk-abc");
        assert_eq!(clean_key("sk-abc\n123"), "sk-abc123");
        assert_eq!(clean_key("   "), "");
    }

    #[test]
    fn preset_urls_are_allowed() {
        for preset in Preset::ALL {
            if preset == Preset::Custom {
                assert_eq!(preset.base_url(), "");
                continue;
            }
            assert!(
                motor_agent::check_url(preset.base_url(), preset.short_name()).is_ok(),
                "{preset:?}"
            );
        }
        assert_eq!(Preset::Claude.kind(), motor_agent::ProviderKind::Anthropic);
        assert_eq!(Preset::Ollama.kind(), motor_agent::ProviderKind::OpenAi);
        assert!(Preset::Claude.needs_key() && !Preset::Ollama.needs_key());
        assert!(Preset::Gemini.images_default() && !Preset::LmStudio.images_default());
        assert_eq!(Preset::Claude.suggested_model(), Some("claude-opus-5-5"));
        assert_eq!(
            Preset::Claude.key_url(),
            Some("https://platform.claude.com/settings/keys")
        );
        assert_eq!(Preset::Ollama.key_url(), None);
    }

    struct BrokenStore;

    impl KeyBackend for BrokenStore {
        fn get(&self, _: &str) -> Result<Option<String>, String> {
            Err("no secret service".into())
        }
        fn set(&self, _: &str, _: &str) -> Result<(), String> {
            Err("no secret service".into())
        }
        fn delete(&self, _: &str) -> Result<(), String> {
            Err("no secret service".into())
        }
    }

    #[test]
    fn system_keys_fall_back_to_memory_when_the_store_fails() {
        let mut keys = SystemKeys::with_backend(Box::new(BrokenStore));
        assert!(keys.notice().is_none());
        keys.set("claude-1", "sk-secreta-123").unwrap();
        assert_eq!(
            keys.get("claude-1").unwrap().as_deref(),
            Some("sk-secreta-123")
        );
        assert!(!keys.is_persistent());
        assert_eq!(
            keys.notice(),
            Some(
                "Tu sistema no tiene un llavero seguro: la clave se usará solo mientras Studio \
                 esté abierto."
            )
        );
        keys.delete("claude-1").unwrap();
        assert_eq!(keys.get("claude-1").unwrap(), None);
    }

    #[test]
    fn new_ids_are_unique() {
        let mut settings = AssistantSettings::default();
        let first = settings.new_id(Preset::Ollama);
        settings.connections.push(Connection {
            id: first.clone(),
            ..claude()
        });
        assert_ne!(settings.new_id(Preset::Ollama), first);
    }
}
