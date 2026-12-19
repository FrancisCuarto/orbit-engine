use glam::Vec3;

use crate::types::{
    Entity, GameStatus, InputState, RuleAction, RuleEvent, SceneMode, SimEvent, Target, World,
};

const GRAVITY: f32 = -9.81;
pub(crate) const OUT_OF_BOUNDS_Y: f32 = -50.0;
/// Extra AABB padding used by the broadphase so pairs pushed into contact during
/// collision resolution are still considered in the same tick.
const BROADPHASE_MARGIN: f32 = 0.25;
/// Vertical tolerance for "standing on" a moving platform.
const RIDE_EPSILON: f32 = 0.05;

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

fn is_actor(e: &Entity) -> bool {
    e.controller.is_some() || e.physics.is_dynamic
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
    for entity in &mut world.entities {
        if entity.physics.is_dynamic {
            entity.physics.grounded = false;
            entity.physics.velocity.y += GRAVITY * dt;
            entity.transform.pos += entity.physics.velocity * dt;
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

    // 7. Check out-of-bounds
    for entity in &world.entities {
        if entity.transform.pos.y < OUT_OF_BOUNDS_Y {
            world.events.push(SimEvent::OutOfBounds {
                entity: entity.id.clone(),
            });
        }
    }

    // 8. Gameplay rules
    apply_rules(world);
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
    let input = world.input;
    let axis = |neg: bool, pos: bool| (pos as i8 - neg as i8) as f32;
    let dir = Vec3::new(
        axis(input.left, input.right),
        0.0,
        if is_2d {
            0.0
        } else {
            axis(input.forward, input.back)
        },
    );

    for entity in &mut world.entities {
        let Some(ctrl) = entity.controller else {
            continue;
        };
        if dir.x != 0.0 {
            entity.facing_left = dir.x < 0.0;
        }
        if entity.physics.is_dynamic {
            entity.physics.velocity.x = dir.x * ctrl.speed;
            if !is_2d {
                entity.physics.velocity.z = dir.z * ctrl.speed;
            }
            if input.jump && entity.physics.grounded {
                entity.physics.velocity.y = ctrl.jump_speed;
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

/// Applies `on <event> -> <action>` rules to the events emitted this tick.
fn apply_rules(world: &mut World) {
    if world.rules.is_empty() {
        return;
    }

    let mut triggers: Vec<(RuleEvent, String)> = Vec::new();
    for ev in &world.events {
        match ev {
            SimEvent::GoalReached { entity, .. } => {
                triggers.push((RuleEvent::Goal, entity.clone()))
            }
            SimEvent::HazardHit { entity, .. } => {
                triggers.push((RuleEvent::Hazard, entity.clone()))
            }
            SimEvent::OutOfBounds { entity } if world.get_entity(entity).is_some_and(is_actor) => {
                triggers.push((RuleEvent::Oob, entity.clone()))
            }
            _ => {}
        }
    }

    let mut respawned: Vec<String> = Vec::new();
    for (event, entity_id) in triggers {
        let Some(rule) = world.rule_for(&event) else {
            continue;
        };
        for action in rule.actions.clone() {
            match action {
                RuleAction::Win | RuleAction::Lose => {
                    if world.status == GameStatus::Playing {
                        world.status = if action == RuleAction::Win {
                            GameStatus::Won
                        } else {
                            GameStatus::Lost
                        };
                        world.events.push(SimEvent::GameOver {
                            status: world.status,
                        });
                    }
                }
                RuleAction::Respawn(None | Some(Target::This)) => {
                    if respawned.contains(&entity_id) {
                        continue;
                    }
                    if let Some(e) = world.get_entity_mut(&entity_id) {
                        e.transform.pos = e.spawn;
                        e.physics.velocity = Vec3::ZERO;
                        e.physics.grounded = false;
                        world.events.push(SimEvent::Respawned {
                            entity: entity_id.clone(),
                        });
                        respawned.push(entity_id.clone());
                    }
                }
                _ => {}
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
/// where `<keys>` joins `left|right|fwd|back|jump` with `+`.
/// Example: `"0-90:right,40:right+jump"`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputScript {
    segments: Vec<(u32, u32, InputState)>,
}

impl InputScript {
    pub fn parse(src: &str) -> Result<Self, String> {
        let mut segments = Vec::new();
        for seg in src.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (range, keys) = seg
                .split_once(':')
                .ok_or_else(|| format!("input segment '{seg}' needs '<ticks>:<keys>'"))?;
            let parse_tick = |s: &str| {
                s.trim()
                    .parse::<u32>()
                    .map_err(|_| format!("invalid tick '{s}' in '{seg}'"))
            };
            let (from, to) = match range.split_once('-') {
                Some((a, b)) => (parse_tick(a)?, parse_tick(b)?),
                None => {
                    let t = parse_tick(range)?;
                    (t, t)
                }
            };
            if to < from {
                return Err(format!("empty tick range in '{seg}'"));
            }
            let mut state = InputState::default();
            for key in keys.split('+').map(str::trim) {
                match key {
                    "left" => state.left = true,
                    "right" => state.right = true,
                    "fwd" | "up" => state.forward = true,
                    "back" | "down" => state.back = true,
                    "jump" => state.jump = true,
                    other => {
                        return Err(format!(
                            "unknown key '{other}', expected left|right|fwd|back|jump"
                        ))
                    }
                }
            }
            segments.push((from, to, state));
        }
        Ok(Self { segments })
    }

    /// Union of all segments active at relative tick `t`.
    pub fn at(&self, t: u32) -> InputState {
        let mut s = InputState::default();
        for &(from, to, k) in &self.segments {
            if (from..=to).contains(&t) {
                s.left |= k.left;
                s.right |= k.right;
                s.forward |= k.forward;
                s.back |= k.back;
                s.jump |= k.jump;
            }
        }
        s
    }
}

/// Like [`simulate`], but drives `world.input` from `script` each tick. Input is cleared
/// afterwards. Stops early if the game ends.
pub fn simulate_with_inputs(
    world: &mut World,
    ticks: u32,
    dt: f32,
    script: &InputScript,
) -> Vec<SimEvent> {
    let mut all_events = Vec::new();
    for t in 0..ticks {
        if world.status != GameStatus::Playing {
            break;
        }
        world.input = script.at(t);
        step(world, dt);
        all_events.extend(world.events.iter().cloned());
    }
    world.input = InputState::default();
    all_events
}
