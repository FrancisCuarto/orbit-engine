# In-Studio AI Assistant Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A chat panel in Orbit Engine Studio where the person talks to an AI (Claude, ChatGPT, Gemini, OpenRouter, Ollama, LM Studio or any OpenAI-compatible service, with their own key) that edits only the open game, live, with one undo step per reply.

**Architecture:** Tool definitions and their world logic move from `motor-cli/src/mcp.rs` into a new crate `motor-tools`, shared by MCP and the assistant. A new crate `motor-agent` holds the providers (Anthropic Messages and OpenAI Chat Completions over streaming HTTP), the tool loop, retries and error translation, with no GPU or egui. Studio runs each reply on a background thread; tool calls come back to the UI thread over a channel and run through a new undo *group* in `EditSession`.

**Tech Stack:** Rust 2021, `ureq` 3 + `rustls` (ring provider, OS certificate store), `keyring` 4, `dirs`, `serde_json`, egui 0.31.

**Spec:** `docs/superpowers/specs/2026-12-18-agents-design.md`

## Global Constraints

- The engine is **Orbit Engine** in code, UI, docs and commits; crates keep `motor-*` names.
- Studio UI text, `docs/studio.md` and the Ayuda tab: Spanish, `tú` form. README, code and comments: English.
- The assistant only ever receives `ToolSet::Assistant`: `get_dsl_slice`, `apply_patch`, `simulate`, `get_entity`, `probe_spatial`, `list_assets`, `get_feedback`, `capture_frame` (last one only when the connection "ve imágenes"). No paths, no `load_scene`/`save_scene`, no clearing notes.
- Every scene change from the assistant goes through `EditSession::group_apply`; one group = one undo step, only if the scene changed.
- Keys: never written to the settings file, logs, error details, or shown after saving. `AgentError` details are redacted of the key.
- No test uses a real key or the internet: providers are faked by a local HTTP server on 127.0.0.1. Live tests exist but are `#[ignore]`.
- Anthropic: `anthropic-version: 2026-10-21`; default model `claude-opus-5-5`; history append-only, assistant content echoed back verbatim (thinking, fallback and unknown blocks included); roles always alternate.
- OpenAI-compatible: echo `tool_calls` back with every field received (e.g. Gemini's `extra_content`).
- `https` required except local addresses (localhost, 127.0.0.0/8, ::1, 10/8, 172.16/12, 192.168/16).
- At most 40 tool calls per reply (`MAX_TOOL_CALLS`). Retries: up to 4, delay 2 s doubling, capped at 30 s; `retry-after` honoured up to 60 s.
- No OpenSSL, no aws-lc (no cmake/nasm on Windows): `rustls` with the `ring` provider.
- egui's default font lacks some glyphs (🧩, ✕): check any new glyph renders; prefer words.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` pass before every commit.

## Review Focus

1. **UTF-8 split across network reads** (Spanish accents, emoji cut mid-character between chunks) must decode intact → `sse_parses_events_split_across_reads` (Task 3).
2. **Stream that ends without its final event** (connection drop) must be retried from scratch with the partial text discarded, never committed → `stream_without_message_stop_is_a_retryable_network_error` (Task 4), `retries_on_overload_then_succeeds_and_resets_partial_text` (Task 6).
3. **Malformed tool input from the model** (invalid JSON, missing `patch_str`) must become an error result the model sees, never a panic or a skipped `tool_result` → `invalid_tool_input_returns_an_error_result` (Task 6).
4. **The key leaking** through a provider error body that echoes it → `invalid_key_fails_without_retry_and_without_leaking_key` (Task 6), `settings_round_trip_and_never_contain_keys` (Task 7).
5. **Detener or closing Studio mid-reply** must return control at once, leave a valid conversation and a consistent undo history → `cancel_during_retry_wait_ends_quickly` (Task 6), `stop_ends_the_turn_immediately_and_keeps_the_scene_consistent` (Task 8).

---

### Task 1: `motor-tools` crate (shared tool definitions and logic)

**Files:**
- Create: `crates/motor-tools/Cargo.toml`, `crates/motor-tools/src/lib.rs`, `crates/motor-tools/src/defs.rs`, `crates/motor-tools/src/exec.rs`
- Create: `crates/motor-tools/tests/tool_tests.rs`
- Modify: `Cargo.toml` (workspace member + `motor-tools` workspace dependency), `crates/motor-cli/Cargo.toml`, `crates/motor-cli/src/mcp.rs`, `crates/motor-cli/src/main.rs`

**Interfaces:**
- Produces:
  - `pub enum ToolSet { Mcp, Assistant { images: bool } }`
  - `pub struct ToolDef { pub name: &'static str, pub description: &'static str, pub input_schema: serde_json::Value }`
  - `pub fn tool_defs(set: ToolSet) -> Vec<ToolDef>`; `impl ToolDef { pub fn to_mcp_json(&self) -> Value }` (key `inputSchema`, as today)
  - `pub fn get_dsl_slice(world: &World, args: &Value) -> String`
  - `pub fn apply_patch(world: &mut World, args: &Value) -> Result<String, String>` (error text starts `patch error:`)
  - `pub struct SimReport { pub status: GameStatus, pub ticks: u32, pub text: String }`; `pub fn simulate(world: &mut World, args: &Value) -> Result<SimReport, String>`
  - `pub fn get_entity(world: &World, args: &Value) -> Result<String, String>`; `pub fn probe(world: &World) -> String`
  - `pub fn list_assets(dir: &Path) -> String`; `pub fn read_feedback(dir: &Path, clear: bool) -> Result<String, String>`
  - `pub fn format_sim_summary(world: &World, ticks: u32, dt: f32, events: &[SimEvent]) -> String`, `pub fn base64_encode(bytes: &[u8]) -> String` (moved, unchanged)

- [ ] **Step 1: Write the failing tests** in `tool_tests.rs`:
  - `assistant_set_has_only_game_tools`: names of `tool_defs(ToolSet::Assistant { images: true })` == `["get_dsl_slice","apply_patch","simulate","get_entity","probe_spatial","list_assets","get_feedback","capture_frame"]`; with `images: false` the same minus `capture_frame`; no schema in either has a property named `path`, `out_path`, `dir` or `clear`.
  - `mcp_set_keeps_all_ten_tools`: 10 names, `load_scene` requires `path`, `capture_frame` has `out_path`, `get_feedback` has `clear`.
  - `apply_patch_error_leaves_world_untouched`: `apply_patch(&mut w, &json!({"patch_str":"e x @nope"}))` is `Err` starting `patch error:` and `w` equals its clone from before.
  - `simulate_reports_the_final_status`: a scene where a dynamic player falls onto a `+goal` → `SimReport.status == GameStatus::Won`, `text` starts with `sim: +`.
- [ ] **Step 2: Run** `cargo test -p motor-tools` → fails to compile (crate missing).
- [ ] **Step 3: Implement** the crate by moving the code out of `mcp.rs` (descriptions and schemas byte-for-byte the same for the MCP set; the assistant set drops the path/dir/clear/out_path parameters and says in `list_assets`/`get_feedback` that they read the open scene's folder). `McpServer` keeps its handlers but calls `motor_tools`; `tools/list` returns `tool_defs(ToolSet::Mcp)` through `to_mcp_json`.
- [ ] **Step 4: Run** `cargo test -p motor-tools -p motor-cli` → all pass, including the existing `mcp_tests`, `mcp_gameplay_tests`, `e2e_minigame` unchanged.
- [ ] **Step 5: Commit** `refactor(tools): share tool definitions and logic between MCP and the assistant`.

### Task 2: Undo groups in `EditSession`

**Files:**
- Modify: `crates/motor-studio/src/edit.rs` (+ tests in the same file)

**Interfaces:**
- Produces: `pub type StepTag = u64;` and on `EditSession`:
  `begin_group(&mut self, tag: StepTag)`, `group_apply(&mut self, patch: &str) -> Result<String, String>`, `end_group(&mut self) -> bool` (true iff a step was added), `is_grouping(&self) -> bool`, `last_step_tag(&self) -> Option<StepTag>`, `undo_tagged(&mut self, tag: StepTag) -> bool`.
- While grouping: `apply`/`preview` return `Err("espera a que el asistente termine")`; `undo`/`redo` return false; `can_undo`/`can_redo` are false. `group_apply` fails with the Play message during a Play session and with `"no hay un cambio del asistente en curso"` without a group. Undo entries carry `Option<StepTag>` (manual steps `None`); `MAX_HISTORY` unchanged.

- [ ] **Step 1: Write the failing tests**: `a_group_is_one_undo_step` (3 `group_apply` adding entities → `end_group()` true → one `undo()` restores the pre-group world, `redo()` the post-group one, `is_dirty()` true); `a_group_without_changes_adds_no_step` (only a failing patch → `end_group()` false, `can_undo()` false); `manual_edits_and_undo_are_blocked_while_grouping`; `undo_tagged_only_undoes_the_latest_step` (group tag 7, then a manual `apply` → `undo_tagged(7)` false; `undo()` → `undo_tagged(7)` true and the group's entities are gone).
- [ ] **Step 2: Run** `cargo test -p motor-studio edit::` → compile errors (methods missing).
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p motor-studio` → pass.
- [ ] **Step 5: Commit** `feat(studio): undo groups for assistant edits`.

### Task 3: `motor-agent` foundations (SSE, errors, retry, HTTP, fake server)

**Files:**
- Create: `crates/motor-agent/Cargo.toml` (deps: `motor-tools`, `serde_json`, `thiserror`, `ureq` 3 `default-features = false, features = ["rustls-no-provider", "platform-verifier", "gzip"]`, `rustls` `default-features = false, features = ["ring", "std", "tls12"]`; feature `test-support`), `src/lib.rs`, `src/sse.rs`, `src/error.rs`, `src/retry.rs`, `src/http.rs`, `src/testing.rs` (behind `test-support`)
- Create: `crates/motor-agent/tests/foundation_tests.rs`
- Modify: `Cargo.toml` (workspace member + dependency)

**Interfaces:**
- Produces:
  - `pub struct SseEvent { pub event: Option<String>, pub data: String }`; `pub struct SseReader<R: Read>` implementing `Iterator<Item = io::Result<SseEvent>>` (buffers raw bytes, decodes UTF-8 per complete line, handles `\r\n`, `:` comments, multi-line `data:`).
  - `pub enum ErrorKind { InvalidKey, NoCredit, RateLimited, Overloaded, Network, ModelNotFound, NoToolSupport, ContextTooLong, Refused, Truncated, Other }`
  - `pub struct AgentError { pub kind: ErrorKind, pub provider: String, pub local: bool, pub status: Option<u16>, pub retry_after: Option<Duration>, details: String }` with `user_message(&self) -> String`, `details(&self) -> &str`, `is_retryable(&self) -> bool` (RateLimited, Overloaded, Network), `redact(self, secret: &str) -> Self`.
  - `pub struct RetryPolicy { pub max_retries: u32, pub base: Duration, pub cap: Duration }` (`Default` = 4, 2 s, 30 s); `pub fn retry_delay(p: &RetryPolicy, attempt: u32, retry_after: Option<Duration>) -> Duration`.
  - `pub fn http_agent() -> ureq::Agent` (installs the ring provider once; OS certificates; proxy from environment; HTTP status codes returned, not raised; connect timeout 15 s; response headers within 120 s).
  - `pub fn is_local_url(url: &str) -> bool`; `pub fn check_url(url: &str, provider: &str) -> Result<(), AgentError>`.
  - `testing::FakeServer::start(Vec<FakeResponse>) -> FakeServer` with `base_url()`, `requests() -> Vec<RecordedRequest { method, path, headers, body: String }>`; `FakeResponse { status, headers, chunks: Vec<Vec<u8>>, chunk_delay: Duration, drop_early: bool }`.
- `user_message()` copy (exact, `<P>` = provider name): InvalidKey "La clave no funciona. Revísala en Agentes."; NoCredit "Tu cuenta de <P> no tiene saldo. Recárgala en su página y vuelve a intentarlo."; RateLimited/Overloaded "<P> está muy ocupado. Prueba en un rato."; Network "No hay conexión con <P>. Revisa internet." or, when `local`, "No hay conexión con <P>. ¿Está abierto <P>?"; ModelNotFound "Ese modelo no está disponible para tu clave. Elige otro."; NoToolSupport "Ese modelo no puede editar la escena. Elige otro."; ContextTooLong "La conversación es muy larga. Empieza una nueva."; Refused "La IA no quiso hacer esto. Prueba a pedirlo de otra forma."; Truncated "La respuesta quedó cortada. Prueba a pedir algo más corto."; Other "Algo salió mal al hablar con <P>. Puedes copiar los detalles para soporte."

- [ ] **Step 1: Write the failing tests**: `sse_parses_events_split_across_reads` (the stream `event: a\ndata: ¡Acción! 🎮\n\n` fed one byte per read → one event with that exact data); `sse_handles_crlf_comments_and_multiline_data`; `error_messages_are_spanish_and_name_the_provider` (asserts three of the exact strings above); `redact_removes_the_key_from_details`; `retry_delay_doubles_caps_and_honours_retry_after` (attempts 0..5 → 2,4,8,16,30,30 s; `retry_after` 45 s → 45 s; 600 s → 60 s); `urls_need_https_unless_local` (`http://localhost:11434/v1`, `http://192.168.1.5:1234/v1`, `http://10.0.0.2` ok; `http://example.com` → `Err`); `http_agent_streams_a_body_from_the_fake_server` (three delayed chunks arrive in order).
- [ ] **Step 2: Run** `cargo test -p motor-agent --features test-support` → compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the same → pass; `cargo build --workspace` still clean.
- [ ] **Step 5: Commit** `feat(agent): streaming, errors and retry foundations`.

### Task 4: Anthropic provider

**Files:**
- Create: `crates/motor-agent/src/anthropic.rs`, `crates/motor-agent/tests/anthropic_tests.rs`

**Interfaces:**
- Consumes: Task 1 `ToolDef`; Task 3 `SseEvent`, `AgentError`.
- Produces (shared with Task 5, defined in `src/lib.rs`): `pub enum Profile { Full, Basic }`; `pub enum StreamDelta { Text(String), Progress(String) }`; `pub struct ToolCall { pub id: String, pub name: String, pub input: Result<Value, String> }`; `pub struct StreamResult { pub message: Value, pub stop_reason: String, pub tool_calls: Vec<ToolCall> }`; `pub struct ToolOutcome { pub text: String, pub image_png: Option<Vec<u8>>, pub is_error: bool }`.
- In `anthropic`: `request(model, system, tools, history, profile) -> (Vec<(String,String)> headers-without-key, Value body)`; `read_stream(events, on: &mut dyn FnMut(StreamDelta)) -> Result<StreamResult, AgentError>`; `tool_results(calls_and_outcomes) -> Value` (one user message; images as `image` blocks inside `tool_result`); `push_user_text(history: &mut Vec<Value>, text: &str)` (appends a text block to a trailing user message, otherwise a new user message); `classify(status, body, provider) -> AgentError`; `list_models(agent, base_url, key) -> Result<Vec<String>, AgentError>` (follows `has_more`/`last_id`).
- Full profile body: `model`, `max_tokens: 64000`, `stream: true`, `system: [{type:text,text}]`, `tools` (`name`, `description`, `input_schema`), `thinking: {type: "adaptive", display: "updates", block_binding: {prefix_mismatch_behavior: "drop_block"}}`, `fallbacks: "default"`, `cache_control: {type: "ephemeral"}`, `messages`; header `anthropic-beta: server-side-fallback-2026-07-01,thinking-display-updates-2026-08-18,thinking-binding-controls-2026-08-01`. Basic profile: `model`, `max_tokens: 8192`, `stream`, `system`, `tools`, `messages`, no beta header. Always `anthropic-version: 2026-10-21`, `x-api-key`.
- Stream rebuild: `content_block_start` stores the block as received; `input_json_delta` accumulates `partial_json` and parses strictly at `content_block_stop` (`""` → `{}`; invalid → `ToolCall.input = Err(raw)` and the echoed block gets `"input": {}`); every other delta appends each string field to the same-named string field of the block, else sets it (covers `text_delta`, `thinking_delta`, `signature_delta`, future ones). `text_delta` → `StreamDelta::Text`, `thinking_delta` → `StreamDelta::Progress`. `message_delta` → stop reason. `error` event → `classify` of its `error.type` (overloaded → retryable). End of stream without `message_stop` → `Network` ("stream ended early").
- `classify` branches on status, `error.type` and `error.details.error_code`: authentication/permission → InvalidKey; billing_error/402 → NoCredit; 429 with `enforced_spend_limit_reached` → NoCredit, other 429 → RateLimited; 529/500/504 → Overloaded; not_found → ModelNotFound; 413 or a 400 whose message contains `prompt is too long` → ContextTooLong; else Other. `retry_after` from the `retry-after` header (seconds).

- [ ] **Step 1: Write the failing tests**: `full_request_has_version_betas_and_game_tools` (body and headers as above; tool names = assistant set); `basic_request_omits_betas_and_thinking`; `stream_rebuilds_blocks_verbatim` (thinking with `signature_delta`, a `fallback` block, text, and a `tool_use` whose input arrives in 3 fragments → `message.content` equals the expected JSON array, deltas `[Progress, Text…]`, one `ToolCall` with parsed input); `stream_without_message_stop_is_a_retryable_network_error`; `error_event_mid_stream_is_overloaded`; `classify_maps_error_types` (the cases listed above); `push_user_text_keeps_roles_alternating` (after a trailing `tool_result` user message, the text is merged into it); `tool_results_carry_images_and_errors`; `list_models_follows_pages` (fake server, two pages).
- [ ] **Step 2: Run** `cargo test -p motor-agent --features test-support --test anthropic_tests` → compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** → pass.
- [ ] **Step 5: Commit** `feat(agent): Anthropic Messages provider`.

### Task 5: OpenAI-compatible provider

**Files:**
- Create: `crates/motor-agent/src/openai.rs`, `crates/motor-agent/tests/openai_tests.rs`

**Interfaces:**
- Consumes: Task 4 shared types.
- Produces in `openai`: the same functions as `anthropic` (`request`, `read_stream`, `tool_results` returning `Vec<Value>`, `push_user_text`, `classify`, `list_models`), no profiles.
- Body: `model`, `stream: true`, `messages` = `[{role:"system",content}]` + history, `tools: [{type:"function", function:{name, description, parameters}}]`; no `max_tokens`, no `stream_options`. `Authorization: Bearer <key>` only when a key exists.
- Stream: `choices[0].delta.content` → Text; `delta.reasoning_content` / `delta.reasoning` → Progress (never echoed); `delta.tool_calls[]` merged by `index` (missing index → by `id`, else next position): `id`, `type`, `function.name` set, `function.arguments` appended, any other field deep-merged and kept. `finish_reason` → stop reason (`tool_calls`, `stop`, `length` → Truncated when tool calls are present, `content_filter` → Refused). `[DONE]` ends; end without `[DONE]` and without `finish_reason` → Network. A `data` object with `error` → `classify`.
- Assistant message: `{role:"assistant", content: text-or-null, tool_calls?}`. Tool results: one `{role:"tool", tool_call_id, content}` per call, then, if any outcome has an image, one `{role:"user", content:[{type:"text",text:"Captura de la vista pedida con capture_frame."},{type:"image_url",image_url:{url:"data:image/png;base64,…"}}]}`.
- `classify`: 401/403 → InvalidKey; 402, or 429 with `insufficient_quota` in `error.code`/`error.type` → NoCredit; other 429 → RateLimited; 5xx → Overloaded; 404 → ModelNotFound; 400 whose message mentions tools together with "support" → NoToolSupport; `context_length_exceeded` → ContextTooLong; else Other.

- [ ] **Step 1: Write the failing tests**: `request_puts_system_first_and_declares_functions`; `no_key_sends_no_authorization_header`; `stream_merges_tool_call_fragments_and_keeps_unknown_fields` (an `extra_content.google.thought_signature` survives into the echoed message); `tool_call_without_index_uses_call_order`; `reasoning_is_progress_not_history`; `images_follow_tool_messages_as_a_user_message`; `classify_cases` (Ollama's "does not support tools" → NoToolSupport, `insufficient_quota` → NoCredit, 401 → InvalidKey).
- [ ] **Step 2: Run** `cargo test -p motor-agent --features test-support --test openai_tests` → compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** → pass.
- [ ] **Step 5: Commit** `feat(agent): OpenAI-compatible provider`.

### Task 6: The reply loop (`run_turn`)

**Files:**
- Create: `crates/motor-agent/src/agent.rs`, `crates/motor-agent/tests/agent_tests.rs`

**Interfaces:**
- Consumes: Tasks 3–5.
- Produces:
  - `pub enum ProviderKind { Anthropic, OpenAi }`; `pub struct Endpoint { pub kind: ProviderKind, pub provider: String, pub base_url: String, pub model: String, pub key: Option<String> }`
  - `pub trait ToolHost { fn call(&mut self, name: &str, input: &Value) -> ToolOutcome; }`
  - `pub enum AgentEvent { Text(String), Progress(String), AttemptReset, ToolUsed { name: String, input: Value, outcome: ToolOutcome }, Committed(Vec<Value>), Retrying { wait: Duration, error: AgentError } }`
  - `pub enum TurnEnd { Done, StepLimit, Refused, Failed(AgentError), Cancelled }`
  - `pub struct Turn<'a> { pub endpoint: &'a Endpoint, pub system: &'a str, pub tools: &'a [ToolDef], pub history: Vec<Value>, pub profile: Profile, pub retry: RetryPolicy }` (history already ends with the person's message)
  - `pub fn run_turn(turn: Turn, host: &mut dyn ToolHost, on_event: &mut dyn FnMut(AgentEvent), cancel: &AtomicBool) -> (TurnEnd, Profile)` (returns the profile that worked)
  - `pub const MAX_TOOL_CALLS: usize = 40;`
- Rules: `check_url` first. Each request is retried on retryable errors (emit `AttemptReset` then `Retrying`, wait in ≤100 ms slices watching `cancel`). An Anthropic Full request answered with a 400 `invalid_request_error` that is not ContextTooLong is repeated once with Basic. `refusal` / `content_filter` → `Refused`, nothing committed for that response, no tools run. `max_tokens`/`length` with tool calls → `Failed(Truncated)`. Tool calls run in order; invalid input → `is_error` outcome with `INVALID_INPUT: <raw or reason>` without calling the host; the 41st call and later get `is_error` "Paré: demasiados pasos seguidos" and the reply ends `StepLimit` after committing. A round is committed as one `Committed` event (assistant message + tool result message(s)) only when complete; the final text reply is committed alone. `cancel` → `Cancelled`, nothing partial committed. Every `AgentError` is `redact`ed with the key.

- [ ] **Step 1: Write the failing tests** (fake server + a `WorldHost` that runs `motor_tools` on a `World`): `anthropic_turn_applies_a_patch_and_finishes` (responses: `tool_use apply_patch` then text → world has the entity, `Done`, 2 `Committed`, 2nd request contains the matching `tool_result`); `openai_turn_applies_a_patch_and_finishes`; `retries_on_overload_then_succeeds_and_resets_partial_text` (1st response: some text then `drop_early`; 2nd ok → `AttemptReset` seen, committed text only from the 2nd); `stops_after_forty_tool_calls` (server always asks for `get_entity` → host called exactly 40 times, `StepLimit`, every committed `tool_use` has a result); `refusal_runs_no_tools`; `invalid_tool_input_returns_an_error_result`; `cancel_during_retry_wait_ends_quickly` (cancel set after 200 ms while waiting a 30 s `retry-after` → returns in < 1 s, `Cancelled`, nothing committed); `full_profile_400_falls_back_to_basic_once` (returns `Profile::Basic`, 2nd request has no `thinking`); `invalid_key_fails_without_retry_and_without_leaking_key` (401 body echoing the key → one request, `Failed(InvalidKey)`, details lack the key).
- [ ] **Step 2: Run** `cargo test -p motor-agent --features test-support --test agent_tests` → compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p motor-agent --features test-support` → all pass.
- [ ] **Step 5: Commit** `feat(agent): reply loop with tools, retries and step limit`.

### Task 7: Connections and keys in Studio

**Files:**
- Create: `crates/motor-studio/src/assistant/mod.rs`, `crates/motor-studio/src/assistant/settings.rs`
- Modify: `crates/motor-studio/Cargo.toml` (`motor-agent`, `motor-tools`, `keyring` 4, `dirs`; dev: `motor-agent` with `test-support`), `crates/motor-studio/src/main.rs` (module)

**Interfaces:**
- Consumes: Task 3 `check_url`; Task 6 `ProviderKind`.
- Produces:
  - `pub enum Preset { Claude, ChatGpt, Gemini, OpenRouter, Ollama, LmStudio, Custom }` with `label()`, `kind()`, `base_url()`, `key_url()`, `needs_key()`, `images_default()`, `suggested_model()`. Values: Claude — Anthropic, `https://api.anthropic.com`, `https://platform.claude.com/settings/keys`, images, `claude-opus-5-5`; ChatGPT (OpenAI) — `https://api.openai.com/v1`, `https://platform.openai.com/api-keys`, images; Gemini (Google) — `https://generativelanguage.googleapis.com/v1beta/openai`, `https://aistudio.google.com/apikey`, images; OpenRouter — `https://openrouter.ai/api/v1`, `https://openrouter.ai/settings/keys`, images; Ollama (en tu computadora) — `http://localhost:11434/v1`, no key; LM Studio (en tu computadora) — `http://localhost:1234/v1`, no key; Otro compatible con OpenAI — URL typed by the person, optional key.
  - `pub struct Connection { pub id: String, pub preset: Preset, pub label: String, pub base_url: String, pub model: String, pub images: bool }`
  - `pub struct AssistantSettings { pub connections: Vec<Connection>, pub active: Option<String> }` with `load(path) -> Self` (missing or invalid file → empty, never panics), `save(&self, path) -> io::Result<()>` (temp file + rename), `default_path() -> Option<PathBuf>` = `dirs::config_dir()/OrbitEngine/asistente.json`.
  - `pub trait KeyStore { fn get(&self, id: &str) -> Result<Option<String>, String>; fn set(&mut self, id: &str, key: &str) -> Result<(), String>; fn delete(&mut self, id: &str) -> Result<(), String>; fn is_persistent(&self) -> bool; }`; `MemoryKeys`; `SystemKeys` (keyring service `OrbitEngine`, user = connection id; if the system store fails, keeps the key in memory and exposes `notice()` = "Tu sistema no tiene un llavero seguro: la clave se usará solo mientras Studio esté abierto.").
  - `pub fn clean_key(raw: &str) -> String` (trims whitespace and newlines, surrounding quotes, a leading `Bearer `).

- [ ] **Step 1: Write the failing tests**: `settings_round_trip_and_never_contain_keys` (save a connection whose key `sk-secreta-123` is in a `MemoryKeys`; the file text lacks it; load returns the connection); `missing_or_corrupt_settings_load_as_empty`; `clean_key_trims_paste_noise`; `preset_urls_are_allowed` (every preset's `base_url` passes `check_url`); `system_keys_fall_back_to_memory_when_the_store_fails` (inject a failing backend → `set` ok, `get` returns the key, `is_persistent()` false, `notice()` set).
- [ ] **Step 2: Run** `cargo test -p motor-studio assistant::settings` → compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p motor-studio` → pass.
- [ ] **Step 5: Commit** `feat(studio): AI connections with keys in the system keychain`.

### Task 8: Assistant controller (threads, tools, chat state)

**Files:**
- Create: `crates/motor-studio/src/assistant/controller.rs`, `host.rs`, `lines.rs`, `prompt.rs`

**Interfaces:**
- Consumes: Task 1 tool logic, Task 2 groups, Task 6 `run_turn`, Task 7 `Connection`.
- Produces:
  - `pub trait StudioTools { fn capture(&mut self, world: &World) -> Result<Vec<u8>, String>; fn assets_dir(&self) -> Option<PathBuf>; fn feedback_dir(&self) -> Option<PathBuf>; }`
  - `pub fn execute_tool(name: &str, input: &Value, session: &mut EditSession, tools: &mut dyn StudioTools) -> ToolOutcome` (`apply_patch` → `group_apply`; `simulate` on a clone of the scene; `get_feedback` never clears; `capture_frame` 800×600 through `tools.capture`).
  - `pub struct ActionLine { pub text: String, pub kind: ActionKind }`, `pub enum ActionKind { Change, Read, Problem }`; `pub fn action_line(name: &str, input: &Value, outcome: &ToolOutcome) -> ActionLine`. Copy: apply_patch ok → "Cambió la escena: a, b" (ids/names from the patch's `e`/`p`/`def` lines, `d :x` → "borró el elemento x"); apply_patch error → Problem "Un cambio no funcionó; la IA lo corrige"; simulate → "Probó el nivel: se gana" / "se pierde" / "no termina"; get_dsl_slice "Leyó la escena"; capture "Miró la escena"; get_entity "Miró <id>"; probe "Revisó posiciones"; list_assets "Revisó las imágenes"; get_feedback "Leyó tus notas".
  - `pub fn system_prompt() -> String` (role, audience, rules from the spec, `include_str!` of `docs/dsl-spec.md`); `pub const SCENE_CHANGED_NOTE: &str` (English, prepended to the person's text when the scene differs from the one at the last commit).
  - `pub enum ChatItem { User(String), Assistant(AssistantReply) }`; `pub struct AssistantReply { pub text: String, pub progress: Vec<String>, pub actions: Vec<ActionLine>, pub tag: StepTag, pub changed_scene: bool, pub notice: Option<String>, pub details: Option<String>, pub done: bool }`
  - `pub struct Assistant` with `can_send(&self, session: &EditSession) -> Result<(), String>` ("Detén el juego (Reset) para pedirle cambios al asistente" during Play), `send(&mut self, text: &str, conn: &Connection, key: Option<String>, session: &mut EditSession)`, `pump(&mut self, session: &mut EditSession, tools: &mut dyn StudioTools)`, `stop(&mut self, session: &mut EditSession)`, `new_conversation(&mut self)`, `select(&mut self, conn_id: &str, model: &str) -> bool` (true when it started a new conversation), `is_busy()`, `chat() -> &[ChatItem]`, `status() -> Option<&str>`, `undo_reply(&mut self, tag: StepTag, session: &mut EditSession) -> bool`.
- Rules: `send` begins the group (tag = new reply id) and spawns `run_turn` on a thread with a clone of the history; the thread's `ToolHost` sends `(name, input, reply_sender)` to the UI and blocks on the reply. `pump` drains events (`Committed` appends to the authoritative history; `AttemptReset` clears the reply's uncommitted text), runs tool requests through `execute_tool`, and on the thread's end calls `end_group` and records `changed_scene`. `stop` sets the cancel flag, drops pending reply senders, ends the group at once and ignores the old thread's late messages (matched by reply id). The profile that worked is remembered per model for the session.

- [ ] **Step 1: Write the failing tests** (no GPU; a `FakeTools` with a temp folder; providers through `motor_agent::testing::FakeServer` on a `Custom` connection): `simulate_does_not_change_the_scene`; `apply_patch_goes_through_the_group`; `assets_and_notes_come_from_the_scene_folder_and_are_never_cleared`; `action_lines_are_plain_spanish` (three of the exact strings); `a_reply_through_a_fake_provider_is_one_undo_step` (pump until idle ≤ 5 s → entity present, one `undo()` removes it, the reply has `changed_scene`); `stop_ends_the_turn_immediately_and_keeps_the_scene_consistent` (server delays 10 s; `stop()` → `is_busy()` false at once, `is_grouping()` false, history still valid for a new `send`); `sending_is_refused_during_play`; `scene_change_note_is_added_after_manual_edits` (recorded request text starts with `SCENE_CHANGED_NOTE`); `choosing_another_model_starts_a_new_conversation`; `system_prompt_contains_the_dsl_reference_and_rules`.
- [ ] **Step 2: Run** `cargo test -p motor-studio assistant::` → compile errors.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p motor-studio` → pass.
- [ ] **Step 5: Commit** `feat(studio): assistant controller with live, undoable edits`.

### Task 9: Studio UI (Asistente panel, Agentes tab, locks)

**Files:**
- Create: `crates/motor-studio/src/assistant/panel.rs`, `crates/motor-studio/src/agents_tab.rs`
- Modify: `crates/motor-studio/src/app.rs`, `crates/motor-studio/src/main.rs`

**Interfaces:**
- Consumes: Tasks 2, 7, 8.
- Produces: `Tab::Agentes` (order Escena, Elementos, Ideas, Agentes, Ayuda); `StudioState` gains `assistant: Assistant`, `assistant_open: bool`, `ai_settings: AssistantSettings`, `keys: SystemKeys`.
- Behaviour (spec "Lo que se ve"): toolbar button **Asistente** toggles a right side panel in Escena; panel top: IA and Modelo combos (switching asks before discarding a conversation), **Nueva conversación**; chat with progress notes (weak), action lines (Change normal, Read weak, Problem orange), **Deshacer estos cambios** enabled only when `session.last_step_tag() == Some(tag)` (tooltip otherwise), notices with **Copiar detalles**; input (Enter sends, Shift+Enter new line), **Enviar** / **Detener**, status line. No connection → "Para usar el asistente, conecta una IA" + **Conectar una IA** (goes to Agentes). Agentes tab: connection rows with state (Funciona / message / Sin probar), **Probar** (models listed on a background thread), **Editar**, **Quitar** (asks), **Agregar conexión** (preset, key as password field, **Conseguir clave** link, URL for Otro, "Esta IA puede ver imágenes", **Probar y guardar**, model picker with search, typed model when the list fails), privacy text from the spec, collapsed "Para programadores: conectar un agente externo por MCP".
- Opening another scene (Abrir… or a reload from disk) starts a new conversation.
- While `assistant.is_busy()`: Play, Paso, Reset, Abrir, Deshacer, Rehacer, Vista disabled; hot reload is not polled; `CloseRequested` calls `assistant.stop()` before the unsaved-changes flow. `pump` runs every frame where the GPU is available (capture uses the Studio camera and `MotorRenderer::render_offscreen_png`).

- [ ] **Step 1: Write the failing tests**: update `tabs_in_order` to the five tabs; `toolbar_actions_wait_for_the_assistant` (a busy assistant → `play_pause()` and `open_scene` attempts leave the state unchanged and set a status explaining why).
- [ ] **Step 2: Run** `cargo test -p motor-studio` → fail.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test --workspace` → pass; launch `cargo run -p motor-studio -- examples/sprites/escena.dsl` for 10 s: no panic, nothing new on stderr.
- [ ] **Step 5: Commit** `feat(studio): Asistente panel and Agentes tab`.

### Task 10: macOS CI, docs and live tests

**Files:**
- Create: `crates/motor-agent/tests/live_tests.rs`
- Modify: `.github/workflows/build.yml`, `docs/studio.md`, `crates/motor-studio/src/help_tab.rs`, `README.md`, `CLAUDE.md`

- [ ] **Step 1: Live tests** (`#[ignore]`): `live_anthropic_turn_edits_a_scene` (env `ORBIT_ENGINE_LIVE_ANTHROPIC_KEY`, optional `ORBIT_ENGINE_LIVE_ANTHROPIC_MODEL`, default `claude-opus-5-5`) asserts the returned profile is `Full` and the world gained an entity; `live_openai_turn_edits_a_scene` (env `ORBIT_ENGINE_LIVE_OPENAI_KEY`, `ORBIT_ENGINE_LIVE_OPENAI_BASE_URL`, `ORBIT_ENGINE_LIVE_OPENAI_MODEL`). Without the env vars each test returns early with a message.
- [ ] **Step 2: CI**: matrix gains `macos-latest` (`target_name: macos-arm64`, `ext: ""`); workflow name "Build & Test (Linux + Windows + macOS)".
- [ ] **Step 3: Docs**: `docs/studio.md` — tabs table gains Agentes; "Hablar con la IA" becomes "Asistente de IA" (connect each provider step by step, the provider charges usage, what data is sent, Deshacer estos cambios, Detener, the error table from the spec; notes 📌 and Ideas export still feed it); "Próximamente" drops Agentes. Ayuda tab: Asistente and Agentes lines. README: architecture lists `motor-tools` and `motor-agent`, Studio paragraph mentions the assistant, "Live provider tests" section with the command `cargo test -p motor-agent --features test-support --test live_tests -- --ignored`. `CLAUDE.md`: workspace rows for the new crates; rules "tool definitions live only in `motor-tools`", "the assistant only gets `ToolSet::Assistant`", "keys only through `KeyStore`, never logged".
- [ ] **Step 4: Run** fmt, clippy, `cargo test --workspace` → pass.
- [ ] **Step 5: Commit** `docs: assistant guide, macOS CI and live provider tests`.

## Closing checks

- Run: `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`. Expected: exit 0.
- Run: `grep -rn "load_scene\|save_scene" crates/motor-studio/src/assistant` Expected: no output.
- Push `feature/agents`, open the PR into `develop`; CI must pass on Linux, Windows and macOS.
