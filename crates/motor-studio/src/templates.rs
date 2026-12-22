//! Ready-made entities for the "+" menu.

use glam::Vec3;
use motor_core::World;

use crate::i18n::t;
use crate::patches::vec3_args;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityTemplate {
    Box,
    Sphere,
    Rect,
    Circle,
    Player,
    MovingPlatform,
    Goal,
    Hazard,
}

impl EntityTemplate {
    pub const ALL: [EntityTemplate; 8] = [
        EntityTemplate::Box,
        EntityTemplate::Sphere,
        EntityTemplate::Rect,
        EntityTemplate::Circle,
        EntityTemplate::Player,
        EntityTemplate::MovingPlatform,
        EntityTemplate::Goal,
        EntityTemplate::Hazard,
    ];

    pub fn label(self) -> &'static str {
        match self {
            EntityTemplate::Box => t("Box", "Caja"),
            EntityTemplate::Sphere => t("Sphere", "Esfera"),
            EntityTemplate::Rect => t("Rectangle", "Rectángulo"),
            EntityTemplate::Circle => t("Circle", "Círculo"),
            EntityTemplate::Player => t("Player", "Jugador"),
            EntityTemplate::MovingPlatform => t("Moving platform", "Plataforma móvil"),
            EntityTemplate::Goal => t("Goal", "Meta"),
            EntityTemplate::Hazard => t("Hazard", "Peligro"),
        }
    }

    pub fn id_prefix(self) -> &'static str {
        match self {
            EntityTemplate::Box => "box",
            EntityTemplate::Sphere => "sphere",
            EntityTemplate::Rect => "rect",
            EntityTemplate::Circle => "circle",
            EntityTemplate::Player => "player",
            EntityTemplate::MovingPlatform => "plat",
            EntityTemplate::Goal => "goal",
            EntityTemplate::Hazard => "hazard",
        }
    }

    /// DSL `e ...` line creating this template with id `id` at `at`.
    pub fn add_patch(self, id: &str, at: Vec3) -> String {
        let pos = vec3_args(at);
        let rest = match self {
            EntityTemplate::Box => "@box(1,1,1) col(#9aa5b1) +col".to_string(),
            EntityTemplate::Sphere => "@sphere(0.5) col(#7fb7be) +col".to_string(),
            EntityTemplate::Rect => "@rect(1,1) col(#c3a6ff) +col".to_string(),
            EntityTemplate::Circle => "@circle(0.5) col(#ffb3c1) +col".to_string(),
            EntityTemplate::Player => "@box(1,2,1) col(#4cc9f0) +dyn +col +ctrl_basic".to_string(),
            EntityTemplate::MovingPlatform => format!(
                "@box(3,0.5,2) col(#f72585) +col +patrol({pos}..{} v=2)",
                vec3_args(at + Vec3::new(3.0, 0.0, 0.0))
            ),
            EntityTemplate::Goal => "@sphere(0.5) col(#ffd166) +static +col +goal".to_string(),
            EntityTemplate::Hazard => "@box(1,0.5,1) col(#ef476f) +hazard".to_string(),
        };
        let (shape, extras) = rest.split_once(' ').unwrap_or((rest.as_str(), ""));
        format!("e {id} {shape} at({pos}) {extras}")
            .trim_end()
            .to_string()
    }
}

/// First unused id of the form `<prefix>1`, `<prefix>2`, ...
pub fn next_free_id(world: &World, prefix: &str) -> String {
    (1..)
        .map(|n| format!("{prefix}{n}"))
        .find(|id| world.get_entity(id).is_none())
        .expect("unbounded range always yields a free id")
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use motor_core::{apply_patch, parse_dsl, World};

    #[test]
    fn templates_are_valid_dsl() {
        for t in EntityTemplate::ALL {
            let mut w = World::new();
            let patch = t.add_patch("x1", Vec3::ZERO);
            apply_patch(&mut w, &patch).unwrap_or_else(|e| panic!("{}: {patch}: {e}", t.label()));
            let e = w.get_entity("x1").unwrap();
            match t {
                EntityTemplate::Player => assert!(e.controller.is_some() && e.physics.is_dynamic),
                EntityTemplate::Goal => assert!(e.has_tag("goal")),
                EntityTemplate::Hazard => assert!(e.has_tag("hazard")),
                EntityTemplate::MovingPlatform => assert!(e.patrol.is_some()),
                _ => {}
            }
        }
        let labels: Vec<&str> = EntityTemplate::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(
            labels,
            [
                "Caja",
                "Esfera",
                "Rectángulo",
                "Círculo",
                "Jugador",
                "Plataforma móvil",
                "Meta",
                "Peligro"
            ]
        );
    }

    #[test]
    fn next_free_id_skips_taken() {
        let w = parse_dsl("scene t\ne box1 @box(1,1,1) at(0,0,0)\ne box2 @box(1,1,1) at(0,0,0)")
            .unwrap();
        assert_eq!(next_free_id(&w, "box"), "box3");
        assert_eq!(next_free_id(&World::new(), "box"), "box1");
    }
}
