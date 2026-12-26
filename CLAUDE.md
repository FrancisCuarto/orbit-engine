# Orbit Engine — notes for AI agents

Orbit Engine is a native Rust 2D/3D game engine built for AI agents (compact scene DSL, MCP
server) and for people who don't program (Orbit Engine Studio, a desktop editor in
English and Spanish).

- The engine is called **Orbit Engine** everywhere: code, UI, docs, commits, PRs. The crates keep
  their `motor-*` names; don't rename them.
- Read `README.md` (architecture, MCP setup), `docs/dsl-spec.md` (scene language) and
  `docs/studio.md` (Studio user guide) before larger changes.

## Workspace

| Crate | What lives there |
| --- | --- |
| `crates/motor-core` | World types, DSL parser/serializer (`dsl.rs`), atomic patches (`patch.rs`), elements and copies (`element.rs`), deterministic simulation (`sim.rs`), probes, asset paths (`assets.rs`). No GPU, no image decoding. |
| `crates/motor-render` | wgpu 24 renderer, WGSL shader, camera/picking, sprite textures (`textures.rs`), offscreen PNG capture. |
| `crates/motor-tools` | Shared AI tool definitions and execution (`defs.rs`, `exec.rs`), used by both MCP and Studio's assistant. |
| `crates/motor-agent` | Headless AI assistant runtime: Anthropic & OpenAI-compatible providers, SSE streaming, retries, tool loop. |
| `crates/motor-player` | What Studio's Play and exported games share: the Play loop and follow camera (`play.rs`), input (`controls.rs`), on-screen display (`hud.rs`) and the wgpu + egui window (`screen.rs`). Anything a running game shows, plays or reads goes here, never only in Studio. Its program (`main.rs`, `game.rs`, `menu.rs`) is the exported game. |
| `crates/motor-export` | Turns a project into a game that opens with a double click, for any system from any system: what goes in (`collect.rs`), cleaning (`clean.rs`), files, icon and `.zip` (`bundle.rs`), macOS signature (`macos.rs`). No GPU, no window; compiles nothing. Used by Studio and `motor-cli export`. |
| `crates/motor-cli` | `motor-cli run` (headless play-test), `motor-cli export` and `motor-cli mcp` (stdio MCP server, tools in `src/mcp.rs`). |
| `crates/motor-studio` | Studio: winit 0.30 + egui 0.31. Tabs Escena / Elementos / Ideas / Agentes / Ayuda, plus the assistant panel (`src/assistant/`). |
| `auto/` | Automatic nightly development (Python, stdlib only): plans with Claude, implements with agy, merges into `develop`, writes reports for the Telegram bot. Tests: `python3 -m unittest discover -s auto/tests -t auto`. |

## Commands

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p motor-studio -- examples/sprites/escena.dsl
cargo run -p motor-cli -- run examples/minigame.dsl --ticks 600 --inputs "0-500:right,60-70:jump"
```

All three checks (fmt, clippy with `-D warnings`, tests) must pass before every commit; CI runs
them on Linux, Windows and macOS. A project hook (`.claude/settings.json`) runs `rustfmt` on each `.rs`
file you edit. GPU tests print "Skipping …" and pass when there is no adapter: check that they
really ran when you touch rendering.

## Rules that keep the design intact

- **Every scene change is a DSL patch.** Agents use `apply_patch` (MCP); Studio builds patch
  strings (`motor-studio/src/patches.rs`) and sends them through `EditSession::apply` (one undo
  step) or `EditSession::preview` + `commit_preview` (drags). Never mutate the `World` directly
  from Studio UI code; only the Play loop and reloading the file from disk do that. This is
  what makes every edit undoable.
- **Patches are atomic**: a failing line leaves the world untouched.
- **The serializer is canonical**: `parse_dsl(serialize_dsl(w))` must round-trip. When the DSL
  grammar changes, update parser, serializer, `docs/dsl-spec.md`, the `apply_patch` tool
  description in `motor-cli/src/mcp.rs`, and tests, together.
- **Copies of elements** store only their differences from the element (`override_tokens`).
  Replacing an element must keep each copy's own differences.
- **The simulation is deterministic** (fixed 1/60 s step; scripted input replays exactly).
  Keep iteration orders stable.
- **Images** live in `assets/` next to the scene file; `img(...)` paths are relative `.png`
  only. `.gitignore` ignores PNGs except inside `assets/` folders.
- **3D models** (`mdl(<file>.glb)`) live in the same `assets/` folder and are only the look;
  physics uses the shape. Sculta (GPL-3.0) makes models for `make_model`: run it only as a
  separate process, never link it or copy its code.

## AI assistant rules

- **Tool definitions live only in `motor-tools`** (names, descriptions, schemas and world
  logic); MCP and the assistant both use them.
- **The assistant only gets `ToolSet::Assistant`**: no file paths, no load/save, no clearing
  notes. Its scene changes go through `EditSession::group_apply` (one undo step per reply).
- **Keys only through `KeyStore`** (system keychain or memory): never in scene or settings
  files, logs, error details or on screen. Tests never use real keys or the internet; fake
  the provider with `motor_agent::testing::FakeServer`.

## Language and copy

- Every Studio UI text is written in both languages where it is used: `t("Save", "Guardar")`,
  `tf!("Saved: {}", "Guardado: {}", path)`, `Tr(en, es)` for constants (`src/i18n.rs`). Never add
  a text in one language only. Spanish uses the `tú` form ("Guarda la escena primero"). A test
  draws every tab in English and fails on Spanish.
- The user guide has two versions to keep in step: `docs/studio.md` (Spanish) and
  `docs/studio.en.md` (English). README, `docs/dsl-spec.md`, code and comments: English.
- The users are non-programmers: UI messages say what happened and what to do next, without
  jargon.
- egui's default font lacks some symbols (🧩 and ✕ don't render). Check that a new glyph
  renders before you use it; `×` works.

## Tests

- Test first (red, then green). Use real code and real files (temp dirs), not mocks.
- Core tests must not need a GPU or the `image` crate; render tests go in
  `crates/motor-render/tests/`.

## Git workflow (see `CONTRIBUTING.md`)

- `feature/*`, `fix/*` or `docs/*` branches from `develop`; PR into `develop`; then
  `develop` → `stage` → `main`. Never commit directly to `develop`, `stage` or `main`.
- Merging and promotions need the repository owner's OK, except the automatic merges into
  `develop` made by `auto/` (see `auto/README.md`) and by the skill `review-merge-pr`
  (Godot ports, the weekly audit and the hourly Orca automation "Desarrollo continuo de Orbit
  Engine", skill `develop-orbit-feature`, which only runs while `scripts/orca-quota.sh` reports
  at least 25% left and no `pausa` issue is open); `stage` and `main` always need it.
- Conventional commit subjects: `feat(studio): …`, `fix(core): …`, `docs: …`.
- Designs and implementation plans go in `docs/superpowers/specs/` and `docs/superpowers/plans/`.
- What the scheduled runs do next, CI retries included, is decided by `scripts/orca-next.py`
  (tests: `auto/tests/test_orca_next.py`).

## Agent tools (every token counts)

- **graphify first.** Ask the graph before any grep or source read; read only the lines it
  points to. Engine graph: `graphify-out/` (from the repo root). Godot graph: run the same
  commands from `third_party/godot/`. Precise lookups: `graphify def|callers|callees|tests|outline
  NAME`; broad ones: `graphify query "<question>"`, `explain`, `path`, `section "<heading>"`.
  `graphify-out/` is not committed: if `graph.json` is missing, run `graphify update .`
  (AST only, no LLM cost); the Godot graph comes from `scripts/godot-ref.sh`.
  Git hooks keep the engine graph current after commits and checkouts.
- **ponytail `full`**: does it need to exist, is it already in the repo, does std/glam/an
  installed crate give it? Only then new code. Reuse, don't duplicate.
- **ctx7** for external library docs (skill `find-docs`):
  `npx ctx7@latest library <name> "<question>"` → `npx ctx7@latest docs <id> "<question>"`.
  Never guess an API.
- **Agent Skills** live in `.claude/skills/<name>/SKILL.md` (agentskills.io format; also
  visible as `.agents/skills/`). If you repeat a procedure twice, propose making it a skill.

## Porting from Godot

- `third_party/godot/` is a read-only reference, pinned to a stable tag (submodule; set up
  with `bash scripts/godot-ref.sh`). The backlog is `PORTING.md`; skill `port-godot-feature`
  ports one task per run, one PR (into `develop`) per task, merged by `review-merge-pr` after
  an independent subagent review and green CI. Label `godot-port-blocked` = needs a human: an open
  PR only holds back the tasks that depend on it (3 waiting PRs pause porting); an open issue
  pauses porting.
- Port small, self-contained algorithms, never subsystems. Adapt, don't translate: no
  Object/ClassDB, Variant, signals, Ref or bindings; plain Rust types and glam. Keep it
  deterministic (no HashMap iteration order, no clocks, seeded randomness only).
- Ported algorithms go in `crates/motor-core/src/algo/<name>.rs` as pure functions/types
  (no GPU, no DSL changes) with their tests in `crates/motor-core/tests/algo_tests.rs`.
  Wiring them into the DSL, Studio and tools is the job of the roadmap feature that needs them.
- Every ported file starts with
  `// Adapted from Godot Engine (MIT): <original path>. See LICENSES/godot-LICENSE.txt`
  (plus the extra notice in `LICENSES/` when the task names one).
- Nothing from `third_party/godot/thirdparty/` unless its licence notice is already in `LICENSES/`.
- Automated port runs must not touch `CLAUDE.md`, `AGENTS.md`, `.gitmodules`, `.claude/`, `.agents/`,
  `scripts/`, `.github/`, `auto/`, `LICENSES/` or `third_party/`, nor delete or weaken tests.
  If one of those needs a change, say so in the PR.
