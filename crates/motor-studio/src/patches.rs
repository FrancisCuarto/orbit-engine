//! Builds DSL patch lines for edits made in the Studio inspector.

use glam::Vec3;
use motor_core::{
    fmt_f32, format_cam, format_def, format_hex_color, format_model, format_sfx, format_shape,
    format_sound, format_sprite, validate_element_name, Cam, ElementDef, ModelRef, Patrol,
    RuleEvent, Sfx, Shape, Sound, Sprite, World,
};

use crate::i18n::{t, tf};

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
        return Err(t("the tag is empty", "la etiqueta está vacía").to_string());
    }
    if tag
        .chars()
        .any(|c| c.is_whitespace() || c == '(' || c == ')')
    {
        return Err(tf!(
            "'{tag}': no spaces or parentheses",
            "'{tag}': sin espacios ni paréntesis"
        ));
    }
    if tag.starts_with(['+', '-', '@', '#']) {
        return Err(tf!(
            "'{tag}': it cannot start with + - @ #",
            "'{tag}': no puede empezar con + - @ #"
        ));
    }
    if RESERVED_TAGS.contains(&tag) {
        return Err(tf!(
            "'{tag}' is turned on with its checkbox, not as a tag",
            "'{tag}' se activa con su casilla, no como etiqueta"
        ));
    }
    Ok(tag)
}

/// Creates or replaces an element (`def ...`); its copies keep their own adjustments.
pub fn def_patch(def: &ElementDef) -> String {
    format_def(def)
}

/// A new copy of `element` at `at`.
pub fn instance_patch(id: &str, element: &str, at: Vec3) -> String {
    format!("e {id} :{element} at({})", vec3_args(at))
}

/// Links `id` to `element` and makes it identical to it (keeps position and patrol).
pub fn link_patch(id: &str, element: &str) -> String {
    format!("p {id} :{element}")
}

/// Deletes an element; its copies stay in the scene as plain entities.
pub fn delete_element_patch(name: &str) -> String {
    format!("d :{name}")
}

/// Moves an element to the game's shared elements file (every scene can use it).
pub fn share_element(name: &str) -> String {
    format!("share {name}")
}

/// Brings the game's shared elements into a scene that does not use them yet: each one is
/// defined (replacing a scene element with the same name) and shared.
pub fn adopt_library(defs: &[ElementDef]) -> String {
    defs.iter()
        .map(|d| format!("{}\nshare {}", format_def(d), d.name))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Sets (`Some`) or removes (`None`) the image of an entity.
pub fn sprite_patch(id: &str, sprite: Option<&Sprite>) -> String {
    match sprite {
        Some(s) => format!("p {id} {}", format_sprite(s)),
        None => format!("p {id} -img"),
    }
}

/// Sets (`mdl(...)`) or removes (`-mdl`) an entity's 3D model.
pub fn model_patch(id: &str, model: Option<&ModelRef>) -> String {
    match model {
        Some(m) => format!("p {id} {}", format_model(m)),
        None => format!("p {id} -mdl"),
    }
}

/// Reshapes the body to the model's proportions (`size` = width, height, depth), keeping
/// the body's current height. Round shapes become boxes/rectangles. `None` when the model
/// has no size.
pub fn fit_body_patch(id: &str, shape: &Shape, size: [f32; 3]) -> Option<String> {
    let model = Vec3::from_array(size);
    let height = match *shape {
        Shape::Box { size } => size.y,
        Shape::Rect { size } => size.y,
        Shape::Sphere { radius } | Shape::Circle { radius } => 2.0 * radius,
    };
    let reference = if model.y > 1e-6 {
        model.y
    } else {
        model.max_element()
    };
    if reference <= 1e-6 {
        return None;
    }
    let scaled = model * (height / reference);
    let new_shape = match shape {
        Shape::Box { .. } | Shape::Sphere { .. } => Shape::Box {
            size: scaled.max(Vec3::splat(0.01)),
        },
        Shape::Rect { .. } | Shape::Circle { .. } => Shape::Rect {
            size: scaled.truncate().max(glam::Vec2::splat(0.01)),
        },
    };
    Some(shape_patch(id, &new_shape))
}

/// Why `name` can't be used for a new element, in Spanish, or `None` if it can.
pub fn new_element_name_error(name: &str, world: &World) -> Option<String> {
    if name.is_empty() {
        return Some(t("Type a name", "Escribe un nombre").to_string());
    }
    if validate_element_name(name).is_err() {
        return Some(tf!(
            "'{name}': no spaces or parentheses, and it cannot start with + - @ # :",
            "'{name}': sin espacios ni paréntesis, y sin empezar con + - @ # :"
        ));
    }
    if world.element(name).is_some() {
        return Some(tf!(
            "There is already an element '{name}'",
            "Ya existe un elemento '{name}'"
        ));
    }
    None
}

pub fn sfx_patch(id: &str, sfx: Option<&Sfx>) -> String {
    match sfx {
        Some(sfx) => format!("p {id} {}", format_sfx(sfx)),
        None => format!("p {id} -sfx"),
    }
}

pub fn music_patch(music: Option<&Sound>) -> String {
    let music = music.map_or("none".to_string(), format_sound);
    format!("scene music={music}")
}

pub fn delete_patch(id: &str) -> String {
    format!("d {id}")
}

/// Removes the rule for `event`.
pub fn rule_remove(event: &RuleEvent) -> String {
    format!("on {} -> none", motor_core::logic::format_event(event))
}

/// Creates or changes a scene variable.
pub fn var_line(name: &str, initial: f32, max: Option<f32>) -> String {
    motor_core::logic::format_var(&motor_core::Var::new(name, initial, max))
}

pub fn var_remove(name: &str) -> String {
    format!("var {name} none")
}

/// Sets an input action's keys (`input dash=Shift,PadB`). With no keys it removes the scene's
/// own action or gives a built-in one its usual keys back.
pub fn set_input(action: &str, keys: &[String]) -> String {
    format!("input {action}={}", keys.join(","))
}

/// Gives `id` health `n`, or takes its health away.
pub fn hp_patch(id: &str, hp: Option<u32>) -> String {
    match hp {
        Some(n) => format!("p {id} {}", motor_core::format_hp(n)),
        None => format!("p {id} -hp"),
    }
}

/// Creates or replaces a camera.
pub fn cam_line(cam: &Cam) -> String {
    format_cam(cam)
}

pub fn cam_remove(id: &str) -> String {
    format!("cam {id} none")
}

/// Writes the cameras again with `id` first: the one the scene starts with.
pub fn cam_first(world: &World, id: &str) -> String {
    let (first, rest): (Vec<_>, Vec<_>) = world.cams.iter().partition(|c| c.id == id);
    let remove = world.cams.iter().map(|c| cam_remove(&c.id));
    let write = first.into_iter().chain(rest).map(cam_line);
    remove.chain(write).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sfx_patch_roundtrip() {
        use crate::edit::EditSession;
        use motor_core::has_overrides;
        let world =
            parse_dsl("scene a mode=2d\ndef hero @rect(1,1) sfx(land=b.wav)\ne h :hero at(0,0)\n");
        let mut session = EditSession::new(world.unwrap());
        let of = |s: &EditSession| s.world().get_entity("h").unwrap().sfx.clone();
        let differs = |s: &EditSession| {
            has_overrides(&s.world().elements[0], s.world().get_entity("h").unwrap())
        };
        let from_element = of(&session);

        let mut sfx = Sfx {
            jump: Some("a.wav".to_string()),
            land: None,
            hurt: None,
            vol: 1.0,
        };
        session.apply(&sfx_patch("h", Some(&sfx))).unwrap();
        assert_eq!(of(&session), Some(sfx.clone()));
        assert!(differs(&session), "a copy's own sounds");
        sfx.hurt = Some("c.wav".to_string());
        sfx.vol = 0.5;
        session.apply(&sfx_patch("h", Some(&sfx))).unwrap();
        assert_eq!(of(&session), Some(sfx.clone()));

        assert_eq!(sfx_patch("h", None), "p h -sfx");
        session.apply(&sfx_patch("h", None)).unwrap();
        assert_eq!(of(&session), None);
        assert!(session.undo());
        assert_eq!(of(&session), Some(sfx));

        // "Igual que el elemento".
        session.apply(&link_patch("h", "hero")).unwrap();
        assert_eq!(of(&session), from_element);
        assert!(!differs(&session));
    }
    use glam::{Vec2, Vec3};
    use motor_core::{apply_patch, parse_dsl, Patrol, Shape, World};

    fn world() -> World {
        parse_dsl("scene t\ne a @box(1,1,1) at(0,0,0)").unwrap()
    }

    #[test]
    fn model_patches_set_remove_and_fit_the_body() {
        use motor_core::{ModelFit, ModelRef};
        let mut w = world();
        let m = ModelRef {
            file: "casa.glb".into(),
            fit: ModelFit::Stretch,
        };
        assert_eq!(model_patch("a", Some(&m)), "p a mdl(casa.glb fit=stretch)");
        apply_patch(&mut w, &model_patch("a", Some(&m))).unwrap();
        assert_eq!(w.get_entity("a").unwrap().model, Some(m));
        apply_patch(&mut w, &model_patch("a", None)).unwrap();
        assert_eq!(w.get_entity("a").unwrap().model, None);

        // The body keeps its height and takes the model's proportions.
        let box2 = Shape::Box {
            size: Vec3::new(1.0, 2.0, 1.0),
        };
        assert_eq!(
            fit_body_patch("a", &box2, [2.2, 1.0, 0.5]).as_deref(),
            Some("p a @box(4.4,2,1)")
        );
        let ball = Shape::Sphere { radius: 0.5 };
        assert_eq!(
            fit_body_patch("a", &ball, [2.0, 1.0, 1.0]).as_deref(),
            Some("p a @box(2,1,1)")
        );
        let rect = Shape::Rect {
            size: Vec2::new(1.0, 1.0),
        };
        assert_eq!(
            fit_body_patch("a", &rect, [3.0, 1.5, 9.0]).as_deref(),
            Some("p a @rect(2,1)")
        );
        assert_eq!(fit_body_patch("a", &box2, [0.0, 0.0, 0.0]), None);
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
            ..Sprite::still("bat.png")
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
    fn set_input_patch_and_undo() {
        let keys = |s: &crate::edit::EditSession| motor_core::effective_bindings(s.world());
        let mut s = crate::edit::EditSession::new(parse_dsl("scene t").unwrap());
        let before = keys(&s);
        assert_eq!(
            set_input("dash", &["Shift".into(), "PadB".into()]),
            "input dash=Shift,PadB"
        );
        s.apply(&set_input("dash", &["Shift".into(), "PadB".into()]))
            .unwrap();
        s.apply(&set_input("jump", &["Enter".into()])).unwrap();
        assert_eq!(s.world().inputs.len(), 2);
        s.apply(&set_input("jump", &[])).unwrap();
        assert_eq!(s.world().inputs.len(), 1);
        assert!(s.undo());
        assert!(s.undo());
        assert!(s.undo());
        assert_eq!(keys(&s), before);
    }

    #[test]
    fn share_element_is_one_undo_step() {
        let mut s =
            crate::edit::EditSession::new(parse_dsl("scene t\ndef heroe @rect(1,1)").unwrap());
        s.apply(&share_element("heroe")).unwrap();
        assert!(s.world().element("heroe").unwrap().shared);
        assert!(s.undo());
        assert!(!s.world().element("heroe").unwrap().shared);
        assert!(s.world().library.is_none());
    }

    #[test]
    fn adopt_library_patch_loads_defs() {
        let lib = motor_core::parse_library(
            "elementos.dsl",
            "def moneda @circle(0.3) col(#ffd54f)\ndef llave @rect(0.5,0.2)",
        )
        .unwrap();
        let mut w =
            parse_dsl("scene t\ndef moneda @rect(1,1)\ne m :moneda at(0,0)\ndef cofre @rect(1,1)")
                .unwrap();
        apply_patch(&mut w, &adopt_library(&lib)).unwrap();
        let shared: Vec<_> = w
            .elements
            .iter()
            .filter(|d| d.shared)
            .map(|d| d.name.as_str())
            .collect();
        assert_eq!(shared, ["moneda", "llave"]);
        assert!(!w.element("cofre").unwrap().shared);
        // The local coin took the shared coin's shape, and its copy followed.
        assert_eq!(
            w.get_entity("m").unwrap().shape,
            Shape::Circle { radius: 0.3 }
        );
    }
}
