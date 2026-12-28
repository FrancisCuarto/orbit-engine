use crate::camera::{apply_cam, parse_cam_tokens, validate_cams};
use crate::dsl::{
    apply_look_token, parse_def_tokens, parse_entity_tokens, parse_f32, parse_hex_color, parse_pos,
    parse_scene_tokens, parse_vec3, strip_func, tokenize_line,
};
use crate::element::rebase;
use crate::error::MotorError;
use crate::input::{apply_input, parse_input_tokens};
use crate::library::DEFAULT_LIBRARY;
use crate::logic::{parse_rule, parse_var_tokens, validate_rules, VarLine};
use crate::types::{ElementDef, Library, Rule, World};
use crate::ui::{apply_ui, parse_ui_tokens, validate_ui};

/// Applies a single-line or multi-line patch to `world` atomically: either every line
/// applies, or `world` is left untouched and the first error is returned.
///
/// Supported commands:
/// - `def <name> ...` (create or replace an element; copies keep their own overrides)
/// - `e <id> ...` / `e <id> :<element> ...` (add entity / copy of an element)
/// - `p <id> ...` (patch existing entity, incl. `@shape(...)`, `img(...)`, `-img`, and
///   `:<element>` to link it to an element and reset it to the element's look)
/// - `d <id>` (delete entity) / `d :<element>` (delete element; its copies become plain)
/// - `share <element>` (move an element to the scene's shared elements file)
/// - `var <name>=<n> [max=<n>]` / `var <name> none` (set or remove a scene variable)
/// - `input <action>=<key>,<key>…` / `input <action>=` (set an action's keys; with no keys,
///   remove a custom action or reset a built-in one)
/// - `cam <id> ...` / `cam <id> none` (set or remove a game camera)
/// - `ui <id> ...` / `ui <id> none` (set or remove an on-screen interface item)
/// - `scene <name> [mode=2d|3d] [bg=#rrggbb] [music=<file>|none] [vol=V]` (update scene config)
/// - `on <event> -> <action>[, <action>…]` / `on <event> -> none` (set/remove a rule)
pub fn apply_patch(world: &mut World, patch: &str) -> Result<String, MotorError> {
    apply_patch_sharing_in(world, patch, DEFAULT_LIBRARY)
}

/// [`apply_patch`], where `share` uses `library` as the shared elements file of a scene that
/// has none yet.
pub fn apply_patch_sharing_in(
    world: &mut World,
    patch: &str,
    library: &str,
) -> Result<String, MotorError> {
    let mut staged = world.clone();
    let summary = apply_patch_in_place(&mut staged, patch, library)?;
    *world = staged;
    Ok(summary)
}

fn apply_patch_in_place(
    world: &mut World,
    patch: &str,
    library: &str,
) -> Result<String, MotorError> {
    let mut added: usize = 0;
    let mut patched: usize = 0;
    let mut deleted: usize = 0;
    let mut scene_updated = false;
    let mut rules: usize = 0;
    let mut defs: usize = 0;
    let mut vars: usize = 0;
    let mut inputs: usize = 0;
    let mut cams: usize = 0;
    let mut ui: usize = 0;

    for (idx, raw_line) in patch.lines().enumerate() {
        let line_num = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let tokens = tokenize_line(trimmed).map_err(|msg| MotorError::InvalidPatch {
            line: line_num,
            msg,
        })?;
        if tokens.is_empty() {
            continue;
        }

        match tokens[0].as_str() {
            "e" => {
                let entity = parse_entity_tokens(&tokens[1..], &world.elements).map_err(|msg| {
                    MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    }
                })?;
                if world.get_entity(&entity.id).is_some() {
                    return Err(MotorError::DuplicateEntity(entity.id));
                }
                world.entities.push(entity);
                added += 1;
            }
            "var" => {
                let line =
                    parse_var_tokens(&tokens[1..]).map_err(|msg| MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    })?;
                match line {
                    VarLine::Set(var) => match world.vars.iter_mut().find(|v| v.name == var.name) {
                        Some(slot) => *slot = var,
                        None => world.vars.push(var),
                    },
                    VarLine::Remove(name) => {
                        let before = world.vars.len();
                        world.vars.retain(|v| v.name != name);
                        if world.vars.len() == before {
                            return Err(MotorError::InvalidPatch {
                                line: line_num,
                                msg: format!("variable '{name}' does not exist"),
                            });
                        }
                    }
                }
                vars += 1;
            }
            "input" => {
                let binding =
                    parse_input_tokens(&tokens[1..]).map_err(|msg| MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    })?;
                apply_input(world, binding).map_err(|msg| MotorError::InvalidPatch {
                    line: line_num,
                    msg,
                })?;
                inputs += 1;
            }
            "cam" => {
                let line =
                    parse_cam_tokens(&tokens[1..]).map_err(|msg| MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    })?;
                apply_cam(world, line).map_err(|msg| MotorError::InvalidPatch {
                    line: line_num,
                    msg,
                })?;
                cams += 1;
            }
            "ui" => {
                let line =
                    parse_ui_tokens(&tokens[1..]).map_err(|msg| MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    })?;
                apply_ui(world, line).map_err(|msg| MotorError::InvalidPatch {
                    line: line_num,
                    msg,
                })?;
                ui += 1;
            }
            "def" => {
                let def =
                    parse_def_tokens(&tokens[1..]).map_err(|msg| MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    })?;
                upsert_element(world, def).map_err(|msg| MotorError::InvalidPatch {
                    line: line_num,
                    msg,
                })?;
                defs += 1;
            }
            "share" => {
                let [name] = &tokens[1..] else {
                    return Err(MotorError::InvalidPatch {
                        line: line_num,
                        msg: "share requires 'share <element>'".to_string(),
                    });
                };
                share_element(world, name, library)?;
                defs += 1;
            }
            "p" => {
                apply_entity_patch(world, &tokens[1..], line_num)?;
                patched += 1;
            }
            "d" => {
                if tokens.len() != 2 {
                    return Err(MotorError::InvalidPatch {
                        line: line_num,
                        msg: "delete requires 'd <id>'".to_string(),
                    });
                }
                let id = &tokens[1];
                if let Some(name) = id.strip_prefix(':') {
                    delete_element(world, name)?;
                    defs += 1;
                    continue;
                }
                let pos = world
                    .entities
                    .iter()
                    .position(|e| e.id == *id)
                    .ok_or_else(|| MotorError::EntityNotFound(id.clone()))?;
                world.entities.remove(pos);
                deleted += 1;
            }
            "scene" => {
                parse_scene_tokens(&tokens[1..], &mut world.config).map_err(|msg| {
                    MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    }
                })?;
                scene_updated = true;
            }
            "on" => {
                let (event, actions) =
                    parse_rule(&tokens[1..]).map_err(|msg| MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    })?;
                match actions {
                    Some(actions) => world.set_rule(Rule { event, actions }),
                    None => world.rules.retain(|r| r.event != event),
                }
                rules += 1;
            }
            other => {
                return Err(MotorError::UnknownCommand(other.to_string()));
            }
        }
    }

    validate_cams(world).map_err(MotorError::RuleError)?;
    validate_rules(world).map_err(MotorError::RuleError)?;
    validate_ui(world).map_err(MotorError::RuleError)?;

    let mut summary = Vec::new();
    if added > 0 {
        summary.push(format!("+{added}"));
    }
    if patched > 0 {
        summary.push(format!("~{patched}"));
    }
    if deleted > 0 {
        summary.push(format!("-{deleted}"));
    }
    if scene_updated {
        summary.push("scene".to_string());
    }
    if rules > 0 {
        summary.push(format!("rules:{rules}"));
    }
    if defs > 0 {
        summary.push(format!("defs:{defs}"));
    }
    if vars > 0 {
        summary.push(format!("vars:{vars}"));
    }
    if inputs > 0 {
        summary.push(format!("inputs:{inputs}"));
    }
    if cams > 0 {
        summary.push(format!("cams:{cams}"));
    }
    if ui > 0 {
        summary.push(format!("ui:{ui}"));
    }

    if summary.is_empty() {
        Ok("ok: no-op".to_string())
    } else {
        Ok(format!("ok: {}", summary.join(" ")))
    }
}

/// Moves an element into the scene's shared elements file (`file` if the scene has
/// none yet). Shared elements stay first, in order, so the scene reloads the same.
fn share_element(world: &mut World, name: &str, file: &str) -> Result<(), MotorError> {
    let idx = world
        .elements
        .iter()
        .position(|d| d.name == name)
        .ok_or_else(|| MotorError::ElementNotFound(name.to_string()))?;
    let library = world.library.get_or_insert_with(|| Library {
        file: file.to_string(),
        removed: Vec::new(),
        new: true,
    });
    library.removed.retain(|n| n != name);
    if world.elements[idx].shared {
        return Ok(());
    }
    let mut def = world.elements.remove(idx);
    def.shared = true;
    let end = world.elements.iter().take_while(|d| d.shared).count();
    world.elements.insert(end, def);
    Ok(())
}

/// Adds `def`, or replaces the element with the same name and rebases its copies. A shared
/// element stays shared.
fn upsert_element(world: &mut World, mut def: ElementDef) -> Result<(), String> {
    let Some(idx) = world.elements.iter().position(|d| d.name == def.name) else {
        world.elements.push(def);
        return Ok(());
    };
    def.shared = world.elements[idx].shared;
    let old = std::mem::replace(&mut world.elements[idx], def.clone());
    for e in world
        .entities
        .iter_mut()
        .filter(|e| e.element.as_deref() == Some(def.name.as_str()))
    {
        rebase(e, &old, &def)?;
    }
    Ok(())
}

/// Removes an element; its copies keep their current look as plain entities.
fn delete_element(world: &mut World, name: &str) -> Result<(), MotorError> {
    let idx = world
        .elements
        .iter()
        .position(|d| d.name == name)
        .ok_or_else(|| MotorError::ElementNotFound(name.to_string()))?;
    let removed = world.elements.remove(idx);
    if let (true, Some(lib)) = (removed.shared, world.library.as_mut()) {
        lib.removed.push(name.to_string());
    }
    for e in &mut world.entities {
        if e.element.as_deref() == Some(name) {
            e.element = None;
        }
    }
    Ok(())
}

pub(crate) fn apply_entity_patch(
    world: &mut World,
    tokens: &[String],
    line_num: usize,
) -> Result<(), MotorError> {
    if tokens.is_empty() {
        return Err(MotorError::InvalidPatch {
            line: line_num,
            msg: "patch requires 'p <id> ...'".to_string(),
        });
    }

    let id = &tokens[0];
    let link = tokens[1..]
        .iter()
        .find_map(|t| t.strip_prefix(':'))
        .map(|name| {
            world
                .element(name)
                .cloned()
                .ok_or_else(|| MotorError::ElementNotFound(name.to_string()))
        })
        .transpose()?;
    let entity = world
        .get_entity_mut(id)
        .ok_or_else(|| MotorError::EntityNotFound(id.clone()))?;

    for tok in &tokens[1..] {
        if tok.starts_with(':') {
            if let Some(def) = &link {
                def.apply_to(entity);
            }
        } else if let Some(inner) = strip_func(tok, "at") {
            entity.transform.pos = parse_pos(inner).map_err(|msg| MotorError::InvalidPatch {
                line: line_num,
                msg,
            })?;
            entity.spawn = entity.transform.pos;
        } else if let Some(inner) = strip_func(tok, "rot") {
            entity.transform.rot = parse_vec3(inner).map_err(|msg| MotorError::InvalidPatch {
                line: line_num,
                msg,
            })?;
        } else if let Some(inner) = strip_func(tok, "col") {
            entity.color = parse_hex_color(inner)?;
        } else if let Some(v_str) = tok.strip_prefix("v=") {
            let speed = parse_f32(v_str).map_err(|msg| MotorError::InvalidPatch {
                line: line_num,
                msg,
            })?;
            let mut updated = false;
            if let Some(patrol) = &mut entity.patrol {
                patrol.speed = speed;
                updated = true;
            }
            if let Some(ctrl) = &mut entity.controller {
                ctrl.speed = speed;
                updated = true;
            }
            if !updated {
                return Err(MotorError::InvalidPatch {
                    line: line_num,
                    msg: format!("entity '{id}' has no patrol or controller for 'v={v_str}'"),
                });
            }
        } else if apply_look_token(entity, tok).map_err(|msg| MotorError::InvalidPatch {
            line: line_num,
            msg,
        })? {
        } else {
            return Err(MotorError::InvalidPatch {
                line: line_num,
                msg: format!("unknown patch token '{tok}'"),
            });
        }
    }

    Ok(())
}
