//! The game's on-screen display while playing: the player's hearts, the game's numbers
//! (variables) and a banner when the game is won or lost. Drawn over the viewport only.

use std::sync::Arc;

use egui::{
    Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2,
    Rect, Stroke, Vec2,
};
use motor_core::{fmt_f32, GameStatus, World};

/// The font of the display: Inter, with egui's fonts for the symbols it lacks.
pub fn fonts() -> FontDefinitions {
    let inter = include_bytes!("../assets/fonts/Inter-Regular.ttf");
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("Inter".into(), Arc::new(FontData::from_static(inter)));
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".into());
    fonts
}

/// What the display shows, read from the running game.
#[derive(Debug, Clone, PartialEq)]
pub struct Hud {
    /// The player's health (`+ctrl_basic` with `+hp`): current and maximum.
    pub hearts: Option<(u32, u32)>,
    /// One line per variable: a readable name and its value (`2/3` when it has a maximum).
    pub counters: Vec<(String, String)>,
    pub status: GameStatus,
}

/// `núcleos_de_energía` → `Núcleos de energía`.
fn label(name: &str) -> String {
    let text = name.replace('_', " ");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

pub fn hud(world: &World) -> Hud {
    let hearts = world
        .entities
        .iter()
        .find(|e| e.controller.is_some())
        .and_then(|e| e.hp)
        .map(|h| (h.current, h.max));
    let counters = world
        .vars
        .iter()
        .map(|v| {
            let value = match v.max {
                Some(max) => format!("{}/{}", fmt_f32(v.value), fmt_f32(max)),
                None => fmt_f32(v.value),
            };
            (label(&v.name), value)
        })
        .collect();
    Hud {
        hearts,
        counters,
        status: world.status,
    }
}

/// The display is drawn over the game, so its colors don't follow Studio's theme.
pub(crate) const PANEL: Color32 = Color32::from_rgba_premultiplied(8, 10, 20, 170);
const HEART: Color32 = Color32::from_rgb(0xff, 0x4d, 0x6d);
const HEART_EMPTY: Color32 = Color32::from_rgb(0x4a, 0x4e, 0x69);
const TEXT: Color32 = Color32::from_rgb(0xf4, 0xf4, 0xf8);
const GOLD: Color32 = Color32::from_rgb(0xff, 0xd1, 0x66);
const WON: Color32 = Color32::from_rgb(0x7c, 0xe0, 0x8a);

/// The words of the end banner, in the language of whoever draws it.
pub struct EndTexts<'a> {
    pub won: &'a str,
    pub lost: &'a str,
    /// The line under them: how to play again.
    pub again: &'a str,
}

/// A pixel heart (7×6 cells) with its top-left corner at `at`.
fn heart(painter: &Painter, at: Pos2, cell: f32, color: Color32) {
    const ROWS: [&str; 6] = [
        ".##.##.", "#######", "#######", ".#####.", "..###..", "...#...",
    ];
    for (y, row) in ROWS.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            if c == '#' {
                let min = at + Vec2::new(x as f32 * cell, y as f32 * cell);
                painter.rect_filled(Rect::from_min_size(min, Vec2::splat(cell)), 0.0, color);
            }
        }
    }
}

/// Draws the display inside `rect` (the viewport).
pub fn draw(painter: &Painter, rect: Rect, hud: &Hud, end: &EndTexts) {
    let pad = 12.0;
    let font = FontId::proportional(18.0);
    let line_h = 26.0;
    let cell = 3.0;
    let mut lines = hud.counters.len() as f32;
    if hud.hearts.is_some() {
        lines += 1.0;
    }
    if lines > 0.0 {
        let width = hud
            .counters
            .iter()
            .map(|(k, v)| (k.chars().count() + v.chars().count()) as f32 * 9.5 + 30.0)
            .fold(
                hud.hearts.map_or(0.0, |(_, m)| m as f32 * 8.0 * cell + 8.0),
                f32::max,
            );
        let panel = Rect::from_min_size(
            rect.min + Vec2::splat(pad),
            Vec2::new(width + 2.0 * pad, lines * line_h + pad),
        );
        painter.rect_filled(panel, CornerRadius::same(8), PANEL);
        let mut y = panel.min.y + pad * 0.5;
        if let Some((cur, max)) = hud.hearts {
            for i in 0..max {
                let color = if i < cur { HEART } else { HEART_EMPTY };
                let at = Pos2::new(panel.min.x + pad + i as f32 * 8.0 * cell, y + 4.0);
                heart(painter, at, cell, color);
            }
            y += line_h;
        }
        for (name, value) in &hud.counters {
            let left = Pos2::new(panel.min.x + pad, y + line_h * 0.5);
            painter.text(left, Align2::LEFT_CENTER, name, font.clone(), TEXT);
            let right = Pos2::new(panel.max.x - pad, y + line_h * 0.5);
            painter.text(right, Align2::RIGHT_CENTER, value, font.clone(), GOLD);
            y += line_h;
        }
    }

    let banner = match hud.status {
        GameStatus::Playing => return,
        GameStatus::Won => (end.won, WON),
        GameStatus::Lost => (end.lost, HEART),
    };
    let center = rect.center();
    let size = Vec2::new(rect.width().min(420.0), 110.0);
    painter.rect(
        Rect::from_center_size(center, size),
        CornerRadius::same(12),
        PANEL,
        Stroke::new(2.0_f32, banner.1),
        egui::StrokeKind::Inside,
    );
    painter.text(
        center - Vec2::new(0.0, 12.0),
        Align2::CENTER_CENTER,
        banner.0,
        FontId::proportional(40.0),
        banner.1,
    );
    painter.text(
        center + Vec2::new(0.0, 30.0),
        Align2::CENTER_CENTER,
        end.again,
        FontId::proportional(15.0),
        TEXT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::parse_dsl;

    #[test]
    fn hud_reads_hearts_and_counters() {
        let w = parse_dsl(
            "scene s mode=2d\nvar estrellas=4\nvar núcleos_de_energía=1 max=3\n\
             e h @rect(1,1) at(0,0) +dyn +ctrl_basic +hp(3)",
        )
        .unwrap();
        let h = hud(&w);
        assert_eq!(h.hearts, Some((3, 3)));
        assert_eq!(
            h.counters,
            vec![
                ("Estrellas".to_string(), "4".to_string()),
                ("Núcleos de energía".to_string(), "1/3".to_string()),
            ]
        );
        assert_eq!(h.status, GameStatus::Playing);
        assert_eq!(hud(&parse_dsl("scene s").unwrap()).hearts, None);
    }
}
