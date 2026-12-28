//! On-screen game interface in the DSL (`ui <id> …`): parsing, formatting, validation and
//! live value lookup.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::camera::{near, parse_range_f32};
use crate::dsl::{fmt_f32, format_hex_color, parse_hex_color, parse_vec2, strip_func};
use crate::logic::{check_action, format_action, parse_actions, validate_var_name};
use crate::types::{GameStatus, Health, RuleAction, Target, World};

const USAGE: &str =
    "ui requires '<id> text(...)|bar(...)|button(...) [options…] [-> <actions>]' or '<id> none'";

const fn rgb(r: u8, g: u8, b: u8) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}

const DEFAULT_TEXT_COLOR: [f32; 4] = rgb(0xf4, 0xf4, 0xf8);
const DEFAULT_BAR_COLOR: [f32; 4] = rgb(0xff, 0x4d, 0x6d);
const DEFAULT_BUTTON_COLOR: [f32; 4] = rgb(0x2f, 0x5f, 0xd0);

/// Which screen an interface item belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiScreen {
    #[default]
    Game,
    Pause,
    Won,
    Lost,
}

/// Where on the screen an interface item sits (or stacks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiPlace {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl UiPlace {
    pub const ALL: [UiPlace; 9] = [
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::Left,
        Self::Center,
        Self::Right,
        Self::BottomLeft,
        Self::Bottom,
        Self::BottomRight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::Top => "top",
            Self::TopRight => "top-right",
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
            Self::BottomLeft => "bottom-left",
            Self::Bottom => "bottom",
            Self::BottomRight => "bottom-right",
        }
    }
}

/// What kind of interface item a `ui` line declares.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UiKind {
    Text(String),
    /// A variable's name, or `hp`.
    Bar(String),
    Button {
        text: String,
        actions: Vec<RuleAction>,
    },
}

/// A `ui` line: on-screen text, bar or button.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiItem {
    pub id: String,
    pub kind: UiKind,
    pub place: UiPlace,
    /// Pixels from `place`, on a view 720 high. `None`: it stacks with the others there.
    pub at: Option<Vec2>,
    /// `None` = the default of its kind, never written.
    pub size: Option<f32>,
    pub w: Option<f32>,
    pub color: Option<[f32; 4]>,
    pub screen: UiScreen,
}

fn default_size(kind: &UiKind) -> f32 {
    match kind {
        UiKind::Bar(_) => 18.0,
        UiKind::Text(_) | UiKind::Button { .. } => 24.0,
    }
}

fn default_w(kind: &UiKind) -> Option<f32> {
    match kind {
        UiKind::Text(_) => None,
        UiKind::Bar(_) => Some(200.0),
        UiKind::Button { .. } => Some(260.0),
    }
}

fn default_color(kind: &UiKind) -> [f32; 4] {
    match kind {
        UiKind::Text(_) => DEFAULT_TEXT_COLOR,
        UiKind::Bar(_) => DEFAULT_BAR_COLOR,
        UiKind::Button { .. } => DEFAULT_BUTTON_COLOR,
    }
}

impl UiItem {
    /// With the default look, on the game's screen.
    pub fn new(id: &str, kind: UiKind) -> Self {
        let place = Self::default_place(&kind, UiScreen::Game);
        Self {
            id: id.to_string(),
            kind,
            place,
            at: None,
            size: None,
            w: None,
            color: None,
            screen: UiScreen::Game,
        }
    }

    pub fn default_place(kind: &UiKind, screen: UiScreen) -> UiPlace {
        match (kind, screen) {
            (UiKind::Text(_) | UiKind::Bar(_), UiScreen::Game) => UiPlace::TopLeft,
            _ => UiPlace::Center,
        }
    }

    pub fn size(&self) -> f32 {
        self.size.unwrap_or_else(|| default_size(&self.kind))
    }

    pub fn w(&self) -> Option<f32> {
        self.w.or_else(|| default_w(&self.kind))
    }

    pub fn color(&self) -> [f32; 4] {
        self.color.unwrap_or_else(|| default_color(&self.kind))
    }
}

/// What a `ui` line asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum UiLine {
    Set(UiItem),
    Remove(String),
}

fn uses_other(action: &RuleAction) -> bool {
    matches!(
        action,
        RuleAction::Respawn(Some(Target::Other))
            | RuleAction::Destroy(Target::Other)
            | RuleAction::Hurt(Target::Other, _)
            | RuleAction::Heal(Target::Other, _)
            | RuleAction::Patch {
                target: Target::Other,
                ..
            }
    )
}

/// Checks text syntax (non-empty, balanced parentheses, well-formed `{var}` / `{var.max}`
/// placeholders) and returns every placeholder `(name, is_max)`.
fn check_text_syntax(text: &str) -> Result<Vec<(&str, bool)>, String> {
    if text.is_empty() {
        return Err("text cannot be empty".to_string());
    }
    let mut parens = 0usize;
    for ch in text.chars() {
        match ch {
            '(' => parens += 1,
            ')' => {
                if parens == 0 {
                    return Err("unbalanced parentheses".to_string());
                }
                parens -= 1;
            }
            _ => {}
        }
    }
    if parens != 0 {
        return Err("unbalanced parentheses".to_string());
    }

    let mut found = Vec::new();
    let mut start: Option<usize> = None;
    for (i, ch) in text.char_indices() {
        match ch {
            '{' => {
                if start.is_some() {
                    return Err("unclosed '{'".to_string());
                }
                start = Some(i + 1);
            }
            '}' => {
                let Some(s) = start.take() else {
                    return Err("unexpected '}'".to_string());
                };
                let expr = &text[s..i];
                if expr.is_empty() {
                    return Err("empty '{}' placeholder".to_string());
                }
                let (name, is_max) = match expr.strip_suffix(".max") {
                    Some(n) => (n, true),
                    None => (expr, false),
                };
                validate_var_name(name)?;
                found.push((name, is_max));
            }
            _ => {}
        }
    }
    if start.is_some() {
        return Err("unclosed '{'".to_string());
    }
    Ok(found)
}

/// Parses the tokens after `ui`: `<id> <kind> [options…] [-> <actions>]` or `<id> none`.
pub(crate) fn parse_ui_tokens(tokens: &[String]) -> Result<UiLine, String> {
    let Some(raw_id) = tokens.first() else {
        return Err(USAGE.to_string());
    };
    validate_var_name(raw_id).map_err(|e| e.replace("variable", "ui id"))?;
    let id = raw_id.clone();
    let rest = &tokens[1..];
    if rest.is_empty() {
        return Err(USAGE.to_string());
    }
    if rest.len() == 1 && rest[0] == "none" {
        return Ok(UiLine::Remove(id));
    }

    let fail = |msg: &str| format!("ui '{id}': {msg}");

    let mut kind = if let Some(inner) = strip_func(&rest[0], "text") {
        let text = inner.trim();
        check_text_syntax(text).map_err(|e| fail(&e))?;
        UiKind::Text(text.to_string())
    } else if let Some(inner) = strip_func(&rest[0], "bar") {
        let name = inner.trim();
        validate_var_name(name).map_err(|e| fail(&e))?;
        UiKind::Bar(name.to_string())
    } else if let Some(inner) = strip_func(&rest[0], "button") {
        let text = inner.trim();
        check_text_syntax(text).map_err(|e| fail(&e))?;
        UiKind::Button {
            text: text.to_string(),
            actions: Vec::new(),
        }
    } else {
        return Err(fail(&format!(
            "expected text(...), bar(...) or button(...), got '{}'",
            rest[0]
        )));
    };

    let (opts, after_arrow) = match rest[1..].iter().position(|t| t == "->") {
        Some(pos) => (&rest[1..1 + pos], Some(&rest[2 + pos..])),
        None => (&rest[1..], None),
    };

    let mut place: Option<UiPlace> = None;
    let mut at: Option<Vec2> = None;
    let mut size: Option<f32> = None;
    let mut w: Option<f32> = None;
    let mut color: Option<[f32; 4]> = None;
    let mut screen: Option<UiScreen> = None;

    for tok in opts {
        if let Some(p) = UiPlace::ALL.into_iter().find(|p| p.name() == tok) {
            if place.is_some() {
                return Err(fail("place specified twice"));
            }
            place = Some(p);
        } else if let Some(inner) = strip_func(tok, "at") {
            if at.is_some() {
                return Err(fail("'at' specified twice"));
            }
            at = Some(parse_vec2(inner).map_err(|e| fail(&e))?);
        } else if let Some(v) = tok.strip_prefix("size=") {
            if size.is_some() {
                return Err(fail("'size' specified twice"));
            }
            size = Some(parse_range_f32("size", v, 8.0, 200.0).map_err(|e| fail(&e))?);
        } else if let Some(v) = tok.strip_prefix("w=") {
            if w.is_some() {
                return Err(fail("'w' specified twice"));
            }
            w = Some(parse_range_f32("w", v, 16.0, 1280.0).map_err(|e| fail(&e))?);
        } else if let Some(inner) = strip_func(tok, "col") {
            if color.is_some() {
                return Err(fail("'col' specified twice"));
            }
            color = Some(parse_hex_color(inner).map_err(|e| fail(&e.to_string()))?);
        } else if let Some(v) = tok.strip_prefix("screen=") {
            if screen.is_some() {
                return Err(fail("'screen' specified twice"));
            }
            screen = Some(match v {
                "pause" => UiScreen::Pause,
                "won" => UiScreen::Won,
                "lost" => UiScreen::Lost,
                _ => {
                    return Err(fail(&format!(
                        "unknown screen '{v}', expected pause, won or lost"
                    )))
                }
            });
        } else {
            return Err(fail(&format!("unknown ui option '{tok}'")));
        }
    }

    let screen = screen.unwrap_or(UiScreen::Game);
    match (&mut kind, after_arrow) {
        (UiKind::Button { actions, .. }, Some(act_tokens)) => {
            if act_tokens.is_empty() {
                return Err(fail("expected at least one action after '->'"));
            }
            *actions = parse_actions(&act_tokens.join(" ")).map_err(|e| fail(&e))?;
            if actions.iter().any(uses_other) {
                return Err(fail("a button has no 'other'"));
            }
        }
        (UiKind::Button { .. }, None) => {
            if screen != UiScreen::Pause {
                return Err(fail(
                    "button needs '-> <action>' (only screen=pause buttons can have no actions)",
                ));
            }
        }
        (_, Some(_)) => {
            return Err(fail("only buttons can have '->' actions"));
        }
        (_, None) => {}
    }

    let place = place.unwrap_or_else(|| UiItem::default_place(&kind, screen));
    let size = size.filter(|&s| !near(s, default_size(&kind)));
    let w = w.filter(|&v| !default_w(&kind).is_some_and(|d| near(v, d)));
    let def_hex = format_hex_color(default_color(&kind));
    let color = color.filter(|&c| format_hex_color(c) != def_hex);

    Ok(UiLine::Set(UiItem {
        id,
        kind,
        place,
        at,
        size,
        w,
        color,
        screen,
    }))
}

/// Formats an interface item as its canonical `ui` line (default values omitted).
pub fn format_ui(item: &UiItem) -> String {
    let mut parts = vec!["ui".to_string(), item.id.clone()];
    match &item.kind {
        UiKind::Text(t) => parts.push(format!("text({t})")),
        UiKind::Bar(v) => parts.push(format!("bar({v})")),
        UiKind::Button { text, .. } => parts.push(format!("button({text})")),
    }
    if item.place != UiItem::default_place(&item.kind, item.screen) {
        parts.push(item.place.name().to_string());
    }
    if let Some(at) = item.at {
        parts.push(format!("at({},{})", fmt_f32(at.x), fmt_f32(at.y)));
    }
    if let Some(s) = item.size {
        if !near(s, default_size(&item.kind)) {
            parts.push(format!("size={}", fmt_f32(s)));
        }
    }
    if let Some(w) = item.w {
        if !default_w(&item.kind).is_some_and(|d| near(w, d)) {
            parts.push(format!("w={}", fmt_f32(w)));
        }
    }
    if let Some(c) = item.color {
        let hex = format_hex_color(c);
        if hex != format_hex_color(default_color(&item.kind)) {
            parts.push(format!("col({hex})"));
        }
    }
    match item.screen {
        UiScreen::Game => {}
        UiScreen::Pause => parts.push("screen=pause".to_string()),
        UiScreen::Won => parts.push("screen=won".to_string()),
        UiScreen::Lost => parts.push("screen=lost".to_string()),
    }
    if let UiKind::Button { actions, .. } = &item.kind {
        if !actions.is_empty() {
            parts.push("->".to_string());
            let list: Vec<String> = actions.iter().map(format_action).collect();
            parts.push(list.join(", "));
        }
    }
    parts.join(" ")
}

/// Applies a `ui` patch line: creates or replaces the item in place, or removes it.
pub(crate) fn apply_ui(world: &mut World, line: UiLine) -> Result<(), String> {
    match line {
        UiLine::Set(item) => match world.ui.iter_mut().find(|u| u.id == item.id) {
            Some(slot) => *slot = item,
            None => world.ui.push(item),
        },
        UiLine::Remove(id) => {
            let before = world.ui.len();
            world.ui.retain(|u| u.id != id);
            if world.ui.len() == before {
                return Err(format!("ui '{id}': does not exist"));
            }
        }
    }
    Ok(())
}

/// Checks every `ui` line's text placeholders, bar variables, and button actions.
pub fn validate_ui(world: &World) -> Result<(), String> {
    for item in &world.ui {
        let err = |msg: &str| format!("ui '{}': {msg}", item.id);
        match &item.kind {
            UiKind::Text(text) => check_text_vars(world, text).map_err(|e| err(&e))?,
            UiKind::Bar(name) => {
                validate_var_name(name).map_err(|e| err(&e))?;
                if name != "hp" {
                    let var = world
                        .var(name)
                        .ok_or_else(|| err(&format!("variable '{name}' does not exist")))?;
                    if var.max.is_none() {
                        return Err(err(&format!("variable '{name}' has no max")));
                    }
                }
            }
            UiKind::Button { text, actions } => {
                check_text_vars(world, text).map_err(|e| err(&e))?;
                if actions.is_empty() && item.screen != UiScreen::Pause {
                    return Err(err(
                        "button needs '-> <action>' (only screen=pause buttons can have no actions)",
                    ));
                }
                for action in actions {
                    if uses_other(action) {
                        return Err(err("a button has no 'other'"));
                    }
                    check_action(world, action).map_err(|e| err(&e))?;
                }
            }
        }
    }
    Ok(())
}

fn check_text_vars(world: &World, text: &str) -> Result<(), String> {
    for (name, is_max) in check_text_syntax(text)? {
        if name == "hp" {
            continue;
        }
        let var = world
            .var(name)
            .ok_or_else(|| format!("variable '{name}' does not exist"))?;
        if is_max && var.max.is_none() {
            return Err(format!("variable '{name}' has no max"));
        }
    }
    Ok(())
}

fn player_hp(world: &World) -> Option<Health> {
    world
        .entities
        .iter()
        .find(|e| e.controller.is_some() && e.hp.is_some())
        .and_then(|e| e.hp)
}

fn resolve_placeholder(world: &World, expr: &str) -> Option<f32> {
    if let Some(name) = expr.strip_suffix(".max") {
        if name == "hp" {
            return Some(player_hp(world).map_or(0.0, |h| h.max as f32));
        }
        return world.var(name)?.max;
    }
    if expr == "hp" {
        return Some(player_hp(world).map_or(0.0, |h| h.current as f32));
    }
    Some(world.var(expr)?.value)
}

/// `text` with every `{name}` and `{name.max}` replaced by its value now.
pub fn ui_text(world: &World, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let expr = &after[..close];
        if let Some(val) = resolve_placeholder(world, expr) {
            out.push_str(&fmt_f32(val));
        } else {
            out.push_str(&rest[open..open + 1 + close + 1]);
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Value and maximum of a variable with `max`, or of the player's health (`hp`).
pub fn ui_level(world: &World, name: &str) -> Option<(f32, f32)> {
    if name == "hp" {
        return player_hp(world).map(|h| (h.current as f32, h.max as f32));
    }
    let var = world.var(name)?;
    Some((var.value, var.max?))
}

fn screen_name(screen: UiScreen) -> &'static str {
    match screen {
        UiScreen::Game => "game",
        UiScreen::Pause => "pause",
        UiScreen::Won => "won",
        UiScreen::Lost => "lost",
    }
}

/// The screen of a game that is not paused.
pub fn screen_of(status: GameStatus) -> UiScreen {
    match status {
        GameStatus::Playing => UiScreen::Game,
        GameStatus::Won => UiScreen::Won,
        GameStatus::Lost => UiScreen::Lost,
    }
}

/// The scene's button `id`, if it can be pressed now: on the current screen or on the pause one.
pub fn button_now<'a>(world: &'a World, id: &str) -> Result<&'a UiItem, String> {
    let Some(item) = world.ui(id) else {
        return Err(format!("no button '{id}'"));
    };
    if !matches!(item.kind, UiKind::Button { .. }) {
        return Err(format!("no button '{id}'"));
    }
    if item.screen == screen_of(world.status) || item.screen == UiScreen::Pause {
        Ok(item)
    } else {
        Err(format!(
            "button '{id}' is on the {} screen",
            screen_name(item.screen)
        ))
    }
}
