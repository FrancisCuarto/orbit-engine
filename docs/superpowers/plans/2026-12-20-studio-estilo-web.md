# Studio with the ivorbitgames.online style — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Orbit Engine Studio uses one light theme built from the ivorbitgames.online design values, with Inter and JetBrains Mono embedded, and no hand-written colors outside the theme.

**Architecture:** A new `crates/motor-studio/src/theme.rs` holds the palette as named constants, builds the egui `Style`/`Visuals`, installs the fonts, and exposes `contrast_ratio` for tests. `app.rs` calls `theme::apply` once at start-up instead of `Visuals::dark()`. Every panel then uses the theme constants.

**Tech Stack:** Rust, egui 0.31 / epaint 0.31 (`CornerRadius` u8, `Shadow { offset: [i8; 2], blur: u8, spread: u8, color }`, `FontData` in `Arc`).

**Spec:** `docs/superpowers/specs/2026-12-20-studio-estilo-web-design.md`

## Global Constraints

- One light theme, no dark mode or theme switch.
- Palette (sRGB hex): CANVAS `#fbfbfb`, SURFACE `#ffffff`, SUNKEN `#f3f3f4`, HOVER `#ececef`, SELECTED `#eeeef0`, LINE `#e6e6e9`, LINE_STRONG `#d4d4d8`, RULE `#efeff1`, INK `#09090b`, INK_SECONDARY `#3f3f46`, MUTED `#64636e`, FAINT `#81818b` (never for text), BRAND `#2171cc`, SUCCESS `#1c882d`, WARNING `#b45309`, DANGER `#c0362c`, IDEA_ENTIDAD = BRAND, IDEA_REGLA = WARNING, IDEA_ESTETICA `#7c3aed`.
- Translucent tints: `brand_soft()` = BRAND at alpha 0x24 (≈14 %), `success_soft()` = SUCCESS at 0x14, `warning_soft()` = `#d97706` at 0x14 (functions if `Color32` constructors are not `const`).
- Radii: buttons and inputs 11, inner elements 6, menus and cards 12, windows 16.
- Shadows: windows offset [0, 10], blur 28, colour `#0f172a` at alpha 0x1f; popups offset [0, 16], blur 40, alpha 0x29.
- Text sizes: Body 14, Button 14, Heading 18, Small 12, Monospace 13.
- Fonts embedded with `include_bytes!` from `crates/motor-studio/assets/fonts/`: `Inter-Regular.ttf` (Inter 4.1) first in Proportional, `JetBrainsMono-Regular.ttf` (2.304) first in Monospace; egui's default fonts stay after them as fallback (emoji). Their OFL licence files go next to them.
- The scene viewport keeps its own colours; `elements_tab.rs`'s conversion of scene colours (`Color32::from_rgb(to_u8(..)…)`) stays.
- UI text in Spanish, `tú` form; don't change any copy. Don't add glyphs.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass before every commit.

## Review Focus

- Text on white panels must stay readable: every text colour ≥ 4.5:1 on SURFACE (pinned by `text_colors_meet_contrast`).
- Emoji in labels (📁, 🗑, ▶, …) must still render: default fonts stay as fallback (pinned by `fonts_keep_default_fallbacks`).
- Selected tab / selected list item must be clearly visible on white (selection uses `brand_soft()` fill and BRAND stroke; pinned in `visuals_use_site_palette`).
- A colour added later by hand slips past the theme (pinned by `no_hand_written_colors_outside_theme`).
- Multi-line text boxes must not turn into pills: widget radius is 11, never 255.

---

### Task 1: Theme module, fonts, and start-up wiring

**Files:**
- Create: `crates/motor-studio/src/theme.rs`
- Create: `crates/motor-studio/assets/fonts/Inter-Regular.ttf`, `JetBrainsMono-Regular.ttf`, `Inter-LICENSE.txt`, `JetBrainsMono-OFL.txt`
- Modify: `crates/motor-studio/src/main.rs` (`mod theme;`), `crates/motor-studio/src/app.rs` (lines ~1474–1476 and the egui pass clear colour ~389)

**Interfaces:**
- Produces: the palette constants named in Global Constraints (`pub const CANVAS: Color32` …), `pub fn brand_soft() -> Color32`, `pub fn success_soft() -> Color32`, `pub fn warning_soft() -> Color32`, `pub fn style() -> egui::Style`, `pub fn fonts() -> egui::FontDefinitions`, `pub fn apply(ctx: &egui::Context)` (sets style and fonts), `pub fn contrast_ratio(a: Color32, b: Color32) -> f32` (WCAG 2 relative luminance).

- [ ] **Step 1: Fonts.** The controller downloads them (agy does not):
  `https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip` → `extras/ttf/Inter-Regular.ttf`, `LICENSE.txt` → `Inter-LICENSE.txt`;
  `https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip` → `fonts/ttf/JetBrainsMono-Regular.ttf`, `OFL.txt` → `JetBrainsMono-OFL.txt`.

- [ ] **Step 2: Write the failing tests** in `theme.rs` `#[cfg(test)] mod tests`:

```rust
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
    assert_eq!(v.widgets.inactive.corner_radius, egui::CornerRadius::same(11));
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
            assert!(f.families[&family].contains(name), "{name} dropped from {family:?}");
        }
    }
}

#[test]
fn text_colors_meet_contrast() {
    for fg in [INK, INK_SECONDARY, MUTED, BRAND, SUCCESS, WARNING, DANGER, IDEA_ESTETICA] {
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
```

- [ ] **Step 3: Run** `cargo test -p motor-studio theme` — Expected: compile failure (module doesn't exist).

- [ ] **Step 4: Implement `theme.rs`.** Start from `egui::Visuals::light()` and `egui::Style::default()` and set the values the tests and Global Constraints pin. Also: `faint_bg_color` CANVAS, `code_bg_color` SUNKEN, `window_stroke` LINE, `widgets.noninteractive.bg_stroke` LINE, `widgets.inactive.bg_fill` SUNKEN, `widgets.inactive.fg_stroke` INK, `widgets.hovered.bg_stroke` LINE_STRONG, `widgets.active.weak_bg_fill` SELECTED, `widgets.open` like hovered, `menu_corner_radius` 12, `popup_shadow` per Global Constraints, `spacing.button_padding` (10, 5). Add a module doc comment that names ivorbitgames.online as the source of the values.

- [ ] **Step 5: Wire it.** In `app.rs` replace `Visuals::dark()` + `window_fill` with `crate::theme::apply(&egui_ctx);`. Set the egui pass clear colour from `egui::Rgba::from(theme::CANVAS)` (linear values) instead of `0.08/0.08/0.10`.

- [ ] **Step 6: Run** `cargo test -p motor-studio theme` — Expected: 6 passed. Then the three workspace checks.

- [ ] **Step 7: Commit** `feat(studio): light theme and fonts from ivorbitgames.online`

### Task 2: Every panel uses the theme

**Files:**
- Modify: `crates/motor-studio/src/{app.rs, agents_tab.rs, assistant/panel.rs, scene_panel.rs, elements_tab.rs, project_panel.rs, intent_board.rs}`
- Test: `crates/motor-studio/src/theme.rs`

**Interfaces:**
- Consumes: Task 1's constants and tint functions.
- Produces: `CardKind::color()` in `intent_board.rs` returns `theme::IDEA_ENTIDAD | IDEA_REGLA | IDEA_ESTETICA`.

- [ ] **Step 1: Write the failing test** in `theme.rs` tests:

```rust
#[test]
fn no_hand_written_colors_outside_theme() {
    // Scans the crate's sources; theme.rs is the only place allowed to name colours.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut bad = Vec::new();
    // walk src recursively; for every .rs file except theme.rs, report lines that contain
    // `Color32::from_rgb(` followed by a digit, `Color32::from_rgba` followed by a digit,
    // or a named constant `Color32::` followed by an uppercase letter (YELLOW, WHITE, …),
    // except `Color32::TRANSPARENT`.
    assert!(bad.is_empty(), "hand-written colours:\n{}", bad.join("\n"));
}
```

The implementer writes the walk and the checks (no new dependencies).

- [ ] **Step 2: Run** `cargo test -p motor-studio no_hand_written_colors` — Expected: FAIL listing ~35 lines.

- [ ] **Step 3: Replace the colours** with this mapping:
  - warnings and notices (`240,190,80`, `240,180,80`, `240,180,60`, `WARNING` consts in `agents_tab.rs` and `assistant/panel.rs`) → `theme::WARNING`
  - success (`120,220,120`, `120,200,140`, `OK` const) → `theme::SUCCESS`
  - loss and delete buttons (`240,90,90`, `240,110,100`) → `theme::DANGER`
  - Ideas board (`intent_board.rs`): canvas fill SUNKEN with LINE stroke; card fill SURFACE with a 1.5 px stroke in the card's kind colour; card being linked from: 2 px BRAND stroke; header strip = kind colour at `gamma_multiply(0.12)`; header and title text INK; description MUTED; link arrows MUTED, the arrow being drawn and the "Conectando desde…" label BRAND; link button fill SUNKEN with INK text; delete button fill DANGER with SURFACE text.
  Remove the local `WARNING`/`OK` constants rather than re-pointing them.

- [ ] **Step 4: Run** `cargo test -p motor-studio` — Expected: all pass, including `no_hand_written_colors_outside_theme`. Then the three workspace checks.

- [ ] **Step 5: Commit** `feat(studio): panels use the theme colours`

### After the tasks (controller)

- Run Studio (`cargo run -p motor-studio -- examples/sprites/escena.dsl`), capture each tab (Escena, Elementos, Ideas, Agentes, Ayuda) and the assistant panel, and compare with ivorbitgames.online. Fix anything unreadable or misaligned before the PR.
- Add one line to `docs/studio.md` only if it describes colours (check; otherwise nothing).
