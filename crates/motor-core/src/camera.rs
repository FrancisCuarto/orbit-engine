//! Game cameras in the DSL (`cam <id> …`): parsing, formatting, validation and active lookup.

use glam::{Vec2, Vec3};

use crate::dsl::{fmt_f32, parse_f32, parse_pos, parse_vec2, parse_vec3, strip_func};
use crate::logic::plain_id;
use crate::types::{Cam, CamAim, CamFollow, CamLook, SceneMode, World};

const USAGE: &str = "cam requires '<id> follow=<entity>|at(x,y[,z]) [options…]' or '<id> none'";

/// What a `cam` line asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CamLine {
    Set(Cam),
    Remove(String),
}

/// Points closer than this could be written as the same one (the file keeps 4 decimals).
const MIN_GAP: f32 = 1e-3;

pub(crate) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-6
}

pub(crate) fn parse_range_f32(name: &str, v: &str, min: f32, max: f32) -> Result<f32, String> {
    let n = parse_f32(v)?;
    if !(min..=max).contains(&n) {
        return Err(format!("{name} must be from {min} to {max}, got '{v}'"));
    }
    Ok(n)
}

fn parse_range_i32(name: &str, v: &str, min: i32, max: i32) -> Result<i32, String> {
    let n = v
        .parse::<i32>()
        .map_err(|_| format!("{name} must be a whole number from {min} to {max}, got '{v}'"))?;
    if !(min..=max).contains(&n) {
        return Err(format!(
            "{name} must be a whole number from {min} to {max}, got '{v}'"
        ));
    }
    Ok(n)
}

fn parse_bounds(inner: &str) -> Result<(Vec2, Vec2), String> {
    let parts: Vec<&str> = inner.split("..").collect();
    let [a, b] = parts[..] else {
        return Err(format!(
            "bounds requires 'bounds(x1,y1..x2,y2)', got 'bounds({inner})'"
        ));
    };
    let min = parse_vec2(a)?;
    let max = parse_vec2(b)?;
    if (max - min).min_element() < MIN_GAP {
        return Err(format!(
            "bounds min must be smaller than max, got 'bounds({inner})'"
        ));
    }
    Ok((min, max))
}

/// Parses the tokens after `cam`: `<id> follow=<entity>|at(x,y[,z]) [options…]` or `<id> none`.
pub(crate) fn parse_cam_tokens(tokens: &[String]) -> Result<CamLine, String> {
    let Some(raw_id) = tokens.first() else {
        return Err(USAGE.to_string());
    };
    let id = plain_id(raw_id)?;
    let rest = &tokens[1..];
    if rest.is_empty() {
        return Err(USAGE.to_string());
    }
    if rest.len() == 1 && rest[0] == "none" {
        return Ok(CamLine::Remove(id));
    }

    let mut follow: Option<String> = None;
    let mut at: Option<Vec3> = None;
    let mut look: Option<CamLook> = None;
    let mut f = CamFollow::new("");
    // The last option seen that only `follow` cameras take.
    let mut follow_only: Option<&str> = None;
    let mut fov = Cam::DEFAULT_FOV;
    let mut zoom = Cam::DEFAULT_ZOOM;

    for tok in rest {
        if let Some(target) = tok.strip_prefix("follow=") {
            if follow.is_some() {
                return Err(format!("cam '{id}': 'follow' specified twice"));
            }
            follow = Some(plain_id(target)?);
        } else if let Some(inner) = strip_func(tok, "at") {
            if at.is_some() {
                return Err(format!("cam '{id}': 'at' specified twice"));
            }
            at = Some(parse_pos(inner)?);
        } else if let Some(target) = tok.strip_prefix("look=") {
            if look.is_some() {
                return Err(format!("cam '{id}': 'look' specified twice"));
            }
            look = Some(CamLook::Entity(plain_id(target)?));
        } else if let Some(inner) = strip_func(tok, "look") {
            if look.is_some() {
                return Err(format!("cam '{id}': 'look' specified twice"));
            }
            look = Some(CamLook::Point(parse_vec3(inner)?));
        } else if let Some(v) = tok.strip_prefix("dist=") {
            f.dist = parse_range_f32("dist", v, 0.5, 500.0)?;
            follow_only = Some("dist");
        } else if let Some(v) = tok.strip_prefix("height=") {
            f.height = parse_range_f32("height", v, -100.0, 100.0)?;
            follow_only = Some("height");
        } else if let Some(v) = tok.strip_prefix("yaw=") {
            f.yaw = parse_range_i32("yaw", v, -360, 360)?;
            follow_only = Some("yaw");
        } else if let Some(v) = tok.strip_prefix("pitch=") {
            f.pitch = parse_range_i32("pitch", v, -89, 89)?;
            follow_only = Some("pitch");
        } else if let Some(v) = tok.strip_prefix("smooth=") {
            f.smooth = parse_range_f32("smooth", v, 0.0, 10.0)?;
            follow_only = Some("smooth");
        } else if let Some(inner) = strip_func(tok, "bounds") {
            f.bounds = Some(parse_bounds(inner)?);
            follow_only = Some("bounds");
        } else if let Some(inner) = strip_func(tok, "deadzone") {
            let dz = parse_vec2(inner)?;
            if dz.x < 0.0 || dz.y < 0.0 {
                return Err(format!("deadzone values must be >= 0, got '({inner})'"));
            }
            f.deadzone = dz;
            follow_only = Some("deadzone");
        } else if tok == "orbit" {
            f.orbit = true;
            follow_only = Some("orbit");
        } else if let Some(v) = tok.strip_prefix("fov=") {
            fov = parse_range_f32("fov", v, 10.0, 120.0)?;
        } else if let Some(v) = tok.strip_prefix("zoom=") {
            zoom = parse_range_f32("zoom", v, 0.05, 100.0)?;
        } else {
            return Err(format!("unknown cam option '{tok}'"));
        }
    }

    let aim = match (follow, at) {
        (Some(_), Some(_)) => {
            return Err(format!("cam '{id}' cannot have both 'follow' and 'at'"));
        }
        (None, None) => {
            return Err(format!(
                "cam '{id}' requires 'follow=<entity>' or 'at(x,y[,z])'"
            ));
        }
        (Some(target), None) => {
            if look.is_some() {
                return Err(format!("cam '{id}': 'look' is only for 'at' cameras"));
            }
            f.target = target;
            CamAim::Follow(f)
        }
        (None, Some(at)) => {
            if let Some(name) = follow_only {
                return Err(format!("cam '{id}': '{name}' is only for 'follow' cameras"));
            }
            CamAim::Fixed {
                at,
                look: look.unwrap_or(CamLook::Point(Vec3::ZERO)),
            }
        }
    };

    Ok(CamLine::Set(Cam { id, aim, fov, zoom }))
}

/// Formats a camera as its canonical `cam` line (default values omitted).
pub fn format_cam(cam: &Cam) -> String {
    let mut parts = vec!["cam".to_string(), cam.id.clone()];
    match &cam.aim {
        CamAim::Follow(f) => {
            parts.push(format!("follow={}", f.target));
            if !near(f.dist, CamFollow::DEFAULT_DIST) {
                parts.push(format!("dist={}", fmt_f32(f.dist)));
            }
            if !near(f.height, CamFollow::DEFAULT_HEIGHT) {
                parts.push(format!("height={}", fmt_f32(f.height)));
            }
            if f.yaw != CamFollow::DEFAULT_YAW {
                parts.push(format!("yaw={}", f.yaw));
            }
            if f.pitch != CamFollow::DEFAULT_PITCH {
                parts.push(format!("pitch={}", f.pitch));
            }
            if !near(f.smooth, CamFollow::DEFAULT_SMOOTH) {
                parts.push(format!("smooth={}", fmt_f32(f.smooth)));
            }
            if let Some((min, max)) = f.bounds {
                parts.push(format!(
                    "bounds({},{}..{},{})",
                    fmt_f32(min.x),
                    fmt_f32(min.y),
                    fmt_f32(max.x),
                    fmt_f32(max.y)
                ));
            }
            if !near(f.deadzone.x, 0.0) || !near(f.deadzone.y, 0.0) {
                parts.push(format!(
                    "deadzone({},{})",
                    fmt_f32(f.deadzone.x),
                    fmt_f32(f.deadzone.y)
                ));
            }
        }
        CamAim::Fixed { at, look } => {
            if at.z.abs() < 1e-6 {
                parts.push(format!("at({},{})", fmt_f32(at.x), fmt_f32(at.y)));
            } else {
                parts.push(format!(
                    "at({},{},{})",
                    fmt_f32(at.x),
                    fmt_f32(at.y),
                    fmt_f32(at.z)
                ));
            }
            match look {
                CamLook::Entity(target) => parts.push(format!("look={target}")),
                CamLook::Point(p) if !near(p.x, 0.0) || !near(p.y, 0.0) || !near(p.z, 0.0) => {
                    parts.push(format!(
                        "look({},{},{})",
                        fmt_f32(p.x),
                        fmt_f32(p.y),
                        fmt_f32(p.z)
                    ));
                }
                CamLook::Point(_) => {}
            }
        }
    }
    if !near(cam.fov, Cam::DEFAULT_FOV) {
        parts.push(format!("fov={}", fmt_f32(cam.fov)));
    }
    if !near(cam.zoom, Cam::DEFAULT_ZOOM) {
        parts.push(format!("zoom={}", fmt_f32(cam.zoom)));
    }
    if matches!(&cam.aim, CamAim::Follow(f) if f.orbit) {
        parts.push("orbit".to_string());
    }
    parts.join(" ")
}

/// Checks every `cam` line's entity references, mode compatibility and (in 3D) that `at` and
/// `look` are not the same point.
pub fn validate_cams(world: &World) -> Result<(), String> {
    let is_2d = world.config.mode == SceneMode::D2;
    for cam in &world.cams {
        let fail = |msg: &str| Err(format!("cam '{}': {msg}", cam.id));
        match &cam.aim {
            CamAim::Follow(f) => {
                if world.get_entity(&f.target).is_none() {
                    return fail(&format!("entity '{}' does not exist", f.target));
                }
                if is_2d {
                    if !near(f.dist, CamFollow::DEFAULT_DIST) {
                        return fail("dist is for 3d scenes, use zoom in 2d");
                    }
                    if f.yaw != CamFollow::DEFAULT_YAW {
                        return fail("yaw is for 3d scenes");
                    }
                    if f.pitch != CamFollow::DEFAULT_PITCH {
                        return fail("pitch is for 3d scenes");
                    }
                    if f.orbit {
                        return fail("orbit is for 3d scenes");
                    }
                } else {
                    if f.bounds.is_some() {
                        return fail("bounds is for 2d scenes");
                    }
                    if !near(f.deadzone.x, 0.0) || !near(f.deadzone.y, 0.0) {
                        return fail("deadzone is for 2d scenes");
                    }
                }
            }
            CamAim::Fixed { at, look } => {
                if let CamLook::Entity(target) = look {
                    if world.get_entity(target).is_none() {
                        return fail(&format!("entity '{target}' does not exist"));
                    }
                }
                if is_2d {
                    let is_default_look = matches!(
                        look,
                        CamLook::Point(p) if near(p.x, 0.0) && near(p.y, 0.0) && near(p.z, 0.0)
                    );
                    if !is_default_look {
                        return fail("look is for 3d scenes");
                    }
                } else if let CamLook::Point(p) = look {
                    if at.distance(*p) < MIN_GAP {
                        return fail("at and look cannot be the same point");
                    }
                }
            }
        }
        if is_2d {
            if !near(cam.fov, Cam::DEFAULT_FOV) {
                return fail("fov is for 3d scenes, use zoom in 2d");
            }
        } else if !near(cam.zoom, Cam::DEFAULT_ZOOM) {
            return fail("zoom is for 2d scenes, use dist or fov in 3d");
        }
    }
    Ok(())
}

/// Applies a `cam` patch line: creates or replaces the camera in place, or removes it.
pub(crate) fn apply_cam(world: &mut World, line: CamLine) -> Result<(), String> {
    match line {
        CamLine::Set(cam) => match world.cams.iter_mut().find(|c| c.id == cam.id) {
            Some(slot) => *slot = cam,
            None => world.cams.push(cam),
        },
        CamLine::Remove(id) => {
            let before = world.cams.len();
            world.cams.retain(|c| c.id != id);
            if world.cams.len() == before {
                return Err(format!("camera '{id}' does not exist"));
            }
            if world.logic.camera.as_deref() == Some(id.as_str()) {
                world.logic.camera = None;
            }
        }
    }
    Ok(())
}

/// The scene's active camera: `logic.camera` if it exists, otherwise the first `cam`.
pub fn active_cam(world: &World) -> Option<&Cam> {
    world
        .logic
        .camera
        .as_deref()
        .and_then(|id| world.cam(id))
        .or_else(|| world.cams.first())
}

/// Whether looking along `dir` is so close to vertical that it has no horizontal heading.
/// True for a zero `dir` too. Only `at` cameras use it: `follow` ones have their yaw.
pub fn cam_is_vertical(dir: Vec3) -> bool {
    Vec2::new(dir.x, dir.z).length() <= 0.05 * dir.length()
}

/// `(sin, cos)` of whole degrees, the same on every system: exact on quarter turns and rounded
/// from `f64` elsewhere.
fn sin_cos_deg(deg: i32) -> (f32, f32) {
    match deg.rem_euclid(360) {
        0 => (0.0, 1.0),
        90 => (1.0, 0.0),
        180 => (0.0, -1.0),
        270 => (-1.0, 0.0),
        d => {
            let (sin, cos) = f64::from(d).to_radians().sin_cos();
            (sin as f32, cos as f32)
        }
    }
}

/// Unit `(x, z)` from what the active camera looks at towards the camera: what the player sees as
/// "back". `None` in 2D, without cameras, and for a fixed camera that looks straight down or lost
/// the entity it looks at.
pub fn cam_back(world: &World) -> Option<Vec2> {
    if world.config.mode != SceneMode::D3 {
        return None;
    }
    match &active_cam(world)?.aim {
        // It keeps its heading even when the entity it follows is gone.
        CamAim::Follow(f) => Some(sin_cos_deg(f.turned(world.input.look)).into()),
        CamAim::Fixed { at, look } => {
            let target = match look {
                CamLook::Point(p) => *p,
                CamLook::Entity(id) => world.get_entity(id)?.transform.pos,
            };
            let dir = *at - target;
            (!cam_is_vertical(dir)).then(|| Vec2::new(dir.x, dir.z).normalize())
        }
    }
}
