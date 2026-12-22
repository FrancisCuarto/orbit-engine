# Configurable Input (F7) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Named input actions bound to keys, mouse and gamepad, written as `input` DSL lines, usable in `press(...)` rules and input scripts, editable in Studio.

**Architecture:** `motor-core/src/input.rs` owns key names, default bindings, `input` line parse/format and the effective map; `InputState` becomes an ordered set of held action names. Studio maps hardware (egui keys/mouse, gilrs pads) to actions each Play frame and edits bindings through patches.

**Tech Stack:** Rust, egui 0.31, gilrs (new, Studio only).

**Spec:** `docs/superpowers/specs/2026-12-20-configurable-input-design.md`

## Global Constraints

- Scenes and input scripts without `input` lines behave exactly as today.
- Built-in actions and keys, verbatim: `left=A,Left,PadLeft,StickLeft` `right=D,Right,PadRight,StickRight` `fwd=W,Up,PadUp,StickUp` `back=S,Down,PadDown,StickDown` `jump=Space,PadA` `attack=J,MouseLeft,PadX` `interact=E,PadY` `pause=Escape,PadStart`.
- Stick deadzone 0.5. `act` in scripts = `interact`.
- Ordered collections only (`BTreeSet`, `Vec`) in simulated state.
- Studio copy in Spanish `tú`; docs/code in English except `docs/studio.md`/Ayuda.
- fmt, clippy `-D warnings`, tests pass before each commit.

## Review Focus

- Lower-case key in a DSL line (`input dash=shift`) → accepted, written back as `Shift`.
- `input jump=` on a built-in that was never overridden → no-op success, no line written.
- Deleting a custom action used by `on press(x)` → patch fails, world untouched.
- Holding an action across many ticks → `press` fires once; releasing and pressing again fires again.
- A Studio text field focused during Play → no actions held (existing behaviour kept).

---

### Task 1: Core input model, DSL line and patch

**Files:**
- Create: `crates/motor-core/src/input.rs`
- Modify: `types.rs` (`InputBinding`, `World.inputs`), `dsl.rs` (parse after `var`, serialize after vars), `patch.rs` (`input` command), `logic.rs` (`RuleEvent::Press`, parse/format/validate), `lib.rs`
- Test: `crates/motor-core/tests/input_tests.rs`

**Interfaces — Produces:**
- `pub struct InputBinding { pub action: String, pub keys: Vec<String> }` (serde)
- `World.inputs: Vec<InputBinding>` (`#[serde(default)]`)
- `pub const BUILTIN_ACTIONS: [(&str, &[&str]); 8]`
- `pub fn canonical_key(name: &str) -> Option<&'static str>` (case-insensitive lookup)
- `pub fn parse_input_tokens(tokens: &[String]) -> Result<InputBinding, String>` (empty keys allowed only for patches; parser rejects)
- `pub fn format_input(b: &InputBinding) -> String`
- `pub fn effective_bindings(world: &World) -> Vec<(String, Vec<String>)>` built-ins first in table order, then custom in file order
- `pub fn has_action(world: &World, name: &str) -> bool`
- `RuleEvent::Press(String)`, text `press(<action>)`

- [ ] Step 1: tests — `round_trips_input_lines`, `lowercase_key_is_canonical`, `unknown_key_errors` (message contains `unknown key 'Foo'`), `action_twice_errors`, `builtin_override_replaces_keys` (effective jump == `[Enter]`), `custom_actions_follow_builtins`, `patch_input_upserts_in_place`, `patch_empty_removes_custom_and_resets_builtin`, `patch_cannot_remove_action_used_by_rule`, `press_rule_needs_existing_action`, `press_rule_round_trips`.
- [ ] Step 2: run `cargo test -p motor-core --test input_tests` → fails to compile.
- [ ] Step 3: implement. Key list: A–Z, 0–9, F1–F12, Space Enter Escape Tab Backspace Shift Ctrl Alt Up Down Left Right, MouseLeft MouseRight MouseMiddle, PadA PadB PadX PadY PadLB PadRB PadLT PadRT PadStart PadSelect PadUp PadDown PadLeft PadRight StickLeft StickRight StickUp StickDown. Action names use `validate_var_name`. Removing an action checks `validate_rules` after the change (patch atomicity already rolls back).
- [ ] Step 4: tests pass; full motor-core suite passes.
- [ ] Step 5: commit `feat(core): input lines and press(...) rules in the scene language`.

### Task 2: Action set at runtime, scripts, agents

**Files:**
- Modify: `types.rs` (`InputState { held: BTreeSet<String> }`, `LogicState.prev_held`), `sim.rs` (controllers, `InputScript` any name, `act`→`interact`), `logic_sim.rs` (press + interact edges), `project.rs`, `motor-tools` (simulate validation, `APPLY_PATCH_DESC`), `motor-cli` (`run --inputs` validation), `docs/dsl-spec.md`, existing tests using `InputState` fields
- Test: `input_tests.rs` additions, existing gameplay/logic tests (compat)

**Interfaces — Produces:**
- `InputState::press(&mut self, action: &str)`, `InputState::is_held(&self, action: &str) -> bool`, `InputState::is_idle()`
- `InputScript::actions(&self) -> BTreeSet<String>` (names used, `act` normalized)
- `pub fn check_script_actions(world: &World, script: &InputScript) -> Result<(), String>` in `input.rs`, message `unknown action 'dsah' in inputs; this scene has: left, right, …`

- [ ] Step 1: tests — `press_fires_once_per_press` (script `0-10:dash,20-25:dash`, rule `on press(dash) -> add(n 1)` → n == 2), `act_alias_still_interacts`, `script_with_unknown_action_errors`, `rebinding_does_not_change_scripts` (scripts name actions, not keys).
- [ ] Step 2: run → fail.
- [ ] Step 3: implement; update all compile errors from the struct change.
- [ ] Step 4: whole workspace tests pass with no changed expectations in existing tests; `motor-cli run examples/proyecto/proyecto.orbit` → `status=won`.
- [ ] Step 5: commit `feat(core): named actions in the running game and input scripts`.

### Task 3: Studio — hardware mapping and Controles

**Files:**
- Create: `crates/motor-studio/src/controls.rs` (key name ↔ egui, Spanish labels, gamepad poll, `read_actions`), `crates/motor-studio/src/controls_panel.rs` (UI)
- Modify: `app.rs` (`capture_input` uses `read_actions`), `patches.rs` (`set_input(action, keys)`), `scene_panel.rs` (Controles section), `help_tab.rs`, `docs/studio.md`, `Cargo.toml` (gilrs), `.github/workflows/*.yml` (`libudev-dev`), README one line

**Interfaces — Produces:**
- `pub fn key_label(key: &str) -> String` (`Space`→"Espacio", `PadA`→"Mando A", `MouseLeft`→"Clic izquierdo", `StickLeft`→"Palanca ←", letters as is)
- `pub struct Pressed { keys: BTreeSet<&'static str> }` — physical keys down this frame; `pub fn actions_from(bindings: &[(String, Vec<String>)], pressed: &Pressed) -> InputState`
- `patches::set_input(action: &str, keys: &[String]) -> String` → `input dash=Shift,PadB` / `input dash=`

- [ ] Step 1: tests — `actions_from_uses_scene_bindings` (scene with `input jump=Enter`: Enter → jump held, Space → nothing), `labels_are_spanish`, `set_input_patch_and_undo`, `every_key_name_has_a_label`.
- [ ] Step 2: run → fail.
- [ ] Step 3: implement. Mouse buttons count only while the pointer is over the viewport; gamepad via `gilrs::Gilrs` kept in the app (missing/failed init → no pad, no error). "＋ Tecla" capture state: waiting for next key/button/pad; a "Cancelar" button cancels (Escape is a bindable key).
- [ ] Step 4: workspace fmt/clippy/tests pass.
- [ ] Step 5: commit `feat(studio): controls panel, gamepad and mouse in Play`.
