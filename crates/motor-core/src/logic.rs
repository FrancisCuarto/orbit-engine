//! Game logic in the DSL: scene variables (`var`) and rules (`on <event> -> <actions>`).

use glam::Vec3;

use crate::dsl::{
    fmt_f32, format_sound, parse_f32, parse_pos, parse_sound, strip_func, tokenize_line,
};
use crate::element::validate_element_name;
use crate::input::has_action;
use crate::project::validate_scene_ref;
use crate::save::{validate_slot, DEFAULT_SLOT};
use crate::types::{CmpOp, Rule, RuleAction, RuleEvent, Selector, Target, Var, VarCond, World};

/// Variable names: letters (accents and `ñ` too), digits and `_`; not starting with a digit.
pub fn validate_var_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err("variable name is empty".to_string());
    };
    let ok = |c: char| c.is_alphanumeric() || c == '_';
    if first.is_numeric() || !ok(first) || !chars.all(ok) {
        return Err(format!(
            "invalid variable name '{name}': use letters, digits and _, not starting with a digit"
        ));
    }
    Ok(())
}

/// What a `var` line asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum VarLine {
    Set(Var),
    Remove(String),
}

/// Parses the tokens after `var`: `<name>=<n> [max=<n>]` or `<name> none`.
pub(crate) fn parse_var_tokens(tokens: &[String]) -> Result<VarLine, String> {
    const USAGE: &str = "var requires '<name>=<number> [max=<number>]' or '<name> none'";
    match tokens {
        [name, none] if none == "none" => {
            validate_var_name(name)?;
            Ok(VarLine::Remove(name.clone()))
        }
        [first, rest @ ..] if rest.len() <= 1 => {
            let (name, value) = first.split_once('=').ok_or(USAGE)?;
            validate_var_name(name)?;
            let initial = parse_f32(value)?;
            let max = match rest {
                [] => None,
                [m] => Some(parse_f32(m.strip_prefix("max=").ok_or_else(|| {
                    format!("unknown var option '{m}', expected max=<number>")
                })?)?),
                _ => unreachable!("rest has at most one token"),
            };
            Ok(VarLine::Set(Var::new(name, initial, max)))
        }
        _ => Err(USAGE.to_string()),
    }
}

/// Formats a variable as its `var` line.
pub fn format_var(v: &Var) -> String {
    match v.max {
        Some(max) => format!("var {}={} max={}", v.name, fmt_f32(v.initial), fmt_f32(max)),
        None => format!("var {}={}", v.name, fmt_f32(v.initial)),
    }
}

const RULE_USAGE: &str = "rule requires 'on <event> -> <action>[, <action>…]' (or '-> none')";

/// Parses the tokens after `on`. Returns the event and its actions, or `None` for
/// `-> none` (remove the rule).
pub fn parse_rule(tokens: &[String]) -> Result<(RuleEvent, Option<Vec<RuleAction>>), String> {
    let [event, arrow, rest @ ..] = tokens else {
        return Err(RULE_USAGE.to_string());
    };
    if arrow != "->" {
        return Err(format!("expected '->' after the event, got '{arrow}'"));
    }
    if rest.is_empty() {
        return Err(RULE_USAGE.to_string());
    }
    let event = parse_event(event)?;
    let body = rest.join(" ");
    if body == "none" {
        return Ok((event, None));
    }
    let actions = parse_actions(&body)?;
    Ok((event, Some(actions)))
}

/// Parses a comma-separated list of rule actions (`<action>[, <action>…]`).
pub(crate) fn parse_actions(body: &str) -> Result<Vec<RuleAction>, String> {
    split_top_level(body)
        .into_iter()
        .map(|a| parse_action(a.trim()))
        .collect()
}

/// Splits on commas that are not inside parentheses.
fn split_top_level(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

fn parse_event(tok: &str) -> Result<RuleEvent, String> {
    Ok(match tok {
        "goal" => RuleEvent::Goal,
        "hazard" => RuleEvent::Hazard,
        "oob" => RuleEvent::Oob,
        "start" => RuleEvent::Start,
        _ => {
            if let Some(inner) = strip_func(tok, "touch") {
                let (a, b) = two_selectors(inner, "touch")?;
                RuleEvent::Touch(a, b)
            } else if let Some(inner) = strip_func(tok, "interact") {
                let (a, b) = two_selectors(inner, "interact")?;
                RuleEvent::Interact(a, b)
            } else if let Some(inner) = strip_func(tok, "var") {
                RuleEvent::Var(parse_cond(inner)?)
            } else if let Some(inner) = strip_func(tok, "timer") {
                RuleEvent::Timer(parse_seconds(inner)?)
            } else if let Some(inner) = strip_func(tok, "every") {
                RuleEvent::Every(parse_seconds(inner)?)
            } else if let Some(inner) = strip_func(tok, "press") {
                let action = inner.trim();
                validate_var_name(action).map_err(|e| e.replace("variable", "action"))?;
                RuleEvent::Press(action.to_string())
            } else if let Some(inner) = strip_func(tok, "dead") {
                RuleEvent::Dead(parse_selector(inner.trim())?)
            } else {
                return Err(format!(
                    "unknown rule event '{tok}', expected start|touch(a b)|interact(a b)|var(<cond>)|timer(s)|every(s)|dead(a)|press(action)|goal|hazard|oob"
                ));
            }
        }
    })
}

fn two_selectors(inner: &str, what: &str) -> Result<(Selector, Selector), String> {
    let parts: Vec<&str> = inner.split_whitespace().collect();
    let [a, b] = parts[..] else {
        return Err(format!(
            "{what}(...) needs two things, e.g. {what}(:heroe :moneda)"
        ));
    };
    Ok((parse_selector(a)?, parse_selector(b)?))
}

fn parse_selector(s: &str) -> Result<Selector, String> {
    if let Some(name) = s.strip_prefix(':') {
        validate_element_name(name)?;
        Ok(Selector::Element(name.to_string()))
    } else if let Some(tag) = s.strip_prefix('+') {
        if tag.is_empty() {
            return Err("empty tag '+'".to_string());
        }
        Ok(Selector::Tag(tag.to_string()))
    } else {
        Ok(Selector::Id(plain_id(s)?))
    }
}

pub(crate) fn plain_id(s: &str) -> Result<String, String> {
    if s.is_empty() || s.contains(['(', ')', ',']) || s.starts_with(['+', '-', '@', '#', ':']) {
        return Err(format!("invalid id '{s}'"));
    }
    Ok(s.to_string())
}

fn parse_seconds(inner: &str) -> Result<f32, String> {
    let s = parse_f32(inner.trim())?;
    if s <= 0.0 {
        return Err(format!("seconds must be > 0, got '{inner}'"));
    }
    Ok(s)
}

fn parse_cond(inner: &str) -> Result<VarCond, String> {
    let inner = inner.trim();
    let at = inner
        .find(['<', '>', '=', '!'])
        .ok_or_else(|| format!("var({inner}) needs a comparison: < <= > >= == !="))?;
    let (name, rest) = inner.split_at(at);
    let (op, value) = [
        ("<=", CmpOp::Le),
        (">=", CmpOp::Ge),
        ("==", CmpOp::Eq),
        ("!=", CmpOp::Ne),
        ("<", CmpOp::Lt),
        (">", CmpOp::Gt),
    ]
    .into_iter()
    .find_map(|(sym, op)| rest.strip_prefix(sym).map(|v| (op, v)))
    .ok_or_else(|| format!("unknown comparison in var({inner}), expected < <= > >= == !="))?;
    let name = name.trim();
    validate_var_name(name)?;
    Ok(VarCond {
        var: name.to_string(),
        op,
        value: parse_f32(value.trim())?,
    })
}

fn parse_target(s: &str) -> Result<Target, String> {
    Ok(match s {
        "self" => Target::This,
        "other" => Target::Other,
        _ => Target::Id(plain_id(s)?),
    })
}

/// `<target> [n]` with `n` a whole number >= 1 (default 1).
fn target_amount(inner: &str, what: &str) -> Result<(Target, u32), String> {
    let parts: Vec<&str> = inner.split_whitespace().collect();
    let (target, n) = match parts[..] {
        [t] => (t, 1),
        [t, n] => (
            t,
            n.parse::<u32>()
                .ok()
                .filter(|n| *n >= 1)
                .ok_or_else(|| format!("{what} amount must be a whole number >= 1, got '{n}'"))?,
        ),
        _ => return Err(format!("{what}(...) needs '<self|other|id> [amount]'")),
    };
    Ok((parse_target(target)?, n))
}

fn var_amount(inner: &str, what: &str) -> Result<(String, f32), String> {
    let parts: Vec<&str> = inner.split_whitespace().collect();
    let [name, n] = parts[..] else {
        return Err(format!("{what}(...) needs '<variable> <number>'"));
    };
    validate_var_name(name)?;
    Ok((name.to_string(), parse_f32(n)?))
}

fn parse_action(s: &str) -> Result<RuleAction, String> {
    Ok(match s {
        "" => return Err("empty action (two commas in a row?)".to_string()),
        "win" => RuleAction::Win,
        "lose" => RuleAction::Lose,
        "respawn" => RuleAction::Respawn(None),
        "save" => RuleAction::Save(DEFAULT_SLOT.to_string()),
        "load" => RuleAction::Load(DEFAULT_SLOT.to_string()),
        "restart" => RuleAction::Restart,
        "quit" => RuleAction::Quit,
        _ => {
            if let Some(inner) = strip_func(s, "respawn") {
                RuleAction::Respawn(Some(parse_target(inner.trim())?))
            } else if let Some(inner) = strip_func(s, "set") {
                let (v, n) = var_amount(inner, "set")?;
                RuleAction::Set(v, n)
            } else if let Some(inner) = strip_func(s, "add") {
                let (v, n) = var_amount(inner, "add")?;
                RuleAction::Add(v, n)
            } else if let Some(inner) = strip_func(s, "destroy") {
                RuleAction::Destroy(parse_target(inner.trim())?)
            } else if let Some(inner) = strip_func(s, "hurt") {
                let (t, n) = target_amount(inner, "hurt")?;
                RuleAction::Hurt(t, n)
            } else if let Some(inner) = strip_func(s, "heal") {
                let (t, n) = target_amount(inner, "heal")?;
                RuleAction::Heal(t, n)
            } else if let Some(inner) = strip_func(s, "spawn") {
                parse_spawn(inner)?
            } else if let Some(inner) = strip_func(s, "goto") {
                parse_goto(inner)?
            } else if let Some(inner) = strip_func(s, "save") {
                RuleAction::Save(validate_slot(inner.trim())?)
            } else if let Some(inner) = strip_func(s, "load") {
                RuleAction::Load(validate_slot(inner.trim())?)
            } else if let Some(inner) = strip_func(s, "camera") {
                parse_camera(inner)?
            } else if let Some(inner) = strip_func(s, "shake") {
                RuleAction::Shake(parse_seconds(inner)?)
            } else if let Some(inner) = strip_func(s, "sound") {
                RuleAction::Sound(parse_sound(inner)?)
            } else if let Some(inner) = strip_func(s, "p") {
                let mut tokens = tokenize_line(inner.trim())?;
                if tokens.len() < 2 {
                    return Err(
                        "p(...) needs '<self|other|id> <changes>', e.g. p(puerta -col)".to_string(),
                    );
                }
                let target = parse_target(&tokens.remove(0))?;
                RuleAction::Patch { target, tokens }
            } else {
                return Err(format!(
                    "unknown rule action '{s}', expected win|lose|respawn|set|add|destroy|spawn|p|hurt|heal|goto|save|load|camera|shake|sound|restart|quit"
                ));
            }
        }
    })
}

fn parse_camera(inner: &str) -> Result<RuleAction, String> {
    let parts: Vec<&str> = inner.split_whitespace().collect();
    let (id, seconds) = match parts[..] {
        [id] => (plain_id(id)?, 0.0),
        [id, s] => (plain_id(id)?, parse_seconds(s)?),
        _ => return Err("camera(...) needs '<id> [seconds]'".to_string()),
    };
    Ok(RuleAction::Camera { id, seconds })
}

fn parse_goto(inner: &str) -> Result<RuleAction, String> {
    const USAGE: &str = "goto(...) needs '<scene> [at=<id>]'";
    let parts: Vec<&str> = inner.split_whitespace().collect();
    let (scene, at) = match parts[..] {
        [scene] => (scene, None),
        [scene, at] => (scene, Some(plain_id(at.strip_prefix("at=").ok_or(USAGE)?)?)),
        _ => return Err(USAGE.to_string()),
    };
    Ok(RuleAction::Goto {
        scene: validate_scene_ref(scene)?,
        at,
    })
}

fn parse_spawn(inner: &str) -> Result<RuleAction, String> {
    let tokens = tokenize_line(inner.trim())?;
    let (name, at) = match &tokens[..] {
        [name] => (name, None),
        [name, at] => (
            name,
            Some(parse_pos(strip_func(at, "at").ok_or_else(|| {
                format!("spawn(...) expects at(x,y[,z]) after the element, got '{at}'")
            })?)?),
        ),
        _ => return Err("spawn(...) needs ':<element> [at(x,y[,z])]'".to_string()),
    };
    let element = name
        .strip_prefix(':')
        .ok_or_else(|| format!("spawn(...) needs an element like :moneda, got '{name}'"))?;
    validate_element_name(element)?;
    Ok(RuleAction::Spawn {
        element: element.to_string(),
        at,
    })
}

pub fn format_selector(s: &Selector) -> String {
    match s {
        Selector::Id(id) => id.clone(),
        Selector::Element(name) => format!(":{name}"),
        Selector::Tag(tag) => format!("+{tag}"),
    }
}

pub fn format_target(t: &Target) -> String {
    match t {
        Target::This => "self".to_string(),
        Target::Other => "other".to_string(),
        Target::Id(id) => id.clone(),
    }
}

pub fn cmp_op_str(op: CmpOp) -> &'static str {
    match op {
        CmpOp::Lt => "<",
        CmpOp::Le => "<=",
        CmpOp::Gt => ">",
        CmpOp::Ge => ">=",
        CmpOp::Eq => "==",
        CmpOp::Ne => "!=",
    }
}

/// The event as written in the DSL (`touch(:heroe :moneda)`); also the rule's key.
pub fn format_event(e: &RuleEvent) -> String {
    match e {
        RuleEvent::Goal => "goal".to_string(),
        RuleEvent::Hazard => "hazard".to_string(),
        RuleEvent::Oob => "oob".to_string(),
        RuleEvent::Start => "start".to_string(),
        RuleEvent::Touch(a, b) => format!("touch({} {})", format_selector(a), format_selector(b)),
        RuleEvent::Interact(a, b) => {
            format!("interact({} {})", format_selector(a), format_selector(b))
        }
        RuleEvent::Var(c) => format!("var({}{}{})", c.var, cmp_op_str(c.op), fmt_f32(c.value)),
        RuleEvent::Timer(s) => format!("timer({})", fmt_f32(*s)),
        RuleEvent::Every(s) => format!("every({})", fmt_f32(*s)),
        RuleEvent::Dead(a) => format!("dead({})", format_selector(a)),
        RuleEvent::Press(a) => format!("press({a})"),
    }
}

fn format_amount(t: &Target, n: u32) -> String {
    if n == 1 {
        format_target(t)
    } else {
        format!("{} {n}", format_target(t))
    }
}

fn format_at(p: Vec3) -> String {
    if p.z == 0.0 {
        format!("at({},{})", fmt_f32(p.x), fmt_f32(p.y))
    } else {
        format!("at({},{},{})", fmt_f32(p.x), fmt_f32(p.y), fmt_f32(p.z))
    }
}

pub fn format_action(a: &RuleAction) -> String {
    match a {
        RuleAction::Win => "win".to_string(),
        RuleAction::Lose => "lose".to_string(),
        RuleAction::Respawn(None) => "respawn".to_string(),
        RuleAction::Respawn(Some(t)) => format!("respawn({})", format_target(t)),
        RuleAction::Set(v, n) => format!("set({v} {})", fmt_f32(*n)),
        RuleAction::Add(v, n) => format!("add({v} {})", fmt_f32(*n)),
        RuleAction::Destroy(t) => format!("destroy({})", format_target(t)),
        RuleAction::Spawn { element, at: None } => format!("spawn(:{element})"),
        RuleAction::Spawn {
            element,
            at: Some(p),
        } => format!("spawn(:{element} {})", format_at(*p)),
        RuleAction::Patch { target, tokens } => {
            format!("p({} {})", format_target(target), tokens.join(" "))
        }
        RuleAction::Hurt(t, n) => format!("hurt({})", format_amount(t, *n)),
        RuleAction::Heal(t, n) => format!("heal({})", format_amount(t, *n)),
        RuleAction::Goto { scene, at: None } => format!("goto({scene})"),
        RuleAction::Goto {
            scene,
            at: Some(at),
        } => format!("goto({scene} at={at})"),
        RuleAction::Save(slot) if slot == DEFAULT_SLOT => "save".to_string(),
        RuleAction::Save(slot) => format!("save({slot})"),
        RuleAction::Load(slot) if slot == DEFAULT_SLOT => "load".to_string(),
        RuleAction::Load(slot) => format!("load({slot})"),
        RuleAction::Camera { id, seconds } if *seconds <= 0.0 => format!("camera({id})"),
        RuleAction::Camera { id, seconds } => format!("camera({id} {})", fmt_f32(*seconds)),
        RuleAction::Shake(s) => format!("shake({})", fmt_f32(*s)),
        RuleAction::Sound(s) => format!("sound({})", format_sound(s)),
        RuleAction::Restart => "restart".to_string(),
        RuleAction::Quit => "quit".to_string(),
    }
}

/// The rule as its DSL line: `on <event> -> <action>, <action>`.
pub fn format_rule(r: &Rule) -> String {
    let actions: Vec<String> = r.actions.iter().map(format_action).collect();
    format!("on {} -> {}", format_event(&r.event), actions.join(", "))
}

/// Checks that every variable, element, camera and entity id an action names exists.
pub(crate) fn check_action(world: &World, action: &RuleAction) -> Result<(), String> {
    match action {
        RuleAction::Set(v, _) | RuleAction::Add(v, _) if world.var(v).is_none() => {
            Err(format!("variable '{v}' does not exist"))
        }
        RuleAction::Spawn { element, .. } if world.element(element).is_none() => {
            Err(format!("element '{element}' does not exist"))
        }
        RuleAction::Camera { id, .. } if world.cam(id).is_none() => {
            Err(format!("camera '{id}' does not exist"))
        }
        RuleAction::Respawn(Some(Target::Id(id)))
        | RuleAction::Destroy(Target::Id(id))
        | RuleAction::Hurt(Target::Id(id), _)
        | RuleAction::Heal(Target::Id(id), _)
        | RuleAction::Patch {
            target: Target::Id(id),
            ..
        } if world.get_entity(id).is_none() => Err(format!("entity '{id}' does not exist")),
        _ => Ok(()),
    }
}

/// Checks that every variable, element and fixed id the rules use exists. The error names
/// the rule.
pub fn validate_rules(world: &World) -> Result<(), String> {
    for rule in &world.rules {
        let fail = |what: &str| Err(format!("rule '{}': {what}", format_rule(rule)));
        let selector_ok = |s: &Selector| match s {
            Selector::Id(id) => world.get_entity(id).is_some(),
            Selector::Element(n) => world.element(n).is_some(),
            Selector::Tag(_) => true,
        };
        let selectors: Vec<&Selector> = match &rule.event {
            RuleEvent::Touch(a, b) | RuleEvent::Interact(a, b) => vec![a, b],
            RuleEvent::Dead(a) => vec![a],
            _ => vec![],
        };
        for s in selectors {
            if !selector_ok(s) {
                return fail(&missing_selector(s));
            }
        }
        if let RuleEvent::Press(a) = &rule.event {
            if !has_action(world, a) {
                return fail(&format!(
                    "action '{a}' does not exist: add it with 'input {a}=<key>'"
                ));
            }
        }
        if let RuleEvent::Var(c) = &rule.event {
            if world.var(&c.var).is_none() {
                return fail(&format!("variable '{}' does not exist", c.var));
            }
        }
        for action in &rule.actions {
            check_action(world, action)
                .map_err(|msg| format!("rule '{}': {msg}", format_rule(rule)))?;
            if *action == RuleAction::Restart && rule.event == RuleEvent::Start {
                return fail("restart in 'on start' would never let the game begin");
            }
        }
    }
    Ok(())
}

fn missing_selector(s: &Selector) -> String {
    match s {
        Selector::Id(id) => format!("entity '{id}' does not exist"),
        Selector::Element(n) => format!("element '{n}' does not exist"),
        Selector::Tag(t) => format!("tag '{t}'"),
    }
}
