//! The exported game's own menu: pause (Esc or Start) and the end of the game. It works with the
//! keyboard, the mouse and a gamepad.

use std::collections::BTreeSet;

use egui::{Align2, Color32, FontId, RichText, Vec2};
use motor_player::Pressed;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Continue,
    FullScreen,
    Restart,
    Quit,
}

pub const PAUSE: &[Choice] = &[
    Choice::Continue,
    Choice::FullScreen,
    Choice::Restart,
    Choice::Quit,
];
pub const END: &[Choice] = &[Choice::Restart, Choice::Quit];

const UP: [&str; 4] = ["Up", "W", "PadUp", "StickUp"];
const DOWN: [&str; 4] = ["Down", "S", "PadDown", "StickDown"];
/// Not Space: it is the jump key, and the end menu can appear in the middle of a jump.
const ACCEPT: [&str; 2] = ["Enter", "PadA"];

/// Keys that went down this frame.
pub fn just_pressed(now: &Pressed, before: &Pressed) -> BTreeSet<&'static str> {
    now.0.difference(&before.0).copied().collect()
}

#[derive(Debug)]
pub struct Menu {
    choices: &'static [Choice],
    selected: usize,
}

impl Menu {
    pub fn new(choices: &'static [Choice]) -> Self {
        Self {
            choices,
            selected: 0,
        }
    }

    /// Moves with the keys or gamepad buttons that went down; the choice accepted, if any.
    pub fn keys(&mut self, just: &BTreeSet<&'static str>) -> Option<Choice> {
        let any = |keys: &[&str]| keys.iter().any(|k| just.contains(k));
        let n = self.choices.len();
        if any(&UP) {
            self.selected = (self.selected + n - 1) % n;
        }
        if any(&DOWN) {
            self.selected = (self.selected + 1) % n;
        }
        any(&ACCEPT).then(|| self.choices[self.selected])
    }

    /// Draws the menu `below` the middle of the window; the choice clicked, if any.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        below: f32,
        label: impl Fn(Choice) -> &'static str,
    ) -> Option<Choice> {
        let mut clicked = None;
        egui::Window::new("menu")
            .title_bar(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, below])
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                ui.set_width(260.0);
                for (i, choice) in self.choices.iter().enumerate() {
                    let text = RichText::new(label(*choice))
                        .font(FontId::proportional(20.0))
                        .color(Color32::WHITE);
                    let mut button = egui::Button::new(text);
                    if i == self.selected {
                        button = button.fill(Color32::from_rgb(0x2f, 0x5f, 0xd0));
                    }
                    let response = ui.add_sized([260.0, 40.0], button);
                    if response.hovered() && ui.input(|i| i.pointer.is_moving()) {
                        self.selected = i;
                    }
                    if response.clicked() {
                        clicked = Some(*choice);
                    }
                }
            });
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(keys: &[&'static str]) -> Pressed {
        Pressed(keys.iter().copied().collect())
    }

    #[test]
    fn keyboard_and_gamepad_move_and_accept() {
        let mut menu = Menu::new(PAUSE);
        assert_eq!(menu.keys(&pressed(&["Down"]).0), None);
        assert_eq!(menu.keys(&pressed(&["Enter"]).0), Some(Choice::FullScreen));
        menu.keys(&pressed(&["PadUp"]).0);
        assert_eq!(menu.keys(&pressed(&["PadA"]).0), Some(Choice::Continue));
        menu.keys(&pressed(&["StickUp"]).0);
        assert_eq!(menu.keys(&pressed(&["Enter"]).0), Some(Choice::Quit));
        assert_eq!(menu.keys(&pressed(&["Space"]).0), None);
    }

    #[test]
    fn a_held_key_counts_once() {
        let held = pressed(&["Down", "A"]);
        assert_eq!(just_pressed(&held, &pressed(&["A"])), pressed(&["Down"]).0);
        assert!(just_pressed(&held, &held).is_empty());
    }
}
