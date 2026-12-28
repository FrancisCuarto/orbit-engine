//! "Reglas del juego" and "Variables" in the Escena panel. Rules read as sentences;
//! the editor builds an `on …` line and applies it through [`EditSession`], so every change
//! is one undo step.

use egui::RichText;
use motor_core::logic::{cmp_op_str, format_event, format_selector, format_target};
use motor_core::{
    effective_bindings, fmt_f32, format_sound, validate_slot, CmpOp, Rule, RuleAction, RuleEvent,
    Selector, Sound, Target, World, DEFAULT_SLOT,
};

use crate::asset_library::AssetInfo;
use crate::controls::action_label;
use crate::edit::EditSession;
use crate::i18n::{t, tf, Tr};
use crate::patches::{rule_remove, var_line, var_remove};
use crate::widgets::{classify, sound_picker, volume_slider, Change, Listen};

// ---------------------------------------------------------------------------------------
// Sentences

fn who(s: &Selector) -> String {
    match s {
        Selector::Id(id) => id.clone(),
        Selector::Element(name) => tf!("any {name}", "un {name}"),
        Selector::Tag(tag) => tf!("something tagged {tag}", "algo con la etiqueta {tag}"),
    }
}

fn target_name(target: &Target) -> String {
    match target {
        Target::This => t("it", "eso").to_string(),
        Target::Other => t("the touched one", "lo tocado").to_string(),
        Target::Id(id) => id.clone(),
    }
}

fn op_word(op: CmpOp) -> &'static str {
    match op {
        CmpOp::Lt => "<",
        CmpOp::Le => "≤",
        CmpOp::Gt => ">",
        CmpOp::Ge => "≥",
        CmpOp::Eq => "=",
        CmpOp::Ne => "≠",
    }
}

fn event_sentence(e: &RuleEvent) -> String {
    match e {
        RuleEvent::Start => t("At the start", "Al empezar").to_string(),
        RuleEvent::Touch(a, b) => tf!("When {} touches {}", "Cuando {} toque {}", who(a), who(b)),
        RuleEvent::Interact(a, b) => tf!(
            "When {} interacts with {}",
            "Cuando {} interactúe con {}",
            who(a),
            who(b)
        ),
        RuleEvent::Var(c) => tf!(
            "When {} {} {}",
            "Cuando {} {} {}",
            c.var,
            op_word(c.op),
            fmt_f32(c.value)
        ),
        RuleEvent::Timer(s) => tf!("After {} s", "A los {} s", fmt_f32(*s)),
        RuleEvent::Every(s) => tf!("Every {} s", "Cada {} s", fmt_f32(*s)),
        RuleEvent::Dead(a) => tf!(
            "When {} runs out of health",
            "Cuando {} se quede sin vida",
            who(a)
        ),
        RuleEvent::Goal => t("On touching the goal", "Al tocar la meta").to_string(),
        RuleEvent::Hazard => t("On touching a hazard", "Al tocar un peligro").to_string(),
        RuleEvent::Oob => t("On falling out", "Al caerse").to_string(),
        RuleEvent::Press(a) => tf!("On pressing {}", "Al pulsar {}", action_label(a)),
    }
}

fn action_sentence(a: &RuleAction) -> String {
    match a {
        RuleAction::Win => t("win", "ganar").to_string(),
        RuleAction::Lose => t("lose", "perder").to_string(),
        RuleAction::Respawn(None) => t("go back to the start", "volver al inicio").to_string(),
        RuleAction::Respawn(Some(t)) => tf!(
            "send {} back to the start",
            "volver al inicio a {}",
            target_name(t)
        ),
        RuleAction::Set(v, n) => tf!("set {v} to {}", "poner {v} en {}", fmt_f32(*n)),
        RuleAction::Add(v, n) if *n < 0.0 => {
            tf!("subtract {} from {v}", "restar {} a {v}", fmt_f32(-n))
        }
        RuleAction::Add(v, n) => tf!("add {} to {v}", "sumar {} a {v}", fmt_f32(*n)),
        RuleAction::Destroy(t) => tf!("delete {}", "borrar {}", target_name(t)),
        RuleAction::Spawn { element, at: None } => {
            tf!("create a new {element}", "crear un {element}")
        }
        RuleAction::Spawn {
            element,
            at: Some(p),
        } => tf!(
            "create a new {element} at ({}, {})",
            "crear un {element} en ({}, {})",
            fmt_f32(p.x),
            fmt_f32(p.y)
        ),
        RuleAction::Patch { target, tokens } => {
            tf!(
                "change {} ({})",
                "cambiar {} ({})",
                target_name(target),
                tokens.join(" ")
            )
        }
        RuleAction::Hurt(t, n) => tf!(
            "take {n} health from {}",
            "quitar {n} de vida a {}",
            target_name(t)
        ),
        RuleAction::Heal(t, n) => tf!(
            "give {n} health to {}",
            "dar {n} de vida a {}",
            target_name(t)
        ),
        RuleAction::Goto { scene, at: None } => {
            tf!("go to scene {scene}", "ir a la escena {scene}")
        }
        RuleAction::Goto {
            scene,
            at: Some(at),
        } => tf!(
            "go to scene {scene} (at {at})",
            "ir a la escena {scene} (en {at})"
        ),
        RuleAction::Save(slot) if slot == DEFAULT_SLOT => {
            t("save the game", "guardar la partida").to_string()
        }
        RuleAction::Save(slot) => tf!(
            "save the game in slot {slot}",
            "guardar la partida en la ranura {slot}"
        ),
        RuleAction::Load(slot) if slot == DEFAULT_SLOT => {
            t("load the game", "cargar la partida").to_string()
        }
        RuleAction::Load(slot) => tf!(
            "load the game from slot {slot}",
            "cargar la partida de la ranura {slot}"
        ),
        RuleAction::Camera { id, seconds } if *seconds <= 0.0 => {
            tf!("switch to camera {id}", "cambiar a la cámara {id}")
        }
        RuleAction::Camera { id, seconds } => tf!(
            "switch to camera {id} in {} s",
            "cambiar a la cámara {id} en {} s",
            fmt_f32(*seconds)
        ),
        RuleAction::Shake(s) => tf!(
            "shake the camera for {} s",
            "temblar la cámara {} s",
            fmt_f32(*s)
        ),
        RuleAction::Sound(s) if s.vol == 1.0 => tf!("play {}", "reproducir {}", s.file),
        RuleAction::Sound(s) => tf!(
            "play {} ({} %)",
            "reproducir {} ({} %)",
            s.file,
            (s.vol * 100.0).round()
        ),
        RuleAction::Restart => t("start again", "empezar de nuevo").to_string(),
        RuleAction::Quit => t("quit the game", "salir del juego").to_string(),
    }
}

/// The rule as a sentence: "Cuando un heroe toque un moneda: borrar lo tocado, …".
pub fn sentence(rule: &Rule) -> String {
    let actions: Vec<String> = rule.actions.iter().map(action_sentence).collect();
    format!("{}: {}", event_sentence(&rule.event), actions.join(", "))
}

/// Variables and the player's health while playing: "monedas 2 · vida 3/3".
pub fn play_status(world: &World) -> String {
    let mut parts: Vec<String> = world
        .vars
        .iter()
        .map(|v| format!("{} {}", v.name, fmt_f32(v.value)))
        .collect();
    if let Some(h) = world
        .entities
        .iter()
        .find(|e| e.controller.is_some() && e.hp.is_some())
        .and_then(|e| e.hp)
    {
        parts.push(tf!("health {}/{}", "vida {}/{}", h.current, h.max));
    }
    parts.join(" · ")
}

// ---------------------------------------------------------------------------------------
// Editor

#[derive(Debug, Clone, Copy, PartialEq)]
enum EventKind {
    Start,
    Touch,
    Interact,
    Var,
    Timer,
    Every,
    Dead,
    Goal,
    Hazard,
    Oob,
    Press,
}

const EVENT_KINDS: [(EventKind, Tr); 11] = [
    (EventKind::Start, Tr("At the start", "Al empezar")),
    (
        EventKind::Touch,
        Tr("When something touches something", "Cuando algo toque algo"),
    ),
    (
        EventKind::Interact,
        Tr(
            "When someone interacts (E key)",
            "Cuando alguien interactúe (tecla E)",
        ),
    ),
    (
        EventKind::Press,
        Tr(
            "When a control is pressed (jump, attack…)",
            "Al pulsar un control (saltar, atacar…)",
        ),
    ),
    (
        EventKind::Var,
        Tr(
            "When a variable reaches a value",
            "Cuando una variable llegue a un valor",
        ),
    ),
    (EventKind::Timer, Tr("After … seconds", "A los … segundos")),
    (EventKind::Every, Tr("Every … seconds", "Cada … segundos")),
    (
        EventKind::Dead,
        Tr(
            "When something runs out of health",
            "Cuando algo se quede sin vida",
        ),
    ),
    (
        EventKind::Goal,
        Tr("On touching the goal", "Al tocar la meta"),
    ),
    (
        EventKind::Hazard,
        Tr("On touching a hazard", "Al tocar un peligro"),
    ),
    (EventKind::Oob, Tr("On falling out", "Al caerse")),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum ActionKind {
    Win,
    Lose,
    Respawn,
    Set,
    Add,
    Destroy,
    Spawn,
    Patch,
    Hurt,
    Heal,
    Goto,
    Save,
    Load,
    Camera,
    Shake,
    Sound,
    Restart,
    Quit,
}

const ACTION_KINDS: [(ActionKind, Tr); 18] = [
    (ActionKind::Win, Tr("win", "ganar")),
    (ActionKind::Lose, Tr("lose", "perder")),
    (
        ActionKind::Respawn,
        Tr("go back to the start", "volver al inicio"),
    ),
    (
        ActionKind::Add,
        Tr("add to a variable", "sumar a una variable"),
    ),
    (
        ActionKind::Set,
        Tr("set a variable to", "poner una variable en"),
    ),
    (ActionKind::Destroy, Tr("delete", "borrar")),
    (
        ActionKind::Spawn,
        Tr("create an element", "crear un elemento"),
    ),
    (ActionKind::Hurt, Tr("take health", "quitar vida")),
    (ActionKind::Heal, Tr("give health", "dar vida")),
    (ActionKind::Patch, Tr("change something", "cambiar algo")),
    (
        ActionKind::Goto,
        Tr("go to another scene", "ir a otra escena"),
    ),
    (ActionKind::Save, Tr("save the game", "guardar la partida")),
    (ActionKind::Load, Tr("load the game", "cargar la partida")),
    (ActionKind::Camera, Tr("switch camera", "cambiar de cámara")),
    (
        ActionKind::Shake,
        Tr("shake the camera", "temblar la cámara"),
    ),
    (
        ActionKind::Sound,
        Tr("play a sound", "reproducir un sonido"),
    ),
    (ActionKind::Restart, Tr("start again", "empezar de nuevo")),
    (ActionKind::Quit, Tr("quit the game", "salir del juego")),
];

#[derive(Debug, Clone)]
struct ActionDraft {
    kind: ActionKind,
    target: Target,
    var: String,
    amount: f32,
    element: String,
    changes: String,
    /// `goto`: the scene and the optional entry entity.
    scene: String,
    at: String,
    /// `save` / `load`: optional slot (empty means the default slot `"1"`).
    slot: String,
    /// `camera`: camera id.
    camera: String,
    /// `sound`: the file; its volume is `amount`.
    sound: String,
}

impl ActionDraft {
    fn new(world: &World) -> Self {
        Self {
            kind: ActionKind::Add,
            target: Target::Other,
            var: world
                .vars
                .first()
                .map(|v| v.name.clone())
                .unwrap_or_default(),
            amount: 1.0,
            element: world
                .elements
                .first()
                .map(|d| d.name.clone())
                .unwrap_or_default(),
            changes: String::new(),
            scene: String::new(),
            at: String::new(),
            slot: String::new(),
            camera: world.cams.first().map(|c| c.id.clone()).unwrap_or_default(),
            sound: String::new(),
        }
    }

    /// The usual amount of the action just chosen: seconds or volume.
    fn start_amount(&mut self) {
        match self.kind {
            ActionKind::Camera => self.amount = 0.0,
            ActionKind::Shake => self.amount = 0.3,
            ActionKind::Sound => self.amount = 1.0,
            _ => {}
        }
    }

    fn from_action(a: &RuleAction, world: &World) -> Self {
        let mut d = Self::new(world);
        match a {
            RuleAction::Win => d.kind = ActionKind::Win,
            RuleAction::Lose => d.kind = ActionKind::Lose,
            RuleAction::Respawn(t) => {
                d.kind = ActionKind::Respawn;
                d.target = t.clone().unwrap_or(Target::This);
            }
            RuleAction::Set(v, n) | RuleAction::Add(v, n) => {
                d.kind = if matches!(a, RuleAction::Set(..)) {
                    ActionKind::Set
                } else {
                    ActionKind::Add
                };
                d.var = v.clone();
                d.amount = *n;
            }
            RuleAction::Destroy(t) => {
                d.kind = ActionKind::Destroy;
                d.target = t.clone();
            }
            RuleAction::Spawn { element, at } => {
                d.kind = ActionKind::Spawn;
                d.element = element.clone();
                // The position is edited as text "x,y[,z]" (empty: where `self` is).
                if let Some(p) = at {
                    d.changes = if p.z == 0.0 {
                        format!("{},{}", fmt_f32(p.x), fmt_f32(p.y))
                    } else {
                        format!("{},{},{}", fmt_f32(p.x), fmt_f32(p.y), fmt_f32(p.z))
                    };
                }
            }
            RuleAction::Patch { target, tokens } => {
                d.kind = ActionKind::Patch;
                d.target = target.clone();
                d.changes = tokens.join(" ");
            }
            RuleAction::Hurt(t, n) | RuleAction::Heal(t, n) => {
                d.kind = if matches!(a, RuleAction::Hurt(..)) {
                    ActionKind::Hurt
                } else {
                    ActionKind::Heal
                };
                d.target = t.clone();
                d.amount = *n as f32;
            }
            RuleAction::Goto { scene, at } => {
                d.kind = ActionKind::Goto;
                d.scene = scene.clone();
                d.at = at.clone().unwrap_or_default();
            }
            RuleAction::Save(slot) | RuleAction::Load(slot) => {
                d.kind = if matches!(a, RuleAction::Save(..)) {
                    ActionKind::Save
                } else {
                    ActionKind::Load
                };
                d.slot = if slot == DEFAULT_SLOT {
                    String::new()
                } else {
                    slot.clone()
                };
            }
            RuleAction::Camera { id, seconds } => {
                d.kind = ActionKind::Camera;
                d.camera = id.clone();
                d.amount = *seconds;
            }
            RuleAction::Shake(seconds) => {
                d.kind = ActionKind::Shake;
                d.amount = *seconds;
            }
            RuleAction::Sound(s) => {
                d.kind = ActionKind::Sound;
                d.sound = s.file.clone();
                d.amount = s.vol;
            }
            RuleAction::Restart => d.kind = ActionKind::Restart,
            RuleAction::Quit => d.kind = ActionKind::Quit,
        }
        d
    }

    fn to_dsl(&self) -> Result<String, String> {
        let target = format_target(&self.target);
        let whole = (self.amount.round().max(1.0)) as u32;
        let need_var = || {
            if self.var.is_empty() {
                Err(t(
                    "Choose a variable (create it below, in Variables)",
                    "Elige una variable (créala abajo, en Variables)",
                )
                .to_string())
            } else {
                Ok(())
            }
        };
        Ok(match self.kind {
            ActionKind::Win => "win".to_string(),
            ActionKind::Lose => "lose".to_string(),
            ActionKind::Respawn => format!("respawn({target})"),
            ActionKind::Set => {
                need_var()?;
                format!("set({} {})", self.var, fmt_f32(self.amount))
            }
            ActionKind::Add => {
                need_var()?;
                format!("add({} {})", self.var, fmt_f32(self.amount))
            }
            ActionKind::Destroy => format!("destroy({target})"),
            ActionKind::Spawn => {
                if self.element.is_empty() {
                    return Err(
                        t("Choose which element to create", "Elige qué elemento crear").to_string(),
                    );
                }
                let at = self.changes.trim();
                if at.is_empty() {
                    format!("spawn(:{})", self.element)
                } else {
                    format!("spawn(:{} at({at}))", self.element)
                }
            }
            ActionKind::Patch => {
                if self.changes.trim().is_empty() {
                    return Err(t(
                        "Type what to change, for example -col",
                        "Escribe qué cambiar, por ejemplo -col",
                    )
                    .to_string());
                }
                format!("p({target} {})", self.changes.trim())
            }
            ActionKind::Hurt if whole == 1 => format!("hurt({target})"),
            ActionKind::Hurt => format!("hurt({target} {whole})"),
            ActionKind::Heal if whole == 1 => format!("heal({target})"),
            ActionKind::Heal => format!("heal({target} {whole})"),
            ActionKind::Goto => {
                let scene = self.scene.trim();
                if scene.is_empty() {
                    return Err(
                        t("Choose which scene to go to", "Elige a qué escena ir").to_string()
                    );
                }
                match self.at.trim() {
                    "" => format!("goto({scene})"),
                    at => format!("goto({scene} at={at})"),
                }
            }
            ActionKind::Save | ActionKind::Load => {
                let verb = if self.kind == ActionKind::Save {
                    "save"
                } else {
                    "load"
                };
                let slot = self.slot.trim();
                if slot.is_empty() || slot == DEFAULT_SLOT {
                    verb.to_string()
                } else {
                    validate_slot(slot).map_err(|_| {
                        t("The slot can only have 1 to 32 unaccented letters, numbers, _ or - (no spaces)", "La ranura solo puede tener entre 1 y 32 letras sin acentos, números, _ o - (sin espacios)").to_string()
                    })?;
                    format!("{verb}({slot})")
                }
            }
            ActionKind::Camera => {
                let id = self.camera.trim();
                if id.is_empty() {
                    return Err(t("Choose a camera", "Elige una cámara").to_string());
                }
                if self.amount > 0.0 {
                    format!("camera({id} {})", fmt_f32(self.amount))
                } else {
                    format!("camera({id})")
                }
            }
            ActionKind::Shake => {
                if self.amount <= 0.0 {
                    return Err(t(
                        "The seconds must be more than 0",
                        "Los segundos tienen que ser más de 0",
                    )
                    .to_string());
                }
                format!("shake({})", fmt_f32(self.amount))
            }
            ActionKind::Sound => {
                if self.sound.is_empty() {
                    return Err(t("Choose a sound", "Elige un sonido").to_string());
                }
                format!(
                    "sound({})",
                    format_sound(&Sound {
                        file: self.sound.clone(),
                        vol: self.amount,
                    })
                )
            }
            ActionKind::Restart => "restart".to_string(),
            ActionKind::Quit => "quit".to_string(),
        })
    }
}

#[derive(Debug, Clone)]
struct Draft {
    /// The rule being edited (its event), or `None` for a new rule.
    original: Option<RuleEvent>,
    kind: EventKind,
    a: Option<Selector>,
    b: Option<Selector>,
    var: String,
    op: CmpOp,
    value: f32,
    seconds: f32,
    /// The input action of `press(...)`.
    action: String,
    actions: Vec<ActionDraft>,
}

impl Draft {
    fn new(world: &World) -> Self {
        Self {
            original: None,
            kind: EventKind::Touch,
            a: None,
            b: None,
            var: world
                .vars
                .first()
                .map(|v| v.name.clone())
                .unwrap_or_default(),
            op: CmpOp::Ge,
            value: 1.0,
            seconds: 1.0,
            action: "attack".to_string(),
            actions: vec![ActionDraft::new(world)],
        }
    }

    fn from_rule(rule: &Rule, world: &World) -> Self {
        let mut d = Self::new(world);
        d.original = Some(rule.event.clone());
        d.kind = match &rule.event {
            RuleEvent::Start => EventKind::Start,
            RuleEvent::Touch(a, b) | RuleEvent::Interact(a, b) => {
                d.a = Some(a.clone());
                d.b = Some(b.clone());
                if matches!(rule.event, RuleEvent::Touch(..)) {
                    EventKind::Touch
                } else {
                    EventKind::Interact
                }
            }
            RuleEvent::Var(c) => {
                d.var = c.var.clone();
                d.op = c.op;
                d.value = c.value;
                EventKind::Var
            }
            RuleEvent::Timer(s) => {
                d.seconds = *s;
                EventKind::Timer
            }
            RuleEvent::Every(s) => {
                d.seconds = *s;
                EventKind::Every
            }
            RuleEvent::Dead(a) => {
                d.a = Some(a.clone());
                EventKind::Dead
            }
            RuleEvent::Goal => EventKind::Goal,
            RuleEvent::Hazard => EventKind::Hazard,
            RuleEvent::Oob => EventKind::Oob,
            RuleEvent::Press(a) => {
                d.action = a.clone();
                EventKind::Press
            }
        };
        d.actions = rule
            .actions
            .iter()
            .map(|a| ActionDraft::from_action(a, world))
            .collect();
        d
    }

    fn event_dsl(&self) -> Result<String, String> {
        let sel = |s: &Option<Selector>| {
            s.as_ref().map(format_selector).ok_or_else(|| {
                t(
                    "Choose what the rule works with",
                    "Elige con qué cosas funciona la regla",
                )
                .to_string()
            })
        };
        let secs = || {
            if self.seconds > 0.0 {
                Ok(fmt_f32(self.seconds))
            } else {
                Err(t(
                    "The seconds must be more than 0",
                    "Los segundos tienen que ser más de 0",
                )
                .to_string())
            }
        };
        Ok(match self.kind {
            EventKind::Start => "start".to_string(),
            EventKind::Touch => format!("touch({} {})", sel(&self.a)?, sel(&self.b)?),
            EventKind::Interact => format!("interact({} {})", sel(&self.a)?, sel(&self.b)?),
            EventKind::Var => {
                if self.var.is_empty() {
                    return Err(t(
                        "Create a variable first, below in Variables",
                        "Crea primero una variable, abajo en Variables",
                    )
                    .to_string());
                }
                format!(
                    "var({}{}{})",
                    self.var,
                    cmp_op_str(self.op),
                    fmt_f32(self.value)
                )
            }
            EventKind::Timer => format!("timer({})", secs()?),
            EventKind::Every => format!("every({})", secs()?),
            EventKind::Dead => format!("dead({})", sel(&self.a)?),
            EventKind::Goal => "goal".to_string(),
            EventKind::Hazard => "hazard".to_string(),
            EventKind::Oob => "oob".to_string(),
            EventKind::Press => format!("press({})", self.action),
        })
    }

    /// The patch that saves this draft: the new `on …` line, after removing the edited rule
    /// when its event changed (one undo step either way).
    fn patch(&self) -> Result<String, String> {
        let event = self.event_dsl()?;
        if self.actions.is_empty() {
            return Err(t("Add at least one action", "Añade al menos una acción").to_string());
        }
        let actions = self
            .actions
            .iter()
            .map(ActionDraft::to_dsl)
            .collect::<Result<Vec<_>, _>>()?;
        let line = format!("on {event} -> {}", actions.join(", "));
        Ok(match &self.original {
            Some(old) if format_event(old) != event => format!("{}\n{line}", rule_remove(old)),
            _ => line,
        })
    }
}

/// Everything a selector combo can pick: entities, `:elements` and `+tags` of the scene.
fn selector_options(world: &World) -> Vec<Selector> {
    let mut out: Vec<Selector> = world
        .elements
        .iter()
        .map(|d| Selector::Element(d.name.clone()))
        .collect();
    let mut tags: Vec<String> = world
        .entities
        .iter()
        .flat_map(|e| e.tags.iter().cloned())
        .chain(world.elements.iter().flat_map(|d| d.tags.iter().cloned()))
        .collect();
    tags.sort();
    tags.dedup();
    out.extend(tags.into_iter().map(Selector::Tag));
    out.extend(world.entities.iter().map(|e| Selector::Id(e.id.clone())));
    out
}

fn selector_combo(ui: &mut egui::Ui, salt: &str, value: &mut Option<Selector>, world: &World) {
    let text = value
        .as_ref()
        .map_or(t("choose…", "elige…").to_string(), who);
    egui::ComboBox::from_id_salt(salt)
        .selected_text(text)
        .show_ui(ui, |ui| {
            for option in selector_options(world) {
                let label = who(&option);
                ui.selectable_value(value, Some(option), label);
            }
        });
}

fn target_combo(ui: &mut egui::Ui, salt: (usize, &str), value: &mut Target, world: &World) {
    egui::ComboBox::from_id_salt(salt)
        .selected_text(target_name(value))
        .show_ui(ui, |ui| {
            ui.selectable_value(
                value,
                Target::This,
                t(
                    "it (whatever triggers the rule)",
                    "eso (quien provoca la regla)",
                ),
            );
            ui.selectable_value(value, Target::Other, t("the touched one", "lo tocado"));
            for e in &world.entities {
                ui.selectable_value(value, Target::Id(e.id.clone()), &e.id);
            }
        });
}

fn text_combo(ui: &mut egui::Ui, salt: (usize, &str), value: &mut String, options: &[String]) {
    let text = if value.is_empty() {
        t("choose…", "elige…").to_string()
    } else {
        value.clone()
    };
    egui::ComboBox::from_id_salt(salt)
        .selected_text(text)
        .show_ui(ui, |ui| {
            for o in options {
                ui.selectable_value(value, o.clone(), o);
            }
        });
}

/// `scenes`: the scenes of the game's folder, for "ir a otra escena".
fn draft_editor(
    ui: &mut egui::Ui,
    draft: &mut Draft,
    world: &World,
    scenes: &[String],
    files: &[AssetInfo],
    listen: &Listen,
) -> Option<bool> {
    let vars: Vec<String> = world.vars.iter().map(|v| v.name.clone()).collect();
    let elements: Vec<String> = world.elements.iter().map(|d| d.name.clone()).collect();
    let cams: Vec<String> = world.cams.iter().map(|c| c.id.clone()).collect();
    let mut result = None;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        let current = EVENT_KINDS
            .iter()
            .find(|(k, _)| *k == draft.kind)
            .map_or("", |(_, l)| l.get());
        egui::ComboBox::from_id_salt("rule_event")
            .selected_text(current)
            .width(240.0)
            .show_ui(ui, |ui| {
                for (k, label) in EVENT_KINDS {
                    ui.selectable_value(&mut draft.kind, k, label.get());
                }
            });
        match draft.kind {
            EventKind::Touch | EventKind::Interact => {
                ui.horizontal(|ui| {
                    ui.label(t("Who", "Quién"));
                    selector_combo(ui, "rule_a", &mut draft.a, world);
                });
                ui.horizontal(|ui| {
                    ui.label(if draft.kind == EventKind::Touch {
                        t("touches", "toca a")
                    } else {
                        t("with", "con")
                    });
                    selector_combo(ui, "rule_b", &mut draft.b, world);
                });
            }
            EventKind::Dead => {
                ui.horizontal(|ui| {
                    ui.label(t("Who", "Quién"));
                    selector_combo(ui, "rule_a", &mut draft.a, world);
                });
            }
            EventKind::Var => {
                ui.horizontal(|ui| {
                    text_combo(ui, (0, "rule_var"), &mut draft.var, &vars);
                    egui::ComboBox::from_id_salt("rule_op")
                        .selected_text(op_word(draft.op))
                        .width(40.0)
                        .show_ui(ui, |ui| {
                            for op in [
                                CmpOp::Ge,
                                CmpOp::Le,
                                CmpOp::Eq,
                                CmpOp::Ne,
                                CmpOp::Gt,
                                CmpOp::Lt,
                            ] {
                                ui.selectable_value(&mut draft.op, op, op_word(op));
                            }
                        });
                    ui.add(egui::DragValue::new(&mut draft.value).speed(0.1));
                });
            }
            EventKind::Press => {
                ui.horizontal(|ui| {
                    ui.label("Control");
                    egui::ComboBox::from_id_salt("rule_press")
                        .selected_text(action_label(&draft.action))
                        .show_ui(ui, |ui| {
                            for (action, _) in effective_bindings(world) {
                                let label = action_label(&action);
                                ui.selectable_value(&mut draft.action, action, label);
                            }
                        });
                });
            }
            EventKind::Timer | EventKind::Every => {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut draft.seconds)
                            .speed(0.1)
                            .range(0.1..=3600.0),
                    );
                    ui.label(t("seconds", "segundos"));
                });
            }
            _ => {}
        }

        ui.label(RichText::new(t("Then", "Entonces")).weak());
        let mut remove = None;
        for (i, a) in draft.actions.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let current = ACTION_KINDS
                    .iter()
                    .find(|(k, _)| *k == a.kind)
                    .map_or("", |(_, l)| l.get());
                let prev_kind = a.kind;
                egui::ComboBox::from_id_salt((i, "action_kind"))
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (k, label) in ACTION_KINDS {
                            ui.selectable_value(&mut a.kind, k, label.get());
                        }
                    });
                if a.kind != prev_kind {
                    a.start_amount();
                }
                match a.kind {
                    ActionKind::Set | ActionKind::Add => {
                        text_combo(ui, (i, "action_var"), &mut a.var, &vars);
                        ui.add(egui::DragValue::new(&mut a.amount).speed(0.1));
                    }
                    ActionKind::Respawn | ActionKind::Destroy => {
                        target_combo(ui, (i, "action_target"), &mut a.target, world);
                    }
                    ActionKind::Hurt | ActionKind::Heal => {
                        ui.add(
                            egui::DragValue::new(&mut a.amount)
                                .speed(0.1)
                                .range(1.0..=999.0)
                                .fixed_decimals(0),
                        );
                        ui.label(if a.kind == ActionKind::Hurt {
                            t("from", "a")
                        } else {
                            t("to", "a")
                        });
                        target_combo(ui, (i, "action_target"), &mut a.target, world);
                    }
                    ActionKind::Spawn => {
                        text_combo(ui, (i, "action_element"), &mut a.element, &elements);
                        ui.label(t("at x,y", "en x,y"));
                        ui.add(
                            egui::TextEdit::singleline(&mut a.changes)
                                .hint_text(t("where it is", "donde está"))
                                .desired_width(70.0),
                        )
                        .on_hover_text(t("Empty: it appears where the rule was triggered", "Vacío: aparece donde está quien provoca la regla"));
                    }
                    ActionKind::Patch => {
                        target_combo(ui, (i, "action_target"), &mut a.target, world);
                        ui.add(
                            egui::TextEdit::singleline(&mut a.changes)
                                .hint_text("-col col(#00ff00)")
                                .desired_width(120.0),
                        )
                        .on_hover_text(t("The same changes as in the inspector, written in the scene language", "Los mismos cambios que en el inspector, escritos en el lenguaje de escenas"));
                    }
                    ActionKind::Goto => {
                        text_combo(ui, (i, "action_scene"), &mut a.scene, scenes);
                        ui.label(t("appear at", "aparecer en"));
                        ui.add(
                            egui::TextEdit::singleline(&mut a.at)
                                .hint_text(t("where it starts", "donde empieza"))
                                .desired_width(70.0),
                        )
                        .on_hover_text(
                            t("Optional: the name of something in the other scene (for example, a door). The player appears there.", "Opcional: el nombre de algo de la otra escena (por ejemplo, una puerta). El jugador aparece ahí."),
                        );
                    }
                    ActionKind::Save | ActionKind::Load => {
                        ui.add(
                            egui::TextEdit::singleline(&mut a.slot)
                                .hint_text(t("slot (optional)", "ranura (opcional)"))
                                .desired_width(110.0),
                        )
                        .on_hover_text(
                            t("Empty: uses slot 1. You can type another name (for example, 2 or auto).", "Vacío: usa la ranura 1. Puedes escribir otro nombre (por ejemplo, 2 o auto)."),
                        );
                    }
                    ActionKind::Camera => {
                        text_combo(ui, (i, "action_cam"), &mut a.camera, &cams);
                        ui.label(t("in", "en"));
                        ui.add(
                            egui::DragValue::new(&mut a.amount)
                                .speed(0.1)
                                .range(0.0..=60.0)
                                .clamp_existing_to_range(false),
                        )
                        .on_hover_text(t(
                            "0 = instant cut; more than 0 = smooth transition in seconds",
                            "0 = corte directo; más de 0 = transición suave en segundos",
                        ));
                        ui.label(t("seconds", "segundos"));
                    }
                    ActionKind::Shake => {
                        ui.add(
                            egui::DragValue::new(&mut a.amount)
                                .speed(0.05)
                                .range(0.05..=60.0)
                                .clamp_existing_to_range(false),
                        );
                        ui.label(t("seconds", "segundos"));
                    }
                    ActionKind::Sound => {
                        let current = Some(a.sound.as_str()).filter(|s| !s.is_empty());
                        let salt = (i, "action_sound");
                        if let Some(picked) =
                            sound_picker(ui, true, salt, current, a.amount, files, listen)
                        {
                            a.sound = picked.unwrap_or_default();
                        }
                        volume_slider(ui, &mut a.amount);
                    }
                    ActionKind::Win
                    | ActionKind::Lose
                    | ActionKind::Restart
                    | ActionKind::Quit => {}
                }
                if ui.small_button("×").on_hover_text(t("Remove this action", "Quitar esta acción")).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            draft.actions.remove(i);
        }
        if ui.button(t("Add action", "Añadir acción")).clicked() {
            draft.actions.push(ActionDraft::new(world));
        }
        ui.horizontal(|ui| {
            if ui.button(t("Save rule", "Guardar regla")).clicked() {
                result = Some(true);
            }
            if ui.button(t("Cancel", "Cancelar")).clicked() {
                result = Some(false);
            }
        });
    });
    result
}

// ---------------------------------------------------------------------------------------
// Panel

/// The rules list, the rule editor and the variables of the scene.
pub fn ui(
    ui: &mut egui::Ui,
    session: &mut EditSession,
    status: &mut String,
    scenes: &[String],
    files: &[AssetInfo],
    listen: &Listen,
) {
    let draft_id = egui::Id::new("rule_draft");
    let mut draft: Option<Draft> = ui.data(|d| d.get_temp(draft_id));
    let mut patches: Vec<(Change, String)> = Vec::new();

    ui.label(RichText::new(t("Game rules", "Reglas del juego")).strong());
    ui.add_enabled_ui(session.can_edit(), |ui| {
        let world = session.world();
        if world.rules.is_empty() {
            ui.label(RichText::new(t("No rules yet.", "Todavía no hay reglas.")).weak());
        }
        for rule in &world.rules {
            ui.horizontal_wrapped(|ui| {
                ui.label(sentence(rule));
                if ui
                    .small_button("✏")
                    .on_hover_text(t("Edit", "Editar"))
                    .clicked()
                {
                    draft = Some(Draft::from_rule(rule, world));
                }
                if ui
                    .small_button("×")
                    .on_hover_text(t("Delete the rule", "Borrar la regla"))
                    .clicked()
                {
                    patches.push((Change::Apply, rule_remove(&rule.event)));
                }
            });
        }
        if draft.is_none() && ui.button(t("Add rule", "Añadir regla")).clicked() {
            draft = Some(Draft::new(world));
        }
        if let Some(d) = &mut draft {
            match draft_editor(ui, d, world, scenes, files, listen) {
                Some(true) => match d.patch() {
                    Ok(patch) => patches.push((Change::Apply, patch)),
                    Err(msg) => *status = msg,
                },
                Some(false) => draft = None,
                None => {}
            }
        }
    });

    ui.add_space(6.0);
    ui.label(RichText::new("Variables").strong())
        .on_hover_text(t(
            "The game's numbers: coins, lives, keys… Rules change them",
            "Números del juego: monedas, vidas, llaves… Las reglas los cambian",
        ));
    ui.add_enabled_ui(session.can_edit(), |ui| {
        let world = session.world();
        egui::Grid::new("vars_grid").num_columns(4).show(ui, |ui| {
            for v in &world.vars {
                ui.label(&v.name);
                let mut initial = v.initial;
                let resp = ui
                    .add(egui::DragValue::new(&mut initial).speed(0.1))
                    .on_hover_text(t("Value at the start", "Valor al empezar"));
                let c = classify(&resp);
                let mut has_max = v.max.is_some();
                let mut max = v.max.unwrap_or(initial.max(1.0));
                let toggled = ui.checkbox(&mut has_max, t("maximum", "máximo")).changed();
                let resp_max = ui.add_enabled(has_max, egui::DragValue::new(&mut max).speed(0.1));
                let c = c.max(classify(&resp_max));
                if toggled {
                    patches.push((Change::Apply, var_line(&v.name, initial, has_max.then_some(max))));
                } else if c != Change::None {
                    patches.push((c, var_line(&v.name, initial, has_max.then_some(max))));
                }
                if ui.small_button("×").on_hover_text(t("Delete the variable", "Borrar la variable")).clicked() {
                    patches.push((Change::Apply, var_remove(&v.name)));
                }
                ui.end_row();
            }
        });
        let name_id = egui::Id::new("new_var_name");
        let mut name: String = ui.data(|d| d.get_temp(name_id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut name)
                    .hint_text(t("coins", "monedas"))
                    .desired_width(100.0),
            );
            if ui.button(t("Add variable", "Añadir variable")).clicked() {
                let clean = name.trim();
                if motor_core::logic::validate_var_name(clean).is_err() {
                    *status =
                        t("The variable's name can only have letters, numbers and _, and cannot start with a number", "El nombre de la variable solo puede tener letras, números y _, y no empezar por un número").to_string();
                } else if world.var(clean).is_some() {
                    *status = tf!("There is already a variable called {clean}", "Ya hay una variable llamada {clean}");
                } else {
                    patches.push((Change::Apply, var_line(clean, 0.0, None)));
                    name.clear();
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(name_id, name));
    });

    let saving_rule = patches.iter().any(|(_, p)| {
        p.lines()
            .last()
            .is_some_and(|l| l.starts_with("on ") && !l.ends_with("-> none"))
    });
    for (change, patch) in patches {
        let result = match change {
            Change::Preview => session.preview(&patch),
            Change::Apply => session.apply(&patch),
            Change::None => continue,
        };
        match result {
            Ok(_) if saving_rule => {
                *status = t("Rule saved", "Regla guardada").to_string();
                draft = None;
            }
            Ok(_) => {}
            Err(err) => {
                *status = tf!(
                    "Could not apply the change: {err}",
                    "No se pudo aplicar el cambio: {err}"
                )
            }
        }
    }
    ui.data_mut(|d| match draft {
        Some(d2) => d.insert_temp(draft_id, d2),
        None => d.remove::<Draft>(draft_id),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::EditSession;
    use crate::patches::{hp_patch, rule_remove, var_line, var_remove};
    use motor_core::logic::format_rule as rule_line;
    use motor_core::parse_dsl;

    const BASE: &str = "scene s mode=2d\nvar monedas=0\ncam faro at(10,6)\ndef heroe @rect(1,1)\ndef moneda @circle(0.3)\ndef murcielago @rect(1,1)\ne heroe1 :heroe at(0,0)\ne puerta @rect(1,2) at(5,1) +col";

    fn rule(line: &str) -> motor_core::Rule {
        parse_dsl(&format!("{BASE}\n{line}"))
            .unwrap()
            .rules
            .remove(0)
    }

    #[test]
    fn sentences_read_like_spanish() {
        assert_eq!(
            sentence(&rule(
                "on touch(:heroe :moneda) -> destroy(other), add(monedas 1)"
            )),
            "Cuando un heroe toque un moneda: borrar lo tocado, sumar 1 a monedas"
        );
        assert_eq!(
            sentence(&rule("on every(10) -> spawn(:murcielago)")),
            "Cada 10 s: crear un murcielago"
        );
        assert_eq!(
            sentence(&rule("on var(monedas>=5) -> p(puerta -col)")),
            "Cuando monedas ≥ 5: cambiar puerta (-col)"
        );
        assert_eq!(
            sentence(&rule("on press(jump) -> add(monedas 1)")),
            "Al pulsar saltar: sumar 1 a monedas"
        );
        assert_eq!(
            sentence(&rule("on dead(heroe1) -> lose")),
            "Cuando heroe1 se quede sin vida: perder"
        );
        assert_eq!(
            sentence(&rule("on touch(heroe1 +pinchos) -> hurt(self 2), add(monedas -1)")),
            "Cuando heroe1 toque algo con la etiqueta pinchos: quitar 2 de vida a eso, restar 1 a monedas"
        );
        assert_eq!(sentence(&rule("on goal -> win")), "Al tocar la meta: ganar");
        assert_eq!(
            sentence(&rule("on touch(:heroe puerta) -> goto(nivel2 at=entrada)")),
            "Cuando un heroe toque puerta: ir a la escena nivel2 (en entrada)"
        );
        assert_eq!(
            sentence(&rule("on goal -> goto(fin)")),
            "Al tocar la meta: ir a la escena fin"
        );
        assert_eq!(
            sentence(&rule("on goal -> save")),
            "Al tocar la meta: guardar la partida"
        );
        assert_eq!(
            sentence(&rule("on goal -> save(2)")),
            "Al tocar la meta: guardar la partida en la ranura 2"
        );
        assert_eq!(
            sentence(&rule("on oob -> load")),
            "Al caerse: cargar la partida"
        );
        assert_eq!(
            sentence(&rule("on interact(:heroe puerta) -> load(auto)")),
            "Cuando un heroe interactúe con puerta: cargar la partida de la ranura auto"
        );
        assert_eq!(
            sentence(&rule("on start -> camera(faro)")),
            "Al empezar: cambiar a la cámara faro"
        );
        assert_eq!(
            sentence(&rule("on start -> camera(faro 2)")),
            "Al empezar: cambiar a la cámara faro en 2 s"
        );
        assert_eq!(
            sentence(&rule("on start -> shake(0.3)")),
            "Al empezar: temblar la cámara 0.3 s"
        );
    }

    #[test]
    fn camera_and_shake_draft_roundtrip() {
        let world = parse_dsl(BASE).unwrap();
        let cut = ActionDraft::from_action(
            &RuleAction::Camera {
                id: "faro".into(),
                seconds: 0.0,
            },
            &world,
        );
        assert_eq!(cut.to_dsl().unwrap(), "camera(faro)");

        let mut trans = ActionDraft::from_action(
            &RuleAction::Camera {
                id: "faro".into(),
                seconds: 2.0,
            },
            &world,
        );
        assert_eq!(trans.to_dsl().unwrap(), "camera(faro 2)");

        trans.camera.clear();
        assert_eq!(trans.to_dsl().unwrap_err(), "Elige una cámara");

        let mut shake = ActionDraft::from_action(&RuleAction::Shake(0.3), &world);
        assert_eq!(shake.to_dsl().unwrap(), "shake(0.3)");
        shake.amount = 0.0;
        assert!(shake.to_dsl().is_err());
    }

    #[test]
    fn sound_draft_roundtrip() {
        let world = parse_dsl(BASE).unwrap();
        for line in [
            "on start -> sound(a.ogg vol=0.5)",
            "on start -> sound(a.ogg), win",
        ] {
            let draft = Draft::from_rule(&rule(line), &world);
            assert_eq!(draft.patch().unwrap(), line);
        }
        assert_eq!(
            sentence(&rule("on start -> sound(a.ogg)")),
            "Al empezar: reproducir a.ogg"
        );
        assert_eq!(
            sentence(&rule("on start -> sound(a.wav vol=0.5)")),
            "Al empezar: reproducir a.wav (50 %)"
        );
    }

    #[test]
    fn sound_is_offered_in_new_rules() {
        let world = parse_dsl(BASE).unwrap();
        assert!(ACTION_KINDS.iter().any(|(k, _)| *k == ActionKind::Sound));
        let mut action = ActionDraft::new(&world);
        action.amount = 5.0;
        action.kind = ActionKind::Sound;
        action.start_amount();
        assert_eq!(action.to_dsl().unwrap_err(), "Elige un sonido");
        action.sound = "a.wav".to_string();
        assert_eq!(action.to_dsl().unwrap(), "sound(a.wav)");
    }

    #[test]
    fn save_load_draft_roundtrip() {
        let world = parse_dsl(BASE).unwrap();
        let mut draft = ActionDraft::from_action(&RuleAction::Save("2".into()), &world);
        assert_eq!(draft.to_dsl().unwrap(), "save(2)");
        draft.slot.clear();
        assert_eq!(draft.to_dsl().unwrap(), "save");

        let mut load = ActionDraft::from_action(&RuleAction::Load("auto".into()), &world);
        assert_eq!(load.to_dsl().unwrap(), "load(auto)");
        load.slot.clear();
        assert_eq!(load.to_dsl().unwrap(), "load");

        load.slot = "../x".to_string();
        assert!(load.to_dsl().is_err());
    }

    #[test]
    fn goto_draft_needs_a_scene() {
        let world = parse_dsl(BASE).unwrap();
        let mut draft = Draft::from_rule(&rule("on goal -> goto(fin)"), &world);
        draft.actions[0].scene.clear();
        assert!(draft.patch().unwrap_err().contains("escena"));
    }

    #[test]
    fn builders_apply_and_undo() {
        let r = rule("on start -> set(monedas 2), spawn(:moneda at(1,2))");
        assert_eq!(
            rule_line(&r),
            "on start -> set(monedas 2), spawn(:moneda at(1,2))"
        );
        assert_eq!(rule_remove(&r.event), "on start -> none");
        assert_eq!(var_line("vidas", 3.0, None), "var vidas=3");
        assert_eq!(var_line("vidas", 3.0, Some(5.0)), "var vidas=3 max=5");
        assert_eq!(var_remove("monedas"), "var monedas none");
        assert_eq!(hp_patch("heroe1", Some(3)), "p heroe1 +hp(3)");
        assert_eq!(hp_patch("heroe1", None), "p heroe1 -hp");

        // (scene before, line): each line changes the scene and one undo restores it.
        let with_rule = format!("{BASE}\n{}", rule_line(&r));
        let with_hp = format!("{BASE}\ne h @rect(1,1) at(2,0) +hp(2)");
        for (src, line) in [
            (BASE.to_string(), rule_line(&r)),
            (with_rule, rule_remove(&r.event)),
            (BASE.to_string(), var_line("vidas", 3.0, Some(5.0))),
            (BASE.to_string(), var_remove("monedas")),
            (BASE.to_string(), hp_patch("heroe1", Some(3))),
            (with_hp, hp_patch("h", None)),
        ] {
            let mut session = EditSession::new(parse_dsl(&src).unwrap());
            let before = session.world().clone();
            session
                .apply(&line)
                .unwrap_or_else(|e| panic!("{line}: {e}"));
            assert_ne!(*session.world(), before, "{line} changed nothing");
            assert!(session.undo());
            assert_eq!(*session.world(), before, "{line} undone");
        }
    }

    #[test]
    fn editing_a_rule_and_saving_keeps_it_the_same() {
        let world = parse_dsl(BASE).unwrap();
        for line in [
            "on start -> set(monedas 0)",
            "on touch(:heroe :moneda) -> destroy(other), add(monedas 1)",
            "on interact(:heroe puerta) -> p(puerta -col), heal(self 2)",
            "on var(monedas!=2) -> win",
            "on timer(2.5) -> lose",
            "on every(10) -> spawn(:moneda at(4,3))",
            "on every(0.5) -> spawn(:moneda)",
            "on dead(:heroe) -> respawn(self), hurt(heroe1)",
            "on oob -> respawn(self)",
            "on goal -> goto(nivel2)",
            "on interact(:heroe puerta) -> goto(nivel2 at=puerta)",
            "on press(attack) -> add(monedas 1)",
            "on goal -> save",
            "on start -> save(2), load(auto)",
            "on oob -> load",
            "on start -> camera(faro 2), shake(0.3)",
            "on goal -> camera(faro)",
        ] {
            let r = rule(line);
            let draft = Draft::from_rule(&r, &world);
            assert_eq!(draft.patch().unwrap(), line);
        }
    }

    #[test]
    fn drawing_a_camera_or_shake_rule_leaves_it_as_it_is() {
        let world = parse_dsl(BASE).unwrap();
        // Also with values outside what dragging allows.
        let line = "on start -> camera(faro 90), shake(0.01), camera(faro), shake(0.3)";
        let mut draft = Draft::from_rule(&rule(line), &world);
        for _ in 0..3 {
            let _ = egui::Context::default().run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let asked = std::cell::Cell::new(None);
                    let listen = Listen {
                        playing: None,
                        asked: &asked,
                    };
                    draft_editor(ui, &mut draft, &world, &[], &[], &listen);
                });
            });
        }
        assert_eq!(draft.patch().unwrap(), line);
        // Editing something else in the rule keeps them.
        draft
            .actions
            .push(ActionDraft::from_action(&RuleAction::Win, &world));
        assert_eq!(draft.patch().unwrap(), format!("{line}, win"));
        draft.actions[1].amount = 0.5;
        assert!(draft.patch().unwrap().contains("shake(0.5)"));
    }

    #[test]
    fn changing_the_event_replaces_the_old_rule() {
        let world = parse_dsl(BASE).unwrap();
        let mut draft = Draft::from_rule(&rule("on timer(2) -> win"), &world);
        draft.kind = EventKind::Start;
        assert_eq!(
            draft.patch().unwrap(),
            "on timer(2) -> none\non start -> win"
        );
        let mut session =
            EditSession::new(parse_dsl(&format!("{BASE}\non timer(2) -> win")).unwrap());
        session.apply(&draft.patch().unwrap()).unwrap();
        assert_eq!(session.world().rules.len(), 1);
        assert_eq!(session.world().rules[0].event, RuleEvent::Start);
    }

    #[test]
    fn incomplete_drafts_explain_what_is_missing() {
        let world = parse_dsl("scene s mode=2d").unwrap();
        let mut draft = Draft::new(&world);
        assert!(draft.patch().unwrap_err().contains("Elige"));
        draft.kind = EventKind::Start;
        assert!(draft.patch().unwrap_err().contains("variable"));
        draft.actions.clear();
        assert!(draft.patch().unwrap_err().contains("acción"));
    }

    #[test]
    fn play_status_lists_vars_and_player_hp() {
        let w =
            parse_dsl("scene s mode=2d\nvar monedas=2\ne p @rect(1,1) at(0,0) +ctrl_basic +hp(3)")
                .unwrap();
        assert_eq!(play_status(&w), "monedas 2 · vida 3/3");
        assert_eq!(play_status(&parse_dsl("scene s").unwrap()), "");
    }

    #[test]
    fn unknown_action_kinds_still_have_a_sentence() {
        let r = rule("on start -> heal(heroe1 2), respawn(heroe1), destroy(self)");
        assert_eq!(
            sentence(&r),
            "Al empezar: dar 2 de vida a heroe1, volver al inicio a heroe1, borrar eso"
        );
    }

    #[test]
    fn restart_and_quit_draft_roundtrip() {
        let world = parse_dsl(BASE).unwrap();
        assert!(ACTION_KINDS
            .iter()
            .any(|(k, l)| *k == ActionKind::Restart && l.get() == "empezar de nuevo"));
        assert!(ACTION_KINDS
            .iter()
            .any(|(k, l)| *k == ActionKind::Quit && l.get() == "salir del juego"));

        for (line, expected_sentence) in [
            (
                "on dead(:heroe) -> restart",
                "Cuando un heroe se quede sin vida: empezar de nuevo",
            ),
            (
                "on press(pause) -> quit",
                "Al pulsar pausa: salir del juego",
            ),
        ] {
            let r = rule(line);
            assert_eq!(sentence(&r), expected_sentence);
            let mut draft = Draft::from_rule(&r, &world);
            assert_eq!(draft.patch().unwrap(), line);
            let _ = egui::Context::default().run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let asked = std::cell::Cell::new(None);
                    let listen = Listen {
                        playing: None,
                        asked: &asked,
                    };
                    draft_editor(ui, &mut draft, &world, &[], &[], &listen);
                });
            });
            assert_eq!(draft.patch().unwrap(), line);
        }

        let mut action = ActionDraft::new(&world);
        action.kind = ActionKind::Restart;
        assert_eq!(action.to_dsl().unwrap(), "restart");
        action.kind = ActionKind::Quit;
        assert_eq!(action.to_dsl().unwrap(), "quit");
    }
}
