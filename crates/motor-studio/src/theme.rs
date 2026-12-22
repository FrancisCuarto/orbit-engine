//! Light theme and embedded typography for Orbit Engine Studio.
//!
//! Palette, radii, shadows, and font choices are taken from the
//! `ivorbitgames.online` design tokens so Studio and the website look like
//! one product.

use std::sync::Arc;

use egui::style::Selection;
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke, TextStyle,
};

/// Window canvas background (`--site-canvas`, `#fbfbfb`).
pub const CANVAS: Color32 = Color32::from_rgb(0xfb, 0xfb, 0xfb);
/// Panel and card surface (`#ffffff`).
pub const SURFACE: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
/// Sunken surface for text inputs and list backgrounds (`#f3f3f4`).
pub const SUNKEN: Color32 = Color32::from_rgb(0xf3, 0xf3, 0xf4);
/// Hovered interactive fill (`#ececef`).
pub const HOVER: Color32 = Color32::from_rgb(0xec, 0xec, 0xef);
/// Selected / pressed neutral fill (`#eeeef0`).
pub const SELECTED: Color32 = Color32::from_rgb(0xee, 0xee, 0xf0);
/// Default border line (`#e6e6e9`).
pub const LINE: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe9);
/// Stronger border line for interactive controls (`#d4d4d8`).
pub const LINE_STRONG: Color32 = Color32::from_rgb(0xd4, 0xd4, 0xd8);
/// Hairline separator rule (`#efeff1`).
#[allow(dead_code)]
pub const RULE: Color32 = Color32::from_rgb(0xef, 0xef, 0xf1);

/// Primary text colour (`#09090b`).
pub const INK: Color32 = Color32::from_rgb(0x09, 0x09, 0x0b);
/// Secondary text colour (`#3f3f46`).
#[allow(dead_code)]
pub const INK_SECONDARY: Color32 = Color32::from_rgb(0x3f, 0x3f, 0x46);
/// Muted text colour (`#64636e`).
pub const MUTED: Color32 = Color32::from_rgb(0x64, 0x63, 0x6e);
/// Faint decorative colour (`#81818b`); never use for text.
#[allow(dead_code)]
pub const FAINT: Color32 = Color32::from_rgb(0x81, 0x81, 0x8b);

/// Brand accent for primary actions, selection, and focus (`#2171cc`).
pub const BRAND: Color32 = Color32::from_rgb(0x21, 0x71, 0xcc);
/// Semantic success colour (`#1c882d`).
pub const SUCCESS: Color32 = Color32::from_rgb(0x1c, 0x88, 0x2d);
/// Semantic warning colour (`#b45309`).
pub const WARNING: Color32 = Color32::from_rgb(0xb4, 0x53, 0x09);
/// Semantic danger / destructive colour (`#c0362c`).
pub const DANGER: Color32 = Color32::from_rgb(0xc0, 0x36, 0x2c);

/// Ideas board colour for Entidad cards.
pub const IDEA_ENTIDAD: Color32 = BRAND;
/// Ideas board colour for Regla cards.
pub const IDEA_REGLA: Color32 = WARNING;
/// Ideas board colour for Estética cards (`#7c3aed`).
pub const IDEA_ESTETICA: Color32 = Color32::from_rgb(0x7c, 0x3a, 0xed);

/// In-game display (drawn over the game while playing, so it stays dark in both themes):
/// the panel behind it.
pub const HUD_PANEL: Color32 = Color32::from_rgba_premultiplied(8, 10, 20, 170);
/// In-game display: a full heart.
pub const HUD_HEART: Color32 = Color32::from_rgb(0xff, 0x4d, 0x6d);
/// In-game display: an empty heart.
pub const HUD_HEART_EMPTY: Color32 = Color32::from_rgb(0x4a, 0x4e, 0x69);
/// In-game display: names.
pub const HUD_TEXT: Color32 = Color32::from_rgb(0xf4, 0xf4, 0xf8);
/// In-game display: values.
pub const HUD_VALUE: Color32 = Color32::from_rgb(0xff, 0xd1, 0x66);
/// In-game display: the "won" banner.
pub const HUD_WON: Color32 = Color32::from_rgb(0x7c, 0xe0, 0x8a);

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const JETBRAINS_MONO_REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

/// Translucent brand tint (BRAND at alpha `0x24`, ≈14%).
pub fn brand_soft() -> Color32 {
    Color32::from_rgba_unmultiplied(BRAND.r(), BRAND.g(), BRAND.b(), 0x24)
}

/// Translucent success tint (SUCCESS at alpha `0x14`).
#[allow(dead_code)]
pub fn success_soft() -> Color32 {
    Color32::from_rgba_unmultiplied(SUCCESS.r(), SUCCESS.g(), SUCCESS.b(), 0x14)
}

/// Translucent warning tint (`#d97706` at alpha `0x14`).
#[allow(dead_code)]
pub fn warning_soft() -> Color32 {
    Color32::from_rgba_unmultiplied(0xd9, 0x77, 0x06, 0x14)
}

/// Build the light [`egui::Style`] derived from `ivorbitgames.online`.
pub fn style() -> egui::Style {
    let mut visuals = egui::Visuals::light();
    visuals.dark_mode = false;
    visuals.panel_fill = SURFACE;
    visuals.window_fill = SURFACE;
    visuals.faint_bg_color = CANVAS;
    visuals.extreme_bg_color = SUNKEN;
    visuals.code_bg_color = SUNKEN;
    visuals.hyperlink_color = BRAND;
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = DANGER;

    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.window_stroke = Stroke::new(1.0_f32, LINE);
    visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0x0f, 0x17, 0x2a, 0x1f),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 16],
        blur: 40,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0x0f, 0x17, 0x2a, 0x29),
    };

    visuals.selection = Selection {
        bg_fill: brand_soft(),
        stroke: Stroke::new(1.0_f32, BRAND),
    };
    visuals.text_cursor.stroke = Stroke::new(2.0_f32, BRAND);

    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.weak_bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = SUNKEN;
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(11);

    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, INK);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(11);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = SELECTED;
    visuals.widgets.active.weak_bg_fill = SELECTED;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, BRAND);
    visuals.widgets.active.fg_stroke = Stroke::new(2.0_f32, INK);
    visuals.widgets.active.corner_radius = CornerRadius::same(11);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open = visuals.widgets.hovered;

    let mut style = egui::Style {
        visuals,
        ..egui::Style::default()
    };
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(18.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(13.0, FontFamily::Monospace),
    );
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style
}

/// Build [`egui::FontDefinitions`] with embedded Inter and JetBrains Mono first,
/// keeping egui's default fallback fonts (including emoji) behind them.
pub fn fonts() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    defs.font_data.insert(
        "Inter".to_owned(),
        Arc::new(FontData::from_static(INTER_REGULAR)),
    );
    defs.font_data.insert(
        "JetBrainsMono".to_owned(),
        Arc::new(FontData::from_static(JETBRAINS_MONO_REGULAR)),
    );
    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".to_owned());
    defs.families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "JetBrainsMono".to_owned());
    defs
}

/// Apply the Studio light theme and embedded fonts to `ctx`.
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    ctx.set_style(style());
    ctx.set_fonts(fonts());
}

/// WCAG 2 relative luminance contrast ratio between two opaque sRGB colours.
#[allow(dead_code)]
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (lighter, darker) = if la >= lb { (la, lb) } else { (lb, la) };
    (lighter + 0.05) / (darker + 0.05)
}

#[allow(dead_code)]
fn relative_luminance(c: Color32) -> f32 {
    let linear = |channel: u8| -> f32 {
        let s = f32::from(channel) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visuals_use_site_palette() {
        let v = style().visuals;
        assert!(!v.dark_mode);
        assert_eq!(v.panel_fill, SURFACE);
        assert_eq!(v.window_fill, SURFACE);
        assert_eq!(v.extreme_bg_color, SUNKEN);
        assert_eq!(v.hyperlink_color, BRAND);
        assert_eq!(v.selection.bg_fill, brand_soft());
        assert_eq!(v.selection.stroke.color, BRAND);
        assert_eq!(v.widgets.noninteractive.fg_stroke.color, INK);
        assert_eq!(v.widgets.inactive.weak_bg_fill, SURFACE);
        assert_eq!(v.widgets.inactive.bg_stroke.color, LINE_STRONG);
        assert_eq!(v.widgets.hovered.weak_bg_fill, HOVER);
        assert_eq!(v.widgets.active.bg_stroke.color, BRAND);
        assert_eq!(
            v.widgets.inactive.corner_radius,
            egui::CornerRadius::same(11)
        );
        assert_eq!(v.window_corner_radius, egui::CornerRadius::same(16));
        assert_eq!(v.window_shadow.offset, [0, 10]);
        assert_eq!(v.warn_fg_color, WARNING);
        assert_eq!(v.error_fg_color, DANGER);
    }

    #[test]
    fn text_sizes() {
        let s = style();
        let size = |t| s.text_styles[&t].size;
        assert_eq!(size(egui::TextStyle::Body), 14.0);
        assert_eq!(size(egui::TextStyle::Heading), 18.0);
        assert_eq!(size(egui::TextStyle::Small), 12.0);
        assert_eq!(size(egui::TextStyle::Monospace), 13.0);
    }

    #[test]
    fn fonts_put_inter_and_jetbrains_first() {
        let f = fonts();
        assert_eq!(f.families[&egui::FontFamily::Proportional][0], "Inter");
        assert_eq!(f.families[&egui::FontFamily::Monospace][0], "JetBrainsMono");
        assert!(f.font_data.contains_key("Inter") && f.font_data.contains_key("JetBrainsMono"));
    }

    #[test]
    fn fonts_keep_default_fallbacks() {
        let defaults = egui::FontDefinitions::default();
        let f = fonts();
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            for name in &defaults.families[&family] {
                assert!(
                    f.families[&family].contains(name),
                    "{name} dropped from {family:?}"
                );
            }
        }
    }

    #[test]
    fn text_colors_meet_contrast() {
        for fg in [
            INK,
            INK_SECONDARY,
            MUTED,
            BRAND,
            SUCCESS,
            WARNING,
            DANGER,
            IDEA_ESTETICA,
        ] {
            assert!(contrast_ratio(fg, SURFACE) >= 4.5, "{fg:?} on white");
        }
        for fg in [INK, INK_SECONDARY, MUTED] {
            for bg in [CANVAS, SUNKEN, SELECTED, HOVER] {
                assert!(contrast_ratio(fg, bg) >= 4.5, "{fg:?} on {bg:?}");
            }
        }
        assert!((contrast_ratio(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
    }

    #[test]
    fn apply_sets_the_context_style() {
        let ctx = egui::Context::default();
        apply(&ctx);
        assert_eq!(ctx.style().visuals.panel_fill, SURFACE);
    }

    #[test]
    fn no_hand_written_colors_outside_theme() {
        fn has_hand_written_color(line: &str) -> bool {
            let mut rest = line;
            while let Some(idx) = rest.find("Color32::") {
                let after = &rest[idx + "Color32::".len()..];
                if let Some(args) = after.strip_prefix("from_rgb(") {
                    if args.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                        return true;
                    }
                } else if let Some(rgba_rest) = after.strip_prefix("from_rgba") {
                    if let Some(open) = rgba_rest.find('(') {
                        let fn_tail = &rgba_rest[..open];
                        let args = &rgba_rest[open + 1..];
                        if fn_tail
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_')
                            && args.trim_start().starts_with(|c: char| c.is_ascii_digit())
                        {
                            return true;
                        }
                    }
                } else if after.starts_with(|c: char| c.is_ascii_uppercase()) {
                    let ident: String = after
                        .chars()
                        .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
                        .collect();
                    if ident != "TRANSPARENT" {
                        return true;
                    }
                }
                rest = after;
            }
            false
        }

        fn visit_rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let mut entries: Vec<_> = std::fs::read_dir(dir)
                .expect("read src dir")
                .map(|e| e.expect("dir entry").path())
                .collect();
            entries.sort();
            for path in entries {
                if path.is_dir() {
                    visit_rs_files(&path, out);
                } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                    out.push(path);
                }
            }
        }

        // Scans the crate's sources; theme.rs is the only place allowed to name colours.
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let theme_rs = src.join("theme.rs");
        let mut files = Vec::new();
        visit_rs_files(&src, &mut files);

        let mut bad = Vec::new();
        for file in files {
            if file == theme_rs {
                continue;
            }
            let rel = file.strip_prefix(&src).unwrap_or(&file);
            let content = std::fs::read_to_string(&file).expect("read source file");
            for (i, line) in content.lines().enumerate() {
                if has_hand_written_color(line) {
                    bad.push(format!("{}:{}: {}", rel.display(), i + 1, line.trim()));
                }
            }
        }
        assert!(bad.is_empty(), "hand-written colours:\n{}", bad.join("\n"));
    }
}
