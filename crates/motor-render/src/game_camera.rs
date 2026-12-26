//! Drives the rendering `Camera` from the scene's `cam` declarations (pure math, no GPU).

use std::f32::consts::FRAC_1_SQRT_2;

use glam::{Vec2, Vec3};
use motor_core::algo::funcs::smoothstep;
use motor_core::{
    active_cam, cam_is_vertical, Cam, CamAim, CamFollow, CamLook, SceneMode, SimEvent, World,
};

use crate::camera::{follow_height, level_bounds, FOLLOW_LOOK_UP, VIEW_HEIGHT_2D};
use crate::Camera;

/// Peak camera shake displacement, in world units (divided by `zoom` in 2D).
const SHAKE_MAX: f32 = 0.25;

/// Drives a `Camera` from the game's cameras while playing. Cosmetic: only reads the World.
#[derive(Debug, Clone, Default)]
pub struct GameCamera {
    /// Degrees the player has tilted an `orbit` camera, added to its `pitch`. Only the view: the
    /// turn is part of the game (`InputState::look`).
    pub look_pitch: f32,
    started: bool,
    follow_y: f32,
    /// Seconds of the last `CameraChanged` seen by `observe`; the next `update` turns it
    /// into a `blend` from the current view (or a cut when `<= 0`).
    pending: Option<f32>,
    /// Active transition: `(from, elapsed, total)`.
    blend: Option<(Camera, f32, f32)>,
    /// Active shake: `(remaining, total)`.
    shake: (f32, f32),
    /// Shake displacement added on the last `update`, subtracted at the start of the next.
    offset: Vec3,
}

impl GameCamera {
    /// The next `update` jumps to its place, dropping any transition or shake.
    pub fn cut(&mut self) {
        self.started = false;
        self.pending = None;
        self.blend = None;
        self.shake = (0.0, 0.0);
        self.offset = Vec3::ZERO;
    }

    /// Reads the camera changes and shakes of one simulated tick.
    pub fn observe(&mut self, events: &[SimEvent]) {
        for event in events {
            match event {
                SimEvent::CameraChanged { seconds, .. } => {
                    self.pending = Some(*seconds);
                }
                SimEvent::Shake { seconds } if *seconds > self.shake.0 => {
                    self.shake = (*seconds, *seconds);
                }
                _ => {}
            }
        }
    }

    /// Moves `camera`; false (and no change) when the game has no camera of its own.
    pub fn update(&mut self, world: &World, camera: &mut Camera, aspect: f32, dt: f32) -> bool {
        self.remove_offset(camera);
        let Some(mut cam) = playing_cam(world, camera.zoom) else {
            self.shake = (0.0, 0.0);
            return false;
        };
        if let CamAim::Follow(f) = &mut cam.aim {
            if f.orbit {
                f.pitch = (f.pitch + self.look_pitch.round() as i32).clamp(-89, 89);
            }
        }

        let mut snap = !self.started;
        if let Some(seconds) = self.pending.take() {
            snap |= seconds <= 0.0;
            self.blend = (!snap).then_some((*camera, 0.0, seconds));
        }

        if let Some((from, elapsed, total)) = self.blend {
            let elapsed = elapsed + dt;
            self.blend = (elapsed < total).then_some((from, elapsed, total));
            // A lost target holds the view.
            if let Ok(to) = still_cam(world, &cam, aspect) {
                *camera = lerp_camera(&from, &to, smoothstep(0.0, total, elapsed));
                if let CamAim::Follow(f) = &cam.aim {
                    self.follow_y = world
                        .get_entity(&f.target)
                        .map_or(self.follow_y, |e| e.transform.pos.y);
                }
            }
        } else if self.follow(world, &cam, camera, aspect, dt, snap) {
            self.started = true;
        }

        self.apply_shake(world, camera, dt);
        true
    }

    fn remove_offset(&mut self, camera: &mut Camera) {
        if self.offset == Vec3::ZERO {
            return;
        }
        match camera.mode {
            SceneMode::D3 => {
                camera.eye -= self.offset;
                camera.target -= self.offset;
            }
            SceneMode::D2 => {
                camera.pan -= self.offset.truncate();
            }
        }
        self.offset = Vec3::ZERO;
    }

    /// One frame of `cam` without a transition; false (and no change) if its target is gone.
    fn follow(
        &mut self,
        world: &World,
        cam: &Cam,
        camera: &mut Camera,
        aspect: f32,
        dt: f32,
        snap: bool,
    ) -> bool {
        let Ok(still) = still_cam(world, cam, aspect) else {
            return false;
        };
        let before = *camera;
        *camera = still;
        let CamAim::Follow(f) = &cam.aim else {
            return true;
        };
        let Some(entity) = world.get_entity(&f.target) else {
            return true;
        };
        let pos = entity.transform.pos;
        if snap {
            self.follow_y = pos.y;
            return true;
        }
        let k = if f.smooth > 0.0 {
            1.0 - (-dt / f.smooth).exp()
        } else {
            1.0
        };

        if world.config.mode == SceneMode::D3 {
            camera.target = before.target.lerp(still.target, k);
            camera.eye += camera.target - still.target;
            return true;
        }

        self.follow_y = if entity.controller.is_some() {
            follow_height(self.follow_y, pos.y, entity.physics.grounded)
        } else {
            pos.y
        };
        camera.pan = before.pan;
        let mut target = Vec2::new(pos.x, self.follow_y + (f.height - FOLLOW_LOOK_UP));
        if f.deadzone != Vec2::ZERO {
            // Only the part of the way that leaves the box moves the camera.
            let center = camera.pan - Vec2::new(0.0, FOLLOW_LOOK_UP);
            let half = f.deadzone * 0.5;
            target -= (target - center).clamp(-half, half);
        }
        follow_2d_in_bounds(camera, world, f, target, aspect, k);
        true
    }

    fn apply_shake(&mut self, world: &World, camera: &mut Camera, dt: f32) {
        let (left, total) = self.shake;
        let left = (left - dt).max(0.0);
        self.shake.0 = left;
        if left <= 1e-5 {
            return;
        }
        // Two waves of up to 1/sqrt(2) each: together they never exceed SHAKE_MAX.
        let amp = SHAKE_MAX * FRAC_1_SQRT_2 * left / total;
        let t = world.tick as f32;
        let wave = Vec2::new((t * 1.7).sin(), (t * 2.9).sin()) * amp;
        match camera.mode {
            SceneMode::D3 => {
                let forward = (camera.target - camera.eye).normalize_or_zero();
                let right = forward.cross(camera.up).normalize_or_zero();
                self.offset = right * wave.x + right.cross(forward) * wave.y;
                camera.eye += self.offset;
                camera.target += self.offset;
            }
            SceneMode::D2 => {
                self.offset = (wave / camera.zoom.max(1e-4)).extend(0.0);
                camera.pan += self.offset.truncate();
            }
        }
    }
}

/// The still view of camera `id`, without smoothing.
pub fn camera_of(world: &World, id: &str, aspect: f32) -> Result<Camera, String> {
    let Some(cam) = world.cam(id) else {
        if world.cams.is_empty() {
            return Err(format!(
                "camera '{id}' does not exist; this scene has no cameras"
            ));
        }
        let names: Vec<&str> = world.cams.iter().map(|c| c.id.as_str()).collect();
        return Err(format!(
            "camera '{id}' does not exist; this scene has: {}",
            names.join(", ")
        ));
    };
    still_cam(world, cam, aspect)
}

/// The camera in charge: the scene's active `cam` or, in a 2D scene without any, one that
/// follows the first player and keeps the view's `zoom`.
fn playing_cam(world: &World, zoom: f32) -> Option<Cam> {
    if let Some(cam) = active_cam(world) {
        return Some(cam.clone());
    }
    if world.config.mode != SceneMode::D2 {
        return None;
    }
    let player = world.entities.iter().find(|e| e.controller.is_some())?;
    let mut f = CamFollow::new(&player.id);
    f.smooth = 1.0 / 6.0;
    Some(Cam {
        id: String::new(),
        aim: CamAim::Follow(f),
        fov: Cam::DEFAULT_FOV,
        zoom,
    })
}

fn still_cam(world: &World, cam: &Cam, aspect: f32) -> Result<Camera, String> {
    let entity_pos = |id: &str| {
        world
            .get_entity(id)
            .map(|e| e.transform.pos)
            .ok_or_else(|| format!("cam '{}': entity '{id}' does not exist", cam.id))
    };
    let mut out = Camera::for_mode(world.config.mode);
    match (world.config.mode, &cam.aim) {
        (SceneMode::D3, CamAim::Follow(f)) => {
            let yaw = (f.turned(world.input.look) as f32).to_radians();
            let pitch = (f.pitch as f32).to_radians();
            out.target = entity_pos(&f.target)? + Vec3::new(0.0, f.height, 0.0);
            out.eye = out.target
                + Vec3::new(
                    pitch.cos() * yaw.sin(),
                    -pitch.sin(),
                    pitch.cos() * yaw.cos(),
                ) * f.dist;
        }
        (SceneMode::D3, CamAim::Fixed { at, look }) => {
            out.eye = *at;
            out.target = match look {
                CamLook::Point(p) => *p,
                CamLook::Entity(id) => entity_pos(id)?,
            };
            aim_safely(&mut out);
        }
        (SceneMode::D2, CamAim::Follow(f)) => {
            out.zoom = cam.zoom;
            let target =
                entity_pos(&f.target)?.truncate() + Vec2::new(0.0, f.height - FOLLOW_LOOK_UP);
            follow_2d_in_bounds(&mut out, world, f, target, aspect, 1.0);
        }
        (SceneMode::D2, CamAim::Fixed { at, .. }) => {
            out.zoom = cam.zoom;
            out.pan = at.truncate();
        }
    }
    if world.config.mode == SceneMode::D3 {
        out.fov_y = cam.fov.to_radians();
    }
    Ok(out)
}

/// Looks down when `target` is on top of `eye`, and picks an `up` that is never parallel to
/// the view.
fn aim_safely(camera: &mut Camera) {
    if camera.target.distance_squared(camera.eye) < 1e-8 {
        camera.target = camera.eye + Vec3::NEG_Y;
    }
    camera.up = if cam_is_vertical(camera.target - camera.eye) {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
}

/// `Camera::follow_2d` inside the camera's own `bounds`, which also limit the top, or the
/// level's borders, which leave it open.
fn follow_2d_in_bounds(
    camera: &mut Camera,
    world: &World,
    f: &CamFollow,
    target: Vec2,
    aspect: f32,
    blend: f32,
) {
    camera.follow_2d(
        target,
        f.bounds.or_else(|| level_bounds(world)),
        aspect,
        blend,
    );
    if let Some((min, max)) = f.bounds {
        let half_h = VIEW_HEIGHT_2D * 0.5 / camera.zoom.max(1e-4);
        camera.pan.y = if max.y - min.y <= 2.0 * half_h {
            (min.y + max.y) * 0.5
        } else {
            camera.pan.y.clamp(min.y + half_h, max.y - half_h)
        };
    }
}

fn lerp_camera(from: &Camera, to: &Camera, t: f32) -> Camera {
    if t >= 1.0 {
        return *to;
    }
    let mut out = Camera {
        eye: from.eye.lerp(to.eye, t),
        target: from.target.lerp(to.target, t),
        up: from.up.lerp(to.up, t).normalize_or(to.up),
        fov_y: from.fov_y + (to.fov_y - from.fov_y) * t,
        pan: from.pan.lerp(to.pan, t),
        zoom: from.zoom + (to.zoom - from.zoom) * t,
        ..*to
    };
    // Halfway the view may cross its own `up`, or `target` pass through `eye`.
    let dir = (out.target - out.eye).normalize_or_zero();
    if dir.cross(out.up).length_squared() < 1e-6 {
        aim_safely(&mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec2, Vec3};
    use motor_core::{parse_dsl, step, CamAim, InputScript};

    fn assert_finite_mat4(m: Mat4) {
        for c in m.to_cols_array() {
            assert!(c.is_finite(), "non-finite view_proj: {m:?}");
        }
    }

    #[test]
    fn look_orbits_the_view() {
        let view = |cam: &str, look: i32, look_pitch: f32| {
            let scene = format!("scene s mode=3d\n{cam}\ne h @box(1,1,1) at(0,0,0)");
            let mut world = parse_dsl(&scene).unwrap();
            world.input.look = look;
            let mut camera = Camera::default_3d();
            let mut game = GameCamera {
                look_pitch,
                ..GameCamera::default()
            };
            assert!(game.update(&world, &mut camera, 1.5, 0.0));
            assert_eq!(camera.up, Vec3::Y);
            assert_finite_mat4(camera.view_proj(1.5));
            camera
        };
        let plain = view("cam a follow=h", 0, 0.0);
        assert_eq!(view("cam a follow=h", 90, -30.0), plain, "no orbit");
        assert_eq!(view("cam a follow=h orbit", 0, 0.0), plain);
        assert_eq!(
            view("cam a follow=h orbit", 90, -30.0),
            view("cam a follow=h yaw=90 pitch=-50", 0, 0.0)
        );
        for (tilt, limit) in [(-200.0, -89), (200.0, 89)] {
            assert_eq!(
                view("cam a follow=h orbit", 0, tilt),
                view(&format!("cam a follow=h pitch={limit}"), 0, 0.0)
            );
        }
    }

    #[test]
    fn third_person_view() {
        let mut world = parse_dsl(
            "scene s mode=3d\n\
             cam a follow=h dist=10 height=1 pitch=-30\n\
             e h @box(1,1,1) at(2,0,3)",
        )
        .unwrap();
        let cam = camera_of(&world, "a", 16.0 / 9.0).unwrap();
        assert!(
            (cam.target - Vec3::new(2.0, 1.0, 3.0)).length() < 1e-3,
            "target={:?}",
            cam.target
        );
        let expected_eye = Vec3::new(2.0, 6.0, 3.0 + 10.0 * 30.0_f32.to_radians().cos());
        assert!(
            (cam.eye - expected_eye).length() < 1e-3,
            "eye={:?} expected={expected_eye:?}",
            cam.eye
        );

        if let CamAim::Follow(ref mut f) = world.cams[0].aim {
            f.yaw = 90;
        }
        let cam90 = camera_of(&world, "a", 16.0 / 9.0).unwrap();
        assert!((cam90.target - Vec3::new(2.0, 1.0, 3.0)).length() < 1e-3);
        assert!(
            (cam90.eye.x - (2.0 + 10.0 * 30.0_f32.to_radians().cos())).abs() < 1e-3,
            "eye.x={}",
            cam90.eye.x
        );
        assert!((cam90.eye.y - 6.0).abs() < 1e-3, "eye.y={}", cam90.eye.y);
        assert!((cam90.eye.z - 3.0).abs() < 1e-3, "eye.z={}", cam90.eye.z);
    }

    #[test]
    fn fixed_view_looks_at_entity_or_point() {
        let mut world = parse_dsl(
            "scene s mode=3d\n\
             cam ent at(10,6,-4) look=h fov=60\n\
             cam pt at(0,5,9) look(1,2,3) fov=30\n\
             cam top at(2,10,3) look(2,0,3)\n\
             cam near at(2,10,3) look=h\n\
             cam same at(2,0,3) look=h\n\
             cam steep follow=h pitch=-89\n\
             e h @box(1,1,1) at(2,0,3)",
        )
        .unwrap();
        let aspect = 16.0 / 9.0;

        let c_ent = camera_of(&world, "ent", aspect).unwrap();
        assert_eq!(c_ent.eye, Vec3::new(10.0, 6.0, -4.0));
        assert_eq!(c_ent.target, Vec3::new(2.0, 0.0, 3.0));
        assert_eq!(c_ent.up, Vec3::Y);
        assert!((c_ent.fov_y - 60.0_f32.to_radians()).abs() < 1e-5);
        assert_finite_mat4(c_ent.view_proj(aspect));

        let c_pt = camera_of(&world, "pt", aspect).unwrap();
        assert_eq!(c_pt.eye, Vec3::new(0.0, 5.0, 9.0));
        assert_eq!(c_pt.target, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(c_pt.up, Vec3::Y);
        assert!((c_pt.fov_y - 30.0_f32.to_radians()).abs() < 1e-5);
        assert_finite_mat4(c_pt.view_proj(aspect));

        // Looking straight down: up == NEG_Z and view_proj is finite.
        let c_top = camera_of(&world, "top", aspect).unwrap();
        assert_eq!(c_top.up, Vec3::NEG_Z);
        assert_finite_mat4(c_top.view_proj(aspect));

        // Entity at the same point as the camera: looks down, up == NEG_Z, finite view_proj.
        let c_same = camera_of(&world, "same", aspect).unwrap();
        assert_eq!(c_same.eye, Vec3::new(2.0, 0.0, 3.0));
        assert!(c_same.target.y < c_same.eye.y);
        assert_eq!(c_same.up, Vec3::NEG_Z);
        assert_finite_mat4(c_same.view_proj(aspect));

        // Follow with pitch=-89 keeps up == Vec3::Y and finite view_proj.
        let c_steep = camera_of(&world, "steep", aspect).unwrap();
        assert_eq!(c_steep.up, Vec3::Y);
        assert_finite_mat4(c_steep.view_proj(aspect));

        assert!(cam_is_vertical(Vec3::ZERO));
        assert!(cam_is_vertical(Vec3::NEG_Y));
        assert!(cam_is_vertical(Vec3::Y));
        assert!(cam_is_vertical(Vec3::new(0.04, -1.0, 0.0)));
        assert!(!cam_is_vertical(Vec3::new(0.1, -1.0, 0.0)));

        // Almost straight down (inside 0.05 threshold) still uses NEG_Z.
        world.entities[0].transform.pos = Vec3::new(2.1, 0.0, 3.0);
        let c_near = camera_of(&world, "near", aspect).unwrap();
        assert_eq!(c_near.up, Vec3::NEG_Z);
        assert_finite_mat4(c_near.view_proj(aspect));
    }

    #[test]
    fn view_2d_uses_zoom_bounds_and_deadzone() {
        let mut world = parse_dsl(
            "scene s mode=2d\n\
             cam bounded follow=h smooth=0 bounds(-10,-4..10,6) zoom=2\n\
             cam short follow=h smooth=0 bounds(-20,0..20,4) zoom=1\n\
             cam open follow=h smooth=0\n\
             e floor @rect(100,2) at(0,-20) +static +col\n\
             e h @rect(1,1) at(0,0)",
        )
        .unwrap();
        let aspect = 1.0;

        // zoom=2 leaves camera.zoom == 2.
        let c = camera_of(&world, "bounded", aspect).unwrap();
        assert_eq!(c.zoom, 2.0);

        // Bounds clamp on all four sides, including the top (half_w = half_h = 2.5 at zoom=2).
        world.entities[1].transform.pos = Vec3::new(50.0, 50.0, 0.0);
        let c_tr = camera_of(&world, "bounded", aspect).unwrap();
        assert!(
            (c_tr.pan - Vec2::new(7.5, 3.5)).length() < 1e-5,
            "{:?}",
            c_tr.pan
        );
        let mut gc_b = GameCamera::default();
        let mut cam_b = Camera::default_2d();
        assert!(gc_b.update(&world, &mut cam_b, aspect, 1.0 / 60.0));
        assert_eq!(cam_b.zoom, 2.0);
        assert!((cam_b.pan - Vec2::new(7.5, 3.5)).length() < 1e-5);

        world.entities[1].transform.pos = Vec3::new(-50.0, -50.0, 0.0);
        let c_bl = camera_of(&world, "bounded", aspect).unwrap();
        assert!(
            (c_bl.pan - Vec2::new(-7.5, -1.5)).length() < 1e-5,
            "{:?}",
            c_bl.pan
        );

        // Box shorter than the view (4 < 10): centered vertically at (0 + 4) / 2 = 2.
        world.entities[1].transform.pos = Vec3::new(0.0, 100.0, 0.0);
        let c_short = camera_of(&world, "short", aspect).unwrap();
        assert!(
            (c_short.pan.y - 2.0).abs() < 1e-5,
            "pan.y={}",
            c_short.pan.y
        );

        // Without bounds: top is unlimited.
        let c_open = camera_of(&world, "open", aspect).unwrap();
        assert!(
            (c_open.pan.y - 101.0).abs() < 1e-5,
            "pan.y={}",
            c_open.pan.y
        );

        // Deadzone(4,2), smooth=0, no floor limiting.
        let mut dz_world = parse_dsl(
            "scene s mode=2d\n\
             cam dz follow=h smooth=0 deadzone(4,2)\n\
             e h @rect(1,1) at(0,0)",
        )
        .unwrap();
        let mut gc = GameCamera::default();
        let mut cam = Camera::default_2d();
        assert!(gc.update(&dz_world, &mut cam, aspect, 1.0 / 60.0));
        let start_pan = cam.pan;
        assert!((start_pan - Vec2::new(0.0, 1.0)).length() < 1e-5);

        // Moving target 1.5 in X does not move pan.x.
        dz_world.entities[0].transform.pos.x = 1.5;
        assert!(gc.update(&dz_world, &mut cam, aspect, 1.0 / 60.0));
        assert!(
            (cam.pan.x - start_pan.x).abs() < 1e-5,
            "pan.x={}",
            cam.pan.x
        );

        // Moving target 3 in X moves pan.x by 1.
        dz_world.entities[0].transform.pos.x = 3.0;
        assert!(gc.update(&dz_world, &mut cam, aspect, 1.0 / 60.0));
        assert!(
            (cam.pan.x - (start_pan.x + 1.0)).abs() < 1e-5,
            "pan.x={}",
            cam.pan.x
        );
    }

    #[test]
    fn implicit_2d_matches_the_old_follow() {
        let mut world = parse_dsl(
            "scene s mode=2d\n\
             e suelo @rect(100,2) at(50,-1) +static +col\n\
             e plat @rect(4,0.5) at(10,1.5) +static +col\n\
             e h @rect(1,1) at(3,0.5) +dyn +col +ctrl_basic",
        )
        .unwrap();
        let script =
            InputScript::parse("0-299:right,30-35:jump,110-115:jump,200-205:jump").unwrap();
        let dt = 1.0 / 60.0;
        let aspect = 16.0 / 9.0;

        let mut gc = GameCamera::default();
        let mut cam = Camera::default_2d();
        cam.zoom = 1.35;

        let mut manual = cam;
        let mut follow_y = 0.0_f32;
        let mut started = false;

        for _ in 0..300 {
            world.input = script.at(world.tick as u32);
            step(&mut world, dt);

            assert!(gc.update(&world, &mut cam, aspect, dt));

            let (player, grounded) = crate::camera::player_position(&world).unwrap();
            let snap = !started;
            started = true;
            follow_y = if snap {
                player.y
            } else {
                crate::camera::follow_height(follow_y, player.y, grounded)
            };
            let blend = if snap { 1.0 } else { 1.0 - (-6.0 * dt).exp() };
            manual.follow_2d(
                Vec2::new(player.x, follow_y),
                crate::camera::level_bounds(&world),
                aspect,
                blend,
            );

            assert!(
                (cam.pan - manual.pan).length() < 1e-5,
                "tick {}: {:?} vs {:?}",
                world.tick,
                cam.pan,
                manual.pan
            );
            assert_eq!(cam.zoom, 1.35);
        }
    }

    #[test]
    fn no_game_camera_returns_false() {
        let aspect = 16.0 / 9.0;
        let dt = 1.0 / 60.0;

        let w3 = parse_dsl("scene s mode=3d\ne h @box(1,1,1) at(0,0,0) +ctrl_basic").unwrap();
        let mut gc3 = GameCamera::default();
        let mut cam3 = Camera::default_3d();
        let before3 = cam3;
        assert!(!gc3.update(&w3, &mut cam3, aspect, dt));
        assert_eq!(cam3, before3);

        let w2 = parse_dsl("scene s mode=2d\ne h @rect(1,1) at(0,0)").unwrap();
        let mut gc2 = GameCamera::default();
        let mut cam2 = Camera::default_2d();
        cam2.pan = Vec2::new(3.0, 4.0);
        let before2 = cam2;
        assert!(!gc2.update(&w2, &mut cam2, aspect, dt));
        assert_eq!(cam2, before2);
    }

    #[test]
    fn smoothing_and_cut() {
        let mut world = parse_dsl(
            "scene s mode=3d\n\
             cam a follow=h dist=10 height=1 pitch=-30 smooth=0.15\n\
             e h @box(1,1,1) at(0,0,0)",
        )
        .unwrap();
        let aspect = 16.0 / 9.0;
        let dt = 0.05;
        let mut gc = GameCamera::default();
        let mut cam = Camera::default_3d();

        // First update jumps to place.
        assert!(gc.update(&world, &mut cam, aspect, dt));
        assert!((cam.target - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-5);

        // Next update with smooth=0.15 moves 1 - e^(-dt/0.15) of the way.
        world.entities[0].transform.pos = Vec3::new(10.0, 0.0, 0.0);
        assert!(gc.update(&world, &mut cam, aspect, dt));
        let k = 1.0 - (-dt / 0.15_f32).exp();
        assert!(
            (cam.target.x - 10.0 * k).abs() < 1e-5,
            "got {}, expected {}",
            cam.target.x,
            10.0 * k
        );

        // With smooth=0, arrives immediately.
        if let CamAim::Follow(ref mut f) = world.cams[0].aim {
            f.smooth = 0.0;
        }
        assert!(gc.update(&world, &mut cam, aspect, dt));
        assert!((cam.target - Vec3::new(10.0, 1.0, 0.0)).length() < 1e-5);

        // After cut(), next update jumps immediately even with smooth=0.15.
        if let CamAim::Follow(ref mut f) = world.cams[0].aim {
            f.smooth = 0.15;
        }
        world.entities[0].transform.pos = Vec3::new(25.0, 0.0, 0.0);
        gc.cut();
        assert!(gc.update(&world, &mut cam, aspect, dt));
        assert!((cam.target - Vec3::new(25.0, 1.0, 0.0)).length() < 1e-5);
    }

    #[test]
    fn transition_blends_and_lands() {
        let mut world = parse_dsl(
            "scene s mode=3d\n\
             cam a at(0,2,10) look(0,0,0) fov=45\n\
             cam b at(10,6,0) look(2,2,2) fov=65\n\
             on start -> camera(b 2)\n\
             on timer(0.1) -> camera(a)",
        )
        .unwrap();
        let aspect = 16.0 / 9.0;
        let mut gc = GameCamera::default();
        let mut cam = Camera::default_3d();

        let view_a = camera_of(&world, "a", aspect).unwrap();
        let view_b = camera_of(&world, "b", aspect).unwrap();

        assert!(gc.update(&world, &mut cam, aspect, 1.0 / 60.0));
        assert!((cam.eye - view_a.eye).length() < 1e-5);

        // Tick 1 triggers `camera(b 2)`.
        step(&mut world, 1.0 / 60.0);
        gc.observe(&world.events);

        // At 0 s: previous view.
        assert!(gc.update(&world, &mut cam, aspect, 0.0));
        assert!((cam.eye - view_a.eye).length() < 1e-5);
        assert!((cam.target - view_a.target).length() < 1e-5);
        assert!((cam.fov_y - view_a.fov_y).abs() < 1e-5);

        // At 1 s: midpoint.
        assert!(gc.update(&world, &mut cam, aspect, 1.0));
        assert!((cam.eye - view_a.eye.lerp(view_b.eye, 0.5)).length() < 1e-5);
        assert!((cam.target - view_a.target.lerp(view_b.target, 0.5)).length() < 1e-5);
        assert!((cam.fov_y - (view_a.fov_y + view_b.fov_y) * 0.5).abs() < 1e-5);

        // At 2 s: lands on b.
        assert!(gc.update(&world, &mut cam, aspect, 1.0));
        assert!((cam.eye - view_b.eye).length() < 1e-5);
        assert!((cam.target - view_b.target).length() < 1e-5);
        assert!((cam.fov_y - view_b.fov_y).abs() < 1e-5);

        // Without seconds (`camera(a)`): cuts immediately.
        for _ in 0..6 {
            step(&mut world, 1.0 / 60.0);
            gc.observe(&world.events);
        }
        assert!(gc.update(&world, &mut cam, aspect, 0.0));
        assert!((cam.eye - view_a.eye).length() < 1e-5);
        assert!((cam.target - view_a.target).length() < 1e-5);
    }

    #[test]
    fn shake_fades_and_leaves_no_offset() {
        let mut world = parse_dsl(
            "scene s mode=3d\n\
             cam a follow=h dist=8 smooth=0.15\n\
             e h @box(1,1,1) at(0,0,0) +ctrl_basic\n\
             on start -> shake(0.3)",
        )
        .unwrap();
        let dt = 1.0 / 60.0;
        let aspect = 16.0 / 9.0;

        let mut shaken_gc = GameCamera::default();
        let mut calm_gc = GameCamera::default();
        let mut shaken_cam = Camera::default_3d();
        let mut calm_cam = Camera::default_3d();

        shaken_gc.update(&world, &mut shaken_cam, aspect, dt);
        calm_gc.update(&world, &mut calm_cam, aspect, dt);

        let mut moved = false;
        for i in 0..40 {
            world.input.held.insert("right".into());
            step(&mut world, dt);
            shaken_gc.observe(&world.events);
            shaken_gc.update(&world, &mut shaken_cam, aspect, dt);
            calm_gc.update(&world, &mut calm_cam, aspect, dt);

            let disp_eye = (shaken_cam.eye - calm_cam.eye).length();
            let disp_target = (shaken_cam.target - calm_cam.target).length();
            assert!(
                disp_eye <= 0.25 + 1e-4,
                "tick {i}: eye disp {disp_eye} > 0.25"
            );
            assert!(
                disp_target <= 0.25 + 1e-4,
                "tick {i}: target disp {disp_target} > 0.25"
            );
            if i < 17 && disp_eye > 1e-3 {
                moved = true;
            }
            if i >= 20 {
                assert!(disp_eye < 1e-4, "tick {i}: leftover eye offset {disp_eye}");
                assert!(
                    disp_target < 1e-4,
                    "tick {i}: leftover target offset {disp_target}"
                );
            }
        }
        assert!(moved, "shake never displaced the view");

        // 2D shake scales by 1/zoom and leaves no offset afterwards.
        let mut w2 = parse_dsl(
            "scene s mode=2d\n\
             cam a at(0,0) zoom=2\n\
             on start -> shake(0.3)",
        )
        .unwrap();
        let mut gc2 = GameCamera::default();
        let mut cam2 = Camera::default_2d();
        let mut base2 = Camera::default_2d();
        gc2.update(&w2, &mut cam2, aspect, dt);
        GameCamera::default().update(&w2, &mut base2, aspect, dt);

        step(&mut w2, dt);
        gc2.observe(&w2.events);
        gc2.update(&w2, &mut cam2, aspect, dt);
        let d2 = (cam2.pan - base2.pan).length();
        assert!(d2 > 1e-3 && d2 <= 0.25 / 2.0 + 1e-4, "2D shake disp={d2}");

        gc2.update(&w2, &mut cam2, aspect, 0.3);
        assert!((cam2.pan - base2.pan).length() < 1e-5);
    }

    #[test]
    fn lost_target_holds_the_view() {
        let aspect = 16.0 / 9.0;
        let dt = 1.0 / 60.0;

        let mut w3 = parse_dsl(
            "scene s mode=3d\n\
             cam a follow=h dist=10\n\
             e h @box(1,1,1) at(4,1,2)",
        )
        .unwrap();
        let mut gc3 = GameCamera::default();
        let mut cam3 = Camera::default_3d();
        assert!(gc3.update(&w3, &mut cam3, aspect, dt));
        let last3 = cam3;
        w3.entities.clear();
        assert!(gc3.update(&w3, &mut cam3, aspect, dt));
        assert_eq!(cam3, last3);
        assert_finite_mat4(cam3.view_proj(aspect));

        let mut w2 = parse_dsl(
            "scene s mode=2d\n\
             cam a follow=h\n\
             e h @rect(1,1) at(4,1)",
        )
        .unwrap();
        let mut gc2 = GameCamera::default();
        let mut cam2 = Camera::default_2d();
        assert!(gc2.update(&w2, &mut cam2, aspect, dt));
        let last2 = cam2;
        w2.entities.clear();
        assert!(gc2.update(&w2, &mut cam2, aspect, dt));
        assert_eq!(cam2, last2);
        assert_finite_mat4(cam2.view_proj(aspect));
    }
}
