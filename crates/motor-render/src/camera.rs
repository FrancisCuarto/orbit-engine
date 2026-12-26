use glam::{Mat4, Vec2, Vec3, Vec4};
use motor_core::{SceneMode, World};

/// Camera supporting both 2D orthographic (pan/zoom) and 3D perspective (eye/target/fov_y) modes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub mode: SceneMode,
    // 3D perspective parameters
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
    // 2D orthographic parameters
    pub pan: Vec2,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self::default_3d()
    }
}

impl Camera {
    /// Creates a default 3D perspective camera.
    pub fn default_3d() -> Self {
        Self {
            mode: SceneMode::D3,
            eye: Vec3::new(6.0, 5.0, 8.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: 45.0_f32.to_radians(),
            near: 0.1,
            far: 1000.0,
            pan: Vec2::ZERO,
            zoom: 1.0,
        }
    }

    /// Creates a default 2D orthographic camera.
    pub fn default_2d() -> Self {
        Self {
            mode: SceneMode::D2,
            eye: Vec3::new(0.0, 0.0, 50.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: 45.0_f32.to_radians(),
            near: 0.1,
            far: 100.0,
            pan: Vec2::ZERO,
            zoom: 1.0,
        }
    }

    /// Creates a default camera configured for the given `SceneMode`.
    pub fn for_mode(mode: SceneMode) -> Self {
        match mode {
            SceneMode::D2 => Self::default_2d(),
            SceneMode::D3 => Self::default_3d(),
        }
    }

    /// Computes the combined view-projection matrix for the given viewport aspect ratio (`width / height`).
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let safe_aspect = aspect.max(1e-4);
        match self.mode {
            SceneMode::D3 => {
                let view = Mat4::look_at_rh(self.eye, self.target, self.up);
                let proj = Mat4::perspective_rh(self.fov_y, safe_aspect, self.near, self.far);
                proj * view
            }
            SceneMode::D2 => {
                let eye = Vec3::new(self.pan.x, self.pan.y, 50.0);
                let target = Vec3::new(self.pan.x, self.pan.y, 0.0);
                let view = Mat4::look_at_rh(eye, target, Vec3::Y);
                let half_h = 5.0 / self.zoom.max(1e-4);
                let half_w = half_h * safe_aspect;
                let proj = Mat4::orthographic_rh(-half_w, half_w, -half_h, half_h, 0.1, 100.0);
                proj * view
            }
        }
    }

    /// Converts screen coordinates (`(0, 0)` at top-left) into a world-space ray `(origin, normalized_direction)`.
    pub fn screen_to_ray(
        &self,
        screen_x: f32,
        screen_y: f32,
        width: f32,
        height: f32,
    ) -> (Vec3, Vec3) {
        let w = width.max(1.0);
        let h = height.max(1.0);
        let aspect = w / h;

        let ndc_x = (2.0 * screen_x / w) - 1.0;
        let ndc_y = 1.0 - (2.0 * screen_y / h);

        let inv_vp = self.view_proj(aspect).inverse();
        let near_h = inv_vp * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far_h = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);

        let near_pt = near_h.truncate() / near_h.w;
        let far_pt = far_h.truncate() / far_h.w;
        let dir = (far_pt - near_pt).normalize_or_zero();

        (near_pt, dir)
    }

    /// Orbits the 3D camera around `target` by `delta_yaw` and `delta_pitch` radians, upright.
    pub fn orbit(&mut self, delta_yaw: f32, delta_pitch: f32) {
        let offset = self.eye - self.target;
        let radius = offset.length().max(0.1);
        // A view from straight above has no angle of its own: it was drawn with -Z up.
        let from = if self.up == Vec3::Y {
            offset.z.atan2(offset.x)
        } else {
            std::f32::consts::FRAC_PI_2.copysign(offset.y)
        };
        self.up = Vec3::Y;
        let yaw = from + delta_yaw;
        let pitch = (offset.y / radius).clamp(-1.0, 1.0).asin() + delta_pitch;
        let clamped_pitch = pitch.clamp(-1.5, 1.5);

        let cos_p = clamped_pitch.cos();
        self.eye = self.target
            + Vec3::new(
                radius * cos_p * yaw.cos(),
                radius * clamped_pitch.sin(),
                radius * cos_p * yaw.sin(),
            );
    }

    /// Zooms the camera (adjusts `zoom` in 2D or moves `eye` toward/away from `target` in 3D).
    pub fn zoom_by(&mut self, factor: f32) {
        let safe_factor = factor.max(0.01);
        match self.mode {
            SceneMode::D2 => {
                self.zoom = (self.zoom * safe_factor).clamp(0.05, 100.0);
            }
            SceneMode::D3 => {
                let offset = self.eye - self.target;
                let dist = (offset.length() / safe_factor).clamp(0.5, 500.0);
                self.eye = self.target + offset.normalize_or_zero() * dist;
            }
        }
    }
}

/// Visible height of the default 2D view, in world units, at zoom 1.
pub(crate) const VIEW_HEIGHT_2D: f32 = 10.0;
/// How much of the view sits above the player while following.
pub(crate) const FOLLOW_LOOK_UP: f32 = 1.0;
/// Free space above the highest piece of the level the camera may still show.
const BOUNDS_HEADROOM: f32 = 6.0;

impl Camera {
    /// Moves a 2D camera `blend` of the way (0..=1, 1 = jump there) toward `target`, then keeps
    /// the view inside `bounds` (`min`, `max`): left, right and bottom are walls, the top is
    /// open. A level narrower than the view is centered.
    pub fn follow_2d(
        &mut self,
        target: Vec2,
        bounds: Option<(Vec2, Vec2)>,
        aspect: f32,
        blend: f32,
    ) {
        let goal = target + Vec2::new(0.0, FOLLOW_LOOK_UP);
        self.pan += (goal - self.pan) * blend.clamp(0.0, 1.0);
        let Some((min, max)) = bounds else { return };
        let half_h = VIEW_HEIGHT_2D * 0.5 / self.zoom.max(1e-4);
        let half_w = half_h * aspect.max(1e-4);
        self.pan.x = if max.x - min.x <= 2.0 * half_w {
            (min.x + max.x) * 0.5
        } else {
            self.pan.x.clamp(min.x + half_w, max.x - half_w)
        };
        self.pan.y = self.pan.y.max(min.y + half_h);
    }
}

/// Where a 2D game's camera should look: the first `+ctrl_basic` entity's position and
/// whether it stands on something.
pub fn player_position(world: &World) -> Option<(Vec2, bool)> {
    world
        .entities
        .iter()
        .find(|e| e.controller.is_some())
        .map(|e| (e.transform.pos.truncate(), e.physics.grounded))
}

/// The height the follow camera aims at: where the player last stood, so a jump doesn't
/// shake the view. It still follows a player who falls below it or rises far above it.
pub fn follow_height(anchor: f32, player_y: f32, grounded: bool) -> f32 {
    if grounded || player_y < anchor - 0.5 || player_y > anchor + 3.0 {
        player_y
    } else {
        anchor
    }
}

/// The box around the level's fixed colliders (`+col` and not `+dyn`), with headroom on top:
/// what the camera may show while following the player.
pub fn level_bounds(world: &World) -> Option<(Vec2, Vec2)> {
    let mut out: Option<(Vec2, Vec2)> = None;
    for e in &world.entities {
        if !e.physics.has_collider || e.physics.is_dynamic || e.controller.is_some() {
            continue;
        }
        let half = crate::sprite::sprite_quad_size(&e.shape) * 0.5;
        let p = e.transform.pos.truncate();
        let (lo, hi) = (p - half, p + half);
        out = Some(match out {
            Some((a, b)) => (a.min(lo), b.max(hi)),
            None => (lo, hi),
        });
    }
    out.map(|(lo, hi)| (lo, hi + Vec2::new(0.0, BOUNDS_HEADROOM)))
}

/// Ray-AABB intersection test using the slab method.
/// Returns the distance `t >= 0.0` along the ray to the entry point, or `None` if no hit.
pub fn ray_aabb(origin: Vec3, dir: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    let mut t_min = 0.0_f32;
    let mut t_max = f32::INFINITY;

    for i in 0..3 {
        let o = origin[i];
        let d = dir[i];
        if d.abs() < 1e-8 {
            if o < min[i] || o > max[i] {
                return None;
            }
        } else {
            let inv_d = 1.0 / d;
            let mut t1 = (min[i] - o) * inv_d;
            let mut t2 = (max[i] - o) * inv_d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return None;
            }
        }
    }

    Some(t_min)
}

/// Picks the closest entity in `world` intersected by the ray cast from `(screen_x, screen_y)`.
pub fn pick_entity(
    world: &World,
    camera: &Camera,
    screen_x: f32,
    screen_y: f32,
    width: f32,
    height: f32,
) -> Option<String> {
    let (origin, dir) = camera.screen_to_ray(screen_x, screen_y, width, height);
    let mut best_t = f32::INFINITY;
    let mut best_id: Option<String> = None;

    for entity in &world.entities {
        let (min, max) = entity.aabb();
        if let Some(t) = ray_aabb(origin, dir, min, max) {
            if t < best_t {
                best_t = t;
                best_id = Some(entity.id.clone());
            }
        }
    }

    best_id
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use motor_core::{Entity, SceneConfig, Shape};

    fn make_entity(id: &str, pos: Vec3, shape: Shape) -> Entity {
        let mut e = Entity::new(id, shape, pos);
        e.color = [1.0, 1.0, 1.0, 1.0];
        e
    }

    #[test]
    fn follow_2d_tracks_the_player_inside_the_level() {
        let world = motor_core::parse_dsl(
            "scene s mode=2d\ne suelo @rect(100,2) at(50,-1) +static +col\n\
             e cielo @rect(500,500) at(0,0)\ne h @rect(1,1) at(3,1) +dyn +col +ctrl_basic",
        )
        .unwrap();
        let bounds = level_bounds(&world);
        // Only the fixed collider counts, plus headroom on top.
        assert_eq!(
            bounds,
            Some((Vec2::new(0.0, -2.0), Vec2::new(100.0, BOUNDS_HEADROOM)))
        );
        let (player, grounded) = player_position(&world).unwrap();
        assert!(!grounded);
        let mut cam = Camera::default_2d();
        // Aspect 1 at zoom 1: the view is 10×10, so the left wall keeps x at 5.
        cam.follow_2d(player, bounds, 1.0, 1.0);
        assert_eq!(cam.pan, Vec2::new(5.0, 3.0));
        // In the middle it follows (half way with blend 0.5), never below the floor.
        cam.follow_2d(Vec2::new(55.0, -20.0), bounds, 1.0, 0.5);
        assert_eq!(cam.pan, Vec2::new(30.0, 3.0));
        cam.follow_2d(Vec2::new(99.0, 30.0), bounds, 1.0, 1.0);
        assert_eq!(cam.pan, Vec2::new(95.0, 31.0));
        // A level narrower than the view is centered; no bounds = free.
        cam.follow_2d(
            Vec2::ZERO,
            Some((Vec2::ZERO, Vec2::new(4.0, 4.0))),
            1.0,
            1.0,
        );
        assert_eq!(cam.pan.x, 2.0);
        cam.follow_2d(Vec2::new(-7.0, -7.0), None, 1.0, 1.0);
        assert_eq!(cam.pan, Vec2::new(-7.0, -6.0));
    }

    #[test]
    fn follow_height_ignores_jumps_but_not_falls() {
        assert_eq!(follow_height(1.0, 3.0, false), 1.0); // in a jump
        assert_eq!(follow_height(1.0, 3.0, true), 3.0); // landed higher
        assert_eq!(follow_height(1.0, 0.2, false), 0.2); // falling below
        assert_eq!(follow_height(1.0, 4.5, false), 4.5); // carried far up
    }

    #[test]
    fn pick_entity_3d_returns_closest_and_none_on_miss() {
        let mut world = World::new();
        world.config = SceneConfig {
            name: "test3d".to_string(),
            mode: SceneMode::D3,
            ..Default::default()
        };
        world.entities.push(make_entity(
            "far_box",
            Vec3::new(0.0, 0.0, -5.0),
            Shape::Box {
                size: Vec3::splat(2.0),
            },
        ));
        world.entities.push(make_entity(
            "near_sphere",
            Vec3::new(0.0, 0.0, 0.0),
            Shape::Sphere { radius: 1.0 },
        ));

        let mut cam = Camera::default_3d();
        cam.eye = Vec3::new(0.0, 0.0, 10.0);
        cam.target = Vec3::ZERO;

        let hit = pick_entity(&world, &cam, 400.0, 300.0, 800.0, 600.0);
        assert_eq!(hit.as_deref(), Some("near_sphere"));

        let miss = pick_entity(&world, &cam, 10.0, 10.0, 800.0, 600.0);
        assert_eq!(miss, None);
    }

    #[test]
    fn pick_entity_2d_with_pan_and_zoom() {
        let mut world = World::new();
        world.config = SceneConfig {
            name: "test2d".to_string(),
            mode: SceneMode::D2,
            ..Default::default()
        };
        world.entities.push(make_entity(
            "rect_a",
            Vec3::new(3.0, -2.0, 0.0),
            Shape::Rect {
                size: Vec2::new(2.0, 2.0),
            },
        ));
        world.entities.push(make_entity(
            "circle_b",
            Vec3::new(-4.0, 1.0, 0.0),
            Shape::Circle { radius: 1.0 },
        ));

        let mut cam = Camera::default_2d();
        cam.pan = Vec2::new(3.0, -2.0);
        cam.zoom = 2.0;

        // Center of viewport should hit rect_a since camera is panned to (3, -2).
        let hit = pick_entity(&world, &cam, 400.0, 300.0, 800.0, 600.0);
        assert_eq!(hit.as_deref(), Some("rect_a"));

        // Corner of viewport should miss both entities.
        let miss = pick_entity(&world, &cam, 0.0, 0.0, 800.0, 600.0);
        assert_eq!(miss, None);
    }

    #[test]
    fn screen_to_ray_center_points_at_target() {
        let mut cam = Camera::default_3d();
        cam.eye = Vec3::new(0.0, 0.0, 10.0);
        cam.target = Vec3::ZERO;

        let (origin, dir) = cam.screen_to_ray(400.0, 300.0, 800.0, 600.0);
        assert!((dir - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-4);
        assert!((origin.z - (10.0 - cam.near)).abs() < 1e-2);
    }

    #[test]
    fn orbit_straightens_a_top_down_view() {
        let w = motor_core::parse_dsl("scene s mode=3d\ncam top at(0,10,0)").unwrap();
        let mut cam = crate::camera_of(&w, "top", 1.5).unwrap();
        assert_eq!(cam.up, Vec3::NEG_Z);
        cam.orbit(0.1, 0.0);
        assert_eq!(cam.up, Vec3::Y);
        assert!(cam.view_proj(1.5).is_finite());
        assert!(cam.eye.z > cam.target.z);
        assert!((cam.eye.x - cam.target.x).abs() < cam.eye.z - cam.target.z);
    }
}
