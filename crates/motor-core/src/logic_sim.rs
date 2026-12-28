//! Runs `on <event> -> <actions>` rules each tick (step 8 of `sim::step`).
//!
//! Order per tick, fixed for determinism:
//! 1. invulnerability counts down; `+hazard` hits hurt actors that have health;
//! 2. every rule that is not `var(...)` or `dead(...)`, in file order, each over its matches
//!    in entity order;
//! 3. `dead(...)` rules for what ran out of health so far this tick (or late last tick);
//! 4. `var(...)` rules whose condition just became true.
//!
//! Deaths caused in phases 3–4 wait for the next tick.

use glam::Vec3;

use crate::camera::active_cam;
use crate::error::MotorError;
use crate::logic::format_event;
use crate::patch::apply_entity_patch;
use crate::sim::{broadphase_pairs, is_actor, own_sound};
use crate::types::{
    CmpOp, Entity, GameStatus, GotoRequest, RuleAction, RuleEvent, SceneMode, Selector, SimEvent,
    Target, World,
};
use crate::ui::{UiItem, UiKind};

/// Distance at which two boxes count as touching.
const TOUCH_TOLERANCE: f32 = 0.02;
/// How close (box to box) `interact` reaches.
const INTERACT_REACH: f32 = 1.0;
/// Ticks without damage after being hurt (1 s).
const INVULN_TICKS: u32 = 60;

/// Seconds to ticks at the fixed 60 Hz step (at least 1).
pub(crate) fn seconds_to_ticks(s: f32) -> u64 {
    ((s * 60.0).round() as u64).max(1)
}

/// The entities an event fired for: `self` and `other`.
#[derive(Clone, Default)]
struct Ctx {
    this: Option<String>,
    other: Option<String>,
}

#[derive(Default)]
struct Tick {
    dead_now: Vec<String>,
    respawned: Vec<String>,
}

pub(crate) fn run_logic(world: &mut World) {
    let mut t = Tick {
        dead_now: std::mem::take(&mut world.logic.pending_dead),
        ..Tick::default()
    };

    // 1. Invulnerability and automatic hazard damage.
    for e in &mut world.entities {
        if let Some(h) = &mut e.hp {
            h.invuln = h.invuln.saturating_sub(1);
        }
    }
    let mut hazard_hits: Vec<String> = Vec::new();
    for ev in &world.events {
        if let SimEvent::HazardHit { entity, .. } = ev {
            if !hazard_hits.contains(entity) {
                hazard_hits.push(entity.clone());
            }
        }
    }
    for id in hazard_hits {
        if world.get_entity(&id).is_some_and(|e| e.hp.is_some()) {
            hurt(world, &id, 1, &mut t);
        }
    }

    let touching = touching_pairs(world);
    let new_touches: Vec<(String, String)> = touching
        .iter()
        .filter(|p| world.logic.touching.binary_search(p).is_err())
        .cloned()
        .collect();
    for (a, b) in &new_touches {
        world.events.push(SimEvent::Touch {
            a: a.clone(),
            b: b.clone(),
        });
    }
    let pressed =
        |action: &str| world.input.is_held(action) && !world.logic.prev_held.contains(action);
    let act_pressed = pressed("interact");
    let new_presses: Vec<String> = world
        .input
        .held
        .iter()
        .filter(|a| pressed(a))
        .cloned()
        .collect();
    // `self` of a `press(...)` rule is the player: the first entity with a controller.
    let player = first_player(world);
    let legacy: Vec<(RuleEvent, Ctx)> = world
        .events
        .iter()
        .filter_map(|ev| match ev {
            SimEvent::GoalReached { entity, goal } => Some((RuleEvent::Goal, ctx(entity, goal))),
            SimEvent::HazardHit { entity, hazard } => {
                Some((RuleEvent::Hazard, ctx(entity, hazard)))
            }
            SimEvent::OutOfBounds { entity } if world.get_entity(entity).is_some_and(is_actor) => {
                Some((
                    RuleEvent::Oob,
                    Ctx {
                        this: Some(entity.clone()),
                        other: None,
                    },
                ))
            }
            _ => None,
        })
        .collect();

    // 2. Everything but `var` and `dead`, in file order.
    let tick = world.tick;
    for rule in world.rules.clone() {
        let matches: Vec<Ctx> = match &rule.event {
            RuleEvent::Start => fire_if(tick == 1),
            RuleEvent::Timer(s) => fire_if(tick == seconds_to_ticks(*s)),
            RuleEvent::Every(s) => fire_if(tick.is_multiple_of(seconds_to_ticks(*s))),
            RuleEvent::Touch(sa, sb) => new_touches
                .iter()
                .filter_map(|(x, y)| {
                    if selects(world, x, sa) && selects(world, y, sb) {
                        Some(ctx(x, y))
                    } else if selects(world, y, sa) && selects(world, x, sb) {
                        Some(ctx(y, x))
                    } else {
                        None
                    }
                })
                .collect(),
            RuleEvent::Interact(sa, sb) if act_pressed => interactions(world, sa, sb),
            RuleEvent::Press(action) if new_presses.contains(action) => vec![Ctx {
                this: player.clone(),
                other: None,
            }],
            RuleEvent::Goal | RuleEvent::Hazard | RuleEvent::Oob => legacy
                .iter()
                .filter(|(ev, _)| *ev == rule.event)
                .map(|(_, c)| c.clone())
                .collect(),
            _ => Vec::new(),
        };
        let name = format_event(&rule.event);
        for c in matches {
            if let RuleEvent::Interact(..) = rule.event {
                if let (Some(a), Some(b)) = (&c.this, &c.other) {
                    world.events.push(SimEvent::Interact {
                        a: a.clone(),
                        b: b.clone(),
                    });
                }
            }
            run_actions(world, &name, &rule.actions, &c, &mut t);
        }
    }

    // 3. `dead(...)`.
    let dead: Vec<String> = std::mem::take(&mut t.dead_now);
    for rule in world.rules.clone() {
        let RuleEvent::Dead(sel) = &rule.event else {
            continue;
        };
        let name = format_event(&rule.event);
        for id in &dead {
            if selects(world, id, sel) {
                let c = Ctx {
                    this: Some(id.clone()),
                    other: None,
                };
                run_actions(world, &name, &rule.actions, &c, &mut t);
            }
        }
    }

    // 4. `var(...)` on a rising edge.
    for rule in world.rules.clone() {
        let RuleEvent::Var(cond) = &rule.event else {
            continue;
        };
        let key = format_event(&rule.event);
        let now = world.var(&cond.var).is_some_and(|v| {
            let (a, b) = (v.value, cond.value);
            match cond.op {
                CmpOp::Lt => a < b,
                CmpOp::Le => a <= b,
                CmpOp::Gt => a > b,
                CmpOp::Ge => a >= b,
                CmpOp::Eq => a == b,
                CmpOp::Ne => a != b,
            }
        });
        let slot = match world.logic.conds.iter().position(|(k, _)| *k == key) {
            Some(i) => i,
            None => {
                world.logic.conds.push((key.clone(), false));
                world.logic.conds.len() - 1
            }
        };
        let before = std::mem::replace(&mut world.logic.conds[slot].1, now);
        if now && !before {
            run_actions(world, &key, &rule.actions, &Ctx::default(), &mut t);
        }
    }

    world.logic.pending_dead = t.dead_now;
    // Remember the contacts measured after physics, not after the rules: something a rule
    // created on top of something else must still start touching it next tick.
    world.logic.touching = touching;
    forget_gone_touches(world);
    world.logic.prev_held = world.input.held.clone();
}

fn ctx(this: &str, other: &str) -> Ctx {
    Ctx {
        this: Some(this.to_string()),
        other: Some(other.to_string()),
    }
}

fn fire_if(cond: bool) -> Vec<Ctx> {
    if cond {
        vec![Ctx::default()]
    } else {
        Vec::new()
    }
}

fn selects(world: &World, id: &str, sel: &Selector) -> bool {
    let Some(e) = world.get_entity(id) else {
        return false;
    };
    match sel {
        Selector::Id(want) => e.id == *want,
        Selector::Element(name) => e.element.as_deref() == Some(name),
        Selector::Tag(tag) => e.has_tag(tag),
    }
}

/// Largest per-axis gap between two boxes (0 when they overlap on every axis).
fn gap(a: &Entity, b: &Entity, is_2d: bool) -> f32 {
    let (min_a, max_a) = a.aabb();
    let (min_b, max_b) = b.aabb();
    let g = (min_b - max_a).max(min_a - max_b).max(Vec3::ZERO);
    if is_2d {
        g.x.max(g.y)
    } else {
        g.max_element()
    }
}

/// Id pairs touching now, each `(smaller, larger)`, sorted.
fn touching_pairs(world: &World) -> Vec<(String, String)> {
    let is_2d = world.config.mode == SceneMode::D2;
    let es = &world.entities;
    let mut out: Vec<(String, String)> = broadphase_pairs(es, TOUCH_TOLERANCE)
        .into_iter()
        .filter(|&(i, j)| gap(&es[i], &es[j], is_2d) <= TOUCH_TOLERANCE)
        .map(|(i, j)| {
            let (a, b) = (es[i].id.clone(), es[j].id.clone());
            if a <= b {
                (a, b)
            } else {
                (b, a)
            }
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn interactions(world: &World, sa: &Selector, sb: &Selector) -> Vec<Ctx> {
    let is_2d = world.config.mode == SceneMode::D2;
    let mut out = Vec::new();
    for a in world.entities.iter().filter(|e| selects(world, &e.id, sa)) {
        for b in world.entities.iter().filter(|e| selects(world, &e.id, sb)) {
            if a.id != b.id && gap(a, b, is_2d) <= INTERACT_REACH {
                out.push(ctx(&a.id, &b.id));
            }
        }
    }
    out
}

fn first_player(world: &World) -> Option<String> {
    world
        .entities
        .iter()
        .find(|e| e.controller.is_some())
        .map(|e| e.id.clone())
}

/// The actions of a button; `self` is the player.
pub(crate) fn run_button(world: &mut World, button: &UiItem) {
    world.events.clear();
    world.events.push(SimEvent::Clicked {
        button: button.id.clone(),
    });
    let UiKind::Button { actions, .. } = &button.kind else {
        return;
    };
    let c = Ctx {
        this: first_player(world),
        other: None,
    };
    let mut t = Tick::default();
    run_actions(world, &format!("button {}", button.id), actions, &c, &mut t);
    world.logic.pending_dead.extend(t.dead_now);
    forget_gone_touches(world);
}

/// Drops the contacts of entities that no longer exist, so a save doesn't name them.
fn forget_gone_touches(world: &mut World) {
    let entities = &world.entities;
    let exists = |id: &str| entities.iter().any(|e| e.id == id);
    world.logic.touching.retain(|(a, b)| exists(a) && exists(b));
}

fn run_actions(world: &mut World, name: &str, actions: &[RuleAction], c: &Ctx, t: &mut Tick) {
    for action in actions {
        if let Err(msg) = run_action(world, action, c, t) {
            world.events.push(SimEvent::ActionFailed {
                rule: name.to_string(),
                msg,
            });
        }
    }
}

fn resolve(world: &World, target: &Target, c: &Ctx) -> Result<String, String> {
    let id = match target {
        Target::This => c.this.clone().ok_or("this event has no 'self'")?,
        Target::Other => c.other.clone().ok_or("this event has no 'other'")?,
        Target::Id(id) => id.clone(),
    };
    if world.get_entity(&id).is_none() {
        return Err(format!("entity '{id}' no longer exists"));
    }
    Ok(id)
}

fn run_action(world: &mut World, action: &RuleAction, c: &Ctx, t: &mut Tick) -> Result<(), String> {
    match action {
        RuleAction::Win | RuleAction::Lose => {
            if world.status == GameStatus::Playing {
                world.status = if *action == RuleAction::Win {
                    GameStatus::Won
                } else {
                    GameStatus::Lost
                };
                world.events.push(SimEvent::GameOver {
                    status: world.status,
                });
            }
        }
        RuleAction::Respawn(target) => {
            let id = resolve(world, target.as_ref().unwrap_or(&Target::This), c)?;
            if !t.respawned.contains(&id) {
                let e = world.get_entity_mut(&id).expect("resolved");
                e.transform.pos = e.spawn;
                e.physics.velocity = Vec3::ZERO;
                e.physics.grounded = false;
                world
                    .events
                    .push(SimEvent::Respawned { entity: id.clone() });
                t.respawned.push(id);
            }
        }
        RuleAction::Set(name, n) | RuleAction::Add(name, n) => {
            let v = world
                .vars
                .iter_mut()
                .find(|v| v.name == *name)
                .ok_or_else(|| format!("variable '{name}' does not exist"))?;
            let mut value = if matches!(action, RuleAction::Add(..)) {
                v.value + n
            } else {
                *n
            };
            if let Some(max) = v.max {
                value = value.min(max);
            }
            if value != v.value {
                v.value = value;
                world.events.push(SimEvent::VarChanged {
                    name: name.clone(),
                    value,
                });
            }
        }
        RuleAction::Destroy(target) => {
            let id = resolve(world, target, c)?;
            world.entities.retain(|e| e.id != id);
            world.events.push(SimEvent::Destroyed { entity: id });
        }
        RuleAction::Spawn { element, at } => {
            let pos = match at {
                Some(p) => *p,
                None => {
                    let id = resolve(world, &Target::This, c)?;
                    world.get_entity(&id).expect("resolved").transform.pos
                }
            };
            let def = world
                .element(element)
                .cloned()
                .ok_or_else(|| format!("element '{element}' does not exist"))?;
            let id = (1..)
                .map(|k| format!("{element}_{k}"))
                .find(|id| world.get_entity(id).is_none())
                .expect("unbounded range always yields a free id");
            world.entities.push(def.instantiate(&id, pos));
            world.events.push(SimEvent::Spawned { entity: id });
        }
        RuleAction::Patch { target, tokens } => {
            let id = resolve(world, target, c)?;
            let idx = world
                .entities
                .iter()
                .position(|e| e.id == id)
                .expect("resolved");
            let backup = world.entities[idx].clone();
            let mut args = vec![id];
            args.extend(tokens.iter().cloned());
            if let Err(err) = apply_entity_patch(world, &args, 1) {
                world.entities[idx] = backup;
                return Err(match err {
                    MotorError::InvalidPatch { msg, .. } => msg,
                    other => other.to_string(),
                });
            }
        }
        RuleAction::Hurt(target, n) => {
            let id = resolve(world, target, c)?;
            if world.get_entity(&id).and_then(|e| e.hp).is_none() {
                return Err(format!("'{id}' has no health (+hp)"));
            }
            hurt(world, &id, *n, t);
        }
        RuleAction::Heal(target, n) => {
            let id = resolve(world, target, c)?;
            let e = world.get_entity_mut(&id).expect("resolved");
            let h =
                e.hp.as_mut()
                    .ok_or_else(|| format!("'{id}' has no health (+hp)"))?;
            h.current = (h.current + n).min(h.max);
        }
        // The scene runner (`project::change_scene`) does the change after the tick.
        RuleAction::Goto { scene, at } => {
            world.logic.goto = Some(GotoRequest {
                scene: scene.clone(),
                at: at.clone(),
            });
        }
        // Save and load requests are handled after the tick by the runner.
        RuleAction::Save(slot) => {
            world.logic.save = Some(slot.clone());
        }
        RuleAction::Load(slot) => {
            world.logic.load = Some(slot.clone());
        }
        RuleAction::Camera { id, seconds } => {
            if world.cam(id).is_none() {
                return Err(format!("camera '{id}' does not exist"));
            }
            if active_cam(world).is_some_and(|c| c.id == *id) {
                return Ok(());
            }
            let is_first = world.cams.first().is_some_and(|c| c.id == *id);
            world.logic.camera = if is_first { None } else { Some(id.clone()) };
            world.events.push(SimEvent::CameraChanged {
                camera: id.clone(),
                seconds: *seconds,
            });
        }
        RuleAction::Shake(seconds) => {
            world.events.push(SimEvent::Shake { seconds: *seconds });
        }
        RuleAction::Sound(s) => {
            world.events.push(SimEvent::Sound {
                file: s.file.clone(),
                vol: s.vol,
            });
        }
        RuleAction::Restart => {
            world.events.push(SimEvent::Restarted);
        }
        RuleAction::Quit => {
            world.events.push(SimEvent::Quit);
        }
    }
    Ok(())
}

/// Takes `n` health from `id` unless it is invulnerable or already at 0.
fn hurt(world: &mut World, id: &str, n: u32, t: &mut Tick) {
    let Some(e) = world.get_entity_mut(id) else {
        return;
    };
    let Some(h) = &mut e.hp else {
        return;
    };
    if h.invuln > 0 || h.current == 0 {
        return;
    }
    h.current = h.current.saturating_sub(n);
    h.invuln = INVULN_TICKS;
    let (hp, max) = (h.current, h.max);
    let sound = own_sound(e, |s| &s.hurt);
    world.events.push(SimEvent::Hurt {
        entity: id.to_string(),
        hp,
        max,
    });
    world.events.extend(sound);
    if hp == 0 {
        world.events.push(SimEvent::Dead {
            entity: id.to_string(),
        });
        t.dead_now.push(id.to_string());
    }
}
