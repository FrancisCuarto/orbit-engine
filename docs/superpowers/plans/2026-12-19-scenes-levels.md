# Several scenes, levels and project (F4) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a game move between `.dsl` scenes with a `goto` rule action, keeping chosen
variables and the player's health, driven by an optional `proyecto.orbit` file.

**Architecture:** `goto` only records a request in `world.logic`; the pure simulation is
untouched. A runner in `motor-core/src/project.rs` (`change_scene`, `simulate_game`) loads the
target through a `SceneSource` trait (folder or in-memory) between ticks. CLI, MCP, the Studio
assistant and Studio's Play loop all use that runner.

**Tech Stack:** Rust workspace (motor-core, motor-tools, motor-cli, motor-studio with egui 0.31).

**Spec:** `docs/superpowers/specs/2026-12-19-scenes-levels-design.md`

## Global Constraints

- Project file name: `proyecto.orbit`, in the folder of the scenes; scene refs are file stems
  (`nivel1` = `nivel1.dsl`), chars `[A-Za-z0-9_-]` only, `.dsl` suffix accepted and dropped.
- `keep` word `hp` = health of the player (entities with `controller` and `hp`).
- Every scene still opens and plays alone; outputs for scenes without a project do not change.
- Serializers canonical, round-trip tested. Grammar changes update parser, serializer,
  `docs/dsl-spec.md`, `APPLY_PATCH_DESC` and tests together.
- Determinism: no HashMap iteration; scene lists sorted by name.
- Studio UI text in Spanish, `tú` form; core/tools messages in English.
- Check glyphs before using them (`★` must be checked; fall back to `*`).
- Before every commit: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

- `goto` to a scene that does not exist or fails to parse: world unchanged, one
  `ActionFailed`, game keeps running (Task 2 test `goto_missing_scene_keeps_world`).
- A rule that keeps firing `goto` to a missing scene every tick must not flood: summaries
  already dedupe failed events; Task 3 test `failed_goto_listed_once`.
- `at=` naming an entity that the target scene lacks: change fails, reported (Task 2 test
  `goto_at_missing_entity_fails`).
- Scene names with `..`, `/`, `\` or absolute paths, from patches or the project file: rejected
  at parse (Task 1 test `scene_ref_rejects_paths`).
- Kept variable whose value exceeds the new scene's `max`: clamped (Task 2 test
  `kept_value_clamped_to_max`).

---

### Task 1: Project file and `goto` action (parse/serialize)

**Files:**
- Create: `crates/motor-core/src/project.rs` (Project parse/serialize, `validate_scene_ref`)
- Modify: `crates/motor-core/src/types.rs` (`RuleAction::Goto`), `crates/motor-core/src/logic.rs`
  (parse/format/validate), `crates/motor-core/src/lib.rs` (exports)
- Test: `crates/motor-core/tests/project_tests.rs`

**Interfaces:**
- Produces:
  - `pub const PROJECT_FILE: &str = "proyecto.orbit";`
  - `pub struct Project { pub name: String, pub start: String, pub keep: Vec<String> }` (Debug, Clone, PartialEq)
  - `pub fn parse_project(src: &str) -> Result<Project, String>`
  - `pub fn serialize_project(p: &Project) -> String` → `"game <name> start=<start>\n"` plus `"keep a b\n"` when non-empty
  - `pub fn validate_scene_ref(s: &str) -> Result<String, String>` (returns stem without `.dsl`)
  - `RuleAction::Goto { scene: String, at: Option<String> }`, text `goto(nivel2)` / `goto(nivel2 at=puerta)`

- [ ] **Step 1: Write failing tests** in `project_tests.rs`:
  - `project_roundtrip`: `parse_project("# c\ngame La_isla start=nivel1.dsl\nkeep monedas\nkeep hp\n")` == `Project{name:"La_isla", start:"nivel1", keep:["monedas","hp"]}`; `serialize_project` of it == `"game La_isla start=nivel1\nkeep monedas hp\n"`.
  - `project_errors`: missing `game` line → Err containing `"game"`; two `game` lines → Err; `game x` without start → Err containing `"start="`; unknown line `foo` → Err containing `"line 1"`; `keep 1x` → Err (invalid var name, reuse `logic::validate_var_name`; `hp` accepted).
  - `scene_ref_rejects_paths`: `validate_scene_ref` Ok for `"nivel-2"`, `"n_3.dsl"`→`"n_3"`; Err for `"../x"`, `"a/b"`, `"a\\b"`, `"/abs"`, `""`, `"x.png"`.
  - `goto_action_roundtrip`: `parse_dsl` of a scene with `on goal -> goto(nivel2)` and `on start -> add(a 1), goto(fin.dsl at=puerta)`; `serialize_dsl` contains `goto(nivel2)` and `goto(fin at=puerta)`; reparse equal.
  - `goto_bad_ref_is_parse_error`: `on goal -> goto(../x)` → Err.
- [ ] **Step 2:** `cargo test -p motor-core --test project_tests` → FAIL (unresolved imports).
- [ ] **Step 3: Implement.** `project.rs` as above (line-based, `#` comments, blank lines skipped). In `logic.rs` add `goto` to `parse_action`/`format_action` via `strip_func(s,"goto")`; inner split on whitespace: first token scene ref, optional `at=<id>` (id validated like entity ids). `validate_rules` needs nothing for goto (the target is not known at parse). Export from `lib.rs`: `pub mod project;` and re-export `Project, PROJECT_FILE, parse_project, serialize_project, validate_scene_ref`. Fix any non-exhaustive matches (Studio `action_label`/`sentence`: temporary `RuleAction::Goto{..}` arm with text `ir a la escena {scene}`; proper editor in Task 5).
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** fmt + clippy; commit `feat(core): project file and the goto action`.

### Task 2: Scene runner

**Files:**
- Modify: `crates/motor-core/src/project.rs` (runner), `types.rs` (`LogicState`, `SimEvent`), `logic_sim.rs` (Goto action)
- Test: `crates/motor-core/tests/runner_tests.rs`

**Interfaces:**
- Consumes: Task 1 `Project`, `RuleAction::Goto`.
- Produces:
  - `LogicState` new fields: `pub goto: Option<GotoRequest>`, `pub carried: Vec<(String, f32)>`, `pub carried_hp: Option<u32>` (all `#[serde(default)]`); `pub struct GotoRequest { pub scene: String, pub at: Option<String> }`.
  - `SimEvent::SceneChanged { scene: String }`.
  - `pub trait SceneSource { fn load(&self, scene: &str) -> Result<World, String>; fn keep(&self) -> &[String]; }`
  - `pub struct MemSource { pub scenes: Vec<(String, String)>, pub keep: Vec<String> }` (name, DSL text) implementing `SceneSource`.
  - `pub struct DirSource` with `pub fn open(dir: &Path) -> Result<DirSource, String>` (reads `PROJECT_FILE` if present; broken file → Err), `pub fn for_scene(scene_path: &Path) -> Result<DirSource, String>` (its parent), `pub fn dir(&self) -> &Path`, `pub fn project(&self) -> Option<&Project>`, `pub fn scenes(&self) -> Vec<String>` (sorted stems of `*.dsl` in the folder).
  - `pub fn change_scene(world: &mut World, src: &dyn SceneSource) -> Option<SimEvent>` (None when no request).
  - `pub fn simulate_game(world: &mut World, ticks: u32, dt: f32, script: &InputScript, src: &dyn SceneSource) -> Vec<SimEvent>`.
  - `pub enum ProjectIssue { MissingStart(String), BrokenScene { scene: String, msg: String }, MissingScene { from: String, to: String }, MissingEntry { from: String, scene: String, at: String }, UnusedKeep(String) }` and `pub fn check_project(src: &DirSource) -> Vec<ProjectIssue>` (scenes in sorted order, then rules in file order).

- [ ] **Step 1: Write failing tests** in `runner_tests.rs` (scenes as `MemSource`; 2D, a floor, a hero `+ctrl_basic +dyn +hp(3)`, a goal):
  - `three_scenes_keep_vars_and_hp`: `nivel1` has `var monedas=2`, `on goal -> add(monedas 1), goto(pasillo)`; `pasillo` declares no vars, `on start -> goto(nivel2 at=puerta)`... (start fires on tick 1 of pasillo); `nivel2` has `var monedas=0`, entity `puerta` at (5,1), hero hp max 5. Keep `["monedas","hp"]`. Hero takes 1 hazard hit in nivel1 before the goal. Run `simulate_game` with right input; assert events contain `SceneChanged{scene:"pasillo"}` then `SceneChanged{scene:"nivel2"}`, final `world.var("monedas").value == 3.0`, hero `hp.current == 2` (3−1), hero `transform.pos` x≈5 and `spawn` == puerta's pos.
  - `goto_missing_scene_keeps_world`: request `goto(nada)`; after `change_scene`, world `config` name unchanged, returned event is `ActionFailed{rule:"goto(nada)", msg}` with msg containing `"nada"`; `world.logic.goto` is None.
  - `goto_at_missing_entity_fails`: target exists but lacks `at` id → `ActionFailed`, world unchanged.
  - `kept_value_clamped_to_max`: carried `monedas=9`, target `var monedas=0 max=5` → 5.
  - `same_scene_restarts`: `goto(nivel1)` from nivel1 restores the entity positions from source and `tick == 0`.
  - `last_goto_in_tick_wins`: `on start -> goto(a), goto(b)` → `SceneChanged{scene:"b"}`.
  - `dir_source_reads_folder` (temp dir): writes `proyecto.orbit`, `b.dsl`, `a.dsl`, `x.txt`; `scenes() == ["a","b"]`; `project().unwrap().start`; broken `proyecto.orbit` → `open` Err.
  - `check_project_reports_issues` (temp dir): start `nope`, `a.dsl` with `goto(c)` and `goto(b at=zz)`, `keep ghost` → issues `MissingStart("nope")`, `MissingScene{from:"a",to:"c"}`, `MissingEntry{from:"a",scene:"b",at:"zz"}`, `UnusedKeep("ghost")`.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement.** In `logic_sim.rs` the Goto action sets `world.logic.goto = Some(GotoRequest{..})` (never fails at this point). `change_scene`: take the request; `src.load(scene)`; resolve `at` in the new world (Err → `ActionFailed`, rule text `format_action(&RuleAction::Goto{..})`); gather kept values: for each `keep` name except `hp`, value from `world.var(name)` else from `world.logic.carried`; hp from the first entity with controller and hp, else `carried_hp`; apply to the new world (declared var: `value = min(v, max)`; undeclared: push to `new.logic.carried`; hp: every controller+hp entity gets `current = min(hp, max)`, `carried_hp` kept if none); move each controller entity's `transform.pos` and `spawn` to the entry pos, velocity zero; `*world = new`; return `SceneChanged`. `simulate_game` mirrors `simulate_with_inputs` and after each `step` calls `change_scene`, pushing its event. Without a request, `change_scene` returns None, so scenes without goto behave exactly as `simulate_with_inputs`.
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** fmt + clippy; commit `feat(core): scene runner (change_scene, simulate_game, project check)`.

### Task 3: Agents, CLI, docs and example

**Files:**
- Modify: `crates/motor-tools/src/exec.rs`, `crates/motor-tools/src/defs.rs`, `crates/motor-cli/src/mcp.rs`, `crates/motor-cli/src/main.rs`, `crates/motor-studio/src/assistant/host.rs` (pass `None` for now; Task 4 wires the folder), `docs/dsl-spec.md`, `README.md`
- Create: `examples/proyecto/proyecto.orbit`, `nivel1.dsl`, `nivel2.dsl`, `fin.dsl`
- Test: `crates/motor-tools/tests/tool_tests.rs`, `crates/motor-cli/tests/` (existing CLI test file, or create `cli_project.rs`)

**Interfaces:**
- Consumes: Task 2 runner.
- Produces:
  - `pub fn simulate(world: &World, args: &Value, src: Option<&dyn SceneSource>) -> Result<SimReport, String>` (with `src`, uses `simulate_game`; without, unchanged).
  - `summarize_events` formats `SceneChanged` as `scene(<name>)`.
  - `pub fn project_info(src: &DirSource) -> Option<String>` → `None` without project, else `project <name> start=<s> keep=<a,b> scenes=<x,y>` plus `; warn: <issue>; ...` (English issue texts, e.g. `a goto(c): no scene`, `a goto(b at=zz): no entity`, `start nope: no scene`, `keep ghost: no scene declares it`, `b: <parse error>`).

- [ ] **Step 1: Write failing tests:**
  - `simulate_reports_scene_change` (tool_tests): `MemSource` with two scenes; text contains `scene(nivel2)`.
  - `failed_goto_listed_once`: rule `on goal -> goto(nada)` with the hero standing on the goal for 30 ticks; summary contains `failed(goto(nada)` exactly once.
  - `project_info_line` (temp dir): no project → None; with project → starts with `project Mi_juego start=a keep=monedas scenes=a,b`.
  - CLI test: `motor-cli run examples/proyecto/proyecto.orbit --ticks <N> --inputs <script>` stdout contains `status=won` (use the run output's existing status token) and `scene(fin)`.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement.** exec as above. `APPLY_PATCH_DESC`: add `goto(scene[ at=id])` to the action list (keep the addition under ~15 tokens). MCP: keep a `DirSource` for the loaded scene's folder (rebuilt on `load_scene`/`save_scene`); pass it to `simulate`; append `project_info` as a new line to the `load_scene` reply. CLI `run`: if the path ends with `proyecto.orbit`, open its folder and load `start`; otherwise `DirSource::for_scene`; use `simulate_game`. Write the example: `nivel1` (2D, coins with F3 rules, goal → `goto(nivel2 at=entrada)`), `nivel2` (top-down 3D or 2D, reach goal → `goto(fin)`), `fin` (no vars; `on start -> win`). `proyecto.orbit`: `game Ejemplo_de_niveles start=nivel1` + `keep monedas hp`. Find the winning `--inputs` by running the CLI. Docs: `dsl-spec.md` — `goto` in the actions table and a new "Project file" section (grammar, keep/hp, scene names, runner order: the change happens after the tick, last request wins, failure reported); README features line + `motor-cli run examples/proyecto/proyecto.orbit` example.
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** fmt + clippy; commit `feat(tools): agents and the CLI follow scene changes`.

### Task 4: Studio Play across scenes and "Probar juego"

**Files:**
- Modify: `crates/motor-studio/src/app.rs`, `crates/motor-studio/src/assistant/host.rs` (+ wherever `GpuTools`/host gets the scene folder)

**Interfaces:**
- Consumes: Task 2 `change_scene`, `DirSource`; Task 3 `simulate(.., Some(src))`.
- Produces: `AppState::project: Option<DirSource>` refreshed on open/save/hot-reload (`DirSource::for_scene`; on Err keep None and show the error in `scene_status`); `fn play_game(&mut self)` (starts a Play session, then replaces the play world with the start scene).

- [ ] **Step 1: Write failing tests** (app.rs `#[cfg(test)]`, using the existing `scene_dir` helper and temp files):
  - `play_follows_goto`: scene `a` with `on start -> goto(b)`; `b.dsl` exists; after `play_pause()` and one fixed step through the same code path the render loop uses (extract `fn advance_play(&mut self, dt: f32)` from `render_frame`), `session.world().config` is b's and `scene_status` == `"Ahora en la escena b"`; `reset()` brings back a.
  - `play_game_starts_from_start_scene`: project start `b`, open `a`; `play_game()` → world is b, `scene_path` still a; `scene_to_save()` is a.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement.** `advance_play` does the accumulator loop; after each `step`, if `change_scene` returns `SceneChanged{scene}` set `scene_status = "Ahora en la escena {scene}"` and refresh the camera mode if the mode changed; `ActionFailed` from goto → `scene_status = "No se pudo ir a la escena {scene}: {msg}"`. Toolbar: when `project.is_some()`, a `"▶ Probar juego"` button after Reset (hover: "Jugar desde la escena de inicio"). Assistant host: `simulate` gets `Some(&project)` when available.
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** fmt + clippy; commit `feat(studio): Play follows scene changes; Probar juego`.

### Task 5: Studio "Escenas del juego" and the goto action in the rule editor

**Files:**
- Create: `crates/motor-studio/src/project_panel.rs`
- Modify: `crates/motor-studio/src/scene_panel.rs` (call it after the rules panel), `rules_panel.rs` (action kind "ir a la escena"), `main.rs`, `help_tab.rs`, `docs/studio.md`

**Interfaces:**
- Consumes: Task 1 `Project`/`serialize_project`, Task 2 `DirSource`/`check_project`/`ProjectIssue`, Task 4 `AppState::project`, `open_scene`.
- Produces (pure, tested):
  - `pub fn issue_text(i: &ProjectIssue) -> String` (Spanish: `"La escena de inicio {s} no existe"`, `"Una regla de {from} va a la escena {to}, que no existe"`, `"Una regla de {from} va a {scene} en {at}, pero esa escena no tiene {at}"`, `"Ninguna escena tiene la variable {k}"`, `"La escena {scene} tiene un error: {msg}"`).
  - `pub fn new_scene_text(name: &str, mode: SceneMode) -> String` → `"scene <name> mode=2d|3d\n"` (parses).
  - `pub fn create_scene(dir: &Path, name: &str, mode: SceneMode, current: Option<&str>) -> Result<PathBuf, String>`: validates the name, refuses an existing file (`"Ya existe una escena llamada {name}"`), writes it; writes `proyecto.orbit` with `start=current` (or the new scene) and the folder name as game name (spaces → `_`, invalid chars dropped, fallback `Mi_juego`) if missing.
  - `pub fn set_start(dir: &Path, scene: &str) -> Result<(), String>`, `pub fn set_keep(dir: &Path, name: &str, on: bool) -> Result<(), String>` (read-modify-write `proyecto.orbit`, keeps the order: existing names, new appended).
  - Panel actions returned as `pub enum ProjectAction { Open(PathBuf), PlayGame, Changed }` so app.rs performs the open (with its unsaved-changes prompt).
  - Rule editor: `ActionKind::Goto` with a scene combo (`DirSource::scenes()`, or a text field without folder) and an optional "aparecer en" combo of… free text id; sentence `"ir a la escena {scene}"` / `"ir a la escena {scene} (en {at})"`.

- [ ] **Step 1: Write failing tests** (module tests): `issue_texts`, `new_scene_text_parses` (both modes), `create_scene_makes_project_once` (temp dir: first call creates scene + project with start=current; second name exists → Err; project not overwritten), `set_start_and_keep_roundtrip`, `goto_sentence` (`"Cuando un heroe toque un meta: ir a la escena nivel2 (en puerta)"` — match the exact format the existing `sentence` tests use for touch), `goto_draft_patch` (editor draft with Goto produces `on ... -> goto(nivel2 at=puerta)`).
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement** the panel: collapsing header "Escenas del juego"; without project and without other `.dsl`: one line "Este juego tiene una sola escena." + **Nueva escena…**; list of scenes (start marked with a glyph verified to render, `★` or `*`), the open one as a selected label, others clickable → `Open`; **Usar como inicio** for the open scene; "Al cambiar de escena se conserva:" checkboxes for each var of the open scene plus "la vida del jugador" (`hp`); issues list in a warning color; **Nueva escena…** inline text field + Crear/Cancelar. After any write, `Changed` → app refreshes `project`. Update `help_tab.rs` (section "Varias escenas") and `docs/studio.md` (Escenas del juego, Probar juego, ir a la escena, that project changes save at once and are not undone with Deshacer).
- [ ] **Step 4:** `cargo test --workspace` → PASS; launch `target/debug/motor-studio examples/proyecto/nivel1.dsl`, screenshot (spectacle), check the section renders and glyphs show.
- [ ] **Step 5:** fmt + clippy; commit `feat(studio): scenes of the game panel and the go-to-scene action`.
