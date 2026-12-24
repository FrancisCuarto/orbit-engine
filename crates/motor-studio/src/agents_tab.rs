//! The "Agentes" tab: the AI connections the assistant can use.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use motor_agent::{check_url, http_agent, AgentError, ErrorKind, ProviderKind};

use crate::accounts::Accounts;
use crate::assistant::settings::{clean_key, AssistantSettings, Connection, KeyStore, Preset};
use crate::i18n::{lang, t, Tr};
use crate::theme;

/// One label per line.
const PRIVACY: [Tr; 4] = [
    Tr(
        "What is sent to the AI: your messages and what it needs from your game (the scene's text, your notes and ideas, the names and folder of your images and models, test results and captures of the view).",
        "Qué se envía a la IA: tus mensajes y lo que necesita de tu juego (el texto de la escena, tus notas e ideas, los nombres y la carpeta de tus imágenes y modelos, los resultados de las pruebas y las capturas de la vista).",
    ),
    Tr(
        "• With your own account: they go to Anthropic (Claude Code), OpenAI (Codex) or the company service your program is set up with. The program also sends its maker its usual data, such as your account's details.",
        "• Con tu propia cuenta: van a Anthropic (Claude Code), a OpenAI (Codex) o al servicio de empresa que tenga configurado tu programa. El programa también envía a su fabricante sus datos habituales, como los de tu cuenta.",
    ),
    Tr(
        "• With a key or another service: they go to the service you choose, together with your key if it has one.",
        "• Con una clave u otro servicio: van al servicio que elijas, junto con tu clave si la tiene.",
    ),
    Tr(
        "• With a model that runs on your computer: nothing leaves it.",
        "• Con un modelo que corre en tu computadora: no sale nada de ella.",
    ),
];
const BAD_ADDRESS: Tr = Tr(
    "The address must start with https:// (http:// only works for your own computer).",
    "La dirección debe empezar con https:// (solo en tu computadora puede usar http://).",
);

type ModelList = Result<Vec<String>, AgentError>;

#[derive(Debug, Clone, PartialEq)]
enum TestState {
    Testing,
    Works,
    Failed(String),
}

enum FormStep {
    Fill,
    Probing(Receiver<ModelList>),
    /// Saved; the person picks one of the provider's models.
    PickModel,
    /// The list could not be obtained: the name is typed and nothing is saved until then.
    TypeModel,
}

struct Form {
    /// Id of the connection being edited, `None` when adding.
    editing: Option<String>,
    preset: Preset,
    base_url: String,
    key: String,
    images: bool,
    step: FormStep,
    error: Option<String>,
    /// Id the connection was saved under, once saved.
    saved: Option<String>,
    model: String,
    search: String,
}

impl Form {
    fn new(preset: Preset) -> Self {
        Self {
            editing: None,
            preset,
            base_url: preset.base_url().to_string(),
            key: String::new(),
            images: preset.images_default(),
            step: FormStep::Fill,
            error: None,
            saved: None,
            model: String::new(),
            search: String::new(),
        }
    }

    fn connection(&self, settings: &AssistantSettings) -> Connection {
        let existing = self
            .saved
            .as_ref()
            .or(self.editing.as_ref())
            .and_then(|id| settings.connections.iter().find(|c| &c.id == id));
        let id = existing.map_or_else(|| settings.new_id(self.preset), |c| c.id.clone());
        let label = existing.map_or_else(
            || {
                let name = self.preset.short_name();
                let taken = settings.connections.iter().any(|c| c.label == name);
                match id.rsplit('-').next() {
                    Some(number) if taken => format!("{name} {number}"),
                    _ => name.to_string(),
                }
            },
            |c| c.label.clone(),
        );
        Connection {
            id,
            preset: self.preset,
            label,
            base_url: self.base_url.trim().to_string(),
            model: self.model.clone(),
            images: self.images,
        }
    }

    /// The key to use: the one just typed or, only if the address did not change, the saved one.
    fn key(&self, settings: &AssistantSettings, keys: &dyn KeyStore) -> Option<String> {
        let typed = clean_key(&self.key);
        if !typed.is_empty() {
            return Some(typed);
        }
        let conn = self.connection(settings);
        let same_address = settings
            .connections
            .iter()
            .any(|c| c.id == conn.id && c.base_url == conn.base_url);
        if !same_address {
            return None;
        }
        keys.get(&conn.id).ok().flatten()
    }
}

#[derive(Default)]
pub struct AgentsTab {
    pub accounts: Accounts,
    /// Model lists fetched this session, by connection id.
    pub models: HashMap<String, Vec<String>>,
    states: HashMap<String, TestState>,
    tests: Vec<(String, Receiver<ModelList>)>,
    form: Option<Form>,
    confirm_remove: Option<String>,
}

/// Asks the provider for its models on a background thread.
/// Where Sculta (the 3D modeler the AI uses) was found; looked up once.
fn sculta_path() -> Option<&'static std::path::Path> {
    static PATH: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    PATH.get_or_init(motor_tools::find_sculta).as_deref()
}

/// One line telling the person whether the AI can make 3D models.
fn sculta_status(path: Option<&std::path::Path>) -> String {
    match path {
        Some(_) => t("3D models with AI: the AI can make 3D models with Sculta.", "Modelos 3D con IA: la IA puede crear modelos 3D con Sculta.").to_string(),
        None => t("Sculta is not installed: the AI cannot make 3D models. It builds objects from shapes, or you can import your own .glb models.", "Sculta no está instalado: la IA no puede crear modelos 3D; arma los objetos con formas o importa tus propios modelos .glb.")
            .to_string(),
    }
}

fn fetch_models(conn: &Connection, key: Option<String>) -> Receiver<ModelList> {
    let (tx, rx) = mpsc::channel();
    let conn = conn.clone();
    let spawned = thread::Builder::new()
        .name("orbit-engine-models".into())
        .spawn(move || {
            let agent = http_agent();
            let result = match conn.preset.kind() {
                ProviderKind::Anthropic => motor_agent::anthropic::list_models(
                    &agent,
                    &conn.base_url,
                    key.as_deref().unwrap_or(""),
                    &conn.label,
                ),
                ProviderKind::OpenAi => motor_agent::openai::list_models(
                    &agent,
                    &conn.base_url,
                    key.as_deref(),
                    &conn.label,
                ),
            };
            let _ = tx.send(result);
        });
    // A thread that never started drops `tx`, which reads as a failed test.
    drop(spawned);
    rx
}

/// `None` while still waiting.
fn received(rx: &Receiver<ModelList>) -> Option<ModelList> {
    match rx.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(AgentError::new(
            ErrorKind::Other,
            "",
            "the request thread ended without a result",
        ))),
    }
}

impl AgentsTab {
    fn open_add(&mut self, preset: Preset) {
        self.form = Some(Form::new(preset));
    }

    fn open_edit(&mut self, conn: &Connection) {
        self.form = Some(Form {
            editing: Some(conn.id.clone()),
            base_url: conn.base_url.clone(),
            images: conn.images,
            model: conn.model.clone(),
            ..Form::new(conn.preset)
        });
    }

    #[cfg(test)]
    fn is_probing(&self) -> bool {
        matches!(
            self.form,
            Some(Form {
                step: FormStep::Probing(_),
                ..
            })
        )
    }

    /// "Probar y guardar".
    fn start_probe(&mut self, settings: &AssistantSettings, keys: &dyn KeyStore) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        form.error = None;
        let conn = form.connection(settings);
        if check_url(&conn.base_url, &conn.label).is_err() {
            form.error = Some(BAD_ADDRESS.get().to_string());
            return;
        }
        let key = form.key(settings, keys);
        if key.is_none() && form.preset.needs_key() {
            form.error = Some(
                t(
                    "Paste your key to test the connection.",
                    "Pega tu clave para probar la conexión.",
                )
                .to_string(),
            );
            return;
        }
        form.step = FormStep::Probing(fetch_models(&conn, key));
    }

    /// Stores the form's connection and key. A changed address forgets the old key.
    fn save_form(&mut self, settings: &mut AssistantSettings, keys: &mut dyn KeyStore) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let conn = form.connection(settings);
        let typed = clean_key(&form.key);
        // A new connection or a changed address must not pick up whatever is stored under
        // this id.
        let keeps_key = settings
            .connections
            .iter()
            .any(|c| c.id == conn.id && c.base_url == conn.base_url);
        // A keychain that fails keeps the key in memory and says so through its notice.
        if !typed.is_empty() {
            let _ = keys.set(&conn.id, &typed);
        } else if !keeps_key {
            let _ = keys.delete(&conn.id);
        }
        form.key.clear();
        form.saved = Some(conn.id.clone());
        match settings.connections.iter_mut().find(|c| c.id == conn.id) {
            Some(existing) => *existing = conn.clone(),
            None => settings.connections.push(conn.clone()),
        }
        if settings.active_connection().is_none() {
            settings.active = Some(conn.id);
        }
    }

    /// The name typed when the provider gave no list. Returns true if it was saved.
    fn save_typed_model(
        &mut self,
        model: &str,
        settings: &mut AssistantSettings,
        keys: &mut dyn KeyStore,
    ) -> bool {
        let model = model.trim();
        let Some(form) = self.form.as_mut() else {
            return false;
        };
        if model.is_empty() {
            return false;
        }
        form.model = model.to_string();
        self.save_form(settings, keys);
        self.form = None;
        true
    }

    fn remove(&mut self, id: &str, settings: &mut AssistantSettings, keys: &mut dyn KeyStore) {
        let _ = keys.delete(id);
        settings.remove(id);
        self.states.remove(id);
        self.models.remove(id);
        self.tests.retain(|(other, _)| other != id);
    }

    fn start_test(&mut self, conn: &Connection, keys: &dyn KeyStore) {
        let key = keys.get(&conn.id).ok().flatten();
        self.states.insert(conn.id.clone(), TestState::Testing);
        self.tests.push((conn.id.clone(), fetch_models(conn, key)));
    }

    /// Call every frame. Returns true when the settings changed.
    pub fn poll(&mut self, settings: &mut AssistantSettings, keys: &mut dyn KeyStore) -> bool {
        self.accounts.poll();
        let mut finished = Vec::new();
        self.tests.retain(|(id, rx)| match received(rx) {
            Some(result) => {
                finished.push((id.clone(), result));
                false
            }
            None => true,
        });
        for (id, result) in finished {
            let state = match result {
                Ok(models) => {
                    self.models.insert(id.clone(), models);
                    TestState::Works
                }
                Err(err) => TestState::Failed(err.user_message(lang())),
            };
            self.states.insert(id, state);
        }

        let Some(Form {
            step: FormStep::Probing(rx),
            ..
        }) = &self.form
        else {
            return false;
        };
        let Some(result) = received(rx) else {
            return false;
        };
        let Some(form) = self.form.as_mut() else {
            return false;
        };
        match result {
            Ok(models) if !models.is_empty() => {
                let known = |name: &str| models.iter().any(|m| m == name);
                if !known(&form.model) {
                    form.model = form
                        .preset
                        .suggested_model()
                        .filter(|m| known(m))
                        .map_or_else(|| models[0].clone(), str::to_string);
                }
                form.step = FormStep::PickModel;
                self.save_form(settings, keys);
                if let Some(id) = self.form.as_ref().and_then(|f| f.saved.clone()) {
                    self.models.insert(id.clone(), models);
                    self.states.insert(id, TestState::Works);
                }
                true
            }
            Ok(_) => {
                form.step = FormStep::TypeModel;
                form.error = Some(
                    t(
                        "The service listed no models. Type the name.",
                        "El servicio no dio ningún modelo. Escribe el nombre.",
                    )
                    .into(),
                );
                false
            }
            Err(err) => {
                let blocking = matches!(
                    err.kind,
                    ErrorKind::InvalidKey | ErrorKind::NoCredit | ErrorKind::Network
                );
                form.step = if blocking {
                    FormStep::Fill
                } else {
                    FormStep::TypeModel
                };
                form.error = Some(if blocking {
                    err.user_message(lang())
                } else {
                    t(
                        "Could not get the list of models. Type the model's name.",
                        "No se pudo obtener la lista de modelos. Escribe el nombre del modelo.",
                    )
                    .into()
                });
                false
            }
        }
    }

    /// Draws the tab; true when the settings changed.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut AssistantSettings,
        keys: &mut dyn KeyStore,
        notice: Option<&str>,
    ) -> bool {
        let mut changed = false;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                changed |= self.accounts.ui(ui, settings);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.heading(t("Other ways: a key or a local model", "Otras formas: una clave o un modelo local"));
                    if ui.button(t("Add connection", "Agregar conexión")).clicked() {
                        self.open_add(Preset::Claude);
                    }
                });
                if let Some(notice) = notice {
                    ui.colored_label(theme::WARNING, notice);
                }
                if settings.all().next().is_none() {
                    ui.label(t("You have not connected an AI yet.", "Todavía no conectaste ninguna IA."));
                }
                changed |= self.rows(ui, settings, keys);
                if self.form.is_some() {
                    ui.separator();
                    changed |= self.form_ui(ui, settings, keys);
                }
                ui.separator();
                ui.label(sculta_status(sculta_path()));
                ui.add_space(4.0);
                for line in PRIVACY {
                    ui.label(line.get());
                }
                ui.add_space(8.0);
                egui::CollapsingHeader::new(
                    t("For programmers: connect an external agent over MCP", "Para programadores: conectar un agente externo por MCP"),
                )
                .show(ui, |ui| {
                    ui.label(
                        t("Orbit Engine includes an MCP server. In your agent, add a stdio server with this command:", "Orbit Engine incluye un servidor MCP. En tu agente, agrega un servidor de tipo stdio con este comando:"),
                    );
                    ui.code("motor-cli mcp");
                    ui.label(
                        t("Use the full path to motor-cli if your agent cannot find it. The agent works on .dsl files and Studio reloads them by itself.", "Usa la ruta completa a motor-cli si tu agente no lo encuentra. El agente trabaja sobre archivos .dsl y Studio los recarga solo."),
                    );
                });
            });
        changed
    }

    fn rows(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut AssistantSettings,
        keys: &mut dyn KeyStore,
    ) -> bool {
        let mut changed = false;
        for conn in settings.connections.clone() {
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&conn.label);
                    ui.label(format!("· {} ·", conn.model));
                    match self.states.get(&conn.id) {
                        None => ui.weak(t("Not tested", "Sin probar")),
                        Some(TestState::Testing) => ui.weak(t("Testing…", "Probando…")),
                        Some(TestState::Works) => {
                            ui.colored_label(theme::SUCCESS, t("Works", "Funciona"))
                        }
                        Some(TestState::Failed(why)) => ui.colored_label(theme::WARNING, why),
                    };
                    if ui.button(t("Test", "Probar")).clicked() {
                        self.start_test(&conn, keys);
                    }
                    if ui.button(t("Edit", "Editar")).clicked() {
                        self.open_edit(&conn);
                    }
                    if ui.button(t("Remove", "Quitar")).clicked() {
                        self.confirm_remove = Some(conn.id.clone());
                    }
                });
                if self.confirm_remove.as_deref() == Some(&conn.id) {
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            theme::WARNING,
                            t(
                                "Remove this connection and delete its key?",
                                "¿Quitar esta conexión y borrar su clave?",
                            ),
                        );
                        if ui.button(t("Yes, remove", "Sí, quitar")).clicked() {
                            self.remove(&conn.id, settings, keys);
                            self.confirm_remove = None;
                            self.form = None;
                            changed = true;
                        }
                        if ui.button(t("Cancel", "Cancelar")).clicked() {
                            self.confirm_remove = None;
                        }
                    });
                }
            });
        }
        changed
    }

    fn form_ui(
        &mut self,
        ui: &mut egui::Ui,
        settings: &mut AssistantSettings,
        keys: &mut dyn KeyStore,
    ) -> bool {
        let Some(form) = self.form.as_mut() else {
            return false;
        };
        let (mut probe, mut close, mut picked, mut typed) = (false, false, None, false);
        ui.strong(if form.editing.is_some() {
            t("Edit connection", "Editar conexión")
        } else {
            t("Add connection", "Agregar conexión")
        });
        let filling = matches!(form.step, FormStep::Fill | FormStep::TypeModel);
        ui.add_enabled_ui(filling, |ui| {
            let mut preset = form.preset;
            ui.add_enabled_ui(form.editing.is_none(), |ui| {
                egui::ComboBox::from_label(t("Service", "Servicio"))
                    .selected_text(preset.label())
                    .show_ui(ui, |ui| {
                        for other in Preset::ALL {
                            ui.selectable_value(&mut preset, other, other.label());
                        }
                    });
            });
            if preset != form.preset {
                *form = Form::new(preset);
            }
            if form.preset == Preset::Custom {
                ui.label(t(
                    "Address (for example https://my-service.com/v1):",
                    "Dirección (por ejemplo https://mi-servicio.com/v1):",
                ));
                ui.add(egui::TextEdit::singleline(&mut form.base_url).desired_width(360.0));
            }
            if form.preset.needs_key() || form.preset == Preset::Custom {
                ui.label(if form.editing.is_some() {
                    t(
                        "Key (leave it empty to keep the current one):",
                        "Clave (déjala vacía para no cambiarla):",
                    )
                } else {
                    t("Key:", "Clave:")
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut form.key)
                            .password(true)
                            .desired_width(360.0),
                    );
                    if let Some(url) = form.preset.key_url() {
                        ui.hyperlink_to(t("Get a key", "Conseguir clave"), url);
                    }
                });
            }
            ui.checkbox(
                &mut form.images,
                t("This AI can see images", "Esta IA puede ver imágenes"),
            );
        });
        if let Some(error) = &form.error {
            ui.colored_label(theme::WARNING, error);
        }
        match form.step {
            FormStep::Fill => {
                probe = ui.button(t("Test and save", "Probar y guardar")).clicked();
            }
            FormStep::Probing(_) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(t("Testing…", "Probando…"));
                });
            }
            FormStep::PickModel => {
                ui.colored_label(
                    theme::SUCCESS,
                    t("It works. Choose the model:", "Funciona. Elige el modelo:"),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut form.search)
                        .hint_text(t("Search models", "Buscar modelo")),
                );
                let wanted = form.search.to_lowercase();
                let models = form.saved.as_ref().and_then(|id| self.models.get(id));
                egui::ScrollArea::vertical()
                    .id_salt("model_picker")
                    .max_height(180.0)
                    .show(ui, |ui| {
                        for model in models.into_iter().flatten() {
                            if model.to_lowercase().contains(&wanted)
                                && ui
                                    .selectable_label(*model == form.model, model.as_str())
                                    .clicked()
                            {
                                picked = Some(model.clone());
                            }
                        }
                    });
                close = ui.button(t("Done", "Listo")).clicked();
            }
            FormStep::TypeModel => {
                ui.label(t("Model name:", "Nombre del modelo:"));
                ui.add(egui::TextEdit::singleline(&mut form.model).desired_width(360.0));
                ui.horizontal(|ui| {
                    typed = ui
                        .button(t("Save connection", "Guardar conexión"))
                        .clicked();
                    probe = ui.button(t("Test again", "Probar otra vez")).clicked();
                });
            }
        }
        if !matches!(form.step, FormStep::PickModel) {
            close |= ui.button(t("Cancel", "Cancelar")).clicked();
        }

        let model = form.model.clone();
        let mut changed = false;
        if let Some(model) = picked {
            form.model = model;
            self.save_form(settings, keys);
            changed = true;
        }
        if probe {
            self.start_probe(settings, keys);
        }
        if typed {
            changed |= self.save_typed_model(&model, settings, keys);
        }
        if close {
            self.form = None;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use motor_agent::testing::{FakeResponse, FakeServer};

    use super::*;

    #[test]
    fn sculta_status_says_what_the_ai_can_do() {
        let found = sculta_status(Some(std::path::Path::new("/opt/orbit/sculta")));
        assert!(found.contains("puede crear modelos 3D"), "{found}");
        let missing = sculta_status(None);
        assert!(missing.contains("no puede crear modelos 3D"), "{missing}");
        assert!(missing.contains("formas"), "{missing}");
    }
    use crate::assistant::settings::MemoryKeys;

    const MODELS: &str = r#"{"data":[{"id":"m1"},{"id":"m2"}]}"#;

    fn fresh() -> (AgentsTab, AssistantSettings, MemoryKeys) {
        Default::default()
    }

    fn add_custom(tab: &mut AgentsTab, url: &str, key: &str) {
        tab.open_add(Preset::Custom);
        let form = tab.form.as_mut().unwrap();
        form.base_url = url.to_string();
        form.key = key.to_string();
    }

    fn probe(tab: &mut AgentsTab, settings: &mut AssistantSettings, keys: &mut MemoryKeys) {
        tab.start_probe(settings, keys);
        let start = Instant::now();
        while tab.is_probing() {
            tab.poll(settings, keys);
            assert!(start.elapsed() < Duration::from_secs(10), "probe hangs");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_working_probe_saves_the_connection_and_the_key() {
        let server = FakeServer::start(vec![FakeResponse::json(200, MODELS)]);
        let (mut tab, mut settings, mut keys) = fresh();
        add_custom(&mut tab, &server.base_url(), "  sk-test \n");
        probe(&mut tab, &mut settings, &mut keys);

        assert_eq!(settings.connections.len(), 1);
        let conn = &settings.connections[0];
        assert_eq!(conn.model, "m1");
        assert_eq!(settings.active.as_deref(), Some(conn.id.as_str()));
        assert_eq!(keys.get(&conn.id).unwrap().as_deref(), Some("sk-test"));
        assert_eq!(tab.models[&conn.id], ["m1", "m2"]);
        assert_eq!(tab.form.as_ref().unwrap().key, "", "not kept on screen");
    }

    #[test]
    fn a_rejected_key_saves_nothing() {
        let server = FakeServer::start(vec![FakeResponse::json(401, r#"{"error":"no"}"#)]);
        let (mut tab, mut settings, mut keys) = fresh();
        add_custom(&mut tab, &server.base_url(), "mala");
        probe(&mut tab, &mut settings, &mut keys);

        assert!(settings.connections.is_empty());
        assert_eq!(keys.get("custom-1").unwrap(), None);
        let error = tab.form.as_ref().unwrap().error.as_deref().unwrap();
        assert!(error.contains("La clave no funciona"), "{error}");
    }

    #[test]
    fn without_a_model_list_the_name_can_be_typed() {
        let server = FakeServer::start(vec![FakeResponse::json(404, "{}")]);
        let (mut tab, mut settings, mut keys) = fresh();
        add_custom(&mut tab, &server.base_url(), "");
        probe(&mut tab, &mut settings, &mut keys);
        assert!(settings.connections.is_empty());

        assert!(tab.save_typed_model("mi-modelo", &mut settings, &mut keys));
        assert_eq!(settings.connections[0].model, "mi-modelo");
        assert!(tab.form.is_none());
    }

    #[test]
    fn a_remote_http_address_is_refused_before_sending_anything() {
        let (mut tab, mut settings, mut keys) = fresh();
        add_custom(&mut tab, "http://example.com/v1", "sk");
        tab.start_probe(&settings, &keys);
        assert!(!tab.is_probing());
        tab.poll(&mut settings, &mut keys);
        assert!(tab
            .form
            .as_ref()
            .unwrap()
            .error
            .as_deref()
            .unwrap()
            .contains("https"));
    }

    #[test]
    fn a_changed_address_never_gets_the_saved_key() {
        let first = FakeServer::start(vec![FakeResponse::json(200, MODELS)]);
        let second = FakeServer::start(vec![FakeResponse::json(200, MODELS)]);
        let (mut tab, mut settings, mut keys) = fresh();
        add_custom(&mut tab, &first.base_url(), "sk-secreta");
        probe(&mut tab, &mut settings, &mut keys);

        let id = settings.connections[0].id.clone();
        tab.open_edit(&settings.connections[0]);
        tab.form.as_mut().unwrap().base_url = second.base_url();
        probe(&mut tab, &mut settings, &mut keys);

        assert_eq!(second.requests()[0].header("authorization"), None);
        assert_eq!(settings.connections.len(), 1);
        assert_eq!(keys.get(&id).unwrap(), None);
    }

    #[test]
    fn a_new_connection_never_inherits_a_leftover_key() {
        let server = FakeServer::start(vec![FakeResponse::json(200, MODELS)]);
        let (mut tab, mut settings, mut keys) = fresh();
        // Left in the keychain by a settings file that no longer exists.
        keys.set("custom-1", "sk-vieja").unwrap();
        add_custom(&mut tab, &server.base_url(), "");
        probe(&mut tab, &mut settings, &mut keys);

        assert_eq!(settings.connections[0].id, "custom-1");
        assert_eq!(server.requests()[0].header("authorization"), None);
        assert_eq!(keys.get("custom-1").unwrap(), None);
    }

    #[test]
    fn removing_a_connection_deletes_its_key() {
        let server = FakeServer::start(vec![FakeResponse::json(200, MODELS)]);
        let (mut tab, mut settings, mut keys) = fresh();
        add_custom(&mut tab, &server.base_url(), "sk");
        probe(&mut tab, &mut settings, &mut keys);
        let id = settings.connections[0].id.clone();

        tab.remove(&id, &mut settings, &mut keys);
        assert!(settings.connections.is_empty());
        assert_eq!(settings.active, None);
        assert_eq!(keys.get(&id).unwrap(), None);
    }

    #[test]
    fn the_tab_draws_with_a_connection_and_an_open_form() {
        let (mut tab, mut settings, mut keys) = fresh();
        settings.connections.push(Connection {
            id: "ollama-1".to_string(),
            preset: Preset::Ollama,
            label: "Ollama".to_string(),
            base_url: Preset::Ollama.base_url().to_string(),
            model: "llama".to_string(),
            images: false,
        });
        tab.open_add(Preset::Claude);
        let ctx = egui::Context::default();
        let mut changed = true;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                changed = tab.ui(ui, &mut settings, &mut keys, None);
            });
        });
        assert!(!changed);
    }
}
