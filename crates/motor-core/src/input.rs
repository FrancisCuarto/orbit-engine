//! Named input actions (`input <action>=<key>,<key>…`) and the keys they listen to.
//!
//! The design follows Godot's `InputMap`: each action owns a list of keys, mouse and gamepad
//! buttons, and a gamepad stick counts as pressed past half of its travel (Godot 4's default
//! deadzone of 0.5). The core only knows key *names*; whoever reads the hardware (Studio, the
//! player) turns physical keys into held actions.

use crate::logic::validate_var_name;
use crate::sim::InputScript;
use crate::types::{InputBinding, World};

/// Built-in actions and their default keys, in this order.
pub const BUILTIN_ACTIONS: [(&str, &[&str]); 8] = [
    ("left", &["A", "Left", "PadLeft", "StickLeft"]),
    ("right", &["D", "Right", "PadRight", "StickRight"]),
    ("fwd", &["W", "Up", "PadUp", "StickUp"]),
    ("back", &["S", "Down", "PadDown", "StickDown"]),
    ("jump", &["Space", "PadA"]),
    ("attack", &["J", "MouseLeft", "PadX"]),
    ("interact", &["E", "PadY"]),
    ("pause", &["Escape", "PadStart"]),
];

/// How far a gamepad stick must move (0..1) before its direction counts as pressed.
pub const STICK_DEADZONE: f32 = 0.5;

/// Every key name the DSL accepts, in canonical spelling.
pub const KEY_NAMES: &[&str] = &[
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Space",
    "Enter",
    "Escape",
    "Tab",
    "Backspace",
    "Shift",
    "Ctrl",
    "Alt",
    "Up",
    "Down",
    "Left",
    "Right",
    "MouseLeft",
    "MouseRight",
    "MouseMiddle",
    "PadA",
    "PadB",
    "PadX",
    "PadY",
    "PadLB",
    "PadRB",
    "PadLT",
    "PadRT",
    "PadStart",
    "PadSelect",
    "PadUp",
    "PadDown",
    "PadLeft",
    "PadRight",
    "StickLeft",
    "StickRight",
    "StickUp",
    "StickDown",
];

/// The canonical spelling of a key name, ignoring case (`shift` → `Shift`).
pub fn canonical_key(name: &str) -> Option<&'static str> {
    KEY_NAMES
        .iter()
        .copied()
        .find(|k| k.eq_ignore_ascii_case(name))
}

fn builtin_keys(action: &str) -> Option<&'static [&'static str]> {
    BUILTIN_ACTIONS
        .iter()
        .find(|(a, _)| *a == action)
        .map(|(_, k)| *k)
}

/// Parses the tokens after `input`: `<action>=<key>,<key>…`. An empty key list
/// (`<action>=`) is returned as-is; only patches accept it.
pub fn parse_input_tokens(tokens: &[String]) -> Result<InputBinding, String> {
    const USAGE: &str = "input requires '<action>=<key>,<key>…'";
    let [tok] = tokens else {
        return Err(USAGE.to_string());
    };
    let (action, list) = tok.split_once('=').ok_or(USAGE)?;
    validate_var_name(action).map_err(|e| e.replace("variable", "action"))?;
    let mut keys = Vec::new();
    if !list.is_empty() {
        for name in list.split(',') {
            let key = canonical_key(name).ok_or_else(|| {
                format!("unknown key '{name}' in input {action}: see the key list in dsl-spec")
            })?;
            if !keys.iter().any(|k: &String| k == key) {
                keys.push(key.to_string());
            }
        }
    }
    Ok(InputBinding {
        action: action.to_string(),
        keys,
    })
}

/// The binding as its `input` line.
pub fn format_input(b: &InputBinding) -> String {
    format!("input {}={}", b.action, b.keys.join(","))
}

/// Every action with the keys it listens to: built-ins first (with the scene's
/// replacements), then the scene's own actions in file order.
pub fn effective_bindings(world: &World) -> Vec<(String, Vec<String>)> {
    let own = |action: &str| world.inputs.iter().find(|b| b.action == action);
    let mut out: Vec<(String, Vec<String>)> = BUILTIN_ACTIONS
        .iter()
        .map(|(action, keys)| {
            let keys = match own(action) {
                Some(b) => b.keys.clone(),
                None => keys.iter().map(|k| k.to_string()).collect(),
            };
            (action.to_string(), keys)
        })
        .collect();
    out.extend(
        world
            .inputs
            .iter()
            .filter(|b| builtin_keys(&b.action).is_none())
            .map(|b| (b.action.clone(), b.keys.clone())),
    );
    out
}

/// Whether `name` is a built-in action or one of the scene's `input` lines.
pub fn has_action(world: &World, name: &str) -> bool {
    builtin_keys(name).is_some() || world.inputs.iter().any(|b| b.action == name)
}

/// Whether `action` is one of the built-in actions.
pub fn is_builtin_action(action: &str) -> bool {
    builtin_keys(action).is_some()
}

/// Applies an `input` patch line: sets the binding in place, or with no keys removes a
/// custom action / resets a built-in one to its default keys.
pub(crate) fn apply_input(world: &mut World, binding: InputBinding) -> Result<(), String> {
    let slot = world.inputs.iter().position(|b| b.action == binding.action);
    match (slot, binding.keys.is_empty()) {
        (Some(i), false) => world.inputs[i] = binding,
        (None, false) => world.inputs.push(binding),
        (Some(i), true) => {
            world.inputs.remove(i);
        }
        (None, true) if is_builtin_action(&binding.action) => {}
        (None, true) => {
            return Err(format!("action '{}' does not exist", binding.action));
        }
    }
    Ok(())
}

/// Fails when `script` names an action the scene does not have, listing the ones it has.
pub fn check_script_actions(world: &World, script: &InputScript) -> Result<(), String> {
    for action in script.actions() {
        if !has_action(world, &action) {
            let names: Vec<String> = effective_bindings(world)
                .into_iter()
                .map(|(a, _)| a)
                .collect();
            return Err(format!(
                "unknown action '{action}' in inputs; this scene has: {}",
                names.join(", ")
            ));
        }
    }
    Ok(())
}
