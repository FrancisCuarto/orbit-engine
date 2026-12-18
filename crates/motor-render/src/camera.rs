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

    /// Orbits the 3D camera around `target` by `delta_yaw` and `delta_pitch` radians.
    pub fn orbit(&mut self, delta_yaw: f32, delta_pitch: f32) {
        let offset = self.eye - self.target;
        let radius = offset.length().max(0.1);
        let yaw = offset.z.atan2(offset.x) + delta_yaw;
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
    use motor_core::{Entity, PhysicsBody, SceneConfig, Shape, Transform};

    fn make_entity(id: &str, pos: Vec3, shape: Shape) -> Entity {
        Entity {
            id: id.to_string(),
            transform: Transform {
                pos,
                rot: Vec3::ZERO,
                scale: Vec3::ONE,
            },
            shape,
            color: [1.0, 1.0, 1.0, 1.0],
            spawn: pos,
            physics: PhysicsBody::default(),
            patrol: None,
            controller: None,
            tags: Vec::new(),
        }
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
}
