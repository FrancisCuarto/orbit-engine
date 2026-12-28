//! What Studio's Play and an exported game share, so both behave the same: the fixed-step loop
//! and its follow camera, the input, the on-screen display and the window.

pub mod controls;
pub mod hud;
pub mod play;
pub mod screen;
pub mod ui;

pub use controls::{actions_from, read_keyboard_and_mouse, Gamepads, Pressed};
pub use motor_audio::Audio;
pub use play::{PlayLoop, FIXED_DT};
pub use screen::Screen;
