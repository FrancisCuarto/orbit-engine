//! Pure sprite math: animation frame, UV sub-rectangle and on-screen quad size.

use glam::Vec2;
use motor_core::Shape;

/// Simulation ticks per second assumed by sprite animation (Studio and `simulate` use 1/60 s).
pub const TICKS_PER_SECOND: f32 = 60.0;

/// Frame of a `frames`-long strip shown at `tick` when playing at `fps` frames per second.
pub fn sprite_frame(tick: u64, fps: f32, frames: u32) -> u32 {
    if frames <= 1 || fps <= 0.0 {
        return 0;
    }
    let shown = (tick as f64 / f64::from(TICKS_PER_SECOND) * f64::from(fps)).floor() as u64;
    (shown % u64::from(frames)) as u32
}

/// `[u0, v0, du, dv]` selecting `frame` of a horizontal strip; `flip` mirrors it horizontally
/// (negative width). The shader samples at `uv_rect.xy + uv * uv_rect.zw`.
pub fn sprite_uv_rect(frame: u32, frames: u32, flip: bool) -> [f32; 4] {
    let frames = frames.max(1);
    let du = 1.0 / frames as f32;
    let u0 = (frame % frames) as f32 * du;
    if flip {
        [u0 + du, 0.0, -du, 1.0]
    } else {
        [u0, 0.0, du, 1.0]
    }
}

/// Size of the textured card drawn for a shape: its extent on X/Y.
pub fn sprite_quad_size(shape: &Shape) -> Vec2 {
    match *shape {
        Shape::Rect { size } => size,
        Shape::Box { size } => Vec2::new(size.x, size.y),
        Shape::Circle { radius } | Shape::Sphere { radius } => Vec2::splat(radius * 2.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn frame_advances_with_ticks() {
        assert_eq!(sprite_frame(0, 8.0, 4), 0);
        assert_eq!(sprite_frame(8, 8.0, 4), 1); // 8 ticks ≈ 0.133 s → frame 1
        assert_eq!(sprite_frame(60, 8.0, 4), 0); // 8 frames in 1 s, mod 4
        assert_eq!(sprite_frame(999, 8.0, 1), 0);
    }

    #[test]
    fn uv_rect_selects_and_flips_frame() {
        assert_eq!(sprite_uv_rect(1, 4, false), [0.25, 0.0, 0.25, 1.0]);
        assert_eq!(sprite_uv_rect(1, 4, true), [0.5, 0.0, -0.25, 1.0]);
    }

    #[test]
    fn quad_matches_shape_xy() {
        assert_eq!(sprite_quad_size(&Shape::Circle { radius: 0.5 }), Vec2::ONE);
        assert_eq!(
            sprite_quad_size(&Shape::Box {
                size: Vec3::new(2.0, 3.0, 4.0)
            }),
            Vec2::new(2.0, 3.0)
        );
    }
}
