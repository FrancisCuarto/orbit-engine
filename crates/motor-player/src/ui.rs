//! Layout and drawing of `ui` items (texts, bars and buttons) over the game view.

use std::sync::Arc;

use egui::{
    pos2, Align2, Color32, CornerRadius, FontId, Galley, Painter, Rect, Stroke, StrokeKind,
};
use glam::Vec2;
use motor_core::{ui_level, ui_text, UiItem, UiKind, UiPlace, World};

use crate::hud;

/// Interface sizes are pixels of a view this high.
pub const DESIGN_HEIGHT: f32 = 720.0;

const MARGIN: f32 = 16.0;
const GAP: f32 = 10.0;
const TEXT_WRAP_MARGIN: f32 = 32.0;
const BUTTON_PAD_X: f32 = 32.0;
const BUTTON_HEIGHT_FACTOR: f32 = 1.6;
const BUTTON_MIN_HEIGHT: f32 = 40.0;
const BUTTON_RADIUS: f32 = 8.0;
const SELECTED_BORDER: f32 = 2.0;
const SELECTED_LIGHTEN: f32 = 0.2;
const SHADOW_OFFSET: f32 = 1.0;

fn scale(view: Rect) -> f32 {
    view.height() / DESIGN_HEIGHT
}

fn align_of(place: UiPlace) -> Align2 {
    match place {
        UiPlace::TopLeft => Align2::LEFT_TOP,
        UiPlace::Top => Align2::CENTER_TOP,
        UiPlace::TopRight => Align2::RIGHT_TOP,
        UiPlace::Left => Align2::LEFT_CENTER,
        UiPlace::Center => Align2::CENTER_CENTER,
        UiPlace::Right => Align2::RIGHT_CENTER,
        UiPlace::BottomLeft => Align2::LEFT_BOTTOM,
        UiPlace::Bottom => Align2::CENTER_BOTTOM,
        UiPlace::BottomRight => Align2::RIGHT_BOTTOM,
    }
}

fn color32(c: [f32; 4]) -> Color32 {
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(ch(c[0]), ch(c[1]), ch(c[2]), ch(c[3]))
}

fn layout_text(
    painter: &Painter,
    view: Rect,
    world: &World,
    item: &UiItem,
    text: &str,
    s: f32,
) -> Arc<Galley> {
    let font = FontId::proportional(item.size() * s);
    let wrap_width = match item.w() {
        Some(w) => w * s,
        None => (view.width() - TEXT_WRAP_MARGIN * s).max(1.0),
    };
    painter.layout(ui_text(world, text), font, Color32::PLACEHOLDER, wrap_width)
}

fn layout_button_text(
    painter: &Painter,
    world: &World,
    item: &UiItem,
    text: &str,
    s: f32,
) -> Arc<Galley> {
    let font = FontId::proportional(item.size() * s);
    painter.layout(
        ui_text(world, text),
        font,
        Color32::PLACEHOLDER,
        f32::INFINITY,
    )
}

fn item_size(painter: &Painter, view: Rect, world: &World, item: &UiItem, s: f32) -> egui::Vec2 {
    match &item.kind {
        UiKind::Text(text) => layout_text(painter, view, world, item, text, s).size(),
        UiKind::Bar(_) => egui::vec2(item.w().unwrap_or_default() * s, item.size() * s),
        UiKind::Button { text, .. } => {
            let text_w = layout_button_text(painter, world, item, text, s).size().x;
            let min_w = item.w().unwrap_or_default() * s;
            let width = min_w.max(text_w + BUTTON_PAD_X * s);
            let height = (item.size() * BUTTON_HEIGHT_FACTOR).max(BUTTON_MIN_HEIGHT) * s;
            egui::vec2(width, height)
        }
    }
}

/// Where each item goes inside `view`, in points, in the order of `items`.
pub fn place(painter: &Painter, view: Rect, world: &World, items: &[UiItem]) -> Vec<Rect> {
    let s = scale(view);
    if s <= 0.0 {
        return vec![Rect::from_min_size(view.min, egui::Vec2::ZERO); items.len()];
    }

    let sizes: Vec<egui::Vec2> = items
        .iter()
        .map(|item| item_size(painter, view, world, item, s))
        .collect();
    let mut rects = vec![Rect::NOTHING; items.len()];

    for (i, item) in items.iter().enumerate() {
        if let Some(at) = item.at {
            let align = align_of(item.place);
            let anchor = align.pos_in_rect(&view) + egui::vec2(at.x * s, at.y * s);
            rects[i] = align.anchor_size(anchor, sizes[i]);
        }
    }

    let margin = MARGIN * s;
    let inner = view.shrink2(egui::vec2(
        margin.min(view.width() * 0.5),
        margin.min(view.height() * 0.5),
    ));
    let gap = GAP * s;

    for slot in UiPlace::ALL {
        let col: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.at.is_none() && item.place == slot)
            .map(|(i, _)| i)
            .collect();
        if col.is_empty() {
            continue;
        }
        let block_w = col.iter().map(|&i| sizes[i].x).fold(0.0_f32, f32::max);
        let block_h = col.iter().map(|&i| sizes[i].y).sum::<f32>() + gap * (col.len() - 1) as f32;
        let align = align_of(slot);
        let block = align.anchor_size(align.pos_in_rect(&inner), egui::vec2(block_w, block_h));

        let mut y = block.top();
        for i in col {
            let size = sizes[i];
            let x = align
                .x()
                .align_size_within_range(size.x, block.x_range())
                .min;
            rects[i] = Rect::from_min_size(pos2(x, y), size);
            y += size.y + gap;
        }
    }

    rects
}

/// Draws the items at `rects`. `selected`: the button Enter presses.
pub fn draw(
    painter: &Painter,
    view: Rect,
    world: &World,
    items: &[UiItem],
    rects: &[Rect],
    selected: Option<usize>,
) {
    let s = scale(view);
    if s <= 0.0 {
        return;
    }

    for (idx, (item, &rect)) in items.iter().zip(rects).enumerate() {
        match &item.kind {
            UiKind::Text(text) => {
                let galley = layout_text(painter, view, world, item, text, s);
                let shadow = egui::Vec2::splat(SHADOW_OFFSET * s);
                painter.galley(rect.min + shadow, Arc::clone(&galley), Color32::BLACK);
                painter.galley(rect.min, galley, color32(item.color()));
            }
            UiKind::Bar(name) => {
                painter.rect_filled(rect, CornerRadius::ZERO, hud::PANEL);
                let frac = ui_level(world, name)
                    .filter(|&(_, max)| max > 0.0)
                    .map_or(0.0, |(val, max)| (val / max).clamp(0.0, 1.0));
                if frac > 0.0 {
                    let fill = Rect::from_min_size(
                        rect.min,
                        egui::vec2(rect.width() * frac, rect.height()),
                    );
                    painter.rect_filled(fill, CornerRadius::ZERO, color32(item.color()));
                }
            }
            UiKind::Button { text, .. } => {
                let is_selected = selected == Some(idx);
                let base = color32(item.color());
                let fill = if is_selected {
                    base.lerp_to_gamma(Color32::WHITE, SELECTED_LIGHTEN)
                } else {
                    base
                };
                let stroke = if is_selected {
                    Stroke::new(SELECTED_BORDER * s, Color32::WHITE)
                } else {
                    Stroke::NONE
                };
                let radius = CornerRadius::from(BUTTON_RADIUS * s);
                painter.rect(rect, radius, fill, stroke, StrokeKind::Inside);
                let galley = layout_button_text(painter, world, item, text, s);
                let text_pos = rect.center() - galley.size() * 0.5;
                painter.galley(text_pos, galley, Color32::WHITE);
            }
        }
    }
}

/// The `at(...)`, in whole pixels, that puts an item of place `place` at `rect`.
pub fn at_of(view: Rect, place: UiPlace, rect: Rect) -> Vec2 {
    let s = scale(view);
    if s <= 0.0 {
        return Vec2::ZERO;
    }
    let align = align_of(place);
    let delta = align.pos_in_rect(&rect) - align.pos_in_rect(&view);
    // `+ 0.0` turns -0 into 0, so it is never written as `-0`.
    let whole = |v: f32| (v / s).round() + 0.0;
    Vec2::new(whole(delta.x), whole(delta.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud;
    use egui::{
        pos2, vec2, Align2, Color32, CornerRadius, Id, LayerId, Order, Pos2, RawInput, Shape,
    };
    use motor_core::{parse_dsl, UiKind};

    fn run_ui(
        view: Rect,
        world: &World,
        items: &[UiItem],
        selected: Option<usize>,
    ) -> (Vec<Rect>, Vec<Shape>) {
        let ctx = egui::Context::default();
        ctx.set_fonts(hud::fonts());
        let mut rects = Vec::new();
        let out = ctx.run(
            RawInput {
                screen_rect: Some(view),
                ..Default::default()
            },
            |ctx| {
                let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("ui")));
                rects = place(&painter, view, world, items);
                draw(&painter, view, world, items, &rects, selected);
            },
        );
        let mut shapes = Vec::new();
        for clipped in out.shapes {
            flatten_shapes(clipped.shape, &mut shapes);
        }
        (rects, shapes)
    }

    fn flatten_shapes(shape: Shape, out: &mut Vec<Shape>) {
        match shape {
            Shape::Vec(list) => {
                for s in list {
                    flatten_shapes(s, out);
                }
            }
            other => out.push(other),
        }
    }

    #[test]
    fn columns_stack_in_order() {
        let view = Rect::from_min_size(pos2(20.0, 30.0), vec2(1280.0, 720.0));
        let world = parse_dsl(
            "scene s mode=2d\n\
             var coins=3 max=5\n\
             ui a text(Title) center\n\
             ui b bar(coins) center\n\
             ui c button(Play) center -> restart",
        )
        .unwrap();
        let (rects, _) = run_ui(view, &world, &world.ui, None);
        assert_eq!(rects.len(), 3);
        assert!(rects[0].bottom() < rects[1].top());
        assert!(rects[1].bottom() < rects[2].top());
        assert!((rects[1].top() - rects[0].bottom() - 10.0).abs() < 0.5);
        assert!((rects[2].top() - rects[1].bottom() - 10.0).abs() < 0.5);
        for r in &rects {
            assert!((r.center().x - view.center().x).abs() < 0.5);
        }
        let block = rects[0].union(rects[1]).union(rects[2]);
        assert!((block.center().x - view.center().x).abs() < 0.5);
        assert!((block.center().y - view.center().y).abs() < 0.5);

        let br_world = parse_dsl(
            "scene s mode=2d\n\
             var coins=3 max=5\n\
             ui a text(Coins: {coins}) bottom-right\n\
             ui b bar(coins) bottom-right",
        )
        .unwrap();
        let (br_rects, _) = run_ui(view, &br_world, &br_world.ui, None);
        assert_eq!(br_rects.len(), 2);
        assert!((br_rects[1].top() - br_rects[0].bottom() - 10.0).abs() < 0.5);
        for r in &br_rects {
            assert!((r.right() - (view.right() - 16.0)).abs() < 0.5);
        }
        assert!((br_rects[1].bottom() - (view.bottom() - 16.0)).abs() < 0.5);
    }

    #[test]
    fn the_interface_scales_with_the_view() {
        let world = parse_dsl(
            "scene s mode=2d\n\
             var coins=2 max=5\n\
             ui label text(HP: {coins}) top-left\n\
             ui meter bar(coins) top-left\n\
             ui play button(Play) center -> restart\n\
             ui padded button(OK) bottom w=16 -> restart",
        )
        .unwrap();
        let view_720 = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let view_360 = Rect::from_min_size(Pos2::ZERO, vec2(640.0, 360.0));
        let (rects_720, shapes_720) = run_ui(view_720, &world, &world.ui, Some(2));
        let (rects_360, shapes_360) = run_ui(view_360, &world, &world.ui, Some(2));

        assert_eq!(rects_720.len(), 4);
        assert_eq!(rects_360.len(), 4);
        // The `padded` button is driven by `text + 32`, not by `w=16`.
        assert!(rects_720[3].width() > 40.0);
        for (i, (r720, r360)) in rects_720.iter().zip(&rects_360).enumerate() {
            assert!(
                (r360.width() - r720.width() * 0.5).abs() <= 1.0,
                "item {i}: width 720={} 360={}",
                r720.width(),
                r360.width()
            );
            assert!(
                (r360.height() - r720.height() * 0.5).abs() <= 1.0,
                "item {i}: height 720={} 360={}",
                r720.height(),
                r360.height()
            );
            assert!(
                (r360.min.x - r720.min.x * 0.5).abs() <= 1.0,
                "item {i}: min.x 720={} 360={}",
                r720.min.x,
                r360.min.x
            );
            assert!(
                (r360.min.y - r720.min.y * 0.5).abs() <= 1.0,
                "item {i}: min.y 720={} 360={}",
                r720.min.y,
                r360.min.y
            );
        }
        // Margins and gaps are half.
        assert!((rects_360[0].left() - 8.0).abs() < 0.5);
        assert!((rects_360[0].top() - 8.0).abs() < 0.5);
        assert!((rects_360[1].top() - rects_360[0].bottom() - 5.0).abs() < 0.5);

        // Selected button has a white border (half at 360), corner radius half, and a lighter fill.
        let button_styles = |shapes: &[Shape]| {
            let mut selected = None;
            let mut normal_fill = None;
            for s in shapes {
                if let Shape::Rect(r) = s {
                    if r.stroke.width > 0.0 {
                        selected = Some((r.corner_radius, r.stroke, r.fill));
                    } else if r.corner_radius != CornerRadius::ZERO {
                        normal_fill = Some(r.fill);
                    }
                }
            }
            (
                selected.expect("selected button rect shape"),
                normal_fill.expect("unselected button rect shape"),
            )
        };
        let ((radius_720, stroke_720, sel_fill_720), norm_fill_720) = button_styles(&shapes_720);
        let ((radius_360, stroke_360, _), _) = button_styles(&shapes_360);
        assert_eq!(radius_720, CornerRadius::same(8));
        assert_eq!(radius_360, CornerRadius::same(4));
        assert_eq!(stroke_720.color, Color32::WHITE);
        assert_eq!(stroke_360.color, Color32::WHITE);
        assert!((stroke_720.width - 2.0).abs() < 1e-4);
        assert!((stroke_360.width - 1.0).abs() < 1e-4);
        assert!(sel_fill_720.r() > norm_fill_720.r());
        assert!(sel_fill_720.g() > norm_fill_720.g());
        assert!(sel_fill_720.b() > norm_fill_720.b());

        // Text font size, shadow offset, and button horizontal padding are half.
        let text_metrics = |shapes: &[Shape]| {
            let texts: Vec<_> = shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Text(t) => Some(t),
                    _ => None,
                })
                .collect();
            assert_eq!(texts.len(), 4);
            assert_eq!(texts[0].fallback_color, Color32::BLACK);
            let font_size = texts[1].galley.job.sections[0].format.font_id.size;
            let padded_text_w = texts[3].galley.size().x;
            (texts[0].pos - texts[1].pos, font_size, padded_text_w)
        };
        let (shadow_720, font_720, pad_w_720) = text_metrics(&shapes_720);
        let (shadow_360, font_360, pad_w_360) = text_metrics(&shapes_360);
        assert_eq!(shadow_720, vec2(1.0, 1.0));
        assert_eq!(shadow_360, vec2(0.5, 0.5));
        assert!((font_720 - 24.0).abs() < 1e-4);
        assert!((font_360 - 12.0).abs() < 1e-4);
        assert!((rects_720[3].width() - pad_w_720 - 32.0).abs() < 1e-3);
        assert!((rects_360[3].width() - pad_w_360 - 16.0).abs() < 1e-3);
    }

    #[test]
    fn at_moves_an_item_and_back() {
        let world = parse_dsl("scene s mode=2d\nvar v=1 max=2").unwrap();
        let views = [
            Rect::from_min_size(pos2(10.0, 20.0), vec2(1280.0, 720.0)),
            Rect::from_min_size(pos2(10.0, 20.0), vec2(640.0, 360.0)),
        ];
        let align_for = |place: UiPlace| match place {
            UiPlace::TopLeft => Align2::LEFT_TOP,
            UiPlace::Top => Align2::CENTER_TOP,
            UiPlace::TopRight => Align2::RIGHT_TOP,
            UiPlace::Left => Align2::LEFT_CENTER,
            UiPlace::Center => Align2::CENTER_CENTER,
            UiPlace::Right => Align2::RIGHT_CENTER,
            UiPlace::BottomLeft => Align2::LEFT_BOTTOM,
            UiPlace::Bottom => Align2::CENTER_BOTTOM,
            UiPlace::BottomRight => Align2::RIGHT_BOTTOM,
        };

        for view in views {
            for p in UiPlace::ALL {
                for offset in [Vec2::new(37.0, -23.0), Vec2::ZERO] {
                    let mut item = UiItem::new("b", UiKind::Bar("v".to_string()));
                    item.place = p;
                    item.at = Some(offset);
                    let (rects, _) = run_ui(view, &world, &[item], None);
                    assert_eq!(rects.len(), 1);
                    assert_eq!(at_of(view, p, rects[0]), offset);
                    if offset == Vec2::ZERO {
                        let anchor = align_for(p);
                        let got = anchor.pos_in_rect(&rects[0]);
                        let expected = anchor.pos_in_rect(&view);
                        assert!((got.x - expected.x).abs() < 0.5);
                        assert!((got.y - expected.y).abs() < 0.5);
                    }
                }
            }
        }
    }

    #[test]
    fn long_texts_wrap() {
        let view = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let world = parse_dsl("scene s mode=2d").unwrap();
        let text = "one two three four five six seven eight nine ten eleven twelve";
        let wide = UiItem::new("a", UiKind::Text(text.to_string()));
        let mut narrow = UiItem::new("b", UiKind::Text(text.to_string()));
        narrow.w = Some(100.0);

        let (r_wide, _) = run_ui(view, &world, &[wide], None);
        let (r_narrow, _) = run_ui(view, &world, &[narrow], None);
        assert_eq!(r_wide.len(), 1);
        assert_eq!(r_narrow.len(), 1);
        assert!(r_narrow[0].width() <= 100.0);
        assert!(r_narrow[0].height() > r_wide[0].height());
    }

    #[test]
    fn bar_fill_clamps_and_handles_zero_max() {
        let view = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let mut world = parse_dsl("scene s mode=2d\nvar v=10 max=5").unwrap();
        let bar = UiItem::new("b", UiKind::Bar("v".to_string()));

        // Value > max clamps to full bar width.
        let (rects, shapes) = run_ui(view, &world, std::slice::from_ref(&bar), None);
        let bar_rects: Vec<_> = shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect(r) => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(bar_rects.len(), 2);
        assert!((bar_rects[1].width() - rects[0].width()).abs() < 1e-3);

        // Max <= 0 or value <= 0 draws only the PANEL background.
        world.vars[0].max = Some(0.0);
        let (_, zero_max_shapes) = run_ui(view, &world, std::slice::from_ref(&bar), None);
        assert_eq!(zero_max_shapes.len(), 1);

        world.vars[0].max = Some(5.0);
        world.vars[0].value = -2.0;
        let (_, neg_shapes) = run_ui(view, &world, std::slice::from_ref(&bar), None);
        assert_eq!(neg_shapes.len(), 1);
    }
}
