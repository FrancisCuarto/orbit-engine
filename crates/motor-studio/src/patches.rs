//! Builds DSL patch lines for edits made in the Studio inspector.

use glam::Vec3;
use motor_core::{
    fmt_f32, format_def, format_hex_color, format_shape, format_sprite, validate_element_name,
    ElementDef, Patrol, RuleAction, RuleEvent, Shape, Sprite, World,
};

/// Smallest size/radius the inspector allows.
pub const MIN_SIZE: f32 = 0.01;

/// Components managed by inspector checkboxes; not allowed as free-form tags.
const RESERVED_TAGS: [&str; 4] = ["static", "dyn", "col", "ctrl_basic"];

pub(crate) fn vec3_args(v: Vec3) -> String {
    format!("{},{},{}", fmt_f32(v.x), fmt_f32(v.y), fmt_f32(v.z))
}

pub fn pos_patch(id: &str, p: Vec3) -> String {
    format!("p {id} at({})", vec3_args(p))
}

pub fn rot_patch(id: &str, r: Vec3) -> String {
    format!("p {id} rot({})", vec3_args(r))
}

pub fn color_patch(id: &str, c: [f32; 4]) -> String {
    format!("p {id} col({})", format_hex_color(c))
}

pub fn shape_patch(id: &str, s: &Shape) -> String {
    let clamped = match *s {
        Shape::Box { size } => Shape::Box {
            size: size.max(Vec3::splat(MIN_SIZE)),
        },
        Shape::Sphere { radius } => Shape::Sphere {
            radius: radius.max(MIN_SIZE),
        },
        Shape::Rect { size } => Shape::Rect {
            size: size.max(glam::Vec2::splat(MIN_SIZE)),
        },
        Shape::Circle { radius } => Shape::Circle {
            radius: radius.max(MIN_SIZE),
        },
    };
    format!("p {id} {}", format_shape(&clamped))
}

/// `comp` is one of `static|dyn|col|ctrl_basic|patrol`.
pub fn component_patch(id: &str, comp: &str, on: bool) -> String {
    format!("p {id} {}{comp}", if on { '+' } else { '-' })
}

pub fn patrol_patch(id: &str, p: &Patrol) -> String {
    format!(
        "p {id} +patrol({}..{} v={})",
        vec3_args(p.start),
        vec3_args(p.end),
        fmt_f32(p.speed)
    )
}

/// Adds (`on`) or removes a free-form tag. Rejects tags that would not survive the DSL.
pub fn tag_patch(id: &str, tag: &str, on: bool) -> Result<String, String> {
    let tag = validate_tag(tag)?;
    Ok(format!("p {id} {}{tag}", if on { '+' } else { '-' }))
}

/// A free-form tag, trimmed, or a Spanish message saying why it can't be used.
pub fn validate_tag(tag: &str) -> Result<&str, String> {
    let tag = tag.trim();
    if tag.is_empty() {
        return Err("la etiqueta está vacía".to_string());
    }
    if tag
        .chars()
        .any(|c| c.is_whitespace() || c == '(' || c == ')')
    {
        return Err(format!("'{tag}': sin espacios ni paréntesis"));
    }
    if tag.starts_with(['+', '-', '@', '#']) {
        return Err(format!("'{tag}': no puede empezar con + - @ #"));
    }
    if RESERVED_TAGS.contains(&tag) {
        return Err(format!(
            "'{tag}' se activa con su casilla, no como etiqueta"
        ));
    }
    Ok(tag)
}

/// Creates or replaces an element (`def ...`); its copies keep their own adjustments.
#[allow(dead_code)] // TEMP: first used by the Elementos/Escena tabs (Tasks 9-10)
pub fn def_patch(def: &ElementDef) -> String {
    format_def(def)
}

/// A new copy of `element` at `at`.
#[allow(dead_code)] // TEMP: first used by the Elementos/Escena tabs (Tasks 9-10)
pub fn instance_patch(id: &str, element: &str, at: Vec3) -> String {
    format!("e {id} :{element} at({})", vec3_args(at))
}

/// Links `id` to `element` and makes it identical to it (keeps position and patrol).
#[allow(dead_code)] // TEMP: first used by the Elementos/Escena tabs (Tasks 9-10)
pub fn link_patch(id: &str, element: &str) -> String {
    format!("p {id} :{element}")
}

/// Deletes an element; its copies stay in the scene as plain entities.
#[allow(dead_code)] // TEMP: first used by the Elementos/Escena tabs (Tasks 9-10)
pub fn delete_element_patch(name: &str) -> String {
    format!("d :{name}")
}

/// Sets (`Some`) or removes (`None`) the image of an entity.
#[allow(dead_code)] // TEMP: first used by the Elementos/Escena tabs (Tasks 9-10)
pub fn sprite_patch(id: &str, sprite: Option<&Sprite>) -> String {
    match sprite {
        Some(s) => format!("p {id} {}", format_sprite(s)),
        None => format!("p {id} -img"),
    }
}

/// Why `name` can't be used for a new element, in Spanish, or `None` if it can.
#[allow(dead_code)] // TEMP: first used by the Elementos/Escena tabs (Tasks 9-10)
pub fn new_element_name_error(name: &str, world: &World) -> Option<String> {
    if name.is_empty() {
        return Some("Escribe un nombre".to_string());
    }
    if validate_element_name(name).is_err() {
        return Some(format!(
            "'{name}': sin espacios ni paréntesis, y sin empezar con + - @ # :"
        ));
    }
    if world.element(name).is_some() {
        return Some(format!("Ya existe un elemento '{name}'"));
    }
    None
}

pub fn delete_patch(id: &str) -> String {
    format!("d {id}")
}

pub fn rule_patch(event: RuleEvent, action: Option<RuleAction>) -> String {
    let event = match event {
        RuleEvent::Goal => "goal",
        RuleEvent::Hazard => "hazard",
        RuleEvent::Oob => "oob",
    };
    let action = match action {
        Some(RuleAction::Win) => "win",
        Some(RuleAction::Lose) => "lose",
        Some(RuleAction::Respawn) => "respawn",
        None => "none",
    };
    format!("on {event} -> {action}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use motor_core::{apply_patch, parse_dsl, Patrol, RuleAction, RuleEvent, Shape, World};

    fn world() -> World {
        parse_dsl("scene t\ne a @box(1,1,1) at(0,0,0)").unwrap()
    }

    #[test]
    fn patches_roundtrip_through_apply_patch() {
        let mut w = world();
        assert_eq!(pos_patch("a", Vec3::new(1.5, 2.0, 0.0)), "p a at(1.5,2,0)");
        for patch in [
            pos_patch("a", Vec3::new(1.5, 2.0, 0.0)),
            rot_patch("a", Vec3::new(0.0, 0.0, 45.0)),
            color_patch("a", [1.0, 0.0, 0.0, 1.0]),
            component_patch("a", "dyn", true),
            patrol_patch(
                "a",
                &Patrol {
                    start: Vec3::ZERO,
                    end: Vec3::new(3.0, 0.0, 0.0),
                    speed: 2.0,
                    progress: 0.0,
                    forward: true,
                },
            ),
            shape_patch("a", &Shape::Sphere { radius: 0.5 }),
        ] {
            apply_patch(&mut w, &patch).unwrap_or_else(|e| panic!("{patch}: {e}"));
        }
        let e = w.get_entity("a").unwrap();
        assert_eq!(e.transform.pos, Vec3::new(1.5, 2.0, 0.0));
        assert_eq!(e.transform.rot.z, 45.0);
        assert_eq!(e.color, [1.0, 0.0, 0.0, 1.0]);
        assert!(e.physics.is_dynamic);
        assert_eq!(e.patrol.unwrap().end, Vec3::new(3.0, 0.0, 0.0));
        assert_eq!(e.shape, Shape::Sphere { radius: 0.5 });

        apply_patch(&mut w, &component_patch("a", "dyn", false)).unwrap();
        assert!(!w.get_entity("a").unwrap().physics.is_dynamic);
        apply_patch(&mut w, &delete_patch("a")).unwrap();
        assert!(w.entities.is_empty());
    }

    #[test]
    fn shape_patch_clamps_min_size() {
        assert_eq!(
            shape_patch(
                "a",
                &Shape::Box {
                    size: Vec3::new(0.0, -1.0, 2.0)
                }
            ),
            "p a @box(0.01,0.01,2)"
        );
        assert_eq!(
            shape_patch("a", &Shape::Circle { radius: -3.0 }),
            "p a @circle(0.01)"
        );
    }

    #[test]
    fn tag_with_whitespace_is_rejected() {
        for bad in ["mi tag", "x(y", "", "+x", "-x", "a)b", "@x"] {
            assert!(
                tag_patch("a", bad, true).is_err(),
                "'{bad}' should be rejected"
            );
        }
        assert_eq!(
            tag_patch("a", "enemigo", true),
            Ok("p a +enemigo".to_string())
        );
        assert_eq!(
            tag_patch("a", "enemigo", false),
            Ok("p a -enemigo".to_string())
        );
    }

    #[test]
    fn element_patches_roundtrip() {
        use motor_core::{ElementDef, Sprite};
        let mut w = world();
        let def = ElementDef::new(
            "bat",
            Shape::Rect {
                size: glam::Vec2::ONE,
            },
        );
        let bat_sprite = Sprite {
            file: "bat.png".into(),
            frames: 2,
            fps: 8.0,
        };
        assert_eq!(
            instance_patch("b1", "bat", Vec3::new(1.0, 2.0, 0.0)),
            "e b1 :bat at(1,2,0)"
        );
        assert_eq!(
            sprite_patch("b1", Some(&bat_sprite)),
            "p b1 img(bat.png frames=2)"
        );
        assert_eq!(sprite_patch("b1", None), "p b1 -img");
        assert_eq!(delete_element_patch("bat"), "d :bat");
        for patch in [
            def_patch(&def),
            instance_patch("b1", "bat", Vec3::new(1.0, 2.0, 0.0)),
            sprite_patch("b1", Some(&bat_sprite)),
            link_patch("b1", "bat"),
            sprite_patch("b1", None),
            delete_element_patch("bat"),
        ] {
            apply_patch(&mut w, &patch).unwrap_or_else(|e| panic!("{patch}: {e}"));
        }
        assert!(w.elements.is_empty());
        assert!(w.get_entity("b1").is_some());
    }

    #[test]
    fn new_element_names_are_checked() {
        let w = parse_dsl("scene t\ndef heroe @rect(1,1)").unwrap();
        assert_eq!(new_element_name_error("murciélago", &w), None);
        for bad in ["", "a b", ":x", "heroe"] {
            assert!(new_element_name_error(bad, &w).is_some(), "{bad}");
        }
        assert_eq!(
            new_element_name_error("heroe", &w).unwrap(),
            "Ya existe un elemento 'heroe'"
        );
    }

    #[test]
    fn rule_patch_lines() {
        assert_eq!(
            rule_patch(RuleEvent::Goal, Some(RuleAction::Win)),
            "on goal -> win"
        );
        assert_eq!(rule_patch(RuleEvent::Oob, None), "on oob -> none");
        let mut w = world();
        apply_patch(
            &mut w,
            &rule_patch(RuleEvent::Hazard, Some(RuleAction::Respawn)),
        )
        .unwrap();
        assert_eq!(w.rule_for(RuleEvent::Hazard), Some(RuleAction::Respawn));
    }
}
