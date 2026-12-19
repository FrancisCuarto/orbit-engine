//! Game logic in the DSL: scene variables (`var`) and, later, rules.

use crate::dsl::{fmt_f32, parse_f32};
use crate::types::Var;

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
