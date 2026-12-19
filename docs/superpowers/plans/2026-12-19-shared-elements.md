# Shared Elements Across Scenes (F4b) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A scene can `use elementos.dsl`, a file of `def` lines shared by every scene of a game; saving writes both files; Studio and agents can share elements.

**Architecture:** `motor-core` gains `library.rs` (resolver-based parsing, library text, scene+library file read/write with merge). `ElementDef.shared` and `World.library` carry the split; the `share` patch moves an element into the library. Every file reader/writer (CLI, MCP, Studio, `DirSource`) switches to `read_scene_file` / `write_scene_file`.

**Tech Stack:** Rust workspace (motor-core, motor-tools, motor-cli, motor-studio with egui 0.31).

**Spec:** `docs/superpowers/specs/2026-12-19-shared-elements-design.md`

## Global Constraints

- Every scene change is a DSL patch; `share` is a patch line; Studio goes through `EditSession::apply`.
- Patches atomic; `parse_dsl_with(serialize_dsl(w), lib) == w` must hold when `lib` returns `serialize_library(w)`.
- A scene without `use` behaves and serializes exactly as before (byte-identical).
- Library file: only `def` lines and `#` comments. Library name: `[A-Za-z0-9_-]+\.dsl`. Default `elementos.dsl`.
- Error texts (English, core): `use needs the scene's folder`, `element 'X' is already in F`, `F can only have 'def' lines`.
- Studio copy in Spanish, `tú` form: "Compartido con todas las escenas del juego", "Compartir con todas las escenas", "Usar los elementos compartidos del juego (N)".
- Checks before each commit: fmt, clippy `-D warnings`, `cargo test --workspace` (run separately, not piped through grep).

## Review Focus

- Saving scene B (which shares only `llave`) must keep `moneda` that scene A put in the library → test `write_keeps_other_scenes_elements` (Task 2).
- Deleting a shared element and saving must really remove it from the file (not resurrect it via the merge) → test `write_drops_removed_shared` (Task 2).
- Sharing a local element in the middle of the list must still round-trip → test `share_moves_to_end_of_shared_block` (Task 1).
- A missing library file gives an error naming the file, not a panic → test `missing_library_is_a_clear_error` (Task 2).
- `def` patch over a shared element keeps it shared → test `def_patch_keeps_shared` (Task 1).

---

### Task 1: Core language — `use`, `shared`, `share` patch, serializers

**Files:**
- Create: `crates/motor-core/src/library.rs`
- Modify: `crates/motor-core/src/types.rs`, `dsl.rs`, `patch.rs`, `lib.rs`, `docs/dsl-spec.md`
- Test: `crates/motor-core/tests/library_tests.rs`

**Interfaces:**
- Produces:
  - `ElementDef { …, #[serde(default)] pub shared: bool }`
  - `pub struct Library { pub file: String, pub removed: Vec<String> }` and `World.library: Option<Library>` (serde default)
  - `pub const DEFAULT_LIBRARY: &str = "elementos.dsl"`
  - `pub fn parse_dsl_with(input: &str, resolve: &mut dyn FnMut(&str) -> Result<String, String>) -> Result<World, MotorError>`; `parse_dsl` = same with a resolver returning `Err("use needs the scene's folder")`.
  - `pub fn parse_library(file: &str, text: &str) -> Result<Vec<ElementDef>, String>` (defs come back with `shared = true`)
  - `pub fn serialize_library(world: &World) -> Option<String>` (shared defs, one `format_def` per line; `None` without library)
  - `serialize_dsl` → file text (`use F` right after `scene`, shared defs omitted); `serialize_dsl_filtered(w, f)` → agent view: `use F n1 n2` listing shared names (unfiltered only), all defs as today.
  - Patch `share <name>`.

- [ ] **Step 1: Failing tests** in `library_tests.rs`:
  - `use_loads_library_defs`: resolver returns `"def moneda @circle(0.3) col(#ffd54f)"`; scene `scene s mode=2d\nuse elementos.dsl\ne m1 :moneda at(1,0)` → `w.element("moneda").unwrap().shared`, `w.library.unwrap().file == "elementos.dsl"`.
  - `roundtrip_scene_and_library`: world above plus local `def heroe …`; `serialize_dsl(&w)` starts `"scene s mode=2d bg=…\nuse elementos.dsl\n"` and does not contain `def moneda`; `parse_dsl_with(serialize_dsl(&w), |_| Ok(serialize_library(&w).unwrap())) == w`.
  - `no_use_is_unchanged`: a scene without `use` serializes identically to before (compare with the literal text).
  - `use_without_folder_errors`: `parse_dsl("scene s\nuse elementos.dsl")` error contains `use needs the scene's folder`.
  - `local_def_clashing_with_library_errors` (contains `already in elementos.dsl`), `library_with_other_lines_errors` (`e x @rect(1,1) at(0,0)` → contains `can only have 'def' lines`), `bad_library_name_errors` (`use ../x.dsl`).
  - `share_patch_moves_element_to_library`: no library; `apply_patch(&mut w, "share heroe")` → shared, `library.file == "elementos.dsl"`; `share nadie` errors.
  - `share_moves_to_end_of_shared_block`: library [moneda], locals [a, b]; `share a` → order [moneda, a, b] with a shared; round-trip holds.
  - `def_patch_keeps_shared`, `delete_shared_records_removed` (`d :moneda` → `library.removed == ["moneda"]`; `share` of a re-created moneda removes it from `removed`).
  - `view_lists_shared_names`: `serialize_dsl_filtered(&w, None)` contains `use elementos.dsl moneda` and `def moneda`; parsing the view with the resolver gives `w` back except the view's names are checked (`use elementos.dsl nadie` → error).
- [ ] **Step 2:** `cargo test -p motor-core --test library_tests` → fails to compile (missing items).
- [ ] **Step 3: Implement.** `use` handled in `parse_dsl_with`: validate name, at most once, before any local `def`/`e` (else error `use must come before 'def' and 'e' lines`), resolve, `parse_library`, push defs; optional trailing names must each be a library element. `share` in `patch.rs`: set `shared`, move to index = count of shared defs before it, default library, drop name from `removed`. `upsert_element` keeps `shared`. `delete_element` pushes to `removed` when shared. Update `docs/dsl-spec.md` (new §3f "Shared elements") and the patch doc comment.
- [ ] **Step 4:** tests pass; full workspace compiles (add `shared: false` where `ElementDef` is built literally).
- [ ] **Step 5:** checks + commit `feat(core): shared elements (use, share) in the scene language`.

### Task 2: Files, runner, CLI and agents

**Files:**
- Modify: `crates/motor-core/src/library.rs`, `project.rs`, `lib.rs`; `crates/motor-cli/src/main.rs`, `src/mcp.rs`; `crates/motor-tools/src/defs.rs`
- Modify example: `examples/proyecto/elementos.dsl` (new), `nivel1.dsl`, `nivel2.dsl`
- Test: `crates/motor-core/tests/library_tests.rs`, `runner_tests.rs`, `crates/motor-cli/tests/cli_project.rs`, `tests/mcp_gameplay_tests.rs`

**Interfaces:**
- Consumes: Task 1 items.
- Produces:
  - `pub fn read_scene_file(path: &Path) -> Result<World, String>` (library read from the scene's folder; missing file → `"elementos.dsl not found next to the scene"`)
  - `pub fn write_scene_file(path: &Path, world: &World) -> Result<(), String>`: writes the scene; if `world.library`, writes library = world's shared defs in order + defs from the existing file whose names are neither in the world nor in `removed`.
  - `MemSource` resolves `use x.dsl` against an entry named `x` in `scenes`.

- [ ] **Step 1: Failing tests:** `write_keeps_other_scenes_elements`, `write_drops_removed_shared`, `missing_library_is_a_clear_error`, `read_write_roundtrip_in_temp_dir` (library_tests); `example_game_still_wins_with_library` (runner_tests on `examples/proyecto`, `status == Won`, `var(monedas=3)` via `simulate_game` with the CLI's inputs `0-195:right,196-899:fwd`); MCP `save_scene_writes_the_library` (load a scene with `use`, apply `share`, save to temp dir, library file contains the def).
- [ ] **Step 2:** run them; they fail.
- [ ] **Step 3: Implement** the two functions; `DirSource::load` → `read_scene_file`; `MemSource::load` → `parse_dsl_with`; CLI `run_scene` and MCP `load_scene`/`save_scene` use them (save reply appends ` and F` when a library was written). `APPLY_PATCH_DESC`: add `share <name> (element used by every scene of the game)`. Example: `elementos.dsl` holds `def moneda @circle(0.3) col(#ffd54f)`; nivel1 and nivel2 `use` it and drop their own `def moneda`; nivel2's copy is `e moneda3 :moneda at(4,0,0) @box(0.4,0.4,0.4)`.
- [ ] **Step 4:** tests pass, CLI `run examples/proyecto/proyecto.orbit --ticks 900 --inputs "0-195:right,196-899:fwd"` prints `status=won`.
- [ ] **Step 5:** checks + commit `feat: scenes read and write their shared elements file`.

### Task 3: Studio

**Files:**
- Modify: `crates/motor-studio/src/app.rs` (open/save), `elements_tab.rs`, `project_panel.rs`, `patches.rs`, `help_tab.rs`, `docs/studio.md`, `README.md`
- Test: unit tests in those files

**Interfaces:**
- Consumes: `read_scene_file`, `write_scene_file`, `parse_library`, `DEFAULT_LIBRARY`.
- Produces:
  - `patches::share_element(name) -> String` (`"share <name>"`)
  - `patches::adopt_library(defs: &[ElementDef]) -> String` (`def` line + `share` line per element)
  - `project_panel::library_users(folder: &FolderView, current: Option<&str>, name: &str) -> Vec<String>` (other scenes with copies of `name`, sorted)
  - `project_panel::folder_library(folder: &FolderView) -> Option<Vec<ElementDef>>`

- [ ] **Step 1: Failing tests:** `share_element_is_one_undo_step` (apply, `shared`, undo → not shared); `adopt_library_patch_loads_defs` (patch applied to a scene with no library gives shared defs, local same-name def replaced); `library_users_lists_other_scenes` (temp dir with nivel1/nivel2 using moneda); `new_scene_uses_library_when_present`; app test `save_writes_library_and_reopen_matches`.
- [ ] **Step 2:** run, they fail.
- [ ] **Step 3: Implement.** Studio open/save via core functions. Inspector: label or button as in the spec. Elements list header: button "Usar los elementos compartidos del juego (N)" when no library and the folder has one. Delete window: when shared and `library_users` non-empty, show "Lo usan también: nivel2. Borra allí sus copias primero." and hide "Borrar". `new_scene_text` gains `use elementos.dsl` when the folder has the library. Help section + `docs/studio.md` "Elementos compartidos"; README feature line.
- [ ] **Step 4:** tests pass; launch Studio on `examples/proyecto/nivel1.dsl` and screenshot the inspector of `moneda`.
- [ ] **Step 5:** checks + commit `feat(studio): share elements with every scene of the game`.
