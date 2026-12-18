use glam::Vec3;

use crate::dsl::{
    apply_add_component, parse_entity_tokens, parse_f32, parse_hex_color, parse_pos,
    parse_rule_tokens, parse_scene_tokens, parse_shape, parse_vec3, strip_func, tokenize_line,
};
use crate::error::MotorError;
use crate::types::{Rule, World};

/// Applies a single-line or multi-line patch to `world` atomically: either every line
/// applies, or `world` is left untouched and the first error is returned.
///
/// Supported commands:
/// - `e <id> ...` (add entity)
/// - `p <id> ...` (patch existing entity, incl. `@shape(...)` to change its shape)
/// - `d <id>` (delete entity)
/// - `scene <name> [mode=2d|3d] [bg=#rrggbb]` (update scene config)
/// - `on <goal|hazard|oob> -> <win|lose|respawn|none>` (set/remove gameplay rule)
pub fn apply_patch(world: &mut World, patch: &str) -> Result<String, MotorError> {
    let mut staged = world.clone();
    let summary = apply_patch_in_place(&mut staged, patch)?;
    *world = staged;
    Ok(summary)
}

fn apply_patch_in_place(world: &mut World, patch: &str) -> Result<String, MotorError> {
    let mut added: usize = 0;
    let mut patched: usize = 0;
    let mut deleted: usize = 0;
    let mut scene_updated = false;
    let mut rules: usize = 0;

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
                let entity =
                    parse_entity_tokens(&tokens[1..]).map_err(|msg| MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    })?;
                if world.get_entity(&entity.id).is_some() {
                    return Err(MotorError::DuplicateEntity(entity.id));
                }
                world.entities.push(entity);
                added += 1;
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
                let (event, action) =
                    parse_rule_tokens(&tokens[1..]).map_err(|msg| MotorError::InvalidPatch {
                        line: line_num,
                        msg,
                    })?;
                match action {
                    Some(action) => world.set_rule(Rule { event, action }),
                    None => world.rules.retain(|r| r.event != event),
                }
                rules += 1;
            }
            other => {
                return Err(MotorError::UnknownCommand(other.to_string()));
            }
        }
    }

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

    if summary.is_empty() {
        Ok("ok: no-op".to_string())
    } else {
        Ok(format!("ok: {}", summary.join(" ")))
    }
}

fn apply_entity_patch(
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
    let entity = world
        .get_entity_mut(id)
        .ok_or_else(|| MotorError::EntityNotFound(id.clone()))?;

    for tok in &tokens[1..] {
        if tok.starts_with('@') {
            entity.shape = parse_shape(tok).map_err(|msg| MotorError::InvalidPatch {
                line: line_num,
                msg,
            })?;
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
        } else if let Some(comp) = tok.strip_prefix('+') {
            apply_add_component(
                comp,
                &mut entity.physics,
                &mut entity.patrol,
                &mut entity.controller,
                &mut entity.tags,
            )
            .map_err(|msg| MotorError::InvalidPatch {
                line: line_num,
                msg,
            })?;
        } else if let Some(comp) = tok.strip_prefix('-') {
            if comp.is_empty() {
                return Err(MotorError::InvalidPatch {
                    line: line_num,
                    msg: "empty '-' component".to_string(),
                });
            }
            match comp {
                "static" => entity.physics.is_static = false,
                "dyn" => {
                    entity.physics.is_dynamic = false;
                    entity.physics.velocity = Vec3::ZERO;
                    entity.physics.grounded = false;
                }
                "col" => entity.physics.has_collider = false,
                "ctrl_basic" => entity.controller = None,
                "patrol" => entity.patrol = None,
                tag => entity.tags.retain(|t| t != tag),
            }
        } else {
            return Err(MotorError::InvalidPatch {
                line: line_num,
                msg: format!("unknown patch token '{tok}'"),
            });
        }
    }

    Ok(())
}
