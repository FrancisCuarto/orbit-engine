//! The Play loop: fixed ticks of the game and the camera it is seen from.

use glam::Vec2;
use motor_core::project::{game_tick, SceneSource};
use motor_core::{active_cam, CamAim, InputState, SaveStore, SimEvent, World};
use motor_render::{Camera, GameCamera};

pub const FIXED_DT: f32 = 1.0 / 60.0;
/// The longest frame that counts: after a stall the game and its camera wait instead of rushing.
const MAX_FRAME: f32 = 0.1;
/// How much dragging the mouse one point turns the game's camera.
const DEGREES_PER_POINT: f32 = 0.4;

/// One run of a game, from pressing Play (or opening an exported game) to its end.
#[derive(Debug, Default)]
pub struct PlayLoop {
    /// Seconds not simulated yet, always less than a tick.
    pending: f32,
    camera: GameCamera,
    /// The game went from a scene with cameras to one without: their angle and zoom stay there.
    reset_view: bool,
    /// Degrees the player has turned and tilted the camera, in this scene.
    look: Vec2,
    /// The world this run started with, for `restart`.
    start: Option<World>,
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
            let tick = self.tick(world, input, src, saves);
            let quit = tick.contains(&SimEvent::Quit);
            events.extend(tick);
            if quit {
                break;
            }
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
        let start = self.start.get_or_insert_with(|| world.clone());
        let had_cams = !world.cams.is_empty();
        let input = InputState {
            look: (self.look.x.round() as i32).rem_euclid(360),
            ..input.clone()
        };
        let events = game_tick(world, input, FIXED_DT, src, saves);
        if events.contains(&SimEvent::Restarted) {
            *world = start.clone();
        }
        self.camera.observe(&events);
        if events.iter().any(is_new_scene) {
            self.camera.cut();
            self.look = Vec2::ZERO;
            self.reset_view |= had_cams && world.cams.is_empty();
        }
        events
    }

    /// Turns the game's camera with a mouse drag, in points, if the scene lets the player do it.
    pub fn turn(&mut self, world: &World, drag: Vec2) {
        let Some(CamAim::Follow(cam)) = active_cam(world).map(|c| &c.aim) else {
            return;
        };
        if cam.orbit {
            // To the same side as `Camera::orbit`, whose angles grow the other way.
            let pitch = cam.pitch as f32;
            self.look.x = (self.look.x + drag.x * DEGREES_PER_POINT).rem_euclid(360.0);
            self.look.y =
                (self.look.y - drag.y * DEGREES_PER_POINT).clamp(-89.0 - pitch, 89.0 - pitch);
        }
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
        self.camera.look_pitch = self.look.y;
        self.camera.update(world, camera, aspect, dt.min(MAX_FRAME)) || reset
    }
}

/// The world was replaced by another scene.
pub fn is_new_scene(event: &SimEvent) -> bool {
    matches!(
        event,
        SimEvent::SceneChanged { .. } | SimEvent::GameLoaded { .. } | SimEvent::Restarted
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
    fn frames_restart_like_a_scripted_run() {
        let a = "scene a mode=2d\nvar monedas=0\n\
            e suelo @rect(200,1) at(100,-0.5) +static +col\n\
            e h @rect(1,1) at(50,0.5) +dyn +col +ctrl_basic\n\
            e puerta @rect(1,3) at(55,1.5) +static +col\n\
            on every(0.2) -> add(monedas 1)\n\
            on touch(h puerta) -> goto(b)\n";
        let b = "scene b mode=2d\nvar monedas=0\n\
            e suelo @rect(200,1) at(100,-0.5) +static +col\n\
            e h @rect(1,1) at(120,0.5) +dyn +col +ctrl_basic\n\
            on timer(0.5) -> restart\n";
        let src = MemSource {
            scenes: vec![("a".into(), a.into()), ("b".into(), b.into())],
            keep: vec!["monedas".into()],
            autosave: false,
        };
        let script = InputScript::parse("0-1000:right").unwrap();
        let mut scripted = parse_dsl(a).unwrap();
        let expected = simulate_game_with_saves(
            &mut scripted,
            180,
            FIXED_DT,
            &script,
            &src,
            &mut MemSaves::default(),
        );

        let mut world = parse_dsl(a).unwrap();
        let mut play = PlayLoop::default();
        let mut events = Vec::new();
        let mut ticks = 0;
        let mut frame = 0;
        while ticks < 180 {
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
        assert!(events.contains(&SimEvent::SceneChanged { scene: "b".into() }));
        assert!(events.contains(&SimEvent::Restarted));
        assert_eq!(format!("{events:?}"), format!("{expected:?}"));
        assert_eq!(serialize_dsl(&world), serialize_dsl(&scripted));

        // Restart cuts the camera and forgets any orbit turn.
        let orbit_a = "scene a mode=3d\ncam a follow=h pitch=0 orbit\n\
            e h @box(1,1,1) at(0,0,0) +ctrl_basic\non timer(0.05) -> restart\n";
        let mut w = parse_dsl(orbit_a).unwrap();
        let mut play = PlayLoop::default();
        let mut cam = Camera::default_3d();
        play.tick(
            &mut w,
            &InputState::default(),
            &src,
            &mut MemSaves::default(),
        );
        play.turn(&w, Vec2::new(20.0, 10.0));
        assert_ne!(play.look, Vec2::ZERO);
        for _ in 0..2 {
            play.tick(
                &mut w,
                &InputState::default(),
                &src,
                &mut MemSaves::default(),
            );
        }
        assert_eq!(play.look, Vec2::ZERO);
        assert!(play.move_camera(&w, &mut cam, 1.5, FIXED_DT));

        // Quit stops running any more ticks of that frame.
        let mut q = parse_dsl("scene q mode=2d\non start -> quit\n").unwrap();
        let mut play = PlayLoop::default();
        let qev = play.advance(
            &mut q,
            FIXED_DT * 3.0,
            &InputState::default(),
            &src,
            &mut MemSaves::default(),
        );
        assert_eq!(q.tick, 1);
        assert_eq!(qev.last(), Some(&SimEvent::Quit));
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
    fn dragging_turns_an_orbit_camera() {
        let scene = |options: &str| {
            let text = format!(
                "scene a mode=3d\ncam a follow=h pitch=0 {options}\ne h @box(1,1,1) at(0,0,0) +ctrl_basic\n"
            );
            parse_dsl(&text).unwrap()
        };
        let input = InputState::default();
        let mut camera = Camera::default_3d();
        let mut frame = |play: &mut PlayLoop, world: &mut World| {
            play.tick(world, &input, &source(), &mut MemSaves::default());
            play.move_camera(world, &mut camera, 1.5, FIXED_DT);
            camera
        };
        let mut world = scene("orbit");
        let mut play = PlayLoop::default();
        let mut editing = frame(&mut play, &mut world);
        play.turn(&world, Vec2::new(10.0, 10.0));
        assert_eq!(play.look, Vec2::new(4.0, -4.0));
        let turned = frame(&mut play, &mut world);
        assert_eq!(world.input.look, 4);
        // To the same side as the editing view.
        editing.orbit(-10.0 * 0.008, 10.0 * 0.008);
        assert!(editing.eye.x > 0.1 && turned.eye.x > 0.1);
        assert!(editing.eye.y > 1.1 && turned.eye.y > 1.1);

        // Past the top, dragging back moves it at once.
        play.turn(&world, Vec2::new(0.0, 9999.0));
        play.turn(&world, Vec2::new(0.0, -10.0));
        assert_eq!(play.look.y, -85.0);

        // The next scene starts unturned.
        world.logic.goto = Some(motor_core::GotoRequest {
            scene: "b".into(),
            at: None,
        });
        frame(&mut play, &mut world);
        assert_eq!(world.config.name, "b");
        assert_eq!(play.look, Vec2::ZERO);

        play = PlayLoop::default();
        play.turn(&scene(""), Vec2::new(10.0, 10.0));
        assert_eq!(play.look, Vec2::ZERO, "not an orbit camera");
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
