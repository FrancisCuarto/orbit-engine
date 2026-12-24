//! "Use your account": the assistant through a program the person already has (Claude Code,
//! Codex), signed in by itself. Each card shows how things stand and one next step.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;

use motor_agent::{AgentError, ErrorKind, Program, ProgramState};

use crate::assistant::settings::{AssistantSettings, Connection};
use crate::i18n::{t, tf, Tr};
use crate::theme;

const ABOUT: Tr = Tr(
    "Each program signs in by itself, on its maker's page: Studio never sees your password or your session. Claude Code is made by Anthropic and Codex by OpenAI; Orbit Engine is not affiliated with them.",
    "Cada programa inicia sesión por su cuenta, en la página de su fabricante: Studio nunca ve tu contraseña ni tu sesión. Claude Code es de Anthropic y Codex es de OpenAI; Orbit Engine no está asociado con ellos.",
);

#[derive(Debug)]
enum Status {
    /// Not looked at yet.
    Unknown,
    Checking,
    SigningIn(Arc<AtomicBool>),
    Known(ProgramState),
}

struct Card {
    program: Program,
    status: Status,
    /// The answer of the check or sign-in in progress.
    answer: Option<Receiver<ProgramState>>,
}

/// The cards, and the two slow things they do on a background thread.
pub struct Accounts {
    cards: Vec<Card>,
    check: fn(Program) -> ProgramState,
    sign_in: fn(Program, &AtomicBool) -> ProgramState,
}

impl Default for Accounts {
    fn default() -> Self {
        let new = |program| Card {
            program,
            status: Status::Unknown,
            answer: None,
        };
        Self {
            cards: Program::ALL.map(new).into(),
            // Tests never run the programs of whoever runs them.
            check: if cfg!(test) {
                |_| ProgramState::NotInstalled
            } else {
                motor_agent::check_program
            },
            sign_in: if cfg!(test) {
                |_, _| ProgramState::SignedOut
            } else {
                motor_agent::sign_in
            },
        }
    }
}

enum Click {
    Check,
    SignIn,
    Cancel,
    Use,
    StopUsing,
}

fn in_background(
    work: impl FnOnce() -> ProgramState + Send + 'static,
) -> Option<Receiver<ProgramState>> {
    let (tx, rx) = mpsc::channel();
    // A thread that never started drops `tx`, which reads as a failure.
    let _ = thread::Builder::new()
        .name("orbit-engine-account".into())
        .spawn(move || {
            let _ = tx.send(work());
        });
    Some(rx)
}

impl Accounts {
    fn start_check(&mut self, i: usize) {
        let (check, program) = (self.check, self.cards[i].program);
        self.cards[i].status = Status::Checking;
        self.cards[i].answer = in_background(move || check(program));
    }

    fn start_sign_in(&mut self, i: usize) {
        let (sign_in, program) = (self.sign_in, self.cards[i].program);
        let cancel = Arc::new(AtomicBool::new(false));
        self.cards[i].status = Status::SigningIn(cancel.clone());
        self.cards[i].answer = in_background(move || sign_in(program, &cancel));
    }

    /// Call every frame.
    pub fn poll(&mut self) {
        for card in &mut self.cards {
            let Some(rx) = &card.answer else { continue };
            let state = match rx.try_recv() {
                Ok(state) => state,
                Err(TryRecvError::Empty) => continue,
                Err(TryRecvError::Disconnected) => ProgramState::Failed(AgentError::new(
                    ErrorKind::ProgramStopped,
                    card.program.name(),
                    "the check ended without a result",
                )),
            };
            card.answer = None;
            card.status = Status::Known(state);
        }
    }

    /// A reply found out that `program` needs the person: show it here without asking the
    /// program, which may still believe that all is well.
    pub fn problem(&mut self, program: Program, kind: ErrorKind) {
        let Some(i) = self.cards.iter().position(|c| c.program == program) else {
            return;
        };
        if matches!(self.cards[i].status, Status::SigningIn(_)) {
            return; // Already being solved, and its Cancel button must stay.
        }
        if kind == ErrorKind::SignedOut {
            self.cards[i].answer = None;
            self.cards[i].status = Status::Known(ProgramState::SignedOut);
        } else {
            self.start_check(i);
        }
    }

    /// Draws the section; true when the settings changed.
    pub fn ui(&mut self, ui: &mut egui::Ui, settings: &mut AssistantSettings) -> bool {
        ui.heading(t("Use your account", "Usa tu cuenta"));
        ui.label(t(
            "With the plan you already have, without keys.",
            "Con el plan que ya tienes, sin claves.",
        ));
        let mut changed = false;
        for i in 0..self.cards.len() {
            if matches!(self.cards[i].status, Status::Unknown) {
                self.start_check(i);
            }
            let card = &self.cards[i];
            let account = Connection::account(card.program);
            let connected = settings.accounts.iter().any(|c| c.id == account.id);
            let active = connected && settings.active.as_deref() == Some(account.id.as_str());
            let click = ui
                .group(|ui| {
                    ui.set_width(ui.available_width());
                    card_ui(ui, card, connected, active)
                })
                .inner;
            match click {
                None => {}
                Some(Click::Check) => self.start_check(i),
                Some(Click::SignIn) => self.start_sign_in(i),
                Some(Click::Cancel) => {
                    if let Status::SigningIn(cancel) = &self.cards[i].status {
                        cancel.store(true, Ordering::SeqCst);
                    }
                }
                Some(Click::Use) => {
                    settings.use_account(self.cards[i].program);
                    changed = true;
                }
                Some(Click::StopUsing) => {
                    settings.remove(&account.id);
                    changed = true;
                }
            }
        }
        ui.weak(ABOUT.get());
        changed
    }
}

fn card_ui(ui: &mut egui::Ui, card: &Card, connected: bool, active: bool) -> Option<Click> {
    let program = card.program;
    let name = program.name();
    let mut click = None;
    let mut button = |ui: &mut egui::Ui, text: &str, what: Click| {
        if ui.button(text).clicked() {
            click = Some(what);
        }
    };
    let check_again = t("Check again", "Revisar otra vez");
    ui.horizontal_wrapped(|ui| {
        ui.strong(match program {
            Program::ClaudeCode => t("Claude, with Claude Code", "Claude, con Claude Code"),
            Program::Codex => t("ChatGPT, with Codex", "ChatGPT, con Codex"),
        });
        if program == Program::Codex {
            ui.weak(t("(preview)", "(en prueba)"));
        }
    });
    match &card.status {
        Status::Unknown | Status::Checking => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(t("Checking…", "Revisando…"));
            });
        }
        Status::SigningIn(cancel) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(if cancel.load(Ordering::SeqCst) {
                    t("Cancelling…", "Cancelando…")
                } else {
                    t(
                        "Finish signing in on the page that opened in your browser.",
                        "Termina de iniciar sesión en la página que se abrió en tu navegador.",
                    )
                });
            });
            button(ui, t("Cancel", "Cancelar"), Click::Cancel);
            ui.weak(t(
                "No page opened? Cancel, run this in a terminal and then press Check again:",
                "¿No se abrió ninguna página? Cancela, ejecuta esto en una terminal y después pulsa Revisar otra vez:",
            ));
            command_ui(ui, program.sign_in_command());
        }
        Status::Known(ProgramState::NotInstalled) => {
            ui.label(tf!(
                "{name} is not installed on this computer. To install it:",
                "{name} no está instalado en esta computadora. Para instalarlo:"
            ));
            ui.label(if cfg!(windows) {
                t(
                    "1. Open PowerShell (look for it in the Start menu), paste this and press Enter:",
                    "1. Abre PowerShell (búscalo en el menú Inicio), pega esto y pulsa Enter:",
                )
            } else {
                t(
                    "1. Open the Terminal app, paste this and press Enter:",
                    "1. Abre la aplicación Terminal, pega esto y pulsa Enter:",
                )
            });
            command_ui(ui, program.install_command());
            ui.label(t(
                "2. When it finishes, come back here.",
                "2. Cuando termine, vuelve aquí.",
            ));
            ui.horizontal(|ui| {
                button(ui, check_again, Click::Check);
                official_page(ui, program);
            });
        }
        Status::Known(ProgramState::TooOld { found }) => {
            ui.colored_label(
                theme::WARNING,
                tf!(
                    "Your {name} ({found}) is too old for Studio. To update it, run this in a terminal:",
                    "Tu versión de {name} ({found}) es muy antigua para Studio. Para actualizarla, ejecuta esto en una terminal:"
                ),
            );
            command_ui(ui, program.update_command());
            ui.horizontal(|ui| {
                button(ui, check_again, Click::Check);
                official_page(ui, program);
            });
        }
        Status::Known(ProgramState::SignedOut) => {
            if connected {
                ui.colored_label(
                    theme::WARNING,
                    t("Your session ended.", "Tu sesión terminó."),
                );
                button(
                    ui,
                    t("Sign in again", "Iniciar sesión otra vez"),
                    Click::SignIn,
                );
            } else {
                ui.label(t(
                    "It is installed. You only have to sign in with your account.",
                    "Está instalado. Solo falta que inicies sesión con tu cuenta.",
                ));
                button(ui, t("Sign in", "Iniciar sesión"), Click::SignIn);
            }
        }
        Status::Known(ProgramState::OnlyInItsSettings) => {
            ui.label(tf!(
                "Your {name} works with a key from its own settings, which Studio does not load. To use it here, sign in with your account; or add your key below.",
                "Tu {name} funciona con una clave de sus propios ajustes, que Studio no carga. Para usarlo aquí, inicia sesión con tu cuenta; o agrega tu clave más abajo."
            ));
            ui.horizontal(|ui| {
                button(ui, t("Sign in", "Iniciar sesión"), Click::SignIn);
                button(ui, check_again, Click::Check);
            });
        }
        Status::Known(ProgramState::Ready { plan }) => {
            ui.horizontal_wrapped(|ui| {
                if active {
                    ui.colored_label(theme::SUCCESS, t("In use", "En uso"));
                } else {
                    ui.colored_label(theme::SUCCESS, t("Ready", "Listo"));
                }
                match plan {
                    Some(plan) => ui.label(tf!("Your plan: {plan}", "Tu plan: {plan}")),
                    None => ui.label(tf!(
                        "{name} is set up with a key or a company service: what you use is charged there, not to a plan.",
                        "{name} está configurado con una clave o un servicio de empresa: lo que uses se cobra ahí, no en un plan."
                    )),
                };
            });
            if active {
                ui.label(t(
                    "Press Assistant in the top bar and ask for your first change.",
                    "Pulsa Asistente en la barra de arriba y pide tu primer cambio.",
                ));
            }
            ui.horizontal(|ui| {
                if !active {
                    button(ui, &tf!("Use {name}", "Usar {name}"), Click::Use);
                }
                if connected {
                    button(ui, t("Stop using it", "Dejar de usarlo"), Click::StopUsing);
                }
                button(ui, check_again, Click::Check);
            });
        }
        Status::Known(ProgramState::Failed(err)) => {
            ui.colored_label(
                theme::WARNING,
                tf!(
                    "{name} is installed but did not answer. Open it once in a terminal to see what it says, and check again.",
                    "{name} está instalado pero no respondió. Ábrelo una vez en una terminal para ver qué dice, y revisa otra vez."
                ),
            );
            ui.horizontal(|ui| {
                button(ui, check_again, Click::Check);
                if ui.button(t("Copy details", "Copiar detalles")).clicked() {
                    ui.ctx().copy_text(err.details().to_string());
                }
            });
        }
    }
    click
}

/// A command to run in a terminal, with a button to copy it.
fn command_ui(ui: &mut egui::Ui, command: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.code(command);
        if ui.button(t("Copy", "Copiar")).clicked() {
            ui.ctx().copy_text(command.to_string());
        }
    });
}

fn official_page(ui: &mut egui::Ui, program: Program) {
    ui.hyperlink_to(
        t("Official instructions", "Instrucciones oficiales"),
        program.install_url(),
    );
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::i18n::{set_lang, Lang};

    fn texts(shape: &egui::Shape, out: &mut String) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
            egui::Shape::Text(text) => {
                out.push_str(text.galley.text());
                out.push('\n');
            }
            _ => {}
        }
    }

    /// Every text of the section, after the background work ended.
    fn shown(accounts: &mut Accounts, settings: &mut AssistantSettings) -> String {
        let ctx = egui::Context::default();
        let mut all = String::new();
        let start = Instant::now();
        loop {
            accounts.poll();
            let busy = accounts.cards.iter().any(|c| c.answer.is_some());
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 2000.0),
                )),
                ..Default::default()
            };
            let frame = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    assert!(!accounts.ui(ui, settings), "drawing changes nothing");
                });
            });
            all.clear();
            frame.shapes.iter().for_each(|s| texts(&s.shape, &mut all));
            if !busy && accounts.cards.iter().all(|c| c.answer.is_none()) {
                return all;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "the check hangs");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn known(state: ProgramState) -> Accounts {
        let mut accounts = Accounts::default();
        accounts.cards[0].status = Status::Known(state);
        accounts
    }

    #[test]
    fn each_state_shows_one_next_step_in_both_languages() {
        let failed = AgentError::new(ErrorKind::ProgramStopped, "Claude Code", "x");
        let cases: [(ProgramState, bool, &[&str; 2], &[&str; 2]); 8] = [
            (
                ProgramState::NotInstalled,
                false,
                &["no está instalado", "Instrucciones oficiales"],
                &["is not installed", "Official instructions"],
            ),
            (
                ProgramState::OnlyInItsSettings,
                false,
                &["sus propios ajustes", "Iniciar sesión"],
                &["its own settings", "Sign in"],
            ),
            (
                ProgramState::TooOld {
                    found: "2.0.1".into(),
                },
                false,
                &["(2.0.1) es muy antigua", "claude update"],
                &["(2.0.1) is too old", "claude update"],
            ),
            (
                ProgramState::SignedOut,
                false,
                &["Solo falta que inicies sesión", "Iniciar sesión\n"],
                &["You only have to sign in", "Sign in\n"],
            ),
            (
                ProgramState::SignedOut,
                true,
                &["Tu sesión terminó.", "Iniciar sesión otra vez"],
                &["Your session ended.", "Sign in again"],
            ),
            (
                ProgramState::Ready {
                    plan: Some("pro".into()),
                },
                false,
                &["Tu plan: pro", "Usar Claude Code"],
                &["Your plan: pro", "Use Claude Code"],
            ),
            (
                ProgramState::Ready { plan: None },
                true,
                &["En uso", "lo que uses se cobra ahí"],
                &["In use", "what you use is charged there"],
            ),
            (
                ProgramState::Failed(failed),
                false,
                &["no respondió", "Copiar detalles"],
                &["did not answer", "Copy details"],
            ),
        ];
        for (state, connected, es, en) in cases {
            let mut settings = AssistantSettings::default();
            if connected {
                settings.use_account(Program::ClaudeCode);
            }
            let mut accounts = known(state);
            for (lang, wanted) in [(Lang::Es, es), (Lang::En, en)] {
                set_lang(lang);
                let text = shown(&mut accounts, &mut settings);
                for part in wanted {
                    assert!(text.contains(part), "missing {part:?} in {text}");
                }
            }
        }
    }

    #[test]
    fn signing_in_runs_apart_can_be_cancelled_and_ends_in_its_new_state() {
        let mut accounts = known(ProgramState::SignedOut);
        accounts.sign_in = |_, cancel| {
            while !cancel.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            ProgramState::Ready { plan: None }
        };
        let started = Instant::now();
        accounts.start_sign_in(0);
        accounts.poll();
        assert!(started.elapsed() < Duration::from_millis(100));
        let Status::SigningIn(cancel) = &accounts.cards[0].status else {
            panic!("{:?}", accounts.cards[0].status);
        };
        cancel.store(true, Ordering::SeqCst);
        let text = shown(&mut accounts, &mut AssistantSettings::default());
        assert!(text.contains("Usar Claude Code"), "{text}");
    }

    #[test]
    fn a_failed_reply_updates_the_card() {
        let mut accounts = known(ProgramState::Ready { plan: None });
        accounts.problem(Program::ClaudeCode, ErrorKind::SignedOut);
        let signed_out = Status::Known(ProgramState::SignedOut);
        assert_eq!(
            std::mem::discriminant(&accounts.cards[0].status),
            std::mem::discriminant(&signed_out)
        );
        let mut settings = AssistantSettings::default();
        settings.use_account(Program::ClaudeCode);
        assert!(shown(&mut accounts, &mut settings).contains("Iniciar sesión otra vez"));

        accounts.problem(Program::ClaudeCode, ErrorKind::ProgramMissing);
        assert!(shown(&mut accounts, &mut settings).contains("no está instalado"));
    }
}
