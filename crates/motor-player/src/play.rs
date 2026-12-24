//! The Play loop: fixed ticks of the game and the camera that follows the player.

use glam::Vec2;
use motor_core::project::{game_tick, SceneSource};
use motor_core::{InputState, SaveStore, SceneMode, SimEvent, World};
use motor_render::{follow_height, level_bounds, player_position, Camera};

pub const FIXED_DT: f32 = 1.0 / 60.0;
/// The longest frame that counts: after a stall the game and its camera wait instead of rushing.
const MAX_FRAME: f32 = 0.1;

/// One run of a game, from pressing Play (or opening an exported game) to its end.
#[derive(Debug, Default)]
pub struct PlayLoop {
    /// Seconds not simulated yet, always less than a tick.
    pending: f32,
    /// The camera glides after the player. Until then (the first frame of the run and of each
    /// scene) it jumps to them.
    gliding: bool,
    /// The height the follow camera aims at (see `follow_height`).
    follow_y: f32,
}

impl PlayLoop {
    /// Runs the ticks that fit in `dt` more seconds, with save, load and scene changes.
    pub fn advance(
        &mut self,
        world: &mut World,
        dt: f32,
        input: &InputState,
        src: &dyn SceneSource,
        saves: &mut dyn SaveStore,
    ) -> Vec<SimEvent> {
        let mut events = Vec::new();
        self.pending += dt.min(MAX_FRAME);
        while self.pending >= FIXED_DT {
            self.pending -= FIXED_DT;
            events.extend(self.tick(world, input, src, saves));
        }
        events
    }

    /// Runs one tick.
    pub fn tick(
        &mut self,
        world: &mut World,
        input: &InputState,
        src: &dyn SceneSource,
        saves: &mut dyn SaveStore,
    ) -> Vec<SimEvent> {
        let events = game_tick(world, input.clone(), FIXED_DT, src, saves);
        if events.iter().any(is_new_scene) {
            self.gliding = false;
        }
        events
    }

    /// In a 2D game the camera follows the player smoothly, inside the level. False (and no
    /// change) when there is nobody to follow.
    pub fn follow_player(
        &mut self,
        world: &World,
        camera: &mut Camera,
        aspect: f32,
        dt: f32,
    ) -> bool {
        if world.config.mode != SceneMode::D2 {
            return false;
        }
        let Some((player, grounded)) = player_position(world) else {
            return false;
        };
        let blend = if self.gliding {
            self.follow_y = follow_height(self.follow_y, player.y, grounded);
            1.0 - (-6.0 * dt.min(MAX_FRAME)).exp()
        } else {
            self.follow_y = player.y;
            1.0
        };
        self.gliding = true;
        let target = Vec2::new(player.x, self.follow_y);
        camera.follow_2d(target, level_bounds(world), aspect, blend);
        true
    }
}

/// The world was replaced by another scene.
pub fn is_new_scene(event: &SimEvent) -> bool {
    matches!(
        event,
        SimEvent::SceneChanged { .. } | SimEvent::GameLoaded { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::project::{simulate_game_with_saves, MemSource};
    use motor_core::{parse_dsl, serialize_dsl, InputScript, MemSaves};

    const LEVEL: &str = "scene a mode=2d\ne suelo @rect(200,1) at(100,-0.5) +static +col\n\
        e h @rect(1,1) at(50,0.5) +dyn +col +ctrl_basic\n\
        e puerta @rect(1,3) at(55,1.5) +static +col\non touch(h puerta) -> goto(b)\n";

    fn source() -> MemSource {
        let b = "scene b mode=2d\ne suelo @rect(200,1) at(100,-0.5) +static +col\n\
            e h @rect(1,1) at(120,0.5) +dyn +col +ctrl_basic\n";
        MemSource {
            scenes: vec![("a".into(), LEVEL.into()), ("b".into(), b.into())],
            ..MemSource::default()
        }
    }

    /// Frames of any length give the same game as a scripted run of the same ticks.
    #[test]
    fn frames_match_a_scripted_run() {
        let src = source();
        let script = InputScript::parse("0-1000:right").unwrap();
        let mut scripted = parse_dsl(LEVEL).unwrap();
        let expected = simulate_game_with_saves(
            &mut scripted,
            180,
            FIXED_DT,
            &script,
            &src,
            &mut MemSaves::default(),
        );

        let mut world = parse_dsl(LEVEL).unwrap();
        let mut play = PlayLoop::default();
        let mut events = Vec::new();
        let mut ticks = 0;
        let mut frame = 0;
        while ticks < 180 {
            // 0, 1 or 2 ticks per frame.
            let due = [1, 0, 2][frame % 3];
            let dt = FIXED_DT * due as f32;
            events.extend(play.advance(
                &mut world,
                dt,
                &script.at(0),
                &src,
                &mut MemSaves::default(),
            ));
            ticks += due;
            frame += 1;
        }
        world.input = InputState::default();
        assert_eq!(world.config.name, "b", "the player reached the door");
        assert_eq!(format!("{events:?}"), format!("{expected:?}"));
        assert_eq!(serialize_dsl(&world), serialize_dsl(&scripted));
    }

    #[test]
    fn camera_jumps_on_the_first_frame_and_on_a_new_scene_then_glides() {
        let src = source();
        let mut world = parse_dsl(LEVEL).unwrap();
        let mut play = PlayLoop::default();
        let mut camera = Camera::default_2d();
        assert!(play.follow_player(&world, &mut camera, 1.5, FIXED_DT));
        assert!((camera.pan.x - 50.0).abs() < 0.01, "{:?}", camera.pan);

        world.get_entity_mut("h").unwrap().transform.pos.x = 60.0;
        play.follow_player(&world, &mut camera, 1.5, FIXED_DT);
        assert!(camera.pan.x > 50.0 && camera.pan.x < 55.0, "glides");

        world.logic.goto = Some(motor_core::GotoRequest {
            scene: "b".into(),
            at: None,
        });
        play.tick(
            &mut world,
            &InputState::default(),
            &src,
            &mut MemSaves::default(),
        );
        play.follow_player(&world, &mut camera, 1.5, FIXED_DT);
        assert!((camera.pan.x - 120.0).abs() < 0.01, "{:?}", camera.pan);

        let empty = parse_dsl("scene vacia mode=2d").unwrap();
        assert!(!play.follow_player(&empty, &mut camera, 1.5, FIXED_DT));
    }
}
