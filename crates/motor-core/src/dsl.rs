use std::collections::HashSet;

use glam::{Vec2, Vec3};

use crate::assets::{validate_asset_path, validate_model_path, validate_sound_path};
use crate::camera::{format_cam, parse_cam_tokens, validate_cams, CamLine};
use crate::element::{override_tokens, validate_element_name};
use crate::error::MotorError;
use crate::input::{format_input, parse_input_tokens};
use crate::library::{parse_library, validate_library_name};
use crate::logic::{
    format_rule, format_var, parse_rule, parse_var_tokens, validate_rules, VarLine,
};
use crate::types::{
    BasicController, ElementDef, Entity, Health, Library, ModelFit, ModelRef, Patrol, Rule,
    SceneConfig, SceneMode, Sfx, Shape, Sound, Sprite, World,
};
use crate::ui::{format_ui, parse_ui_tokens, validate_ui, UiLine};

/// Parses an Orbit Engine DSL v0.1 string into a `World`. A `use` line fails: reading the
/// shared elements file needs the scene's folder (see [`parse_dsl_with`]).
pub fn parse_dsl(input: &str) -> Result<World, MotorError> {
    parse_dsl_with(input, &mut |_| {
        Err("use needs the scene's folder".to_string())
    })
}

/// Parses a scene, reading the file named on its `use` line (if any) with `resolve`.
pub fn parse_dsl_with(
    input: &str,
    resolve: &mut dyn FnMut(&str) -> Result<String, String>,
) -> Result<World, MotorError> {
    let mut world = World::new();
    let mut ids: HashSet<String> = HashSet::new();
    // A local `def` or an `e` line was seen: `use` must come before them.
    let mut seen_local = false;

    for (idx, raw_line) in input.lines().enumerate() {
        let line_num = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let tokens = tokenize_line(trimmed).map_err(|msg| MotorError::ParseError {
            line: line_num,
            msg,
        })?;
        if tokens.is_empty() {
            continue;
        }

        match tokens[0].as_str() {
            "scene" => {
                parse_scene_tokens(&tokens[1..], &mut world.config).map_err(|msg| {
                    MotorError::ParseError {
                        line: line_num,
                        msg,
                    }
                })?;
            }
            "var" => {
                let line =
                    parse_var_tokens(&tokens[1..]).map_err(|msg| MotorError::ParseError {
                        line: line_num,
                        msg,
                    })?;
                let VarLine::Set(var) = line else {
                    return Err(MotorError::ParseError {
                        line: line_num,
                        msg: "'var <name> none' only works in patches".to_string(),
                    });
                };
                if world.var(&var.name).is_some() {
                    return Err(MotorError::ParseError {
                        line: line_num,
                        msg: format!("variable '{}' declared twice", var.name),
                    });
                }
                world.vars.push(var);
            }
            "input" => {
                let binding =
                    parse_input_tokens(&tokens[1..]).map_err(|msg| MotorError::ParseError {
                        line: line_num,
                        msg,
                    })?;
                let fail = |msg: String| MotorError::ParseError {
                    line: line_num,
                    msg,
                };
                if binding.keys.is_empty() {
                    return Err(fail(format!(
                        "input {} needs at least one key ('{}=' only works in patches)",
                        binding.action, binding.action
                    )));
                }
                if world.inputs.iter().any(|b| b.action == binding.action) {
                    return Err(fail(format!("input '{}' declared twice", binding.action)));
                }
                world.inputs.push(binding);
            }
            "cam" => {
                let line =
                    parse_cam_tokens(&tokens[1..]).map_err(|msg| MotorError::ParseError {
                        line: line_num,
                        msg,
                    })?;
                let CamLine::Set(cam) = line else {
                    return Err(MotorError::ParseError {
                        line: line_num,
                        msg: "'cam <id> none' only works in patches".to_string(),
                    });
                };
                if world.cam(&cam.id).is_some() {
                    return Err(MotorError::ParseError {
                        line: line_num,
                        msg: format!("camera '{}' declared twice", cam.id),
                    });
                }
                world.cams.push(cam);
            }
            "ui" => {
                let line = parse_ui_tokens(&tokens[1..]).map_err(|msg| MotorError::ParseError {
                    line: line_num,
                    msg,
                })?;
                let item = match line {
                    UiLine::Set(item) => item,
                    UiLine::Remove(id) => {
                        return Err(MotorError::ParseError {
                            line: line_num,
                            msg: format!("ui '{id}': 'ui <id> none' only works in patches"),
                        });
                    }
                };
                if world.ui(&item.id).is_some() {
                    return Err(MotorError::ParseError {
                        line: line_num,
                        msg: format!("ui '{}': declared twice", item.id),
                    });
                }
                world.ui.push(item);
            }
            "use" => {
                if seen_local {
                    return Err(MotorError::ParseError {
                        line: line_num,
                        msg: "use must come before 'def' and 'e' lines".to_string(),
                    });
                }
                parse_use(&tokens[1..], &mut world, resolve).map_err(|msg| {
                    MotorError::ParseError {
                        line: line_num,
                        msg,
                    }
                })?;
            }
            "def" => {
                seen_local = true;
                let def = parse_def_tokens(&tokens[1..]).map_err(|msg| MotorError::ParseError {
                    line: line_num,
                    msg,
                })?;
                if let Some(old) = world.element(&def.name) {
                    let msg = match (&world.library, old.shared) {
                        (Some(lib), true) => {
                            format!("element '{}' is already in {}", def.name, lib.file)
                        }
                        _ => format!("element '{}' defined twice", def.name),
                    };
                    return Err(MotorError::ParseError {
                        line: line_num,
                        msg,
                    });
                }
                world.elements.push(def);
            }
            "e" => {
                seen_local = true;
                let entity = parse_entity_tokens(&tokens[1..], &world.elements).map_err(|msg| {
                    MotorError::ParseError {
                        line: line_num,
                        msg,
                    }
                })?;
                if !ids.insert(entity.id.clone()) {
                    return Err(MotorError::DuplicateEntity(entity.id));
                }
                world.entities.push(entity);
            }
            "on" => {
                let (event, actions) =
                    parse_rule(&tokens[1..]).map_err(|msg| MotorError::ParseError {
                        line: line_num,
                        msg,
                    })?;
                match actions {
                    Some(actions) => world.set_rule(Rule { event, actions }),
                    None => world.rules.retain(|r| r.event != event),
                }
            }
            other => {
                return Err(MotorError::ParseError {
                    line: line_num,
                    msg: format!(
                        "unexpected keyword '{other}', expected 'scene', 'use', 'var', 'input', 'cam', 'ui', 'def', 'e' or 'on'"
                    ),
                });
            }
        }
    }

    validate_cams(&world).map_err(MotorError::RuleError)?;
    validate_rules(&world).map_err(MotorError::RuleError)?;
    validate_ui(&world).map_err(MotorError::RuleError)?;
    Ok(world)
}

/// Handles `use <file>.dsl [names…]` (tokens after `use`): loads the shared elements. The
/// optional names (written by the agents' view) must all be in the file.
fn parse_use(
    tokens: &[String],
    world: &mut World,
    resolve: &mut dyn FnMut(&str) -> Result<String, String>,
) -> Result<(), String> {
    if world.library.is_some() {
        return Err("'use' can only appear once".to_string());
    }
    let file = tokens
        .first()
        .ok_or_else(|| "use requires '<file>.dsl'".to_string())?;
    validate_library_name(file)?;
    let text = resolve(file)?;
    for def in parse_library(file, &text)? {
        if world.element(&def.name).is_some() {
            return Err(format!("element '{}' defined twice in {file}", def.name));
        }
        world.elements.push(def);
    }
    for name in &tokens[1..] {
        if !world.element(name).is_some_and(|d| d.shared) {
            return Err(format!("'{name}' is not in {file}"));
        }
    }
    world.library = Some(Library {
        file: file.clone(),
        removed: Vec::new(),
        new: false,
    });
    Ok(())
}

/// Serializes the `World` as its scene file: shared elements stay in their own file (see
/// [`crate::library::serialize_library`]) and only the `use` line names it.
pub fn serialize_dsl(world: &World) -> String {
    serialize(world, None, false)
}

/// Serializes the `World` for reading (agents' `get_dsl_slice`), optionally filtering entities
/// whose `id` or `tags` contain `filter`. Always includes the `scene` header. Unlike the
/// scene file it shows every element; the unfiltered `use` line names the shared ones.
pub fn serialize_dsl_filtered(world: &World, filter: Option<&str>) -> String {
    serialize(world, filter, true)
}

fn serialize(world: &World, filter: Option<&str>, view: bool) -> String {
    let mut lines = Vec::new();
    let mode_str = match world.config.mode {
        SceneMode::D2 => "2d",
        SceneMode::D3 => "3d",
    };
    let mut scene = format!(
        "scene {} mode={} bg={}",
        world.config.name,
        mode_str,
        format_hex_color(world.config.bg)
    );
    if let Some(music) = &world.config.music {
        scene.push_str(&format!(" music={}", format_sound(music)));
    }
    lines.push(scene);
    if let (Some(lib), None) = (&world.library, filter) {
        let mut line = format!("use {}", lib.file);
        if view {
            for def in world.elements.iter().filter(|d| d.shared) {
                line.push(' ');
                line.push_str(&def.name);
            }
        }
        lines.push(line);
    }
    if filter.is_none() {
        lines.extend(world.vars.iter().map(format_var));
        lines.extend(world.inputs.iter().map(format_input));
        lines.extend(world.cams.iter().map(format_cam));
        lines.extend(world.ui.iter().map(format_ui));
    }

    let entities: Vec<&Entity> = world
        .entities
        .iter()
        .filter(|e| match filter {
            None => true,
            Some(f) => {
                e.id.contains(f)
                    || e.tags.iter().any(|t| t.contains(f))
                    || e.element.as_deref().is_some_and(|n| n.contains(f))
            }
        })
        .collect();

    for def in &world.elements {
        let used = entities
            .iter()
            .any(|e| e.element.as_deref() == Some(def.name.as_str()));
        if def.shared && !view {
            continue;
        }
        if filter.is_none() || used {
            lines.push(format_def(def));
        }
    }
    for entity in entities {
        lines.push(format_entity(entity, world));
    }

    if filter.is_none() {
        lines.extend(world.rules.iter().map(format_rule));
    }

    lines.join("\n")
}

/// Splits a DSL line into tokens, keeping parenthesized expressions together.
pub(crate) fn tokenize_line(line: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth: usize = 0;

    for ch in line.chars() {
        match ch {
            '(' => {
                depth += 1;
                current.push(ch);
            }
            ')' => {
                if depth == 0 {
                    return Err("unexpected ')'".to_string());
                }
                depth -= 1;
                current.push(ch);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }

    if depth != 0 {
        return Err("unclosed '('".to_string());
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    Ok(tokens)
}

/// Updates `SceneConfig` from `scene` command arguments (`<name> [mode=2d|3d] [bg=#rrggbb]
/// [music=<file>|none] [vol=V]`).
pub(crate) fn parse_scene_tokens(
    tokens: &[String],
    config: &mut SceneConfig,
) -> Result<(), String> {
    if tokens.is_empty() {
        return Err("scene requires a name".to_string());
    }

    let mut idx = 0;
    if !tokens[0].contains('=') {
        config.name = tokens[0].clone();
        idx = 1;
    }

    let mut vol = None;
    for tok in &tokens[idx..] {
        if let Some(mode_val) = tok.strip_prefix("mode=") {
            config.mode = match mode_val {
                "2d" => SceneMode::D2,
                "3d" => SceneMode::D3,
                _ => return Err(format!("invalid mode '{mode_val}', expected 2d or 3d")),
            };
        } else if let Some(bg_val) = tok.strip_prefix("bg=") {
            config.bg = parse_hex_color(bg_val).map_err(|e| e.to_string())?;
        } else if let Some(file) = tok.strip_prefix("music=") {
            config.music = match file {
                "none" => None,
                _ => Some(parse_sound(file)?),
            };
        } else if let Some(v) = tok.strip_prefix("vol=") {
            vol = Some(parse_vol(v)?);
        } else {
            return Err(format!("unknown scene option '{tok}'"));
        }
    }
    if let Some(vol) = vol {
        config.music.as_mut().ok_or("vol needs music=<file>")?.vol = vol;
    }

    Ok(())
}

/// Parses an `e <id> @<shape>(...) ...` or `e <id> :<element> ...` entity declaration
/// (tokens after `e`). `elements` are the elements defined so far.
pub(crate) fn parse_entity_tokens(
    tokens: &[String],
    elements: &[ElementDef],
) -> Result<Entity, String> {
    if tokens.len() < 2 {
        return Err("entity requires '<id> @<shape>(...)' or '<id> :<element>'".to_string());
    }

    let id = tokens[0].clone();
    let mut links = tokens[1..].iter().filter_map(|t| t.strip_prefix(':'));
    let link = links.next();
    if links.next().is_some() {
        return Err(format!("entity '{id}' can copy only one element"));
    }
    let (mut entity, mut has_shape) = match link {
        Some(name) => {
            let def = elements
                .iter()
                .find(|d| d.name == name)
                .ok_or_else(|| format!("unknown element '{name}' (define it with 'def' first)"))?;
            (def.instantiate(&id, Vec3::ZERO), true)
        }
        None => (
            Entity::new(id.clone(), Shape::Box { size: Vec3::ONE }, Vec3::ZERO),
            false,
        ),
    };

    for tok in &tokens[1..] {
        if tok.starts_with(':') {
            continue;
        } else if let Some(inner) = strip_func(tok, "at") {
            entity.transform.pos = parse_pos(inner)?;
        } else if let Some(inner) = strip_func(tok, "rot") {
            entity.transform.rot = parse_vec3(inner)?;
        } else if apply_look_token(&mut entity, tok)? {
            has_shape |= tok.starts_with('@');
        } else {
            return Err(format!("unexpected entity token '{tok}'"));
        }
    }

    if !has_shape {
        return Err(format!("entity '{id}' is missing @<shape>(...)"));
    }
    entity.spawn = entity.transform.pos;
    Ok(entity)
}

/// Parses `def <name> @<shape>(...) [col(..)] [img(..)] [+components/tags]` (tokens after `def`).
pub(crate) fn parse_def_tokens(tokens: &[String]) -> Result<ElementDef, String> {
    let Some(name) = tokens.first() else {
        return Err("def requires '<name> @<shape>(...)'".to_string());
    };
    validate_element_name(name)?;
    let mut proto = Entity::new(name.clone(), Shape::Box { size: Vec3::ONE }, Vec3::ZERO);
    let mut has_shape = false;
    for tok in &tokens[1..] {
        let per_entity = if strip_func(tok, "at").is_some() {
            Some("at")
        } else if strip_func(tok, "rot").is_some() {
            Some("rot")
        } else if tok.starts_with("+patrol(") {
            Some("+patrol")
        } else {
            None
        };
        if let Some(what) = per_entity {
            return Err(format!(
                "'{what}' is per entity: put it on the 'e' line, not in 'def'"
            ));
        }
        if tok.starts_with('-') {
            return Err(format!("'def' has nothing to remove: drop '{tok}'"));
        }
        if tok.starts_with(':') {
            return Err(format!("'def' cannot copy another element ('{tok}')"));
        }
        if apply_look_token(&mut proto, tok)? {
            has_shape |= tok.starts_with('@');
        } else {
            return Err(format!("unexpected def token '{tok}'"));
        }
    }
    if !has_shape {
        return Err(format!("element '{name}' is missing @<shape>(...)"));
    }
    Ok(ElementDef::from_entity(name.clone(), &proto))
}

/// Formats an element as its `def` line.
pub fn format_def(def: &ElementDef) -> String {
    let mut parts = vec![
        "def".to_string(),
        def.name.clone(),
        format_shape(&def.shape),
    ];
    let hex = format_hex_color(def.color);
    if hex != "#cccccc" {
        parts.push(format!("col({hex})"));
    }
    if let Some(sprite) = &def.sprite {
        parts.push(format_sprite(sprite));
    }
    if let Some(model) = &def.model {
        parts.push(format_model(model));
    }
    parts.extend(def.sfx.as_ref().map(format_sfx));
    for (on, comp) in [
        (def.is_static, "+static"),
        (def.is_dynamic, "+dyn"),
        (def.has_collider, "+col"),
        (def.controller, "+ctrl_basic"),
    ] {
        if on {
            parts.push(comp.to_string());
        }
    }
    parts.extend(def.hp.map(format_hp));
    parts.extend(def.tags.iter().map(|t| format!("+{t}")));
    parts.join(" ")
}

/// Applies a look/behavior token shared by `e`, `p` and element copies: `@shape(..)`,
/// `col(..)`, `img(..)`, `mdl(..)`, `sfx(..)`, `+component`/`+tag` and `-component`/`-tag`.
/// Returns `Ok(false)` when `tok` is not one of those (the caller handles it).
pub(crate) fn apply_look_token(e: &mut Entity, tok: &str) -> Result<bool, String> {
    if tok.starts_with('@') {
        e.shape = parse_shape(tok)?;
    } else if let Some(inner) = strip_func(tok, "col") {
        e.color = parse_hex_color(inner).map_err(|err| err.to_string())?;
    } else if let Some(inner) = strip_func(tok, "img") {
        e.sprite = Some(parse_sprite(inner)?);
    } else if tok == "-img" {
        e.sprite = None;
    } else if let Some(inner) = strip_func(tok, "mdl") {
        e.model = Some(parse_model(inner)?);
    } else if tok == "-mdl" {
        e.model = None;
    } else if let Some(inner) = strip_func(tok, "sfx") {
        e.sfx = Some(parse_sfx(inner)?);
    } else if let Some(comp) = tok.strip_prefix('+') {
        apply_add_component(comp, e)?;
    } else if let Some(comp) = tok.strip_prefix('-') {
        apply_remove_component(e, comp)?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

/// `-<component>` / `-<tag>`: removes a component or tag.
pub(crate) fn apply_remove_component(e: &mut Entity, comp: &str) -> Result<(), String> {
    match comp {
        "" => return Err("empty '-' component".to_string()),
        "static" => e.physics.is_static = false,
        "dyn" => {
            e.physics.is_dynamic = false;
            e.physics.velocity = Vec3::ZERO;
            e.physics.grounded = false;
        }
        "col" => e.physics.has_collider = false,
        "ctrl_basic" => e.controller = None,
        "patrol" => e.patrol = None,
        "hp" => e.hp = None,
        "img" => e.sprite = None,
        "mdl" => e.model = None,
        "sfx" => e.sfx = None,
        tag => e.tags.retain(|t| t != tag),
    }
    Ok(())
}

/// Parses the inside of `img(<file> [frames=N] [fps=F] [tile[=W]] [parallax=F])`.
pub(crate) fn parse_sprite(inner: &str) -> Result<Sprite, String> {
    let mut parts = inner.split_whitespace();
    let file = parts.next().unwrap_or("");
    validate_asset_path(file)?;
    let mut sprite = Sprite::still(file);
    for part in parts {
        if let Some(v) = part.strip_prefix("frames=") {
            sprite.frames = v
                .parse::<u32>()
                .ok()
                .filter(|n| *n >= 1)
                .ok_or_else(|| format!("frames must be a whole number >= 1, got '{v}'"))?;
        } else if let Some(v) = part.strip_prefix("fps=") {
            let fps = parse_f32(v)?;
            if fps <= 0.0 {
                return Err(format!("fps must be > 0, got '{v}'"));
            }
            sprite.fps = fps;
        } else if part == "tile" {
            sprite.tile = 1.0;
        } else if let Some(v) = part.strip_prefix("tile=") {
            sprite.tile = parse_f32(v)
                .ok()
                .filter(|w| *w > 0.0)
                .ok_or_else(|| format!("tile must be a size > 0, got '{v}'"))?;
        } else if let Some(v) = part.strip_prefix("parallax=") {
            sprite.parallax = parse_f32(v)
                .ok()
                .filter(|p| (0.0..=2.0).contains(p))
                .ok_or_else(|| format!("parallax must be a number from 0 to 2, got '{v}'"))?;
        } else {
            return Err(format!(
                "unknown img option '{part}', expected frames=<n>, fps=<n>, tile, tile=<n> or parallax=<n>"
            ));
        }
    }
    Ok(sprite)
}

/// Parses the inside of `mdl(<file>.glb [fit=contain|stretch|none])`.
pub(crate) fn parse_model(inner: &str) -> Result<ModelRef, String> {
    let mut parts = inner.split_whitespace();
    let file = parts.next().unwrap_or("");
    validate_model_path(file)?;
    let mut model = ModelRef::new(file);
    for part in parts {
        model.fit = match part.strip_prefix("fit=") {
            Some("contain") => ModelFit::Contain,
            Some("stretch") => ModelFit::Stretch,
            Some("none") => ModelFit::None,
            _ => {
                return Err(format!(
                    "unknown mdl option '{part}', expected fit=contain, fit=stretch or fit=none"
                ))
            }
        };
    }
    Ok(model)
}

/// Parses a volume: a number from 0 to 1.
pub(crate) fn parse_vol(v: &str) -> Result<f32, String> {
    parse_f32(v)
        .ok()
        .filter(|v| (0.0..=1.0).contains(v))
        .ok_or_else(|| format!("vol must be a number from 0 to 1, got '{v}'"))
}

/// Parses the inside of `sound(<file> [vol=V])`.
pub(crate) fn parse_sound(inner: &str) -> Result<Sound, String> {
    let mut parts = inner.split_whitespace();
    let file = parts.next().unwrap_or("");
    validate_sound_path(file)?;
    let vol = match (parts.next(), parts.next()) {
        (None, _) => 1.0,
        (Some(v), None) if v.starts_with("vol=") => parse_vol(&v["vol=".len()..])?,
        _ => return Err("sound(...) needs '<file> [vol=<0..1>]'".to_string()),
    };
    Ok(Sound {
        file: file.to_string(),
        vol,
    })
}

/// Formats a sound as written after `music=` and inside `sound(...)`: `a.ogg` or `a.ogg vol=0.5`.
pub fn format_sound(s: &Sound) -> String {
    match fmt_f32(s.vol).as_str() {
        "1" => s.file.clone(),
        vol => format!("{} vol={vol}", s.file),
    }
}

/// Parses the inside of `sfx([jump=<file>] [land=<file>] [hurt=<file>] [vol=V])`.
pub(crate) fn parse_sfx(inner: &str) -> Result<Sfx, String> {
    const USAGE: &str =
        "sfx(...) needs jump=<file>, land=<file> or hurt=<file> (once each), and may add vol=<0..1>";
    let mut sfx = Sfx {
        jump: None,
        land: None,
        hurt: None,
        vol: 1.0,
    };
    for part in inner.split_whitespace() {
        let (key, value) = part.split_once('=').ok_or(USAGE)?;
        let slot = match key {
            "vol" => {
                sfx.vol = parse_vol(value)?;
                continue;
            }
            "jump" => &mut sfx.jump,
            "land" => &mut sfx.land,
            "hurt" => &mut sfx.hurt,
            _ => return Err(USAGE.to_string()),
        };
        validate_sound_path(value)?;
        if slot.replace(value.to_string()).is_some() {
            return Err(USAGE.to_string());
        }
    }
    if sfx.jump.is_none() && sfx.land.is_none() && sfx.hurt.is_none() {
        return Err(USAGE.to_string());
    }
    Ok(sfx)
}

/// Formats an entity's sounds as their DSL token: `sfx(jump=a.wav hurt=b.wav vol=0.8)`.
pub fn format_sfx(s: &Sfx) -> String {
    let mut parts: Vec<String> = [("jump", &s.jump), ("land", &s.land), ("hurt", &s.hurt)]
        .into_iter()
        .filter_map(|(key, file)| Some(format!("{key}={}", file.as_ref()?)))
        .collect();
    let vol = fmt_f32(s.vol);
    if vol != "1" {
        parts.push(format!("vol={vol}"));
    }
    format!("sfx({})", parts.join(" "))
}

/// Formats a model as its DSL token: `mdl(a.glb)` or `mdl(a.glb fit=stretch)`.
pub fn format_model(m: &ModelRef) -> String {
    match m.fit {
        ModelFit::Contain => format!("mdl({})", m.file),
        ModelFit::Stretch => format!("mdl({} fit=stretch)", m.file),
        ModelFit::None => format!("mdl({} fit=none)", m.file),
    }
}

/// Formats a sprite as its DSL token, e.g. `img(a.png)`, `img(a.png frames=2 fps=12)` or
/// `img(sky.png tile parallax=0.2)` (defaults omitted; `fps` only with several frames).
pub fn format_sprite(s: &Sprite) -> String {
    let mut out = format!("img({}", s.file);
    if s.frames > 1 {
        out.push_str(&format!(" frames={}", s.frames));
        if (s.fps - Sprite::DEFAULT_FPS).abs() >= 1e-6 {
            out.push_str(&format!(" fps={}", fmt_f32(s.fps)));
        }
    }
    if (s.tile - 1.0).abs() < 1e-6 {
        out.push_str(" tile");
    } else if s.tile > 0.0 {
        out.push_str(&format!(" tile={}", fmt_f32(s.tile)));
    }
    if (s.parallax - 1.0).abs() >= 1e-6 {
        out.push_str(&format!(" parallax={}", fmt_f32(s.parallax)));
    }
    out.push(')');
    out
}

pub(crate) fn apply_add_component(comp: &str, e: &mut Entity) -> Result<(), String> {
    if comp.is_empty() {
        return Err("empty '+' component".to_string());
    }
    let Entity {
        physics,
        patrol,
        controller,
        tags,
        ..
    } = e;
    match comp {
        "static" => physics.is_static = true,
        "dyn" => physics.is_dynamic = true,
        "col" => physics.has_collider = true,
        "ctrl_basic" => {
            if controller.is_none() {
                *controller = Some(BasicController::default());
            }
        }
        _ if comp.starts_with("patrol(") && comp.ends_with(')') => {
            let inner = &comp["patrol(".len()..comp.len() - 1];
            *patrol = Some(parse_patrol(inner)?);
        }
        _ if comp.starts_with("hp(") && comp.ends_with(')') => {
            e.hp = Some(Health::full(parse_hp(&comp["hp(".len()..comp.len() - 1])?));
        }
        tag => {
            if !tags.iter().any(|t| t == tag) {
                tags.push(tag.to_string());
            }
        }
    }
    Ok(())
}

/// Parses the `n` of `+hp(n)`: a whole number >= 1.
fn parse_hp(inner: &str) -> Result<u32, String> {
    inner
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|n| *n >= 1)
        .ok_or_else(|| format!("hp must be a whole number >= 1, got '{inner}'"))
}

/// `+hp(n)`.
pub fn format_hp(max: u32) -> String {
    format!("+hp({max})")
}

pub(crate) fn strip_func<'a>(tok: &'a str, name: &str) -> Option<&'a str> {
    let rest = tok.strip_prefix(name)?;
    let rest = rest.strip_prefix('(')?;
    rest.strip_suffix(')')
}

pub(crate) fn parse_shape(tok: &str) -> Result<Shape, String> {
    if let Some(inner) = strip_func(tok, "@box") {
        let v = parse_vec3(inner)?;
        Ok(Shape::Box { size: v })
    } else if let Some(inner) = strip_func(tok, "@sphere") {
        let r = parse_f32(inner)?;
        Ok(Shape::Sphere { radius: r })
    } else if let Some(inner) = strip_func(tok, "@rect") {
        let v = parse_vec2(inner)?;
        Ok(Shape::Rect { size: v })
    } else if let Some(inner) = strip_func(tok, "@circle") {
        let r = parse_f32(inner)?;
        Ok(Shape::Circle { radius: r })
    } else {
        Err(format!("unknown or malformed shape '{tok}'"))
    }
}

pub(crate) fn parse_f32(s: &str) -> Result<f32, String> {
    let trimmed = s.trim();
    let v: f32 = trimmed
        .parse()
        .map_err(|_| format!("invalid number '{trimmed}'"))?;
    if !v.is_finite() {
        return Err(format!("non-finite number '{trimmed}'"));
    }
    Ok(v)
}

pub(crate) fn parse_vec2(inner: &str) -> Result<Vec2, String> {
    let parts: Vec<&str> = inner.split(',').collect();
    if parts.len() != 2 {
        return Err(format!("expected 2 numbers in '({inner})'"));
    }
    Ok(Vec2::new(parse_f32(parts[0])?, parse_f32(parts[1])?))
}

pub(crate) fn parse_vec3(inner: &str) -> Result<Vec3, String> {
    let parts: Vec<&str> = inner.split(',').collect();
    if parts.len() != 3 {
        return Err(format!("expected 3 numbers in '({inner})'"));
    }
    Ok(Vec3::new(
        parse_f32(parts[0])?,
        parse_f32(parts[1])?,
        parse_f32(parts[2])?,
    ))
}

pub(crate) fn parse_pos(inner: &str) -> Result<Vec3, String> {
    let parts: Vec<&str> = inner.split(',').collect();
    match parts.len() {
        2 => Ok(Vec3::new(parse_f32(parts[0])?, parse_f32(parts[1])?, 0.0)),
        3 => Ok(Vec3::new(
            parse_f32(parts[0])?,
            parse_f32(parts[1])?,
            parse_f32(parts[2])?,
        )),
        _ => Err(format!("expected 2 or 3 coordinates in 'at({inner})'")),
    }
}

pub(crate) fn parse_patrol(inner: &str) -> Result<Patrol, String> {
    let parts: Vec<&str> = inner.split_whitespace().collect();
    if parts.is_empty() || parts.len() > 2 {
        return Err(format!("invalid patrol syntax 'patrol({inner})'"));
    }

    let endpoints: Vec<&str> = parts[0].split("..").collect();
    if endpoints.len() != 2 {
        return Err(format!("patrol requires 'start..end' in 'patrol({inner})'"));
    }

    let start = parse_pos(endpoints[0])?;
    let end = parse_pos(endpoints[1])?;
    let speed = if parts.len() == 2 {
        let v_str = parts[1]
            .strip_prefix("v=")
            .ok_or_else(|| format!("expected 'v=<speed>' in 'patrol({inner})'"))?;
        parse_f32(v_str)?
    } else {
        2.0
    };

    Ok(Patrol {
        start,
        end,
        speed,
        progress: 0.0,
        forward: true,
    })
}

pub(crate) fn parse_hex_color(s: &str) -> Result<[f32; 4], MotorError> {
    let hex = s.trim();
    if !hex.starts_with('#') || hex.len() != 7 {
        return Err(MotorError::InvalidColor(hex.to_string()));
    }
    let r = u8::from_str_radix(&hex[1..3], 16)
        .map_err(|_| MotorError::InvalidColor(hex.to_string()))?;
    let g = u8::from_str_radix(&hex[3..5], 16)
        .map_err(|_| MotorError::InvalidColor(hex.to_string()))?;
    let b = u8::from_str_radix(&hex[5..7], 16)
        .map_err(|_| MotorError::InvalidColor(hex.to_string()))?;
    Ok([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0])
}

/// Formats an RGBA color as `#rrggbb` (alpha dropped).
pub fn format_hex_color(c: [f32; 4]) -> String {
    let r = (c[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Compact number formatting used by the DSL (`1.5`, `2`, no trailing zeros).
pub fn fmt_f32(v: f32) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    let mut s = format!("{v:.4}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        "0".to_string()
    } else {
        s
    }
}

/// Formats a shape as its DSL token, e.g. `@box(1,2,1)` or `@sphere(0.5)`.
pub fn format_shape(shape: &Shape) -> String {
    match *shape {
        Shape::Box { size } => format!(
            "@box({},{},{})",
            fmt_f32(size.x),
            fmt_f32(size.y),
            fmt_f32(size.z)
        ),
        Shape::Sphere { radius } => format!("@sphere({})", fmt_f32(radius)),
        Shape::Rect { size } => format!("@rect({},{})", fmt_f32(size.x), fmt_f32(size.y)),
        Shape::Circle { radius } => format!("@circle({})", fmt_f32(radius)),
    }
}

fn format_position(p: Vec3, mode: SceneMode) -> String {
    if mode == SceneMode::D2 && p.z.abs() < 1e-6 {
        format!("at({},{})", fmt_f32(p.x), fmt_f32(p.y))
    } else {
        format!("at({},{},{})", fmt_f32(p.x), fmt_f32(p.y), fmt_f32(p.z))
    }
}

fn format_rotation(r: Vec3) -> Option<String> {
    (r.length_squared() > 1e-8)
        .then(|| format!("rot({},{},{})", fmt_f32(r.x), fmt_f32(r.y), fmt_f32(r.z)))
}

fn format_patrol(patrol: &Patrol) -> String {
    format!(
        "+patrol({},{},{}..{},{},{} v={})",
        fmt_f32(patrol.start.x),
        fmt_f32(patrol.start.y),
        fmt_f32(patrol.start.z),
        fmt_f32(patrol.end.x),
        fmt_f32(patrol.end.y),
        fmt_f32(patrol.end.z),
        fmt_f32(patrol.speed)
    )
}

pub(crate) fn format_entity(entity: &Entity, world: &World) -> String {
    let mode = world.config.mode;
    if let Some(def) = entity.element.as_deref().and_then(|n| world.element(n)) {
        // A copy: its element, its own placement, then only what differs.
        let mut parts = vec![
            "e".to_string(),
            entity.id.clone(),
            format!(":{}", def.name),
            format_position(entity.transform.pos, mode),
        ];
        parts.extend(format_rotation(entity.transform.rot));
        parts.extend(override_tokens(def, entity));
        parts.extend(entity.patrol.as_ref().map(format_patrol));
        return parts.join(" ");
    }

    let mut parts = Vec::new();
    parts.push("e".to_string());
    parts.push(entity.id.clone());

    let shape_str = format_shape(&entity.shape);
    parts.push(shape_str);

    parts.push(format_position(entity.transform.pos, mode));
    parts.extend(format_rotation(entity.transform.rot));

    let hex = format_hex_color(entity.color);
    if hex != "#cccccc" {
        parts.push(format!("col({hex})"));
    }
    if let Some(sprite) = &entity.sprite {
        parts.push(format_sprite(sprite));
    }
    if let Some(model) = &entity.model {
        parts.push(format_model(model));
    }
    parts.extend(entity.sfx.as_ref().map(format_sfx));

    if entity.physics.is_static {
        parts.push("+static".to_string());
    }
    if entity.physics.is_dynamic {
        parts.push("+dyn".to_string());
    }
    if entity.physics.has_collider {
        parts.push("+col".to_string());
    }
    if entity.controller.is_some() {
        parts.push("+ctrl_basic".to_string());
    }
    parts.extend(entity.hp.map(|h| format_hp(h.max)));
    parts.extend(entity.patrol.as_ref().map(format_patrol));
    for tag in &entity.tags {
        parts.push(format!("+{tag}"));
    }

    parts.join(" ")
}
