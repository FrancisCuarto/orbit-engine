//! Reusable elements: a copy is its element plus its own differences ("overrides").

use glam::Vec3;

use crate::dsl::{
    apply_look_token, format_hex_color, format_hp, format_model, format_sfx, format_shape,
    format_sprite,
};
use crate::types::{BasicController, ElementDef, Entity, Health, Shape};

impl ElementDef {
    /// A plain element (`#cccccc`, no image, no components).
    pub fn new(name: impl Into<String>, shape: Shape) -> Self {
        let proto = Entity::new("", shape, Vec3::ZERO);
        Self::from_entity(name, &proto)
    }

    /// Takes the element-controlled fields of `e`.
    pub(crate) fn from_entity(name: impl Into<String>, e: &Entity) -> Self {
        Self {
            name: name.into(),
            shape: e.shape,
            color: e.color,
            sprite: e.sprite.clone(),
            model: e.model.clone(),
            sfx: e.sfx.clone(),
            is_static: e.physics.is_static,
            is_dynamic: e.physics.is_dynamic,
            has_collider: e.physics.has_collider,
            controller: e.controller.is_some(),
            hp: e.hp.map(|h| h.max),
            tags: e.tags.clone(),
            shared: false,
        }
    }

    /// Makes `e` look and behave exactly like this element and links it to it. Keeps the
    /// copy's own id, position, rotation, spawn point, patrol and motion.
    pub fn apply_to(&self, e: &mut Entity) {
        e.shape = self.shape;
        e.color = self.color;
        e.sprite = self.sprite.clone();
        e.model = self.model.clone();
        e.sfx = self.sfx.clone();
        e.physics.is_static = self.is_static;
        if e.physics.is_dynamic && !self.is_dynamic {
            e.physics.velocity = Vec3::ZERO;
            e.physics.grounded = false;
        }
        e.physics.is_dynamic = self.is_dynamic;
        e.physics.has_collider = self.has_collider;
        if !self.controller {
            e.controller = None;
        } else if e.controller.is_none() {
            e.controller = Some(BasicController::default());
        }
        if e.hp.map(|h| h.max) != self.hp {
            e.hp = self.hp.map(Health::full);
        }
        e.tags = self.tags.clone();
        e.element = Some(self.name.clone());
    }

    /// A new copy of this element at `pos`.
    pub fn instantiate(&self, id: &str, pos: Vec3) -> Entity {
        let mut e = Entity::new(id, self.shape, pos);
        self.apply_to(&mut e);
        e
    }
}

/// DSL tokens describing how `e` differs from `def` (empty when it is an exact copy).
/// Shape, color and image are compared by their DSL text, so rounding never invents
/// differences.
pub fn override_tokens(def: &ElementDef, e: &Entity) -> Vec<String> {
    let mut out = Vec::new();

    let shape = format_shape(&e.shape);
    if shape != format_shape(&def.shape) {
        out.push(shape);
    }
    let color = format_hex_color(e.color);
    if color != format_hex_color(def.color) {
        out.push(format!("col({color})"));
    }
    match (&e.sprite, &def.sprite) {
        (Some(a), Some(b)) if format_sprite(a) == format_sprite(b) => {}
        (Some(a), _) => out.push(format_sprite(a)),
        (None, Some(_)) => out.push("-img".to_string()),
        (None, None) => {}
    }
    match (&e.model, &def.model) {
        (Some(a), Some(b)) if format_model(a) == format_model(b) => {}
        (Some(a), _) => out.push(format_model(a)),
        (None, Some(_)) => out.push("-mdl".to_string()),
        (None, None) => {}
    }
    match (&e.sfx, &def.sfx) {
        (Some(a), Some(b)) if format_sfx(a) == format_sfx(b) => {}
        (Some(a), _) => out.push(format_sfx(a)),
        (None, Some(_)) => out.push("-sfx".to_string()),
        (None, None) => {}
    }
    for (comp, mine, theirs) in [
        ("static", e.physics.is_static, def.is_static),
        ("dyn", e.physics.is_dynamic, def.is_dynamic),
        ("col", e.physics.has_collider, def.has_collider),
        ("ctrl_basic", e.controller.is_some(), def.controller),
    ] {
        if mine != theirs {
            out.push(format!("{}{comp}", if mine { '+' } else { '-' }));
        }
    }
    let my_hp = e.hp.map(|h| h.max);
    if my_hp != def.hp {
        out.push(my_hp.map_or_else(|| "-hp".to_string(), format_hp));
    }
    for tag in &def.tags {
        if !e.has_tag(tag) {
            out.push(format!("-{tag}"));
        }
    }
    for tag in &e.tags {
        if !def.tags.contains(tag) {
            out.push(format!("+{tag}"));
        }
    }
    out
}

/// Moves the copy `e` from element version `old` to `new`, keeping its own overrides:
/// fields that matched `old` follow `new`, fields that differed stay as they were.
pub(crate) fn rebase(e: &mut Entity, old: &ElementDef, new: &ElementDef) -> Result<(), String> {
    let overrides = override_tokens(old, e);
    new.apply_to(e);
    for tok in &overrides {
        apply_look_token(e, tok)?;
    }
    Ok(())
}

/// True when the copy `e` differs from `def` in any element-controlled field.
pub fn has_overrides(def: &ElementDef, e: &Entity) -> bool {
    !override_tokens(def, e).is_empty()
}

/// Element names: not empty, no whitespace or parentheses, not starting with `+ - @ # :`.
/// Accents and `ñ` are fine.
pub fn validate_element_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("element name is empty".to_string());
    }
    if name
        .chars()
        .any(|c| c.is_whitespace() || c == '(' || c == ')')
    {
        return Err(format!(
            "invalid element name '{name}': no spaces or parentheses"
        ));
    }
    if name.starts_with(['+', '-', '@', '#', ':']) {
        return Err(format!(
            "invalid element name '{name}': cannot start with + - @ # :"
        ));
    }
    Ok(())
}
