// Adapted from Godot Engine (MIT): scene/2d/camera_2d.h, scene/2d/camera_2d.cpp. See LICENSES/godot-LICENSE.txt
//! A 2D camera that follows a target: drag margins, limits and smoothing. Only for the look.

use glam::Vec2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera2d {
    /// Size of the view at zoom 1, in world units.
    pub view: Vec2,
    /// Above zero; 2 shows half as much.
    pub zoom: Vec2,
    /// The box (`min`, `max`) the view stays in; a box smaller than the view is centered.
    pub limits: (Vec2, Vec2),
    /// With `smoothing_speed`, glide to a stop at the limits instead of stopping dead.
    pub limit_smoothing: bool,
    /// How far the target can go toward `min` before the camera moves, per axis: 0 = not at all,
    /// 1 = to the edge of the view.
    pub drag_min: Vec2,
    /// The same toward `max`.
    pub drag_max: Vec2,
    /// Share of the remaining distance covered per second; `None` = no smoothing.
    pub smoothing_speed: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    /// Where the camera wants to be.
    pub pos: Vec2,
    /// Where smoothing has taken it so far.
    pub smoothed: Vec2,
}

impl Camera2d {
    /// A camera without limits, drag margins or smoothing.
    pub fn new(view: Vec2) -> Self {
        Self {
            view,
            zoom: Vec2::ONE,
            limits: (Vec2::NEG_INFINITY, Vec2::INFINITY),
            limit_smoothing: false,
            drag_min: Vec2::ZERO,
            drag_max: Vec2::ZERO,
            smoothing_speed: None,
        }
    }

    /// The camera already on `target`: for the first frame and for jumps.
    pub fn snap(&self, target: Vec2) -> State {
        let pos = self.goal(target);
        State { pos, smoothed: pos }
    }

    /// Follows `target` for `dt` seconds.
    pub fn update(&self, state: State, target: Vec2, dt: f32) -> State {
        let half = self.half_view();
        let pos = self.goal(
            state
                .pos
                .min(target + half * self.drag_min)
                .max(target - half * self.drag_max),
        );
        // Godot doesn't cap this, so a long frame overshoots there.
        let blend = self
            .smoothing_speed
            .map_or(1.0, |s| (s * dt).clamp(0.0, 1.0));
        State {
            pos,
            smoothed: state.smoothed.lerp(pos, blend),
        }
    }

    /// The point at the center of the view.
    pub fn center(&self, state: &State) -> Vec2 {
        if self.limit_smoothing {
            state.smoothed
        } else {
            self.limit(state.smoothed)
        }
    }

    fn goal(&self, pos: Vec2) -> Vec2 {
        if self.limit_smoothing {
            self.limit(pos)
        } else {
            pos
        }
    }

    fn limit(&self, center: Vec2) -> Vec2 {
        let (min, max) = self.limits;
        let (low, high) = (min + self.half_view(), max - self.half_view());
        Vec2::select(
            low.cmpgt(high),
            (min + max) * 0.5,
            center.max(low).min(high),
        )
    }

    fn half_view(&self) -> Vec2 {
        self.view * 0.5 / self.zoom
    }
}
