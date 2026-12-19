# F3 Game Logic Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Scene variables (`var`), health (`+hp`), and rules `on <event> -> <action>, …` with new events and actions, from DSL through simulation, AI tools and Studio.

**Architecture:** Rule/variable types and their DSL grammar live in a new `motor-core/src/logic.rs` (parse + format) and the runtime evaluation in `motor-core/src/logic_sim.rs`, called from step 8 of `sim::step`. Runtime-only state (`LogicState`, current hp) sits on `World`/`Entity` with `serde(default)` and is never serialized to the DSL. Studio builds `on …`/`var …` lines in `patches.rs` and applies them through `EditSession::apply`.

**Tech Stack:** Rust 2021, glam, serde, egui 0.31. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-19-game-logic-design.md`

## Global Constraints

- A scene without `var`, `+hp` or new rule forms serializes byte-for-byte as before (existing tests stay green unchanged).
- `parse_dsl(serialize_dsl(w)) == w` for every new form. Canonical order: `scene`, `var`, `def`, `e`, `on`.
- Deterministic: no `HashMap`/`HashSet` iteration, clock or unseeded randomness in simulation. Fixed step 1/60 s.
- Patches are atomic; reference errors (unknown var/element/id in a rule) fail the patch line.
- Seconds → ticks: `max(1, round(s * 60))`. Touch tolerance `0.02`; interact reach `1.0`; invulnerability 60 ticks.
- Studio copy in Spanish, `tú` form, no jargon; `docs/dsl-spec.md`, code and comments in English.
- `fmt`, `clippy -D warnings`, `test --workspace` pass before every commit. Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

- Destroying an entity in the same tick another rule targets it → later action logs `ActionFailed`, no panic (Task 3 test `destroyed_target_fails_softly`).
- `spawn` ids must stay unique across repeated spawns and after destroys (Task 3 test `spawn_ids_are_unique_and_reused`).
- Free-text-ish actions with nested parens `p(puerta col(#00ff00) -col)` must tokenize and round-trip (Task 2 test `patch_action_roundtrips`).
- Old Studio scenes and the three-row rules UI semantics: `on goal -> win` keeps parsing, and rewriting it replaces rather than duplicates (Task 2 test `legacy_rule_replaced_not_duplicated`).
- Deleting a variable or element that a rule uses must be refused with a message naming the rule (Task 2 test `cannot_delete_var_used_by_rule`).

---

### Task 1: Variables and health in the DSL

**Files:**
- Modify: `crates/motor-core/src/types.rs`, `crates/motor-core/src/dsl.rs`, `crates/motor-core/src/patch.rs`, `crates/motor-core/src/element.rs`, `crates/motor-core/src/error.rs`
- Test: `crates/motor-core/tests/logic_tests.rs` (new)

**Interfaces:**
- Produces: `pub struct Var { pub name: String, pub initial: f32, pub max: Option<f32>, #[serde(default)] pub value: f32 }`; `World.vars: Vec<Var>` (`serde(default)`); `World::var(&self, name) -> Option<&Var>`; `pub struct Health { pub max: u32, pub current: u32, pub invuln: u32 }`; `Entity.hp: Option<Health>`; `ElementDef.hp: Option<u32>`; `pub fn validate_var_name(&str) -> Result<(), String>` in `logic.rs` (new module, `pub mod logic`).

- [ ] **Step 1: Failing tests** in `logic_tests.rs`:
  - `vars_roundtrip_in_canonical_order`: parse `"scene s mode=2d\non goal -> win\nvar llaves=0 max=3\nvar monedas=0\ne a @rect(1,1) at(0,0)"`; `serialize_dsl` equals `"scene s mode=2d bg=#121218\nvar llaves=0 max=3\nvar monedas=0\ne a @rect(1,1) at(0,0)\non goal -> win"`; parsing that again equals the world; `world.var("monedas").unwrap().value == 0.0`.
  - `var_patch_sets_and_removes`: `apply_patch(w, "var vida=3 max=5")` → var with initial 3, value 3, max Some(5); `"var vida=4"` replaces (max None); `"var vida none"` removes; `"var 1x=2"` errors; `"var vida=abc"` errors.
  - `hp_on_entity_def_and_copy`: `def heroe @rect(1,1) +hp(3)` then `e h :heroe at(0,0)` → `h.hp == Some(Health{max:3,current:3,invuln:0})`; `e h2 :heroe at(1,0) +hp(5)` serializes `+hp(5)`; `p h -hp` serializes `-hp` on the copy; `+hp(0)` and `+hp(x)` error; plain entity serializes `+hp(3)` after `+ctrl_basic`, before `+patrol(...)`.
- [ ] **Step 2:** `cargo test -p motor-core --test logic_tests` → FAIL (no `vars`/`hp`).
- [ ] **Step 3: Implement.** `var` line in `parse_dsl` and `apply_patch_in_place` (summary `vars:<n>`), duplicate `var` in a file is a parse error; names: letters (Unicode alphabetic), digits, `_`, not starting with a digit. `+hp(n)` handled in `apply_add_component` (needs `&mut Option<Health>` — pass the entity's hp; keep the signature change local), `-hp` in `apply_remove_component`; `ElementDef::from_entity/apply_to` carry `hp` (apply sets `Health{max, current:max, invuln:0}`); `override_tokens` compares `hp.max`. Error message for `parse_dsl` unknown keyword lists `'scene', 'var', 'def', 'e' or 'on'`; `UnknownCommand` text lists `scene|var|def|e|p|d|on`.
- [ ] **Step 4:** `cargo test --workspace` → PASS (old tests unchanged).
- [ ] **Step 5:** Commit `feat(core): scene variables (var) and health (+hp)`.

### Task 2: Rule grammar (events, actions, validation)

**Files:**
- Modify: `crates/motor-core/src/logic.rs`, `types.rs`, `dsl.rs`, `patch.rs`, `crates/motor-studio/src/patches.rs`, `crates/motor-studio/src/scene_panel.rs` (compile against new types only; UI rewrite is Task 5)
- Test: `crates/motor-core/tests/logic_tests.rs`

**Interfaces:**
- Produces (in `types.rs`, re-exported):
  - `enum Selector { Id(String), Element(String), Tag(String) }`
  - `enum CmpOp { Lt, Le, Gt, Ge, Eq, Ne }`, `struct VarCond { var: String, op: CmpOp, value: f32 }`
  - `enum RuleEvent { Goal, Hazard, Oob, Start, Touch(Selector, Selector), Interact(Selector, Selector), Var(VarCond), Timer(f32), Every(f32), Dead(Selector) }` (derive `PartialEq`, `Clone`, `Debug`, serde; not `Copy`)
  - `enum Target { This, Other, Id(String) }` (DSL `self`/`other`/id)
  - `enum RuleAction { Win, Lose, Respawn(Option<Target>), Set(String, f32), Add(String, f32), Destroy(Target), Spawn { element: String, at: Option<Vec3> }, Patch { target: Target, tokens: Vec<String> }, Hurt(Target, u32), Heal(Target, u32) }`
  - `struct Rule { event: RuleEvent, actions: Vec<RuleAction> }`
  - `World::set_rule(Rule)` replaces by `event ==`; `World::rule_for(&RuleEvent) -> Option<&Rule>`.
  - In `logic.rs`: `pub fn parse_rule(tokens: &[String]) -> Result<(RuleEvent, Option<Vec<RuleAction>>), String>`, `pub fn format_rule(&Rule) -> String`, `pub fn format_event(&RuleEvent) -> String`, `pub fn format_action(&RuleAction) -> String`, `pub fn validate_rules(world: &World) -> Result<(), String>`.

- [ ] **Step 1: Failing tests:**
  - `all_rule_forms_roundtrip`: each of these lines, inside a scene that declares `var monedas=0`, `def heroe @rect(1,1)`, `def moneda @circle(0.3)`, `e viejo @rect(1,1) at(3,0)`, `e puerta @rect(1,2) at(8,1) +col`, parses and serializes back to itself exactly:
    `on start -> set(monedas 0)`, `on touch(:heroe :moneda) -> destroy(other), add(monedas 1)`, `on touch(:heroe +pinchos) -> hurt(self)`, `on touch(viejo +pinchos) -> hurt(self 2)`, `on interact(:heroe viejo) -> heal(self)`, `on var(monedas>=5) -> p(puerta -col)`, `on var(monedas!=2) -> win`, `on timer(2.5) -> lose`, `on every(10) -> spawn(:moneda at(4,3))`, `on every(0.5) -> spawn(:moneda)`, `on dead(:heroe) -> respawn(self)`, `on goal -> win`, `on oob -> respawn`.
  - `patch_action_roundtrips`: `on var(monedas>=1) -> p(puerta col(#00ff00) -col), add(monedas -1)` round-trips; actions vector has 2 entries.
  - `legacy_rule_replaced_not_duplicated`: patch `on goal -> win` then `on goal -> lose` → one rule, action `Lose`; `on touch(:heroe :moneda) -> win` then the same event with `-> lose` → one touch rule; `-> none` removes it.
  - `rule_references_are_checked`: patches fail and leave the world untouched for `on var(nada>1) -> win`, `on start -> add(nada 1)`, `on start -> spawn(:nadie)`, `on touch(:nadie :moneda) -> win`, `on start -> destroy(fantasma)`; `on touch(+cualquiera fantasma) -> win` fails (id), tag selectors never fail.
  - `cannot_delete_var_used_by_rule`: with `on var(monedas>=5) -> win`, patch `var monedas none` errors with a message containing `on var(monedas>=5)`; `d :moneda` while a rule uses `:moneda` errors likewise; `d viejo` while a rule names `viejo` errors.
  - `bad_rule_syntax_errors`: `on touch(:heroe) -> win`, `on var(monedas~5) -> win`, `on timer(0) -> win`, `on goal -> fly`, `on goal ->`, `on start -> hurt(self 0)` all error.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement.** After `->`, re-join the remaining tokens with single spaces and split on commas at paren depth 0; trim each. `Patch` keeps its inner tokens via `tokenize_line` and is validated at parse time only for being non-empty and having a target. Format numbers with `fmt_f32`; `Timer/Every` store the seconds as written. `validate_rules` runs at the end of `parse_dsl` and of `apply_patch_in_place` (so a patch can declare a var and its rule in any order), and is also the check behind var/element/entity deletion. Studio `rule_patch(event, Option<RuleAction>)` keeps working for the three legacy events (wrap as one-action rule).
- [ ] **Step 4:** `cargo test --workspace` → PASS; `cargo clippy --workspace --all-targets -- -D warnings` clean.
- [ ] **Step 5:** Commit `feat(core): rules with events, several actions and reference checks`.

### Task 3: Simulation of rules

**Files:**
- Create: `crates/motor-core/src/logic_sim.rs`
- Modify: `types.rs` (`InputState.act`, `LogicState`, `SimEvent` variants), `sim.rs` (call into logic; `InputScript` key `act`)
- Test: `crates/motor-core/tests/logic_sim_tests.rs` (new)

**Interfaces:**
- Consumes: Task 2 types.
- Produces: `InputState.act: bool`; `World.logic: LogicState { touching: Vec<(String, String)>, conds: Vec<(String, bool)>, prev_act: bool }` (`serde(default)`); `SimEvent::{Touch{a,b}, Interact{a,b}, VarChanged{name, value: f32}, Destroyed{entity}, Spawned{entity}, Hurt{entity, hp: u32, max: u32}, Dead{entity}, ActionFailed{rule: String, msg: String}}`; `pub(crate) fn run_logic(world: &mut World)` replacing `apply_rules`.

Evaluation per tick (spec "Simulación"): (1) auto-hazard damage to actors with hp from this tick's `HazardHit` events; (2) non-`var`/non-`dead` rules in file order, matches in entity-index order — touch pairs from overlaps with tolerance `0.02` that were not in `logic.touching` last tick (store the full current set sorted by id pair); interact when `input.act && !logic.prev_act` and AABB gap ≤ 1.0; `start` at `tick == 1`; `timer` at `tick == n`; `every` when `tick % n == 0`; legacy goal/hazard/oob from events as today (legacy `respawn` without target = actor); (3) `dead` rules for entities whose hp reached 0 this tick; (4) `var` rules on rising edge, keyed by `format_event`. Invulnerability counts down by 1 each tick before phase 1. `p(...)` runs `apply_patch` on `p <id> <tokens>` against the world; errors become `ActionFailed`. `destroy` removes the entity (and drops it from `touching`). Var changes respect `max` and emit `VarChanged`.

- [ ] **Step 1: Failing tests** (2D scenes, `dt = 1.0/60.0`):
  - `coin_pickup_counts_once`: hero `+dyn +col +ctrl_basic` on a floor, two coins in its path; `on touch(heroe +moneda) -> destroy(other), add(monedas 1)`; run 120 ticks with `0-119:right` → `var("monedas").value == 2.0`, both coins gone, exactly two `VarChanged` events.
  - `touch_fires_on_contact_start_only`: hero resting on floor 300 ticks with `on touch(heroe suelo) -> add(n 1)` → `n == 1`.
  - `hazard_hurts_actor_with_hp_then_dead_rule`: hero `+hp(2)` standing in a `+hazard`; `on dead(heroe) -> lose` → after ~200 ticks `status == Lost`, `Hurt` events show `hp` 1 then 0, spaced ≥ 60 ticks apart.
  - `timer_every_start`: `on start -> set(a 1)`, `on timer(1) -> add(a 10)`, `on every(0.5) -> add(b 1)`; after 120 ticks `a == 11`, `b == 4`.
  - `var_rule_fires_on_rising_edge_only`: `on every(0.1) -> add(m 1)` and `on var(m>=3) -> add(hits 1)` → after 60 ticks `hits == 1`.
  - `max_clamps_add`: `var llaves=0 max=3`, `on every(0.1) -> add(llaves 1)` → stays 3.
  - `interact_needs_key_and_reach`: hero 0.5 from `viejo`, `on interact(heroe viejo) -> set(x 1)`; with no input → 0; with `InputScript "10:act"` → 1; hero 5 units away with `10:act` → 0. `InputScript::parse("3:act")` works.
  - `spawn_ids_are_unique_and_reused`: `on every(0.1) -> spawn(:bicho at(0,5))` 3 times → ids `bicho_1, bicho_2, bicho_3`; after `destroy(bicho_2)` the next spawn is `bicho_2`. Spawned copy has the element's look and `spawn == at`.
  - `patch_action_changes_play_world`: `on var(m>=1) -> p(puerta -col)` opens the door; `apply_patch`-invalid tokens in `p(...)` produce `ActionFailed` and the game keeps running.
  - `destroyed_target_fails_softly`: two rules on the same touch, first `destroy(other)`, second `p(other col(#ff0000))` → one `ActionFailed`, no panic.
  - `logic_is_deterministic`: a scene using all events run twice with the same script → identical `World` (`assert_eq!`).
  - Existing `minigame_is_winnable_with_scripted_input` and sprites test stay green.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3:** Implement `logic_sim.rs` per the order above; selectors match `Id` by `entity.id`, `Element` by `entity.element`, `Tag` by `has_tag`. Spawned ids: smallest `k ≥ 1` with `<elem>_<k>` unused.
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** Commit `feat(core): run rules in the simulation (touch, interact, timers, vars, health)`.

### Task 4: Probes and AI tools

**Files:**
- Modify: `crates/motor-core/src/probe.rs`, `crates/motor-tools/src/defs.rs`, `crates/motor-tools/src/exec.rs`, `crates/motor-cli/src/main.rs` (help text), `crates/motor-studio/src/assistant/prompt.rs` (if it lists DSL forms)
- Test: `crates/motor-tools/tests/tool_tests.rs`, `crates/motor-core/tests/logic_tests.rs`

- [ ] **Step 1: Failing tests:**
  - `summary_shows_vars_and_entity_hp`: `inspect_world_summary` contains ` vars:monedas=2,vida=3` (declaration order) and has no `vars:` when there are none; `get_entity_state` contains ` hp=2/3` and ` invuln` while invulnerable.
  - `simulate_reports_logic_events_compactly`: tool `simulate` on a coin scene → text contains `var(monedas=1)` and `destroyed(moneda1)`; `hurt(heroe 1/2)`, `dead(heroe)`, `spawned(bicho_1)`, `interact(heroe->viejo)`, `failed(<msg>)` formats asserted on a small scene each; `Touch` events are only listed with `overlaps: true` (same switch as `Overlap`).
  - `apply_patch_description_mentions_logic`: `APPLY_PATCH_DESC` contains `var <name>=`, `+hp(`, `touch(`, `every(`, `spawn(`; and stays under 2600 characters.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3:** Implement; keys help `left|right|fwd|back|jump|act` everywhere it is listed.
- [ ] **Step 4:** `cargo test --workspace` → PASS.
- [ ] **Step 5:** Commit `feat(tools): agents see variables, health and rule events`.

### Task 5: Studio — rules, variables, health, E key

**Files:**
- Create: `crates/motor-studio/src/rules_panel.rs` (rule list + editor; sentence rendering)
- Modify: `patches.rs` (builders), `scene_panel.rs` (call rules panel, hp in inspector), `app.rs` (E key → `act`, status line during Play), `help_tab.rs`
- Test: unit tests in `patches.rs` and `rules_panel.rs`

**Interfaces:**
- Produces: `patches::rule_line(&Rule) -> String` (= `on ` + `format_rule` body), `patches::rule_remove(&RuleEvent) -> String` (`on <event> -> none`), `patches::var_line(name, initial, max: Option<f32>) -> String`, `patches::var_remove(name) -> String`, `patches::hp_patch(id, Option<u32>) -> String` (`p <id> +hp(n)` / `p <id> -hp`); `rules_panel::sentence(&Rule) -> String`; `rules_panel::play_status(&World) -> String`.

- [ ] **Step 1: Failing tests:**
  - `sentences_read_like_spanish`: `sentence` of `on touch(:heroe :moneda) -> destroy(other), add(monedas 1)` == `"Cuando un heroe toque un moneda → borrar lo tocado, sumar 1 a monedas"`; `on every(10) -> spawn(:murcielago)` == `"Cada 10 s → crear un murcielago"`; `on var(monedas>=5) -> p(puerta -col)` == `"Cuando monedas ≥ 5 → cambiar puerta (-col)"`; `on dead(heroe1) -> lose` == `"Cuando heroe1 se quede sin vida → perder"`; `+pinchos` reads `"algo con la etiqueta pinchos"`. (Check that `→` and `≥` render in egui's default font before using them; otherwise use `->` and `>=`.)
  - `builders_apply_and_undo`: each builder's line applies through `EditSession::apply` and one `undo` restores the previous world.
  - `play_status_lists_vars_and_player_hp`: `"monedas 2 · vida 3/3"` style string for a world with vars and a `+ctrl_basic +hp` entity; empty when neither.
- [ ] **Step 2:** run → FAIL.
- [ ] **Step 3: Implement the UI.** Rules list (sentence, ✎ Editar, × Borrar), **Añadir regla** opens an inline editor: event combo (Al empezar, Cuando … toque …, Cuando … interactúe con …, Cuando una variable…, A los … segundos, Cada … segundos, Cuando … se quede sin vida, Al tocar la meta, Al tocar un peligro, Al caerse), selector pickers listing entities, `:elementos` and `+etiquetas` of the scene, action rows (combo + fields, add/remove row). **Guardar regla** builds `rule_line` and applies it; errors go to the status line in plain Spanish. Variables block: name, valor inicial, máximo opcional, añadir/borrar. Inspector: checkbox **Vida** + number (`hp_patch`). Play: E sets `act`; the status line shows `play_status` while playing. Replace the three-row grid (the legacy events are in the event combo). Ayuda: section "Reglas del juego" and the E key in the shortcuts table.
- [ ] **Step 4:** `cargo test --workspace` and clippy → PASS; run `cargo run -p motor-studio -- examples/logica/monedas.dsl` (after Task 6 creates it, or a temp scene), add and edit a rule, undo it, play with E.
- [ ] **Step 5:** Commit `feat(studio): rules panel, variables and health`.

### Task 6: Docs, examples, benchmark note

**Files:**
- Create: `examples/logica/monedas.dsl` (2D: coins, door opened by `var`, enemy spawner, hp, `dead` → lose, goal → win), `examples/logica/vista_superior.dsl` (3D top-down: controller without `+dyn`, no jumping, pick up keys with `touch`, timer to lose)
- Modify: `docs/dsl-spec.md` (sections 3b and 4–5: grammar, evaluation order, canonical order, `act` key), `docs/studio.md` (new section "Reglas del juego", E key in Atajos, remove from "Próximamente" if listed), `README.md` (feature list line), `docs/token-benchmark.md` (description size before/after)
- Test: `crates/motor-core/tests/logic_sim_tests.rs`

- [ ] **Step 1: Failing tests:** `logic_examples_are_winnable`: `monedas.dsl` reaches `Won` with a scripted input (pin the script in the test and quote it in `dsl-spec.md`); `vista_superior.dsl` reaches `Won` with its own script; both round-trip.
- [ ] **Step 2:** run → FAIL (files missing).
- [ ] **Step 3:** Write the examples and docs; measure `APPLY_PATCH_DESC.len()/4` approx tokens before (from `origin/develop`) and after, record in `token-benchmark.md`.
- [ ] **Step 4:** fmt, clippy, `cargo test --workspace` → PASS.
- [ ] **Step 5:** Commit `docs: game logic in the DSL spec, Studio guide and examples`; push and open PR `feature/game-logic` → `develop`.
