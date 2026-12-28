use crate::camera::active_cam;
use crate::dsl::fmt_f32;
use crate::sim::{aabb_overlap, broadphase_pairs, OUT_OF_BOUNDS_Y};
use crate::types::{GameStatus, SceneMode, Shape, World};
use crate::ui::{screen_of, UiKind};

/// Short status label (`playing|won|lost`).
pub fn status_str(status: GameStatus) -> &'static str {
    match status {
        GameStatus::Playing => "playing",
        GameStatus::Won => "won",
        GameStatus::Lost => "lost",
    }
}

/// Returns an ultra-compact (<150 tokens) summary of the current `World` state.
pub fn inspect_world_summary(world: &World) -> String {
    let mode = match world.config.mode {
        SceneMode::D2 => "2d",
        SceneMode::D3 => "3d",
    };
    let total = world.entities.len();
    let dyn_count = world
        .entities
        .iter()
        .filter(|e| e.physics.is_dynamic)
        .count();
    let static_count = world
        .entities
        .iter()
        .filter(|e| e.physics.is_static)
        .count();
    let col_count = world
        .entities
        .iter()
        .filter(|e| e.physics.has_collider)
        .count();
    let oob_count = world
        .entities
        .iter()
        .filter(|e| e.transform.pos.y < OUT_OF_BOUNDS_Y)
        .count();

    let mut out = format!(
        "scene:{}({}) tick:{} ents:{} dyn:{} static:{} col:{} events:{}",
        world.config.name,
        mode,
        world.tick,
        total,
        dyn_count,
        static_count,
        col_count,
        world.events.len()
    );
    if oob_count > 0 {
        out.push_str(&format!(" oob:{oob_count}"));
    }
    if !world.rules.is_empty() {
        out.push_str(&format!(" rules:{}", world.rules.len()));
    }
    if !world.vars.is_empty() {
        let vars: Vec<String> = world
            .vars
            .iter()
            .map(|v| format!("{}={}", v.name, fmt_f32(v.value)))
            .collect();
        out.push_str(&format!(" vars:{}", vars.join(",")));
    }
    if !world.cams.is_empty() {
        let active = active_cam(world).map(|c| c.id.as_str());
        let cams: Vec<String> = world
            .cams
            .iter()
            .map(|c| {
                if Some(c.id.as_str()) == active {
                    format!("{}*", c.id)
                } else {
                    c.id.clone()
                }
            })
            .collect();
        out.push_str(&format!(" cams:{}", cams.join(",")));
    }
    let screen = screen_of(world.status);
    let ui_ids: Vec<&str> = world
        .ui
        .iter()
        .filter(|u| u.screen == screen && !matches!(u.kind, UiKind::Button { .. }))
        .map(|u| u.id.as_str())
        .collect();
    if !ui_ids.is_empty() {
        out.push_str(&format!(" ui:{}", ui_ids.join(",")));
    }
    let buttons: Vec<&str> = world
        .ui
        .iter()
        .filter(|u| u.screen == screen && matches!(u.kind, UiKind::Button { .. }))
        .map(|u| u.id.as_str())
        .collect();
    if !buttons.is_empty() {
        out.push_str(&format!(" buttons:{}", buttons.join(",")));
    }
    if let Some(music) = &world.config.music {
        out.push_str(&format!(" music:{}", music.file));
    }
    if world.status != GameStatus::Playing {
        out.push_str(&format!(" status:{}", status_str(world.status)));
    }
    out
}

/// Returns all pairs `(a_id, b_id)` of entities whose AABBs currently overlap.
pub fn check_overlaps(world: &World) -> Vec<(String, String)> {
    let is_2d = world.config.mode == SceneMode::D2;
    broadphase_pairs(&world.entities, 0.0)
        .into_iter()
        .filter(|&(i, j)| aabb_overlap(&world.entities[i], &world.entities[j], is_2d).is_some())
        .map(|(i, j)| (world.entities[i].id.clone(), world.entities[j].id.clone()))
        .collect()
}

/// Returns a compact single-line state string for entity `id`, or `None` if not found.
pub fn get_entity_state(world: &World, id: &str) -> Option<String> {
    let e = world.get_entity(id)?;
    let p = e.transform.pos;
    let v = e.physics.velocity;
    let shape = match e.shape {
        Shape::Box { size } => format!(
            "box({},{},{})",
            fmt_f32(size.x),
            fmt_f32(size.y),
            fmt_f32(size.z)
        ),
        Shape::Sphere { radius } => format!("sphere({})", fmt_f32(radius)),
        Shape::Rect { size } => format!("rect({},{})", fmt_f32(size.x), fmt_f32(size.y)),
        Shape::Circle { radius } => format!("circle({})", fmt_f32(radius)),
    };

    let mut s = format!(
        "{} shape={} pos=({},{},{}) vel=({},{},{}) grounded={}",
        e.id,
        shape,
        fmt_f32(p.x),
        fmt_f32(p.y),
        fmt_f32(p.z),
        fmt_f32(v.x),
        fmt_f32(v.y),
        fmt_f32(v.z),
        e.physics.grounded
    );
    if let Some(patrol) = &e.patrol {
        s.push_str(&format!(
            " patrol={:.2}{}",
            patrol.progress,
            if patrol.forward { "->" } else { "<-" }
        ));
    }
    if !e.tags.is_empty() {
        s.push_str(&format!(" tags=[{}]", e.tags.join(",")));
    }
    if let Some(element) = &e.element {
        s.push_str(&format!(" element={element}"));
    }
    if let Some(h) = e.hp {
        s.push_str(&format!(" hp={}/{}", h.current, h.max));
        if h.invuln > 0 {
            s.push_str(" invuln");
        }
    }
    if let Some(sprite) = &e.sprite {
        s.push_str(&format!(" img={}", sprite.file));
    }
    if let Some(model) = &e.model {
        s.push_str(&format!(" mdl={}", model.file));
    }
    if let Some(sfx) = &e.sfx {
        let files: Vec<String> = [
            ("jump", &sfx.jump),
            ("land", &sfx.land),
            ("hurt", &sfx.hurt),
        ]
        .into_iter()
        .filter_map(|(key, file)| Some(format!("{key}:{}", file.as_ref()?)))
        .collect();
        s.push_str(&format!(" sfx={}", files.join(",")));
    }
    Some(s)
}

/// Returns a compact spatial report of overlaps, out-of-bounds entities, and positions.
pub fn probe_spatial(world: &World) -> String {
    let overlaps = check_overlaps(world);
    let overlap_str = if overlaps.is_empty() {
        "none".to_string()
    } else {
        overlaps
            .iter()
            .map(|(a, b)| format!("{a}<->{b}"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let oob: Vec<&str> = world
        .entities
        .iter()
        .filter(|e| e.transform.pos.y < OUT_OF_BOUNDS_Y)
        .map(|e| e.id.as_str())
        .collect();
    let oob_str = if oob.is_empty() {
        "none".to_string()
    } else {
        oob.join(", ")
    };

    let mut lines = vec![
        format!(
            "tick:{} ents:{} status:{}",
            world.tick,
            world.entities.len(),
            status_str(world.status)
        ),
        format!("overlaps: {overlap_str}"),
        format!("oob: {oob_str}"),
        "pos:".to_string(),
    ];

    for e in &world.entities {
        let p = e.transform.pos;
        let mut line = format!(
            "  {} ({},{},{})",
            e.id,
            fmt_f32(p.x),
            fmt_f32(p.y),
            fmt_f32(p.z)
        );
        if e.physics.grounded {
            line.push_str(" grounded");
        }
        lines.push(line);
    }

    lines.join("\n")
}
