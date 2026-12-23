//! The "Asistente" side panel: which AI, the conversation and the message box.

use std::collections::HashMap;

use egui::{Key, KeyboardShortcut, Modifiers};

use super::controller::{Assistant, AssistantReply, ChatItem};
use super::lines::ActionKind;
use super::settings::{AssistantSettings, Connection, KeyStore, Preset};
use crate::edit::EditSession;
use crate::i18n::{t, Tr};
use crate::theme;

const INPUT_ID: &str = "assistant_input";
const UNDO_LATER_HINT: Tr = Tr(
    "You made other changes afterwards; use Ctrl+Z to go back step by step",
    "Hiciste otros cambios después; usa Ctrl+Z para volver atrás paso a paso",
);

/// What the panel asks Studio to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelAction {
    None,
    /// "Conectar una IA".
    OpenAgents,
    /// The chosen AI or model changed and must be saved.
    SettingsChanged,
}

#[derive(Debug, Default)]
pub struct PanelState {
    pub input: String,
    /// Connection id and model waiting for "this starts a new conversation".
    pending_switch: Option<(String, String)>,
    /// Why the last message could not be sent.
    message: Option<String>,
}

impl PanelState {
    /// Changes the AI or model, asking first when that would lose a conversation.
    /// Returns true when the change was made.
    pub fn request_switch(
        &mut self,
        id: &str,
        model: &str,
        assistant: &mut Assistant,
        session: &mut EditSession,
        settings: &mut AssistantSettings,
    ) -> bool {
        self.pending_switch = Some((id.to_string(), model.to_string()));
        if assistant.chat().is_empty() {
            return self.confirm_switch(assistant, session, settings);
        }
        false
    }

    pub fn confirm_switch(
        &mut self,
        assistant: &mut Assistant,
        session: &mut EditSession,
        settings: &mut AssistantSettings,
    ) -> bool {
        let Some((id, model)) = self.pending_switch.take() else {
            return false;
        };
        let Some(conn) = settings.find_mut(&id) else {
            return false;
        };
        conn.model = model;
        settings.active = Some(id);
        self.message = None;
        assistant.new_conversation(session);
        true
    }

    fn send(
        &mut self,
        conn: &Connection,
        assistant: &mut Assistant,
        session: &mut EditSession,
        keys: &dyn KeyStore,
    ) {
        if self.input.trim().is_empty() {
            return;
        }
        let result = if conn.model.trim().is_empty() {
            Err(t(
                "Choose a model for this AI in Agents.",
                "Elige un modelo para esta IA en Agentes.",
            )
            .to_string())
        } else {
            saved_key(conn, keys).and_then(|key| {
                if key.is_none() && conn.preset.needs_key() {
                    return Err(t(
                        "The key is missing. Paste it in Agents.",
                        "Falta la clave. Pégala en Agentes.",
                    )
                    .to_string());
                }
                assistant.send(&self.input, conn, key, session)
            })
        };
        match result {
            Ok(()) => {
                self.input.clear();
                self.message = None;
            }
            Err(message) => self.message = Some(message),
        }
    }
}

/// The key to send with. Local services use none, and for a custom one it is optional, so a
/// system without a keychain can still use them.
fn saved_key(conn: &Connection, keys: &dyn KeyStore) -> Result<Option<String>, String> {
    match conn.preset {
        Preset::Ollama | Preset::LmStudio | Preset::ClaudeCode | Preset::Codex => Ok(None),
        Preset::Custom => Ok(keys.get(&conn.id).unwrap_or_default()),
        _ => keys.get(&conn.id).map_err(|_| {
            t(
                "Could not read the key from your system's keychain.",
                "No pude leer la clave del llavero de tu sistema.",
            )
            .to_string()
        }),
    }
}

pub fn ui_panel(
    ui: &mut egui::Ui,
    panel: &mut PanelState,
    assistant: &mut Assistant,
    session: &mut EditSession,
    settings: &mut AssistantSettings,
    keys: &dyn KeyStore,
    models: &HashMap<String, Vec<String>>,
) -> PanelAction {
    let Some(conn) = settings
        .active_connection()
        .or_else(|| settings.all().next())
        .cloned()
    else {
        ui.label(t(
            "To use the assistant, connect an AI",
            "Para usar el asistente, conecta una IA",
        ));
        return if ui.button(t("Connect an AI", "Conectar una IA")).clicked() {
            PanelAction::OpenAgents
        } else {
            PanelAction::None
        };
    };
    let mut action = PanelAction::None;

    egui::TopBottomPanel::top("assistant_top").show_inside(ui, |ui| {
        let mut wanted: Option<(String, String)> = None;
        ui.add_enabled_ui(!assistant.is_busy(), |ui| {
            ui.horizontal(|ui| {
                ui.label("IA:");
                egui::ComboBox::from_id_salt("assistant_ai")
                    .selected_text(conn.label.as_str())
                    .show_ui(ui, |ui| {
                        for other in settings.all() {
                            if ui
                                .selectable_label(other.id == conn.id, other.label.as_str())
                                .clicked()
                                && other.id != conn.id
                            {
                                wanted = Some((other.id.clone(), other.model.clone()));
                            }
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label(t("Model:", "Modelo:"));
                egui::ComboBox::from_id_salt("assistant_model")
                    .selected_text(conn.model_label(&conn.model))
                    .show_ui(ui, |ui| {
                        let known = models.get(&conn.id).into_iter().flatten();
                        let account = conn.preset.account_models();
                        for model in account.iter().copied().chain(known.map(String::as_str)) {
                            if ui
                                .selectable_label(model == conn.model, conn.model_label(model))
                                .clicked()
                                && model != conn.model
                            {
                                wanted = Some((conn.id.clone(), model.to_string()));
                            }
                        }
                        if account.is_empty() && !models.contains_key(&conn.id) {
                            ui.weak(t(
                                "Press Test in Agents to see the list.",
                                "Pulsa Probar en Agentes para ver la lista.",
                            ));
                        }
                    });
            });
            if ui
                .button(t("New conversation", "Nueva conversación"))
                .clicked()
            {
                assistant.new_conversation(session);
                panel.message = None;
            }
        });
        if let Some((id, model)) = wanted {
            if panel.request_switch(&id, &model, assistant, session, settings) {
                action = PanelAction::SettingsChanged;
            }
        }
        if panel.pending_switch.is_some() {
            ui.colored_label(
                theme::WARNING,
                t(
                    "Changing the AI starts a new conversation. Continue?",
                    "Cambiar de IA empieza una conversación nueva. ¿Seguir?",
                ),
            );
            ui.horizontal(|ui| {
                if ui.button(t("Continue", "Seguir")).clicked()
                    && panel.confirm_switch(assistant, session, settings)
                {
                    action = PanelAction::SettingsChanged;
                }
                if ui.button(t("Cancel", "Cancelar")).clicked() {
                    panel.pending_switch = None;
                }
            });
        }
    });

    egui::TopBottomPanel::bottom("assistant_bottom").show_inside(ui, |ui| {
        if let Some(message) = &panel.message {
            ui.colored_label(theme::WARNING, message);
        }
        if let Some(status) = assistant.status().filter(|_| assistant.is_busy()) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(status);
            });
        }
        let blocked = assistant.can_send(session).err();
        if let Some(why) = blocked.as_ref().filter(|_| !assistant.is_busy()) {
            ui.weak(why);
        }
        let response = ui.add(
            egui::TextEdit::multiline(&mut panel.input)
                .id(egui::Id::new(INPUT_ID))
                .hint_text(t("Type your request…", "Escribe tu pedido…"))
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)),
        );
        let enter =
            response.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
        if assistant.is_busy() {
            if ui.button(t("Stop", "Detener")).clicked() {
                assistant.stop(session);
            }
        } else {
            let clicked = ui
                .add_enabled(blocked.is_none(), egui::Button::new(t("Send", "Enviar")))
                .clicked();
            if clicked || enter {
                panel.send(&conn, assistant, session, keys);
            }
        }
    });

    egui::CentralPanel::default().show_inside(ui, |ui| {
        let latest = session.last_step_tag();
        let mut undo = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for item in assistant.chat() {
                    match item {
                        ChatItem::User(text) => {
                            ui.strong(t("You:", "Tú:"));
                            ui.label(text);
                        }
                        ChatItem::Assistant(reply) => {
                            if reply_ui(ui, reply, latest == Some(reply.tag)) {
                                undo = Some(reply.tag);
                            }
                            if reply.fix_in_agents
                                && ui.button(t("Open Agents", "Abrir Agentes")).clicked()
                            {
                                action = PanelAction::OpenAgents;
                            }
                        }
                    }
                    ui.add_space(8.0);
                }
            });
        if let Some(tag) = undo {
            assistant.undo_reply(tag, session);
        }
    });

    action
}

/// Draws one answer; true when "Deshacer estos cambios" was pressed.
fn reply_ui(ui: &mut egui::Ui, reply: &AssistantReply, is_latest: bool) -> bool {
    ui.strong(t("Assistant:", "Asistente:"));
    for note in &reply.progress {
        ui.weak(note.trim());
    }
    if !reply.text.is_empty() {
        ui.label(&reply.text);
    }
    for line in &reply.actions {
        let text = format!(" · {}", line.text);
        match line.kind {
            ActionKind::Change => ui.label(text),
            ActionKind::Read => ui.weak(text),
            ActionKind::Problem => ui.colored_label(theme::WARNING, text),
        };
    }
    if let Some(notice) = &reply.notice {
        ui.colored_label(theme::WARNING, notice);
    }
    if let Some(details) = &reply.details {
        if ui.button(t("Copy details", "Copiar detalles")).clicked() {
            ui.ctx().copy_text(details.clone());
        }
    }
    reply.done
        && reply.changed_scene
        && ui
            .add_enabled(
                is_latest,
                egui::Button::new(t("Undo these changes", "Deshacer estos cambios")),
            )
            .on_disabled_hover_text(UNDO_LATER_HINT.get())
            .clicked()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashMap;
    use std::time::Duration;

    use motor_agent::testing::{FakeResponse, FakeServer};
    use motor_core::World;

    use super::super::settings::MemoryKeys;
    use super::*;

    /// A local connection whose reply stays pending until the server is dropped.
    pub(crate) fn slow_connection(id: &str) -> (FakeServer, Connection) {
        let mut response = FakeResponse::sse(&[("", "{}")]);
        response.chunk_delay = Duration::from_secs(30);
        let server = FakeServer::start(vec![response]);
        let conn = Connection {
            id: id.to_string(),
            preset: Preset::Custom,
            label: id.to_string(),
            base_url: server.base_url(),
            model: "m".to_string(),
            images: false,
        };
        (server, conn)
    }

    struct Fixture {
        panel: PanelState,
        assistant: Assistant,
        session: EditSession,
        settings: AssistantSettings,
        keys: MemoryKeys,
        servers: Vec<FakeServer>,
    }

    fn fixture() -> Fixture {
        let (server_a, a) = slow_connection("a");
        let (server_b, b) = slow_connection("b");
        Fixture {
            panel: PanelState::default(),
            assistant: Assistant::new(),
            session: EditSession::new(World::default()),
            settings: AssistantSettings {
                connections: vec![a, b],
                accounts: vec![],
                active: Some("a".to_string()),
            },
            keys: MemoryKeys::default(),
            servers: vec![server_a, server_b],
        }
    }

    impl Fixture {
        fn frame(&mut self, ctx: &egui::Context, raw: egui::RawInput) {
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui_panel(
                        ui,
                        &mut self.panel,
                        &mut self.assistant,
                        &mut self.session,
                        &mut self.settings,
                        &self.keys,
                        &HashMap::new(),
                    );
                });
            });
        }
    }

    fn enter(modifiers: egui::Modifiers) -> egui::RawInput {
        egui::RawInput {
            modifiers,
            events: vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        }
    }

    /// A system without a working keychain: reading fails.
    struct BrokenKeys;

    impl KeyStore for BrokenKeys {
        fn get(&self, _id: &str) -> Result<Option<String>, String> {
            Err("no secret service".to_string())
        }
        fn set(&mut self, _id: &str, _key: &str) -> Result<(), String> {
            Ok(())
        }
        fn delete(&mut self, _id: &str) -> Result<(), String> {
            Ok(())
        }
        fn is_persistent(&self) -> bool {
            false
        }
    }

    #[test]
    fn a_local_ai_works_without_a_keychain() {
        let mut f = fixture();
        for preset in [Preset::Ollama, Preset::LmStudio, Preset::Custom] {
            let mut conn = f.settings.connections[0].clone();
            conn.preset = preset;
            f.panel.input = "hola".to_string();
            f.panel
                .send(&conn, &mut f.assistant, &mut f.session, &BrokenKeys);
            assert!(f.assistant.is_busy(), "{preset:?}: {:?}", f.panel.message);
            f.assistant.stop(&mut f.session);
        }
        f.servers.clear();
    }

    #[test]
    fn enter_sends_and_shift_enter_does_not() {
        let mut f = fixture();
        let ctx = egui::Context::default();
        f.panel.input = "agrega una moneda".to_string();
        f.frame(&ctx, Default::default());
        ctx.memory_mut(|m| m.request_focus(egui::Id::new(INPUT_ID)));
        f.frame(&ctx, Default::default());

        f.frame(&ctx, enter(egui::Modifiers::SHIFT));
        assert!(!f.assistant.is_busy());
        assert!(f.panel.input.contains('\n'));

        f.frame(&ctx, enter(egui::Modifiers::NONE));
        assert!(f.assistant.is_busy());
        assert_eq!(f.panel.input, "");
        f.assistant.stop(&mut f.session);
        f.servers.clear();
    }

    #[test]
    fn switching_ai_asks_before_losing_a_conversation() {
        let mut f = fixture();
        assert!(f.panel.request_switch(
            "b",
            "m",
            &mut f.assistant,
            &mut f.session,
            &mut f.settings
        ));
        assert_eq!(f.settings.active.as_deref(), Some("b"));

        let conn = f.settings.connections[1].clone();
        f.assistant
            .send("hola", &conn, None, &mut f.session)
            .unwrap();
        f.assistant.stop(&mut f.session);

        assert!(!f.panel.request_switch(
            "a",
            "m",
            &mut f.assistant,
            &mut f.session,
            &mut f.settings
        ));
        assert_eq!(
            f.settings.active.as_deref(),
            Some("b"),
            "waits for the answer"
        );
        assert!(!f.assistant.chat().is_empty());

        assert!(f
            .panel
            .confirm_switch(&mut f.assistant, &mut f.session, &mut f.settings));
        assert_eq!(f.settings.active.as_deref(), Some("a"));
        assert!(f.assistant.chat().is_empty());
        f.servers.clear();
    }
}
