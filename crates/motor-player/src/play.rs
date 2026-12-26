//! The Play loop: fixed ticks of the game and the camera it is seen from.

use motor_core::project::{game_tick, SceneSource};
use motor_core::{InputState, SaveStore, SimEvent, World};
use motor_render::{Camera, GameCamera};

pub const FIXED_DT: f32 = 1.0 / 60.0;
/// The longest frame that counts: after a stall the game and its camera wait instead of rushing.
const MAX_FRAME: f32 = 0.1;

/// One run of a game, from pressing Play (or opening an exported game) to its end.
#[derive(Debug, Default)]
pub struct PlayLoop {
    /// Seconds not simulated yet, always less than a tick.
    pending: f32,
    camera: GameCamera,
    /// The game went from a scene with cameras to one without: their angle and zoom stay there.
    reset_view: bool,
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
        let had_cams = !world.cams.is_empty();
        let events = game_tick(world, input.clone(), FIXED_DT, src, saves);
        self.camera.observe(&events);
        if events.iter().any(is_new_scene) {
            self.camera.cut();
            self.reset_view |= had_cams && world.cams.is_empty();
        }
        events
    }

    /// Moves the view to the scene's active camera or, in a 2D scene without any, after the
    /// player. False when it leaves the view as it was.
    pub fn move_camera(
        &mut self,
        world: &World,
        camera: &mut Camera,
        aspect: f32,
        dt: f32,
    ) -> bool {
        let reset = std::mem::take(&mut self.reset_view) || camera.mode != world.config.mode;
        if reset {
            *camera = Camera::for_mode(world.config.mode);
        }
        self.camera.update(world, camera, aspect, dt.min(MAX_FRAME)) || reset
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
        assert!(play.move_camera(&world, &mut camera, 1.5, FIXED_DT));
        assert!((camera.pan.x - 50.0).abs() < 0.01, "{:?}", camera.pan);

        world.get_entity_mut("h").unwrap().transform.pos.x = 60.0;
        play.move_camera(&world, &mut camera, 1.5, FIXED_DT);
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
        play.move_camera(&world, &mut camera, 1.5, FIXED_DT);
        assert!((camera.pan.x - 120.0).abs() < 0.01, "{:?}", camera.pan);

        let empty = parse_dsl("scene vacia mode=2d").unwrap();
        assert!(!play.move_camera(&empty, &mut camera, 1.5, FIXED_DT));
    }

    /// A game of scenes `a` (played first) and `b`, seen for `ticks` frames of one tick.
    fn seen(a: &str, b: &str, ticks: u32) -> (World, Camera) {
        let src = MemSource {
            scenes: vec![("a".into(), a.into()), ("b".into(), b.into())],
            ..MemSource::default()
        };
        let mut world = parse_dsl(a).unwrap();
        let mut camera = Camera::for_mode(world.config.mode);
        let mut play = PlayLoop::default();
        let input = InputState::default();
        for _ in 0..ticks {
            play.tick(&mut world, &input, &src, &mut MemSaves::default());
            play.move_camera(&world, &mut camera, 1.5, FIXED_DT);
        }
        (world, camera)
    }

    const FIXED: &str = "scene a mode=3d\ncam b at(1,2,9) look(1,2,1)\n";

    #[test]
    fn camera_action_moves_the_view_in_play() {
        let a = "scene a mode=3d\ncam a follow=h\ncam b at(1,2,9) look(1,2,1)\n\
            e h @box(1,1,1) at(0,0,0)\non timer(0.1) -> camera(b 0.1)\n";
        let (world, camera) = seen(a, FIXED, 5);
        assert_eq!(camera, motor_render::camera_of(&world, "a", 1.5).unwrap());
        let (world, camera) = seen(a, FIXED, 20);
        assert_eq!(camera, motor_render::camera_of(&world, "b", 1.5).unwrap());

        // A transition that was under way ends with its scene.
        let a = format!("{a}on timer(0.15) -> goto(b)\n");
        let (world, camera) = seen(&a, FIXED, 10);
        assert_eq!(world.cams.len(), 1, "in scene b");
        assert_eq!(camera, motor_render::camera_of(&world, "b", 1.5).unwrap());
    }

    #[test]
    fn leaving_a_camera_scene_resets_the_view() {
        let a = format!("{FIXED}on timer(0.05) -> goto(b)\n");
        let (_, camera) = seen(&a, "scene b mode=3d\ne h @box(1,1,1) at(5,0,0)\n", 10);
        assert_eq!(camera, Camera::default_3d());
    }

    #[test]
    fn camera_zoom_does_not_leak_into_scenes_without_cameras() {
        let a = "scene a mode=2d\ncam a follow=h zoom=2\ne h @rect(1,1) at(0,0)\n\
            on timer(0.05) -> goto(b)\n";
        assert_eq!(seen(a, LEVEL, 1).1.zoom, 2.0);
        let (_, camera) = seen(a, LEVEL, 10);
        assert_eq!(camera.zoom, 1.0);
        assert!((camera.pan.x - 50.0).abs() < 0.01, "follows the player");
    }

    #[test]
    fn scenes_without_cameras_keep_the_view_on_goto() {
        let a = "scene a mode=2d\ne h @rect(1,1) at(7,3) +ctrl_basic\non timer(0.05) -> goto(b)\n";
        let before = seen(a, "scene b mode=2d\n", 1).1;
        assert!(before.pan.x > 1.0);
        assert_eq!(seen(a, "scene b mode=2d\n", 10).1, before);
    }
}
