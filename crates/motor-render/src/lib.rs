//! Native 2D/3D wgpu renderer with render-to-texture, offscreen PNG export, and raycasting/picking.

pub mod camera;
pub mod game_camera;
pub mod mesh;
pub mod models;
pub mod renderer;
pub mod sprite;
mod textures;

pub use camera::{follow_height, level_bounds, pick_entity, player_position, ray_aabb, Camera};
pub use game_camera::{camera_of, GameCamera};
pub use mesh::Vertex;
pub use renderer::{MotorRenderer, RenderError};

pub fn crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
