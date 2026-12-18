# Elementos (sprites, assets, reusable elements) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let Orbit Engine users define each game element once (shape, behavior, PNG sprite with sprite-sheet animation), place linked copies in the scene, and manage it all from a new Studio tab "Elementos".

**Architecture:** Elements are `def` lines inside the scene DSL; copies are `e <id> :<name>` plus only their differences. All edits still go through `apply_patch` + `EditSession`. The renderer draws sprite entities as textured quads (one texture per PNG in `assets/` next to the scene, nearest filtering, alpha test). Studio gets an asset library (scan, thumbnails, import via native dialog) and an Elementos tab.

**Tech Stack:** Rust 2021 workspace, wgpu 24, egui 0.31, winit 0.30, image 0.25 (png), rfd 0.18 (new, native file dialog via XDG portal).

**Spec:** `docs/superpowers/specs/2026-12-18-elements-assets-design.md`

## Global Constraints

- The engine is called **Orbit Engine** everywhere (code, UI, docs). Never "Mackerel".
- Studio UI copy is Spanish, `tú` form like the existing UI ("Haz clic", "Guarda la escena primero").
- `docs/dsl-spec.md` and `README.md` stay in English; `docs/studio.md` and the Ayuda tab in Spanish.
- Every scene/element edit goes through `EditSession::apply`/`preview` → `apply_patch` (undoable). Asset import (file copy) is the only non-undoable action.
- Assets folder: `assets/` next to the scene file. Only `.png`. `img()` paths: relative, no `..`, no leading `/`, no `\`, no `:`, must end in `.png` (case-insensitive).
- Sprite defaults: `frames=1`, `fps=8`; animation clock 60 ticks/s; alpha cutoff 0.5; selection highlight mixes toward white by 0.45; nearest filtering.
- Gate for every task: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all clean.
- Branch `feature/elements` (from `develop`); PR into `develop`.

## Review Focus

1. A PNG deleted, renamed or edited while Studio is open → the entity falls back to its shape/color with a warning, and edits show up without restarting (Task 5 test `sprite_follows_file_changes_and_deletion`).
2. "Guardar como" into another folder → the renderer switches to that folder's `assets/` and old textures are not reused (Task 5 test `switching_assets_dir_reloads_textures`).
3. A hand-edited scene where `e x :bat` comes before `def bat`, or names a deleted element → a clear parse error with the line, and hot reload keeps the last good scene (Task 2 test `copy_before_def_is_a_clear_error`).
4. Odd sprite sheets (width not a multiple of height, 0×0, tall images) → no panic, `guess_frames` returns 1 (Task 7 test `guess_frames_cases`).
5. Importing `Héroe Final (1).PNG` → sanitized name that `img()` accepts and that round-trips through the DSL (Task 7 test `imported_name_is_valid_in_img`).

---

### Task 1: Sprite data + `img(...)` syntax + assets folder convention

**Files:**
- Modify: `crates/motor-core/src/types.rs`, `crates/motor-core/src/dsl.rs`, `crates/motor-core/src/patch.rs`, `crates/motor-core/src/feedback.rs`, `crates/motor-core/src/lib.rs`
- Create: `crates/motor-core/src/assets.rs`
- Modify (Entity literals): `crates/motor-render/src/camera.rs`, `crates/motor-render/tests/render_tests.rs`
- Test: `crates/motor-core/tests/elements_tests.rs` (new)

**Interfaces:**
- Produces:
  - `pub struct Sprite { pub file: String, pub frames: u32, pub fps: f32 }` (Clone, PartialEq, Debug, serde), `Sprite::DEFAULT_FPS: f32 = 8.0`.
  - `Entity` new fields, all `#[serde(default)]`: `pub sprite: Option<Sprite>`, `pub element: Option<String>`, `pub facing_left: bool`. `Entity::new` sets `None/None/false`.
  - `pub fn format_sprite(s: &Sprite) -> String` (re-exported from lib): `img(a.png)` when frames==1; `img(a.png frames=4)` when fps==8; else `img(a.png frames=2 fps=12)`.
  - `motor_core::assets::validate_asset_path(file: &str) -> Result<(), String>`.
  - `motor_core::feedback::{ASSETS_DIR = "assets", assets_dir(scene_path: Option<&Path>) -> PathBuf}` = `feedback_dir(..).join("assets")`.
  - Plain (non-copy) entity lines place `img(..)` right after where `col(..)` goes.
  - `pub(crate) fn apply_look_token(e: &mut Entity, tok: &str) -> Result<bool, String>` in dsl.rs: handles `@shape`, `col()`, `img()`, `-img`, `+comp`, `-comp` (same `-comp` semantics as today's `p` patch, incl. `-dyn` zeroing velocity/grounded and `-patrol`); returns `Ok(false)` for anything else. Today's `e` parsing and `p` patch both switch to it.

- [ ] **Step 1: Write failing tests** in `crates/motor-core/tests/elements_tests.rs`:

```rust
#[test]
fn img_parses_serializes_and_patches() {
    let mut w = parse_dsl("scene t mode=2d\ne a @rect(1,2) at(0,0) img(heroe.png frames=4)").unwrap();
    let s = w.get_entity("a").unwrap().sprite.clone().unwrap();
    assert_eq!((s.file.as_str(), s.frames, s.fps), ("heroe.png", 4, 8.0));
    assert!(serialize_dsl(&w).contains("e a @rect(1,2) at(0,0) img(heroe.png frames=4)"));
    apply_patch(&mut w, "p a img(sub/bat.png frames=2 fps=12)").unwrap();
    assert!(serialize_dsl(&w).contains("img(sub/bat.png frames=2 fps=12)"));
    apply_patch(&mut w, "p a -img").unwrap();
    assert!(w.get_entity("a").unwrap().sprite.is_none());
    assert_eq!(format_sprite(&Sprite { file: "x.png".into(), frames: 1, fps: 30.0 }), "img(x.png)");
}

#[test]
fn bad_img_paths_are_rejected() {
    for bad in ["img(../x.png)", "img(/abs.png)", "img(x.jpg)", "img(a\\b.png)", "img(c:x.png)",
                "img(x.png frames=0)", "img(x.png fps=0)", "img(x.png wat=1)", "img()"] {
        let src = format!("scene t\ne a @rect(1,1) at(0,0) {bad}");
        assert!(parse_dsl(&src).is_err(), "{bad} should fail");
    }
    assert!(validate_asset_path("Sub/X.PNG").is_ok());
}

#[test]
fn assets_dir_is_next_to_scene() {
    assert_eq!(assets_dir(Some(Path::new("lv/a.dsl"))), PathBuf::from("lv/assets"));
    assert_eq!(assets_dir(None), PathBuf::from("./assets"));
}
```

- [ ] **Step 2: Run** `cargo test -p motor-core --test elements_tests` — Expected: compile errors (`Sprite`, `format_sprite`, `assets_dir` missing).
- [ ] **Step 3: Implement** the Interfaces above. `parse_sprite(inner)`: `split_whitespace`; first part = file (validated); then `frames=<u32 ≥1>` / `fps=<f32 >0>`; unknown key → error. Update Entity literals in `camera.rs` test and `render_tests.rs`.
- [ ] **Step 4: Run** `cargo test --workspace` — Expected: all pass (existing tests unchanged).
- [ ] **Step 5: Commit** `feat(core): sprite img(...) syntax and assets/ folder convention`.

---

### Task 2: `def` elements and copies `e <id> :<name>` (parse + serialize)

**Files:**
- Modify: `crates/motor-core/src/types.rs`, `crates/motor-core/src/dsl.rs`, `crates/motor-core/src/error.rs`, `crates/motor-core/src/lib.rs`
- Create: `crates/motor-core/src/element.rs`
- Test: `crates/motor-core/tests/elements_tests.rs`

**Interfaces:**
- Consumes: `Sprite`, `apply_look_token` (Task 1).
- Produces:
  - `pub struct ElementDef { pub name: String, pub shape: Shape, pub color: [f32; 4], pub sprite: Option<Sprite>, pub is_static: bool, pub is_dynamic: bool, pub has_collider: bool, pub controller: bool, pub tags: Vec<String> }` (Clone, PartialEq, Debug, serde).
  - `World.elements: Vec<ElementDef>` (`#[serde(default)]`), `World::element(&self, name: &str) -> Option<&ElementDef>`, `World::element_use_count(&self, name: &str) -> usize`.
  - In `element.rs`: `ElementDef::new(name: impl Into<String>, shape: Shape) -> Self` (color `#cccccc`), `ElementDef::apply_to(&self, e: &mut Entity)` (sets shape, color, sprite, the 3 physics flags, controller presence, tags, `element = Some(name)`; keeps id, transform, spawn, patrol, velocity unless `is_dynamic` becomes false), `ElementDef::instantiate(&self, id: &str, pos: Vec3) -> Entity`, `pub fn override_tokens(def: &ElementDef, e: &Entity) -> Vec<String>`, `pub fn has_overrides(def: &ElementDef, e: &Entity) -> bool`, `pub fn validate_element_name(name: &str) -> Result<(), String>`.
  - `pub fn format_def(def: &ElementDef) -> String` (re-exported): `def <name> <shape> [col(#hex) if ≠ #cccccc] [img(..)] [+static] [+dyn] [+col] [+ctrl_basic] [+tags…]`.
  - `pub(crate) fn parse_def_tokens(tokens: &[String]) -> Result<ElementDef, String>` (tokens after `def`).
  - lib re-exports `override_tokens`, `has_overrides`, `validate_element_name`, `format_def`.
  - `MotorError::ElementNotFound(String)` → `"element '{0}' not found"`; `UnknownCommand` text becomes `expected scene|def|e|p|d|on`.
- `override_tokens` order: shape token, `col(..)`, `img(..)`/`-img`, `±static`, `±dyn`, `±col`, `±ctrl_basic`, then `-tag` for element tags the entity lacks (element order), then `+tag` for extra entity tags (entity order). Shape/color/sprite compared by their DSL text (`format_shape`, `format_hex_color`, `format_sprite`).
- Copy line: `e <id> :<name> at(..) [rot(..)] <override_tokens…> [+patrol(..)]`.
- Parsing: `def` needs a shape; `at(`, `rot(`, `+patrol(`, `-x`, `:x` in `def` → error (`'at' is per entity: put it on the 'e' line`, etc.); duplicate `def` name in a file → error `element '<n>' defined twice`. In `e`, one `:<name>` token (looked up in elements defined so far, else `unknown element '<n>'`), shape optional when present, other tokens applied after the element (so `-hazard`, `col(..)` override). `-x` tokens are accepted in `e` lines.
- `serialize_dsl_filtered`: order `scene`, `def`, `e`, `on`; with a filter, an entity also matches when its element name contains the filter, and only defs used by matched entities are written.

- [ ] **Step 1: Write failing tests:**

```rust
const CAVE: &str = "scene cueva mode=2d bg=#121218
def heroe @rect(1,2) img(heroe.png frames=4) +dyn +col +ctrl_basic +player
def murcielago @rect(1,0.6) img(bat.png frames=2) +hazard
e p1 :heroe at(0,1)
e bat1 :murcielago at(4,3) +patrol(4,3,0..8,3,0 v=2)
e bat2 :murcielago at(9,3) col(#ff0000) -hazard
on goal -> win";

#[test]
fn elements_and_copies_roundtrip() {
    let w = parse_dsl(CAVE).unwrap();
    assert_eq!(w.elements.len(), 2);
    let bat2 = w.get_entity("bat2").unwrap();
    assert_eq!(bat2.element.as_deref(), Some("murcielago"));
    assert!(!bat2.has_tag("hazard"));
    assert_eq!(bat2.sprite.as_ref().unwrap().frames, 2);
    assert!(w.get_entity("p1").unwrap().controller.is_some());
    let out = serialize_dsl(&w);
    assert_eq!(out, CAVE);              // canonical text is stable
    assert_eq!(serialize_dsl(&parse_dsl(&out).unwrap()), out);
}

#[test]
fn override_tokens_lists_only_differences() {
    let w = parse_dsl(CAVE).unwrap();
    let def = w.element("murcielago").unwrap();
    assert!(override_tokens(def, w.get_entity("bat1").unwrap()).is_empty());
    assert_eq!(override_tokens(def, w.get_entity("bat2").unwrap()), ["col(#ff0000)", "-hazard"]);
    assert_eq!(w.element_use_count("murcielago"), 2);
}

#[test]
fn copy_before_def_is_a_clear_error() {
    let err = parse_dsl("scene t\ne b :bat at(0,0)\ndef bat @rect(1,1)").unwrap_err().to_string();
    assert!(err.contains("line 2") && err.contains("unknown element 'bat'"), "{err}");
    let err = parse_dsl("scene t\ndef bat @rect(1,1) at(0,0)").unwrap_err().to_string();
    assert!(err.contains("'at' is per entity"), "{err}");
    assert!(parse_dsl("scene t\ndef a @rect(1,1)\ndef a @rect(1,1)").is_err());
}

#[test]
fn element_names_allow_accents_but_not_syntax_chars() {
    assert!(parse_dsl("scene t\ndef murciélago @rect(1,1)\ne m1 :murciélago at(0,0)").is_ok());
    for bad in ["", "+x", "-x", "@x", "#x", ":x", "a(b"] {
        assert!(validate_element_name(bad).is_err(), "{bad}");
    }
}

#[test]
fn filtered_slice_includes_used_defs_and_matches_element_name() {
    let w = parse_dsl(CAVE).unwrap();
    let s = serialize_dsl_filtered(&w, Some("murcielago"));
    assert!(s.contains("def murcielago") && s.contains("e bat1") && s.contains("e bat2"));
    assert!(!s.contains("def heroe") && !s.contains("e p1"));
}
```

- [ ] **Step 2: Run** `cargo test -p motor-core --test elements_tests` — Expected: compile errors / failures for the new tests.
- [ ] **Step 3: Implement** per Interfaces. `parse_entity_tokens` takes `elements: &[ElementDef]`.
- [ ] **Step 4: Run** `cargo test --workspace` — Expected: all pass.
- [ ] **Step 5: Commit** `feat(core): def elements and linked copies in the DSL`.

---

### Task 3: Element patches — replace with rebase, link/reset, delete-detach

**Files:**
- Modify: `crates/motor-core/src/patch.rs`, `crates/motor-core/src/element.rs`
- Test: `crates/motor-core/tests/elements_tests.rs`

**Interfaces:**
- Consumes: Task 2 (`ElementDef`, `override_tokens`, `apply_look_token`, `parse_def_tokens`).
- Produces (patch grammar):
  - `def <name> …` — create, or replace in place (keeps list position); for each copy, `rebase(e, old, new)` = take `override_tokens(old, e)`, `new.apply_to(e)`, re-apply those tokens via `apply_look_token`.
  - `p <id> :<name>` — `apply_to` (link/reset); unknown → `MotorError::ElementNotFound`. Later tokens on the same line still apply.
  - `d :<name>` — remove the def; copies keep their current fields with `element = None`; unknown → `ElementNotFound`.
  - Summary gains `defs:<n>` (count of `def` and `d :` lines), e.g. `ok: +1 defs:1`.

- [ ] **Step 1: Write failing tests:**

```rust
#[test]
fn replacing_element_updates_copies_but_keeps_their_overrides() {
    let mut w = parse_dsl(CAVE).unwrap();
    let r = apply_patch(&mut w, "def murcielago @rect(2,1) col(#00ff00) img(bat2.png) +hazard +volador").unwrap();
    assert!(r.contains("defs:1"), "{r}");
    let (b1, b2) = (w.get_entity("bat1").unwrap(), w.get_entity("bat2").unwrap());
    assert_eq!(b1.shape, Shape::Rect { size: Vec2::new(2.0, 1.0) });
    assert_eq!(b1.sprite.as_ref().unwrap().file, "bat2.png");
    assert!(b1.has_tag("volador") && b1.has_tag("hazard"));
    assert_eq!(format_hex_color(b2.color), "#ff0000");          // own color kept
    assert!(!b2.has_tag("hazard") && b2.has_tag("volador"));     // own removal kept
    assert!(b1.patrol.is_some());                                 // per-copy data kept
}

#[test]
fn link_resets_copy_and_delete_detaches() {
    let mut w = parse_dsl(CAVE).unwrap();
    apply_patch(&mut w, "p bat2 :murcielago").unwrap();
    assert!(!has_overrides(w.element("murcielago").unwrap(), w.get_entity("bat2").unwrap()));
    assert_eq!(w.get_entity("bat2").unwrap().transform.pos, Vec3::new(9.0, 3.0, 0.0));
    apply_patch(&mut w, "d :murcielago").unwrap();
    assert!(w.element("murcielago").is_none());
    let b = w.get_entity("bat1").unwrap();
    assert!(b.element.is_none() && b.sprite.is_some() && b.has_tag("hazard"));
    assert!(serialize_dsl(&w).contains("e bat1 @rect(1,0.6) at(4,3) img(bat.png frames=2)"));
    assert!(matches!(apply_patch(&mut w, "d :nope"), Err(MotorError::ElementNotFound(_))));
    assert!(matches!(apply_patch(&mut w, "p p1 :nope"), Err(MotorError::ElementNotFound(_))));
}

#[test]
fn failed_element_patch_leaves_world_untouched() {
    let mut w = parse_dsl(CAVE).unwrap();
    let before = w.clone();
    assert!(apply_patch(&mut w, "def murcielago @rect(5,5)\ne x :nope at(0,0)").is_err());
    assert_eq!(w, before);
}
```

- [ ] **Step 2: Run** `cargo test -p motor-core --test elements_tests` — Expected: FAIL (unknown command / no rebase).
- [ ] **Step 3: Implement** in `patch.rs` and `element.rs` (`pub(crate) fn rebase(e: &mut Entity, old: &ElementDef, new: &ElementDef) -> Result<(), String>`).
- [ ] **Step 4: Run** `cargo test --workspace` — Expected: all pass.
- [ ] **Step 5: Commit** `feat(core): element replace/link/delete patches with override-preserving rebase`.

---

### Task 4: Facing direction + entity probe shows element/image

**Files:**
- Modify: `crates/motor-core/src/sim.rs`, `crates/motor-core/src/probe.rs`
- Test: `crates/motor-core/tests/elements_tests.rs`

**Interfaces:**
- Produces: `Entity.facing_left` maintained by `step`: controller entities → `true` when input left only, `false` when right only, unchanged otherwise; patrol entities → sign of `(end.x - start.x)` × direction after this tick's update (`forward` ⇒ +1), unchanged when `|end.x - start.x| < 1e-6`. `get_entity_state` appends ` element=<name>` and ` img=<file>` when present.

- [ ] **Step 1: Write failing tests:**

```rust
#[test]
fn facing_follows_input_and_patrol_direction() {
    let mut w = parse_dsl("scene t mode=2d\ne p @rect(1,1) at(0,5) +dyn +ctrl_basic\ne b @rect(1,1) at(0,0) +patrol(0,0,0..1,0,0 v=6)").unwrap();
    w.input.left = true; step(&mut w, 1.0 / 60.0);
    assert!(w.get_entity("p").unwrap().facing_left);
    w.input = InputState::default(); step(&mut w, 1.0 / 60.0);
    assert!(w.get_entity("p").unwrap().facing_left);           // keeps last facing
    assert!(!w.get_entity("b").unwrap().facing_left);           // patrol going +x
    for _ in 0..10 { step(&mut w, 1.0 / 60.0); }                // reached the end, going back
    assert!(w.get_entity("b").unwrap().facing_left);
}

#[test]
fn entity_probe_mentions_element_and_image() {
    let w = parse_dsl(CAVE).unwrap();
    let s = get_entity_state(&w, "bat1").unwrap();
    assert!(s.contains("element=murcielago") && s.contains("img=bat.png"), "{s}");
}
```

- [ ] **Step 2: Run** `cargo test -p motor-core --test elements_tests` — Expected: FAIL.
- [ ] **Step 3: Implement** in `sim.rs` (`apply_controllers`, patrol loop) and `probe.rs`.
- [ ] **Step 4: Run** `cargo test --workspace` — Expected: all pass.
- [ ] **Step 5: Commit** `feat(core): facing direction for sprites; probe shows element and image`.

---

### Task 5: Renderer — textured sprites, cache, highlight

**Files:**
- Modify: `crates/motor-render/src/mesh.rs`, `crates/motor-render/src/renderer.rs`, `crates/motor-render/src/shader.wgsl`, `crates/motor-render/src/lib.rs`
- Create: `crates/motor-render/src/sprite.rs` (pure helpers), `crates/motor-render/src/textures.rs` (GPU cache)
- Test: `crates/motor-render/tests/render_tests.rs`, unit tests in `sprite.rs`

**Interfaces:**
- Consumes: `Entity.sprite`, `Entity.facing_left`, `World.tick`.
- Produces:
  - `Vertex { pos, normal, uv: [f32; 2] }` (location 2, `Float32x2`); rect UVs: `(-.5,-.5)→(0,1)`, `(.5,-.5)→(1,1)`, `(.5,.5)→(1,0)`, `(-.5,.5)→(0,0)`; other meshes `uv = [0,0]`.
  - `sprite.rs` (pub): `TICKS_PER_SECOND: f32 = 60.0`; `sprite_frame(tick: u64, fps: f32, frames: u32) -> u32` (= `floor(tick/60*fps) mod frames`, 0 when frames ≤ 1); `sprite_uv_rect(frame: u32, frames: u32, flip: bool) -> [f32; 4]` = `[u0, v0, du, dv]`, flip ⇒ `u0 += du; du = -du`; `sprite_quad_size(shape: &Shape) -> Vec2` (rect w×h, circle/sphere 2r×2r, box x×y).
  - `MotorRenderer::set_assets_dir(&mut self, dir: Option<PathBuf>)` (clears cache when it changes), `refresh_assets(&mut self)` (drops cache entries whose file mtime changed or file vanished), `missing_assets(&self) -> Vec<String>` (sorted files that failed during the last render), `set_highlight(&mut self, id: Option<&str>)`.
  - `EntityUniform` gains `uv_rect: [f32; 4]`, `flags: [f32; 4]` (x = textured, y = highlight amount 0.45/0). Bind group 2 = texture + shared nearest sampler; non-sprite entities bind a 1×1 white texture.
  - Shader: textured ⇒ sample at `uv_rect.xy + uv * uv_rect.zw`, `discard` if alpha < 0.5, unlit; untextured ⇒ current behavior. Then `rgb = mix(rgb, vec3(1.0), flags.y)`.
  - Textures `Rgba8UnormSrgb`; images larger than `device.limits().max_texture_dimension_2d` count as missing.
- Sprite entities whose texture loaded draw the rect mesh scaled by `sprite_quad_size`; otherwise their own mesh and `color`.

- [ ] **Step 1: Write failing unit tests** in `sprite.rs`:

```rust
#[test] fn frame_advances_with_ticks() {
    assert_eq!(sprite_frame(0, 8.0, 4), 0);
    assert_eq!(sprite_frame(8, 8.0, 4), 1);      // 8 ticks = 1/7.5 s → frame 1
    assert_eq!(sprite_frame(60, 8.0, 4), 0);     // 8 frames in 1 s, mod 4
    assert_eq!(sprite_frame(999, 8.0, 1), 0);
}
#[test] fn uv_rect_selects_and_flips_frame() {
    assert_eq!(sprite_uv_rect(1, 4, false), [0.25, 0.0, 0.25, 1.0]);
    assert_eq!(sprite_uv_rect(1, 4, true), [0.5, 0.0, -0.25, 1.0]);
}
#[test] fn quad_matches_shape_xy() {
    assert_eq!(sprite_quad_size(&Shape::Circle { radius: 0.5 }), Vec2::ONE);
    assert_eq!(sprite_quad_size(&Shape::Box { size: Vec3::new(2.0, 3.0, 4.0) }), Vec2::new(2.0, 3.0));
}
```

- [ ] **Step 2: Write failing GPU tests** in `render_tests.rs` (each returns early on `RenderError::NoAdapter`, like the existing test). Helpers: `temp_assets(name) -> PathBuf` (unique dir under `std::env::temp_dir()`), `write_png(path, w, h, rgba)` (image crate), `center_pixel(png_bytes) -> [u8; 4]`. Scene: 2D, bg `#000000`, one `@rect(4,4)` at origin `col(#00ff00)`, `Camera::default_2d()`, 64×64.
  - `sprite_pixels_replace_shape_color`: solid red 4×4 PNG ⇒ center ≈ `[255,0,0]` (±3).
  - `missing_sprite_falls_back_to_color_and_is_reported`: `img(nope.png)` ⇒ center green, `missing_assets() == ["nope.png"]`.
  - `transparent_sprite_pixels_show_background`: fully transparent PNG ⇒ center = bg.
  - `sprite_follows_file_changes_and_deletion`: red → render; overwrite with blue and bump mtime (`File::set_modified(now + 2s)`), `refresh_assets()` ⇒ blue; delete file, `refresh_assets()` ⇒ green and reported missing.
  - `switching_assets_dir_reloads_textures`: dir A red `x.png`, dir B blue `x.png`; render with A then `set_assets_dir(B)` ⇒ blue.
  - `highlight_lightens_selected_entity`: `col(#000000)`, no sprite: center R < 10 without highlight, > 100 with `set_highlight(Some("a"))`.
- [ ] **Step 3: Run** `cargo test -p motor-render` — Expected: compile errors (missing API).
- [ ] **Step 4: Implement** per Interfaces.
- [ ] **Step 5: Run** `cargo test --workspace` — Expected: all pass (GPU tests run on this machine; note in the ledger if they skipped).
- [ ] **Step 6: Commit** `feat(render): textured sprites with animation, flip, asset cache and highlight`.

---

### Task 6: MCP — `list_assets`, sprites in `capture_frame`, grammar

**Files:**
- Modify: `crates/motor-core/src/assets.rs`, `crates/motor-cli/src/mcp.rs`, `crates/motor-cli/Cargo.toml` (dev-dep `image` if tests write PNGs)
- Test: `crates/motor-core/tests/elements_tests.rs`, `crates/motor-cli/tests/mcp_gameplay_tests.rs`, `crates/motor-cli/tests/mcp_tests.rs` (tool name list)

**Interfaces:**
- Consumes: `assets_dir` (Task 1), renderer API (Task 5).
- Produces:
  - `pub struct AssetInfo { pub file: String, pub width: u32, pub height: u32 }` (0×0 = not a valid PNG); `pub fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)>` (PNG signature + `IHDR` at 12..16, big-endian w/h at 16..24); `pub fn list_png_assets(dir: &Path) -> Vec<AssetInfo>` (recursive, `/`-separated relative paths, `.png` case-insensitive, sorted; missing dir ⇒ empty).
  - MCP tool `list_assets` (optional `dir`, default `assets_dir(scene_path)`); text: first line `assets in <dir>: <n>`, then `<file> <w>x<h>` or `<file> invalid PNG`; empty ⇒ `assets in <dir>: 0 (add PNG files there)`.
  - `capture_frame` calls `set_assets_dir(Some(assets_dir(scene_path)))` + `refresh_assets()` before rendering; note gains `; missing assets: a.png, b.png` when any.
  - `apply_patch` description adds: `def <name> @shape(..) [col] [img(file.png frames=N fps=F)] [+comps/tags]` (create/replace element), `e <id> :<name> at(..) [overrides incl. -comp/-tag/-img]`, `p <id> img(..)|-img`, `p <id> :<name>` (reset copy to element), `d :<name>` (delete element, copies detach); `get_entity` description mentions element/img.

- [ ] **Step 1: Write failing tests.** Core: `png_dimensions` on a real 4×2 PNG = `Some((4,2))`, on `b"nope"` = `None`; `list_png_assets` on a temp dir with `a.png` (4×2), `sub/b.PNG` (2×2), `c.txt`, `bad.png` (garbage) ⇒ `[("a.png",4,2), ("bad.png",0,0), ("sub/b.PNG",2,2)]`. MCP (`mcp_gameplay_tests.rs`, new test `sprites_via_mcp`): temp dir with `escena.dsl` (`def heroe @rect(1,1) img(red.png)` + `e h1 :heroe at(0,0)`) and `assets/red.png` 4×4; `load_scene`; `list_assets` text contains `red.png 4x4`; `capture_frame` text lacks `missing`; `apply_patch` `p h1 img(nope.png)` then `capture_frame` text contains `missing assets: nope.png`; `get_entity h1` contains `element=heroe`. `mcp_tests.rs`: expected tool names include `list_assets`; `apply_patch` description contains `def <name>`.
- [ ] **Step 2: Run** `cargo test -p motor-core -p motor-cli` — Expected: FAIL.
- [ ] **Step 3: Implement** per Interfaces.
- [ ] **Step 4: Run** `cargo test --workspace` — Expected: all pass.
- [ ] **Step 5: Commit** `feat(mcp): list_assets tool, sprites in capture_frame, element grammar`.

---

### Task 7: Studio asset library — import, naming, frames guess, dialogs

**Files:**
- Modify: `Cargo.toml` (workspace dep `rfd = "0.18"`), `crates/motor-studio/Cargo.toml` (`image`, `rfd`), `crates/motor-studio/src/main.rs`
- Create: `crates/motor-studio/src/asset_library.rs`

**Interfaces:**
- Consumes: `AssetInfo`, `list_png_assets`, `png_dimensions`, `validate_asset_path`, `validate_element_name`, `ElementDef`.
- Produces:
  - `pub fn sanitize_file_name(name: &str) -> String` — whitespace, `(`, `)`, `\`, `/`, `:` → `_`; a `.png` extension in any case becomes `.png`.
  - `pub fn import_png(src: &Path, assets_dir: &Path) -> Result<String, String>` — rejects non-`.png` ("Solo se pueden importar imágenes PNG") and invalid headers ("<archivo> no es un PNG válido"); creates the dir; same name + same bytes ⇒ reuse; same name + other bytes ⇒ `stem-2.png`, `stem-3.png`…; returns the stored file name.
  - `pub fn guess_frames(width: u32, height: u32) -> u32` — `width/height` when `height > 0 && width > height && width % height == 0`, else 1.
  - `pub fn element_name_for_file(file: &str, world: &World) -> String` — last path segment without `.png`, invalid chars → `_`, leading `+ - @ # :` stripped, empty ⇒ `elemento`; if taken ⇒ append `2`, `3`…; always passes `validate_element_name`.
  - `pub fn element_for_asset(info: &AssetInfo, name: String, mode: SceneMode) -> ElementDef` — frames = `guess_frames`; height 1, width = `(w / frames) / h` (1 if h == 0); 2D `@rect(width,1)`, 3D `@box(width,1,1)`; `img(file frames=N)`; `has_collider = true`.
  - `pub struct AssetLibrary` with `set_dir(&mut self, dir: Option<PathBuf>)`, `dir(&self) -> Option<&Path>`, `poll(&mut self)` (re-scan at most once per second), `files(&self) -> &[AssetInfo]`, `thumbnail(&mut self, ctx: &egui::Context, file: &str) -> Option<egui::TextureHandle>` (lazy, reloaded when mtime changes, nearest filtering).
  - `pub fn open_in_file_manager(dir: &Path) -> std::io::Result<()>` (creates dir; `xdg-open` / `open` / `explorer`).
  - `pub struct FilePicker` with `open(&mut self)` (rfd `pick_files` filtered to PNG, on a background thread except macOS) and `poll(&mut self) -> Option<Vec<PathBuf>>`.

- [ ] **Step 1: Write failing unit tests** in `asset_library.rs`:
  - `sanitize_cases`: `"Héroe Final (1).PNG"` ⇒ `"Héroe_Final__1_.png"`; `"a:b.png"` ⇒ `"a_b.png"`.
  - `imported_name_is_valid_in_img`: import a temp `Héroe Final (1).PNG` ⇒ returned name passes `validate_asset_path` and `apply_patch(.., "p a img(<name>)")` then `serialize_dsl` contains `img(<name>)`.
  - `import_reuses_identical_and_numbers_different`: import `a.png` twice (same bytes) ⇒ `"a.png"` both times; import a different `a.png` ⇒ `"a-2.png"`; then another ⇒ `"a-3.png"`.
  - `import_rejects_non_png`: `x.jpg` ⇒ Err containing `PNG`; `fake.png` with text ⇒ Err containing `no es un PNG válido`.
  - `guess_frames_cases`: `(64,16)⇒4`, `(16,16)⇒1`, `(10,3)⇒1`, `(0,0)⇒1`, `(16,64)⇒1`.
  - `element_names_from_files`: `"sub/Bat Grande.png"` ⇒ `"Bat_Grande"`; with element `heroe` existing, `"heroe.png"` ⇒ `"heroe2"`; `"+.png"` ⇒ `"elemento"`.
  - `element_for_strip`: `AssetInfo{"heroe.png",64,16}` 2D ⇒ `@rect(1,1)`, frames 4; `{"wide.png",48,32}` ⇒ `@rect(1.5,1)`, frames 1; 3D ⇒ `Shape::Box`.
- [ ] **Step 2: Run** `cargo test -p motor-studio asset_library` — Expected: compile errors.
- [ ] **Step 3: Implement** per Interfaces.
- [ ] **Step 4: Run** `cargo test --workspace` and `cargo build -p motor-studio` — Expected: pass; rfd builds without extra system packages (if CI on ubuntu needs one, add it to `.github/workflows/build.yml` and ledger a ruling).
- [ ] **Step 5: Commit** `feat(studio): asset library with PNG import, naming and frame guessing`.

---

### Task 8: Studio patch builders + shared inspector widgets

**Files:**
- Modify: `crates/motor-studio/src/patches.rs`, `crates/motor-studio/src/scene_panel.rs`, `crates/motor-studio/src/main.rs`
- Create: `crates/motor-studio/src/widgets.rs`

**Interfaces:**
- Consumes: `format_def`, `format_sprite`, `ElementDef`, `Sprite`, `AssetInfo`.
- Produces:
  - `patches.rs`: `def_patch(def: &ElementDef) -> String`; `instance_patch(id: &str, element: &str, at: Vec3) -> String` (`e {id} :{element} at(x,y,z)`); `link_patch(id, element) -> String` (`p {id} :{element}`); `delete_element_patch(name) -> String` (`d :{name}`); `sprite_patch(id: &str, sprite: Option<&Sprite>) -> String` (`p {id} img(..)` / `p {id} -img`); `validate_tag(tag: &str) -> Result<&str, String>` (today's `tag_patch` rules; `tag_patch` uses it); `new_element_name_error(name: &str, world: &World) -> Option<String>` (Spanish: `"Escribe un nombre"`, `"'<n>': sin espacios ni paréntesis, y sin empezar con + - @ # :"`, `"Ya existe un elemento '<n>'"`).
  - `widgets.rs` (moved from `scene_panel.rs`, behavior unchanged): `Change`, `classify`, `vec3_editor`, `vec2_editor`, `shape_editor`, `MAX_SIZE`; new `sprite_editor(ui, id_salt, current: Option<&Sprite>, files: &[AssetInfo]) -> (Change, Option<Sprite>)` (combo "(ninguna)" + files; "Cuadros" 1..=64 and "Velocidad" 1..=60 cuadros/s shown when an image is set; combo = Apply, drags = Preview); `behavior_editor(ui, [is_static, is_dynamic, has_collider, controller]) -> Option<(&'static str, bool)>` (same labels/hints as today); `tag_list_editor(ui, id_salt, tags: &[String], status: &mut String) -> Option<(String, bool)>`.
- `scene_panel.rs` keeps its behavior but calls `widgets::*`.

- [ ] **Step 1: Write failing tests** in `patches.rs`: `element_patches_roundtrip` — on `parse_dsl("scene t\ne a @rect(1,1) at(0,0)")`: apply `def_patch(&ElementDef::new("bat", Shape::Rect{..}))`, `instance_patch("b1","bat",Vec3::new(1.0,2.0,0.0))` == `"e b1 :bat at(1,2,0)"`, `sprite_patch("b1", Some(&Sprite{file:"bat.png".into(),frames:2,fps:8.0}))` == `"p b1 img(bat.png frames=2)"`, `link_patch("b1","bat")`, `sprite_patch("b1", None)` == `"p b1 -img"`, `delete_element_patch("bat")` == `"d :bat"` — each applies OK; `new_element_name_error` returns `None` for `"murciélago"`, `Some` for `""`, `"a b"`, `":x"`, and an existing name.
- [ ] **Step 2: Run** `cargo test -p motor-studio patches` — Expected: FAIL.
- [ ] **Step 3: Implement** builders and move widgets.
- [ ] **Step 4: Run** `cargo test --workspace` + clippy — Expected: pass, no unused-code warnings.
- [ ] **Step 5: Commit** `feat(studio): element patch builders and shared inspector widgets`.

---

### Task 9: Elementos tab + app wiring (assets dir, highlight, warnings, drop/import)

**Files:**
- Create: `crates/motor-studio/src/elements_tab.rs`
- Modify: `crates/motor-studio/src/app.rs`, `crates/motor-studio/src/main.rs`

**Interfaces:**
- Consumes: Tasks 5, 7, 8.
- Produces:
  - `Tab::ALL = [Escena, Elementos, Ideas, Ayuda]`.
  - `pub struct ElementsTab { pub selected: Option<String>, … }` with `pub fn ui(&mut self, ui: &mut egui::Ui, session: &mut EditSession, library: &mut AssetLibrary, status: &mut String, spawn_at: Vec3) -> ElementsAction`; `pub enum ElementsAction { None, GoToScene { select: String }, AskSaveFirst }`.
  - Layout per spec mockup: left = elements (thumbnail/color swatch, name, `×N`), name field + "+ Nuevo" (`@rect(1,1)` 2D / `@box(1,1,1)` 3D, `+col`, errors from `new_element_name_error` to status), Archivos list (thumbnail, `w×h`, "Crear elemento", invalid ⇒ "⚠ no es un PNG válido"), "Importar…", "📂 Carpeta"; right = inspector with animated preview (egui time), image/frames/fps, size, color labelled "Color (si no hay imagen)", behavior, tags (all as `def_patch` previews/applies), "Colocar en la escena" (`instance_patch` with `next_free_id(world, name)` ⇒ `GoToScene`), "🗑 Borrar elemento" with confirmation window "Las N copias quedan en la escena como entidades sueltas." Edits disabled during Play like the Escena inspector.
  - Import without a scene file ⇒ status "Guarda la escena primero" + `AskSaveFirst` (app opens "Guardar como").
  - `app.rs`: `StudioState` owns `assets: AssetLibrary` and `elements_tab: ElementsTab`; `assets.set_dir(scene_path.map(assets_dir))` on start/save-as/reload; each frame the renderer gets `set_assets_dir` (same dir) and `set_highlight(selected)`; `refresh_assets()` runs with the 250 ms hot-reload poll; `highlighted()` is deleted; dropped files (`ctx.input(|i| i.raw.dropped_files.clone())`) are imported like "Importar…".
  - `fn missing_assets_label(missing: &[String]) -> Option<String>`: `[]`⇒`None`; `["a.png"]`⇒`"⚠ Falta assets/a.png"`; `["a.png","b.png"]`⇒`"⚠ Faltan 2 imágenes (assets/a.png, …)"`; shown in the status bar.

- [ ] **Step 1: Write failing tests** in `app.rs`: `tabs_in_order` (labels `["Escena","Elementos","Ideas","Ayuda"]`) and `missing_assets_label_cases` (the three cases above).
- [ ] **Step 2: Run** `cargo test -p motor-studio app` — Expected: FAIL.
- [ ] **Step 3: Implement** `elements_tab.rs` and the app wiring.
- [ ] **Step 4: Run** `cargo test --workspace` + clippy — Expected: pass.
- [ ] **Step 5: Manual check:** run `cargo run -p motor-studio -- <temp copy of examples/minigame.dsl>` after creating `assets/` with a test PNG; screenshot (spectacle) the Elementos tab with an element using the PNG and the Escena viewport showing the sprite. Expected: tab renders, sprite visible, no panic. Record in the ledger what was and wasn't exercised by hand.
- [ ] **Step 6: Commit** `feat(studio): Elementos tab with asset import and element inspector`.

---

### Task 10: Escena tab — elements in ➕ Añadir, copy header, image field

**Files:**
- Modify: `crates/motor-studio/src/scene_panel.rs`, `crates/motor-studio/src/app.rs`

**Interfaces:**
- Consumes: Tasks 8, 9.
- Produces:
  - ➕ Añadir: section "Elementos del juego" (one entry per element ⇒ `instance_patch`), separator, "Piezas básicas" (today's templates).
  - Inspector of a copy: "Copia de 🧩 <name>" + [Ver elemento] + [↺ Igual que el elemento] (enabled iff `has_overrides`; applies `link_patch`). `scene_panel::ui` returns `Option<String>` = element to show; app switches to Elementos and sets `elements_tab.selected`.
  - Inspector "Imagen" row for every entity via `sprite_editor` ⇒ `sprite_patch`.
  - `pub fn entity_list_label(e: &Entity) -> String` = `"{icon}  {id}"` plus `" · {element}"` for copies.

- [ ] **Step 1: Write failing test** `entity_list_label_shows_element`: on `CAVE`-like world, `p1` ⇒ `"🎮  p1 · heroe"`; a plain entity `a` with no element ⇒ `"▪  a"`.
- [ ] **Step 2: Run** `cargo test -p motor-studio scene_panel` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --workspace` + clippy — Expected: pass.
- [ ] **Step 5: Manual check** (screenshot): ➕ menu lists elements; copy inspector shows header and buttons.
- [ ] **Step 6: Commit** `feat(studio): place elements from the scene tab; copy header and image field`.

---

### Task 11: Example, `.gitignore`, documentation

**Files:**
- Create: `examples/sprites/escena.dsl`, `examples/sprites/assets/heroe.png` (64×16, 4 frames), `examples/sprites/assets/murcielago.png` (32×16, 2 frames), `examples/sprites/assets/moneda.png` (32×16, 2 frames) — pixel art generated once with Python/PIL (script not committed)
- Modify: `.gitignore`, `docs/dsl-spec.md`, `docs/studio.md`, `crates/motor-studio/src/help_tab.rs`, `README.md`, `crates/motor-cli/src/main.rs` only if `run` needs nothing (verify)
- Test: `crates/motor-core/tests/gameplay_tests.rs`

**Interfaces:**
- Consumes: everything above.
- Produces: a 2D example using `def` + copies (héroe with `+ctrl_basic`, murciélago `+hazard` with patrol, moneda `+goal`, suelo as a plain colored element) with rules `on goal -> win`, `on hazard -> respawn`, `on oob -> respawn`.

- [ ] **Step 1: Write failing test** `sprites_example_is_valid_and_winnable`: parse `examples/sprites/escena.dsl` (path from `CARGO_MANIFEST_DIR`), every `sprite.file` exists in `list_png_assets(examples/sprites/assets)` with non-zero size, and `simulate_with_inputs` with a fixed script (chosen while building the level) ends `GameStatus::Won`.
- [ ] **Step 2: Run** `cargo test -p motor-core --test gameplay_tests sprites_example` — Expected: FAIL (file missing).
- [ ] **Step 3: Create** the PNGs and the scene; tune the input script.
- [ ] **Step 4: `.gitignore`:** add `!**/assets/**` after `*.png`. Verify: `git check-ignore -q examples/sprites/assets/heroe.png; echo $?` ⇒ `1`; `git check-ignore -q captura.png; echo $?` ⇒ `0`.
- [ ] **Step 5: Docs:** `dsl-spec.md` sections for `img`, `def`, copies, inheritance rules, new patches and `list_assets`; `docs/studio.md` "Elementos e imágenes" step by step (import, crear elemento, colocar, copias y ↺, imagen faltante, git); Ayuda tab section "Elementos e imágenes" + tab list mentions Elementos; README: feature line, `list_assets` in the tools table, run command for the example. Screenshots are not required.
- [ ] **Step 6: Run** `cargo test --workspace`, clippy, fmt — Expected: all clean. Run `cargo run -p motor-cli -- run examples/sprites/escena.dsl --inputs '<script>'` — Expected: reports a win.
- [ ] **Step 7: Commit** `docs: Elementos guide, DSL spec and playable sprites example`.

---

## Finish

- [ ] `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` — Expected: clean.
- [ ] Push `feature/elements`, open a PR into `develop` (Spanish summary of what the user can now do + test evidence), wait for CI (ubuntu + windows) green. Merging waits for the user.
