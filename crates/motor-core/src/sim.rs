use glam::Vec3;
use std::collections::BTreeSet;

use crate::camera::cam_back;
use crate::dsl::strip_func;
use crate::logic::validate_var_name;
use crate::types::{Entity, GameStatus, InputState, SceneMode, Sfx, SimEvent, World};
use crate::ui::button_now;

const GRAVITY: f32 = -9.81;
pub(crate) const OUT_OF_BOUNDS_Y: f32 = -50.0;
/// Extra AABB padding used by the broadphase so pairs pushed into contact during
/// collision resolution are still considered in the same tick.
const BROADPHASE_MARGIN: f32 = 0.25;
/// Vertical tolerance for "standing on" a moving platform.
const RIDE_EPSILON: f32 = 0.05;
/// How fast (units/s) a body must be falling for its landing to be heard.
const LAND_SPEED: f32 = 2.0;

/// Computes the AABB overlap extents `(ox, oy, oz)` between two entities, if overlapping.
pub(crate) fn aabb_overlap(a: &Entity, b: &Entity, is_2d: bool) -> Option<Vec3> {
    let (min_a, max_a) = a.aabb();
    let (min_b, max_b) = b.aabb();

    let ox = max_a.x.min(max_b.x) - min_a.x.max(min_b.x);
    let oy = max_a.y.min(max_b.y) - min_a.y.max(min_b.y);
    let oz = max_a.z.min(max_b.z) - min_a.z.max(min_b.z);

    if ox > 0.0 && oy > 0.0 && (is_2d || oz > 0.0) {
        Some(Vec3::new(ox, oy, oz))
    } else {
        None
    }
}

/// Sweep-and-prune broadphase on the X axis. Returns candidate index pairs `(a, b)` with
/// `a < b`, sorted, whose AABBs (padded by `margin`) overlap on X. Deterministic.
pub(crate) fn broadphase_pairs(entities: &[Entity], margin: f32) -> Vec<(usize, usize)> {
    let bounds: Vec<(f32, f32)> = entities
        .iter()
        .map(|e| {
            let (min, max) = e.aabb();
            (min.x - margin, max.x + margin)
        })
        .collect();

    let mut order: Vec<usize> = (0..entities.len()).collect();
    order.sort_by(|&a, &b| bounds[a].0.total_cmp(&bounds[b].0).then(a.cmp(&b)));

    let mut pairs = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    for &idx in &order {
        let min_x = bounds[idx].0;
        active.retain(|&other| bounds[other].1 >= min_x);
        for &other in &active {
            pairs.push((other.min(idx), other.max(idx)));
        }
        active.push(idx);
    }
    pairs.sort_unstable();
    pairs
}

pub(crate) fn is_actor(e: &Entity) -> bool {
    e.controller.is_some() || e.physics.is_dynamic
}

/// The `Sound` event of one of the entity's own sounds, if it has it.
pub(crate) fn own_sound(e: &Entity, which: fn(&Sfx) -> &Option<String>) -> Option<SimEvent> {
    let sfx = e.sfx.as_ref()?;
    Some(SimEvent::Sound {
        file: which(sfx).clone()?,
        vol: sfx.vol,
    })
}

/// Advances the simulation deterministically by `dt` seconds using `world.input`.
///
/// Does nothing once the game is over (`world.status != Playing`).
pub fn step(world: &mut World, dt: f32) {
    world.events.clear();
    if world.status != GameStatus::Playing {
        return;
    }
    world.tick += 1;

    let is_2d = world.config.mode == SceneMode::D2;
    let n = world.entities.len();

    // 1. Update patrol interpolation, remembering how far each entity moved.
    let mut deltas = vec![Vec3::ZERO; n];
    for (idx, entity) in world.entities.iter_mut().enumerate() {
        if let Some(patrol) = &mut entity.patrol {
            let dist = patrol.start.distance(patrol.end);
            if dist > 1e-6 && patrol.speed > 0.0 {
                let delta = (patrol.speed * dt) / dist;
                if patrol.forward {
                    patrol.progress += delta;
                    if patrol.progress >= 1.0 {
                        patrol.progress = (2.0 - patrol.progress).clamp(0.0, 1.0);
                        patrol.forward = false;
                    }
                } else {
                    patrol.progress -= delta;
                    if patrol.progress <= 0.0 {
                        patrol.progress = (-patrol.progress).clamp(0.0, 1.0);
                        patrol.forward = true;
                    }
                }
                patrol.progress = patrol.progress.clamp(0.0, 1.0);
                let new_pos = patrol.start.lerp(patrol.end, patrol.progress);
                deltas[idx] = new_pos - entity.transform.pos;
                entity.transform.pos = new_pos;
                let dx = patrol.end.x - patrol.start.x;
                if dx.abs() >= 1e-6 {
                    entity.facing_left = (dx < 0.0) == patrol.forward;
                }
            }
        }
    }

    // 2. Carry grounded dynamic bodies standing on platforms that moved this tick.
    carry_riders(world, &deltas, is_2d);

    // 3. Apply player input to controllers.
    apply_controllers(world, dt, is_2d);

    // 4. Apply gravity & integrate dynamic bodies
    let mut falling = Vec::new();
    for (idx, entity) in world.entities.iter_mut().enumerate() {
        if entity.physics.is_dynamic {
            entity.physics.grounded = false;
            entity.physics.velocity.y += GRAVITY * dt;
            entity.transform.pos += entity.physics.velocity * dt;
            if entity.physics.velocity.y <= -LAND_SPEED {
                falling.push(idx);
            }
        }
    }

    let candidates = broadphase_pairs(&world.entities, BROADPHASE_MARGIN);

    // 5. Detect overlaps, goal and hazard triggers before collision resolution
    for &(i, j) in &candidates {
        if aabb_overlap(&world.entities[i], &world.entities[j], is_2d).is_none() {
            continue;
        }
        let a = &world.entities[i];
        let b = &world.entities[j];

        if a.physics.has_collider && b.physics.has_collider {
            world.events.push(SimEvent::Overlap {
                a: a.id.clone(),
                b: b.id.clone(),
            });
        }

        for (actor, other) in [(a, b), (b, a)] {
            if !is_actor(actor) {
                continue;
            }
            if other.has_tag("goal") {
                world.events.push(SimEvent::GoalReached {
                    entity: actor.id.clone(),
                    goal: other.id.clone(),
                });
            }
            if other.has_tag("hazard") {
                world.events.push(SimEvent::HazardHit {
                    entity: actor.id.clone(),
                    hazard: other.id.clone(),
                });
            }
        }
    }

    // 6. Resolve AABB collisions between +dyn+col and +col entities.
    // Pair order matches a full `for i (dynamic) { for j (all) }` scan for determinism.
    let mut contacts: Vec<(usize, usize)> = Vec::new();
    for &(a, b) in &candidates {
        let pa = &world.entities[a].physics;
        let pb = &world.entities[b].physics;
        if pa.is_dynamic && pa.has_collider && pb.has_collider {
            contacts.push((a, b));
        } else if pb.is_dynamic && pb.has_collider && pa.has_collider && !pa.is_dynamic {
            contacts.push((b, a));
        }
    }
    contacts.sort_unstable();
    for (i, j) in contacts {
        resolve_pair(world, i, j, is_2d);
    }
    for idx in falling {
        let entity = &world.entities[idx];
        if entity.physics.grounded {
            world.events.extend(own_sound(entity, |s| &s.land));
        }
    }

    // 7. Check out-of-bounds
    for entity in &world.entities {
        if entity.transform.pos.y < OUT_OF_BOUNDS_Y {
            world.events.push(SimEvent::OutOfBounds {
                entity: entity.id.clone(),
            });
        }
    }

    // 8. Gameplay rules
    crate::logic_sim::run_logic(world);
}

fn carry_riders(world: &mut World, deltas: &[Vec3], is_2d: bool) {
    let n = world.entities.len();
    for i in 0..n {
        let rider = &world.entities[i];
        if !(rider.physics.is_dynamic && rider.physics.grounded) {
            continue;
        }
        let (r_min, r_max) = rider.aabb();
        let mut carry = None;
        for j in 0..n {
            let delta = deltas[j];
            if i == j || delta == Vec3::ZERO || !world.entities[j].physics.has_collider {
                continue;
            }
            // Platform bounds before this tick's move.
            let (p_min, p_max) = world.entities[j].aabb();
            let (p_min, p_max) = (p_min - delta, p_max - delta);
            let on_top = (r_min.y - p_max.y).abs() < RIDE_EPSILON;
            let overlap_x = r_max.x > p_min.x && r_min.x < p_max.x;
            let overlap_z = is_2d || (r_max.z > p_min.z && r_min.z < p_max.z);
            if on_top && overlap_x && overlap_z {
                carry = Some(delta);
                break;
            }
        }
        if let Some(delta) = carry {
            world.entities[i].transform.pos += delta;
        }
    }
}

fn apply_controllers(world: &mut World, dt: f32, is_2d: bool) {
    let held = |a: &str| world.input.is_held(a);
    let axis = |neg: &str, pos: &str| (held(pos) as i8 - held(neg) as i8) as f32;
    let keys = Vec3::new(
        axis("left", "right"),
        0.0,
        if is_2d { 0.0 } else { axis("fwd", "back") },
    );
    // In 3D the player moves in the directions seen by the camera.
    let dir = match cam_back(world) {
        Some(back) => Vec3::new(
            keys.x * back.y + keys.z * back.x,
            0.0,
            keys.z * back.y - keys.x * back.x,
        ),
        None => keys,
    };
    let jump = held("jump");

    for entity in &mut world.entities {
        let Some(ctrl) = entity.controller else {
            continue;
        };
        if keys.x != 0.0 {
            entity.facing_left = keys.x < 0.0;
        }
        if entity.physics.is_dynamic {
            entity.physics.velocity.x = dir.x * ctrl.speed;
            if !is_2d {
                entity.physics.velocity.z = dir.z * ctrl.speed;
            }
            if jump && entity.physics.grounded {
                entity.physics.velocity.y = ctrl.jump_speed;
                world.events.extend(own_sound(entity, |s| &s.jump));
            }
        } else {
            entity.transform.pos += dir * ctrl.speed * dt;
        }
    }
}

fn resolve_pair(world: &mut World, i: usize, j: usize, is_2d: bool) {
    let Some(overlap) = aabb_overlap(&world.entities[i], &world.entities[j], is_2d) else {
        return;
    };

    let (min_a, max_a) = world.entities[i].aabb();
    let (min_b, max_b) = world.entities[j].aabb();
    let center_a = (min_a + max_a) * 0.5;
    let center_b = (min_b + max_b) * 0.5;

    let other_is_dynamic = world.entities[j].physics.is_dynamic;
    let factor_i = if other_is_dynamic { 0.5 } else { 1.0 };

    // Determine minimum penetration axis
    let min_axis = if is_2d {
        if overlap.x < overlap.y {
            0
        } else {
            1
        }
    } else if overlap.x <= overlap.y && overlap.x <= overlap.z {
        0
    } else if overlap.y <= overlap.z {
        1
    } else {
        2
    };

    match min_axis {
        0 => {
            let sign = if center_a.x < center_b.x { -1.0 } else { 1.0 };
            let push = sign * overlap.x * factor_i;
            world.entities[i].transform.pos.x += push;
            if (sign > 0.0 && world.entities[i].physics.velocity.x < 0.0)
                || (sign < 0.0 && world.entities[i].physics.velocity.x > 0.0)
            {
                world.entities[i].physics.velocity.x = 0.0;
            }
            if other_is_dynamic {
                world.entities[j].transform.pos.x -= push;
                world.entities[j].physics.velocity.x = 0.0;
            }
        }
        1 => {
            let sign = if center_a.y < center_b.y { -1.0 } else { 1.0 };
            let push = sign * overlap.y * factor_i;
            world.entities[i].transform.pos.y += push;
            if sign > 0.0 {
                if world.entities[i].physics.velocity.y < 0.0 {
                    world.entities[i].physics.velocity.y = 0.0;
                }
                world.entities[i].physics.grounded = true;
            } else if world.entities[i].physics.velocity.y > 0.0 {
                world.entities[i].physics.velocity.y = 0.0;
            }
            if other_is_dynamic {
                world.entities[j].transform.pos.y -= push;
                if sign < 0.0 {
                    if world.entities[j].physics.velocity.y < 0.0 {
                        world.entities[j].physics.velocity.y = 0.0;
                    }
                    world.entities[j].physics.grounded = true;
                } else if world.entities[j].physics.velocity.y > 0.0 {
                    world.entities[j].physics.velocity.y = 0.0;
                }
            }
        }
        _ => {
            let sign = if center_a.z < center_b.z { -1.0 } else { 1.0 };
            let push = sign * overlap.z * factor_i;
            world.entities[i].transform.pos.z += push;
            if (sign > 0.0 && world.entities[i].physics.velocity.z < 0.0)
                || (sign < 0.0 && world.entities[i].physics.velocity.z > 0.0)
            {
                world.entities[i].physics.velocity.z = 0.0;
            }
            if other_is_dynamic {
                world.entities[j].transform.pos.z -= push;
                world.entities[j].physics.velocity.z = 0.0;
            }
        }
    }
}

/// Runs `step` for `ticks` iterations with the current `world.input` and returns all
/// `SimEvent`s emitted. Stops early if the game ends.
pub fn simulate(world: &mut World, ticks: u32, dt: f32) -> Vec<SimEvent> {
    let mut all_events = Vec::new();
    for _ in 0..ticks {
        if world.status != GameStatus::Playing {
            break;
        }
        step(world, dt);
        all_events.extend(world.events.iter().cloned());
    }
    all_events
}

/// Scripted input timeline for headless play-testing, relative to the start of a run.
///
/// Syntax: comma-separated segments `<from>-<to>:<keys>` (inclusive range) or `<tick>:<keys>`,
/// where `<keys>` joins input action names with `+`: the built-in ones
/// (`left|right|fwd|back|jump|attack|interact|pause`) or the scene's own (`input` lines).
/// `up`, `down` and `act` still mean `fwd`, `back` and `interact`.
/// `look(90)` turns the camera of the game, if the player can turn it.
/// `click(<button id>)` (single tick only) presses an interface button right before that tick.
/// Example: `"0-90:right,40:right+jump,100:click(jugar)"`. See [`crate::input::check_script_actions`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputScript {
    /// First and last tick, what is held and, if the segment turns the camera, to where.
    segments: Vec<(u32, u32, InputState, Option<i32>)>,
    /// `(tick, button id)` clicks, in script order.
    clicks: Vec<(u32, String)>,
}

impl InputScript {
    pub fn parse(src: &str) -> Result<Self, String> {
        let mut segments = Vec::new();
        let mut clicks = Vec::new();
        for seg in src.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (range, keys) = seg
                .split_once(':')
                .ok_or_else(|| format!("input segment '{seg}' needs '<ticks>:<keys>'"))?;
            let parse_tick = |s: &str| {
                s.trim()
                    .parse::<u32>()
                    .map_err(|_| format!("invalid tick '{s}' in '{seg}'"))
            };
            let (from, to, is_range) = match range.split_once('-') {
                Some((a, b)) => (parse_tick(a)?, parse_tick(b)?, true),
                None => {
                    let t = parse_tick(range)?;
                    (t, t, false)
                }
            };
            if to < from {
                return Err(format!("empty tick range in '{seg}'"));
            }
            let mut state = InputState::default();
            let mut look = None;
            for key in keys.split('+').map(str::trim) {
                if let Some(degrees) = strip_func(key, "look") {
                    let degrees: i32 = degrees.trim().parse().map_err(|_| {
                        format!("invalid '{key}' in '{seg}': look needs whole degrees, as look(90)")
                    })?;
                    look = Some(degrees.rem_euclid(360));
                    continue;
                }
                if let Some(id) = strip_func(key, "click") {
                    if is_range {
                        return Err(format!(
                            "invalid '{key}' in '{seg}': click needs a single tick, as 30:click(jugar)"
                        ));
                    }
                    let id = id.trim();
                    validate_var_name(id).map_err(|_| {
                        format!(
                            "invalid '{key}' in '{seg}': click needs a button id, as 30:click(jugar)"
                        )
                    })?;
                    clicks.push((from, id.to_string()));
                    continue;
                }
                let action = match key {
                    "up" => "fwd",
                    "down" => "back",
                    "act" => "interact",
                    other => other,
                };
                validate_var_name(action).map_err(|_| {
                    format!("invalid action '{key}' in '{seg}': use letters, digits and _")
                })?;
                state.press(action);
            }
            segments.push((from, to, state, look));
        }
        Ok(Self { segments, clicks })
    }

    /// Union of all segments active at relative tick `t`; the last `look` wins.
    pub fn at(&self, t: u32) -> InputState {
        let mut s = InputState::default();
        for (from, to, k, look) in &self.segments {
            if (*from..=*to).contains(&t) {
                s.held.extend(k.held.iter().cloned());
                s.look = look.unwrap_or(s.look);
            }
        }
        s
    }

    /// Every action the script names, in order.
    pub fn actions(&self) -> BTreeSet<String> {
        self.segments
            .iter()
            .flat_map(|(_, _, k, _)| k.held.iter().cloned())
            .collect()
    }

    /// Buttons pressed right before tick `t`, in the script's order.
    pub fn clicks(&self, t: u32) -> impl Iterator<Item = &str> {
        self.clicks
            .iter()
            .filter(move |(tick, _)| *tick == t)
            .map(|(_, id)| id.as_str())
    }

    /// Whether some button is pressed at tick `t` or later.
    pub fn clicks_from(&self, t: u32) -> bool {
        self.clicks.iter().any(|(tick, _)| *tick >= t)
    }
}

/// Like [`simulate`], but drives `world.input` from `script` each tick. Input is cleared
/// afterwards. Stops early if the game ends and no scripted clicks remain.
pub fn simulate_with_inputs(
    world: &mut World,
    ticks: u32,
    dt: f32,
    script: &InputScript,
) -> Vec<SimEvent> {
    let start = world.clone();
    let mut all_events = Vec::new();
    for t in 0..ticks {
        if world.status != GameStatus::Playing && !script.clicks_from(t) {
            break;
        }
        let mut quit = false;
        for id in script.clicks(t) {
            match button_now(world, id).cloned() {
                Ok(button) => {
                    crate::logic_sim::run_button(world, &button);
                    all_events.extend(world.events.iter().cloned());
                    let restarted = world.events.contains(&SimEvent::Restarted);
                    quit = world.events.contains(&SimEvent::Quit);
                    if restarted {
                        *world = start.clone();
                    }
                    if quit {
                        break;
                    }
                }
                Err(msg) => {
                    all_events.push(SimEvent::ActionFailed {
                        rule: format!("click({id})"),
                        msg,
                    });
                }
            }
        }
        if quit {
            break;
        }
        if world.status != GameStatus::Playing {
            continue;
        }
        world.input = script.at(t);
        step(world, dt);
        all_events.extend(world.events.iter().cloned());
        let restarted = world.events.contains(&SimEvent::Restarted);
        let quit = world.events.contains(&SimEvent::Quit);
        if restarted {
            *world = start.clone();
        }
        if quit {
            break;
        }
    }
    world.input = InputState::default();
    all_events
}
