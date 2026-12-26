//! Pure sprite math: animation frame, UV sub-rectangle and on-screen quad size.

use glam::Vec2;
use motor_core::{Entity, Shape};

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

/// Frame an entity shows at `tick`. A `+ctrl_basic` body with gravity animates only while
/// it walks: with 3 or more frames, frame 0 is standing, the last frame is in the air and the
/// ones in between are the walk cycle; with 2 frames it stands on frame 0 and walks on both.
/// Everything else plays its whole strip in a loop.
pub fn entity_frame(entity: &Entity, tick: u64, fps: f32, frames: u32) -> u32 {
    let walker = entity.controller.is_some() && entity.physics.is_dynamic;
    if !walker || frames <= 1 {
        return sprite_frame(tick, fps, frames);
    }
    if frames >= 3 && !entity.physics.grounded {
        return frames - 1;
    }
    let v = entity.physics.velocity;
    if v.x.hypot(v.z) < 0.01 {
        return 0;
    }
    if frames >= 3 {
        1 + sprite_frame(tick, fps, frames - 2)
    } else {
        sprite_frame(tick, fps, frames)
    }
}

/// How many times a tiled image repeats across a quad of `size` world units: each copy of
/// a `frame_px` (width, height in pixels) frame is `tile` units wide and keeps the frame's
/// proportions. `[0, 0]` means "not tiled" (the frame is stretched once over the quad).
pub fn tile_repeats(tile: f32, frame_px: [u32; 2], size: Vec2) -> [f32; 2] {
    if tile <= 0.0 {
        return [0.0, 0.0];
    }
    let aspect = frame_px[1].max(1) as f32 / frame_px[0].max(1) as f32;
    [
        (size.x / tile).max(1e-3),
        (size.y / (tile * aspect)).max(1e-3),
    ]
}

/// How far a 2D layer with scroll factor `parallax` is shifted when the camera is at `pan`:
/// a far layer (factor below 1) follows the camera part of the way.
pub fn parallax_offset(pan: Vec2, parallax: f32) -> Vec2 {
    pan * (1.0 - parallax)
}

/// Whether an invulnerable entity is hidden this tick (it blinks while it can't be hurt).
pub fn blink_hidden(invuln_ticks: u32) -> bool {
    invuln_ticks > 0 && (invuln_ticks / 4) % 2 == 1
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

    fn walker(vx: f32, grounded: bool) -> Entity {
        let mut e = Entity::new("h", Shape::Rect { size: Vec2::ONE }, Vec3::ZERO);
        e.controller = Some(Default::default());
        e.physics.is_dynamic = true;
        e.physics.velocity.x = vx;
        e.physics.grounded = grounded;
        e
    }

    #[test]
    fn walkers_stand_walk_and_jump_on_their_frames() {
        // 6 frames: 0 standing, 1..=4 walking, 5 in the air.
        assert_eq!(entity_frame(&walker(0.0, true), 40, 8.0, 6), 0);
        assert_eq!(entity_frame(&walker(5.0, false), 40, 8.0, 6), 5);
        let walking: Vec<u32> = (0..60)
            .map(|t| entity_frame(&walker(5.0, true), t, 8.0, 6))
            .collect();
        assert!(walking.iter().all(|f| (1..=4).contains(f)));
        assert!(walking.contains(&1) && walking.contains(&4));
        // In 3D it may walk straight away from the camera.
        let mut away = walker(0.0, true);
        away.physics.velocity.z = -5.0;
        assert_ne!(entity_frame(&away, 40, 8.0, 6), 0);
        // Two frames: stand on 0, walk on both; non-walkers loop the whole strip.
        assert_eq!(entity_frame(&walker(0.0, false), 8, 8.0, 2), 0);
        assert_eq!(entity_frame(&walker(5.0, true), 8, 8.0, 2), 1);
        let bat = Entity::new("b", Shape::Rect { size: Vec2::ONE }, Vec3::ZERO);
        assert_eq!(entity_frame(&bat, 8, 8.0, 4), 1);
    }

    #[test]
    fn tiles_parallax_and_blink() {
        let size = Vec2::new(8.0, 2.0);
        assert_eq!(tile_repeats(0.0, [16, 16], size), [0.0, 0.0]);
        assert_eq!(tile_repeats(1.0, [16, 16], size), [8.0, 2.0]);
        // A 32×8 frame 4 units wide is 1 unit tall: twice across, twice down.
        assert_eq!(tile_repeats(4.0, [32, 8], size), [2.0, 2.0]);
        let pan = Vec2::new(10.0, 4.0);
        assert_eq!(parallax_offset(pan, 1.0), Vec2::ZERO);
        assert_eq!(parallax_offset(pan, 0.0), pan);
        assert_eq!(parallax_offset(pan, 0.5), Vec2::new(5.0, 2.0));
        assert!(!blink_hidden(0));
        assert!(!blink_hidden(3) && blink_hidden(4) && !blink_hidden(8));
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
