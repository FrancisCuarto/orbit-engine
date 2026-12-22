# Desarrollo automático de Orbit Engine: plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Un orquestador nocturno que, sin intervención, planifica funcionalidades de la hoja de ruta, las implementa con `agy`, abre PRs, los fusiona en `develop` cuando la CI y la revisión los aprueban, e informa por el bot de Telegram de JobOps (`/status`, `/semanal` y un resumen diario a las 08:00).

**Architecture:** Paquete Python solo con la biblioteca estándar en `auto/orbit_auto/`, lanzado por un temporizador systemd de usuario. Las sesiones de IA (`agy -p` por defecto, `claude -p` opcional) solo editan archivos y hacen commits en un worktree. Todo lo demás lo hace el código sin IA: comprobaciones, push, PRs, issues, merges, presupuesto e informes. Los informes son archivos Markdown que n8n lee desde una carpeta montada.

**Tech Stack:** Python 3.14 (`tomllib`, `json`, `subprocess`, `unittest`), `git`, `gh`, `agy` 1.6.1, `claude` 2.1.x, systemd (usuario), n8n (workflows generados con `src/build.mjs` en JobOps).

**Spec:** `docs/superpowers/specs/2026-12-20-desarrollo-automatico-design.md`

## Global Constraints

- Solo biblioteca estándar de Python. Nada de `pip install`.
- La IA nunca ejecuta `gh pr merge`, `git push` ni `gh issue create`: los hace el orquestador. Esto sustituye "el trabajador abre el PR" del diseño 4.1 por una variante más segura, con el mismo resultado visible.
- Nunca hay push a `main` ni a `stage`. Las ramas de tareas son `feature/auto-<issue>-<slug>`. Los merges van solo a `develop`.
- Horario por defecto `02:00-07:00`, `tareas_por_dia = 3`, tiempo máximo por sesión 90 min, `reserva_agy_gemini = 20`, `reserva_agy_claude = 40`, `sesiones_suscripcion_por_dia = 4`.
- **Claude decide, agy ejecuta** (decisión del dueño): el planificador y el revisor son siempre Claude Opus (primero `agy` con `claude-opus-5-5-high`; si esa bolsa está por debajo de su reserva, `claude -p --model opus` con la suscripción, hasta el tope diario). Gemini nunca planifica ni aprueba. Sin Claude disponible no se planifica ni se fusiona esa noche.
- Dos fallos en un issue → etiqueta `necesita-humano`. Tres issues `necesita-humano` seguidos → pausa automática.
- Un solo trabajador a la vez. Cada tarea parte de `origin/develop` recién descargado.
- Rutas: clon `~/.local/share/orbit-auto/repo`, configuración `~/.config/orbit-auto/config.toml`, estado `~/.local/state/orbit-auto/estado/AAAA-MM-DD.json`, informes `~/.local/state/orbit-auto/informes/` (`estado.md`, `diario/AAAA-MM-DD.md`, `semanal.md`).
- Etiquetas de GitHub: `auto`, `necesita-humano`, `pausa`, `resumen-diario`.
- Informes y textos para el dueño en español, en forma de tú y sin jerga. Código y comentarios en inglés (regla de `CLAUDE.md`).
- Las comprobaciones son las de `CLAUDE.md`: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Nunca se pierden los gastos guardados en el workflow "JobOps – Telegram" (`JobOpsTelegram01`).
- Telegram: máximo 4096 caracteres por mensaje; solo al chat `TELEGRAM_ALLOWED_CHAT_ID`.

## Review Focus

1. **`agy` devuelve algo que no es JSON o un `status` distinto de `SUCCESS`** (cuota agotada, caída, tiempo excedido): la sesión cuenta como fallo, o como límite si el texto lo indica, y el día sigue o para. Nunca se cuelga ni lanza una excepción sin capturar. Lo prueba la Task 2.
2. **El PC se enciende a las 05:30 o el temporizador arranca fuera de horario:** solo trabaja lo que queda de horario y nunca empieza una sesión que no termine antes de las 07:00 más 90 min. Lo prueba la Task 3.
3. **Dos ejecuciones a la vez** (el temporizador y un `run` manual): la segunda sale sin tocar nada, gracias a un archivo de bloqueo. Lo prueba la Task 3.
4. **Un issue `auto` cuya dependencia sigue abierta, o un issue editado a mano sin la línea de dependencias:** se salta el bloqueado; sin línea, no tiene dependencias. Lo prueba la Task 4.
5. **Un informe de más de 4096 caracteres, o con `<`, `&` o `_`:** se parte en trozos y se escapa como HTML para que Telegram no lo rechace. Lo prueba la Task 9.

---

## Estructura de archivos

```text
auto/
  README.md                      # qué es, instalar, pausar, configurar (español)
  instalar.sh                    # clon, config por defecto, etiquetas, systemd
  config.ejemplo.toml
  systemd/orbit-auto.service
  systemd/orbit-auto.timer
  prompts/planificador.md        # plantilla con {marcadores}
  prompts/godot.md               # revisión semanal frente a Godot
  prompts/trabajador.md
  prompts/correccion.md
  prompts/revisor.md
  prompts/schemas/{planificador,trabajador,revisor}.json
  orbit_auto/
    __init__.py
    __main__.py                  # CLI: run | informes | estado | prueba-modelos
    config.py                    # carga TOML con valores por defecto
    runner.py                    # ejecutar comandos (inyectable en tests)
    engine.py                    # sesiones agy / claude → SessionResult
    quota.py                     # leer `agy usage`, decidir reservas
    state.py                     # estado del día, bloqueo, horario
    gh.py                        # issues, PRs, CI, merges, etiquetas
    git_ops.py                   # clon, worktrees, checks, push
    pipeline.py                  # el día completo
    reports.py                   # estado.md, diario, semanal
  tests/
    test_config.py  test_engine.py  test_quota.py  test_state.py
    test_gh.py  test_git_ops.py  test_pipeline.py  test_reports.py
    fakes.py                     # FakeRunner que registra comandos y responde guiones
```

Los tests se ejecutan con `python3 -m unittest discover -s auto/tests -t auto`. Para `git` usan repos reales en directorios temporales. `gh`, `agy` y `claude` se simulan con `FakeRunner`, porque son servicios externos con cuenta. Esto es coherente con la regla de `CLAUDE.md`: código y archivos reales, sin red ni claves.

---

### Task 1: Configuración y ejecutor de comandos

**Files:**
- Create: `auto/orbit_auto/__init__.py`, `auto/orbit_auto/config.py`, `auto/orbit_auto/runner.py`, `auto/config.ejemplo.toml`, `auto/tests/fakes.py`, `auto/tests/test_config.py`

**Interfaces:**
- Produces:
  - `@dataclass RoleConfig(motor: str, modelo: str, esfuerzo: str, alternativa: "RoleConfig | None" = None)`
  - `@dataclass Config(horario_inicio: time, horario_fin: time, tareas_por_dia: int, turnos_por_tarea: int, turnos_revision: int, planificador_por_dia: int, minutos_por_sesion: int, informes: Path, clon: Path, estado: Path, planificador: RoleConfig, trabajador: RoleConfig, revisor: RoleConfig, reserva_agy_gemini: int, reserva_agy_claude: int, sesiones_suscripcion_por_dia: int, max_sin_promocionar: int, repo: str)`
  - `load_config(path: Path | None) -> Config`: valores por defecto si falta el archivo o una clave; expande `~`.
  - `@dataclass CmdResult(code: int, stdout: str, stderr: str, timed_out: bool)`
  - `class Runner: def run(self, args: list[str], cwd: Path | None = None, timeout: float | None = None, input: str | None = None) -> CmdResult`. Con `timed_out=True`, `code=-1`.
  - `fakes.FakeRunner(script: list[tuple[list[str] | callable, CmdResult]])`: registra cada llamada en `.calls`. Responde con la primera regla cuyo prefijo coincide. Si ninguna coincide, falla el test.

- [ ] **Step 1: Write the failing tests** (`test_config.py`)
  - `test_defaults_without_file`: `load_config(Path('/nonexistent'))` → `tareas_por_dia == 3`, `horario_inicio == time(2,0)`, `horario_fin == time(7,0)`, `minutos_por_sesion == 90`, `trabajador.motor == 'agy'`, `revisor.modelo == 'claude-opus-5-5-high'`, `revisor.alternativa == RoleConfig('claude','opus','high')`, `planificador.modelo == 'claude-opus-5-5-high'`, `planificador.alternativa.motor == 'claude'`, `trabajador.alternativa is None`, `reserva_agy_claude == 40`, `sesiones_suscripcion_por_dia == 4`, `max_sin_promocionar == 5`, `repo == 'FrancisCuarto/AIFENGINE'`.
  - `test_partial_file_overrides_only_given_keys`: un TOML con `tareas_por_dia = 1` y `[trabajador] esfuerzo = "xhigh"` → esos dos cambian; `trabajador.motor` sigue siendo `'agy'`.
  - `test_rejects_bad_horario`: `horario = "7-2"` → `ValueError` cuyo mensaje contiene `horario`.
  - `test_tilde_expanded`: `informes` empieza por `str(Path.home())`.
- [ ] **Step 2: Run** `python3 -m unittest discover -s auto/tests -t auto -k config` → FAIL (módulo inexistente).
- [ ] **Step 3: Implement** `config.py` (con `tomllib`) y `runner.py` (con `subprocess.run`, `capture_output=True`, `text=True`; captura `TimeoutExpired`). Añade `config.ejemplo.toml` con los valores del diseño 4.3 y un comentario en español por clave. `fakes.py` como se describe arriba.
- [ ] **Step 4: Run** lo mismo → PASS.
- [ ] **Step 5: Commit** `git commit -m "feat(auto): configuration and command runner"`

### Task 2: Motores de IA (`agy` y `claude`)

**Files:**
- Create: `auto/orbit_auto/engine.py`, `auto/tests/test_engine.py`

**Interfaces:**
- Consumes: `RoleConfig`, `Runner`, `CmdResult` (Task 1)
- Produces:
  - `@dataclass SessionResult(ok: bool, limit_hit: bool, text: str, data: dict | None, turns: int, input_tokens: int, output_tokens: int, seconds: float, error: str)`
  - `run_session(role: RoleConfig, prompt: str, cwd: Path, runner: Runner, timeout_min: int, schema_path: Path | None = None, allow_claude: bool = False) -> SessionResult`
  - `LIMIT_PATTERNS: tuple[str, ...]`, en minúsculas: `"quota"`, `"rate limit"`, `"usage limit"`, `"limit reached"`, `"resource_exhausted"`, `"429"`.

Comando agy: `agy -p <prompt> --model <modelo> --effort <esfuerzo> --output-format json --mode accept-edits --print-timeout <timeout_min>m --disable-slash-commands`, más `--json-schema <ruta>` si hay esquema. Se ejecuta con `cwd` y `timeout=timeout_min*60+60`. Salida real verificada:

```json
{"conversation_id":"…","status":"SUCCESS","response":"ok\n","duration_seconds":7.83,"num_turns":1,
 "usage":{"input_tokens":14778,"output_tokens":22,"thinking_tokens":20,"cache_read_tokens":0,"total_tokens":14800}}
```

Comando claude: `claude -p <prompt> --model <modelo> --output-format json --max-turns <n> --permission-mode acceptEdits --strict-mcp-config`. Usa los campos `result`, `is_error`, `num_turns` y `usage.input_tokens`/`output_tokens`. Si `allow_claude` es `False` y `role.motor == 'claude'`, devuelve `ok=False, error="suscripción de Claude desactivada"` sin ejecutar nada.

`data`: si hay esquema, el JSON de `response`/`result`. Si no, el último bloque `{…}` del texto que se pueda parsear, o `None`.

- [ ] **Step 1: Write the failing tests**
  - `test_agy_success_parses_usage`: el FakeRunner devuelve la salida de arriba → `ok`, `turns == 1`, `input_tokens == 14778`, `output_tokens == 22`, `text == "ok\n"`. El comando registrado contiene `--effort` seguido de `high` y `--output-format` seguido de `json`.
  - `test_agy_schema_flag_and_data`: con `schema_path`, el comando incluye `--json-schema` y la ruta, y `response='{"veredicto":"aprobado","problemas":[]}'` → `data["veredicto"] == "aprobado"`.
  - `test_agy_non_json_output_is_failure`: `stdout="panic: boom"`, `code=2` → `ok is False`, `limit_hit is False`, y `error` contiene `boom`.
  - `test_agy_quota_text_sets_limit_hit`: `status="ERROR"`, `response="RESOURCE_EXHAUSTED: weekly quota"` → `limit_hit is True`.
  - `test_timeout_is_failure`: `CmdResult(-1,"","",True)` → `ok is False`, y `error` contiene `tiempo`.
  - `test_claude_disabled_runs_nothing`: `motor='claude'`, `allow_claude=False` → el FakeRunner no registra llamadas.
  - `test_claude_success`: `{"result":"hecho","is_error":false,"num_turns":4,"usage":{"input_tokens":10,"output_tokens":5}}` → `ok`, `turns == 4`.
- [ ] **Step 2: Run** `… -k engine` → FAIL.
- [ ] **Step 3: Implement** `engine.py`.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(auto): agy and claude session engines`

### Task 3: Cuota, estado del día, horario y bloqueo

**Files:**
- Create: `auto/orbit_auto/quota.py`, `auto/orbit_auto/state.py`, `auto/tests/test_quota.py`, `auto/tests/test_state.py`

**Interfaces:**
- Consumes: `Config`, `RoleConfig`, `Runner`, `SessionResult`
- Produces:
  - `read_agy_usage(runner) -> dict[str, int] | None`: claves `"gemini"` y `"claude"`, con el **mínimo** entre la ventana semanal y la de 5 horas. `None` si el comando falla.
  - `pool_for(modelo: str) -> str`: `"claude"` si empieza por `claude-` o `gpt-`; si no, `"gemini"`.
  - `can_launch(role, cfg, usage, subs_used_today: int) -> tuple[bool, str]`: con `motor == 'claude'` → True si `subs_used_today < sesiones_suscripcion_por_dia`. Con agy y `usage is None` → `(False, "no se pudo leer la cuota de agy")`.
  - `pick_role(role, cfg, usage, subs_used_today) -> tuple[RoleConfig | None, str]`: devuelve `role` si se puede lanzar; si no, su `alternativa` si se puede; si no, `(None, motivo)`. **Nunca** devuelve un modelo de otra familia: un papel Claude solo cae en otro Claude.
  - `DayState` lleva también `sesiones_suscripcion: int`.
  - `@dataclass SessionRecord(papel: str, issue: int | None, modelo: str, ok: bool, turns: int, input_tokens: int, output_tokens: int, seconds: float)`
  - `@dataclass DayState(fecha: str, sesiones: list[SessionRecord], integrados: list[dict], necesita_humano: list[dict], abiertos: list[dict], tareas_hechas: int, planificador_usado: int, godot_hecho: bool, limite: str, pausa: str, trabajando_en: str, notas: list[str], eventos: list[str])`. `integrados` contiene `{"pr": int, "issue": int, "titulo": str, "resumen_usuario": str}`; `necesita_humano` contiene `{"issue": int, "titulo": str, "motivo": str}`.
  - `load_day(dir: Path, fecha: str) -> DayState`, `save_day(dir: Path, st: DayState) -> None` (escritura atómica: temporal + `os.replace`).
  - `in_window(now: datetime, cfg) -> bool`: `inicio <= now.time() < fin`. Solo se lanza una sesión dentro del horario; cada sesión queda acotada por `minutos_por_sesion`, así que nada sigue más allá de las 07:00 + 90 min.
  - `class RunLock(path: Path)`: gestor de contexto que usa `fcntl.flock` sin bloquear. `__enter__` lanza `AlreadyRunning` si otro proceso lo tiene.
  - `consecutive_needs_human(dir: Path, today: str) -> int`: recorre los días hacia atrás contando el final de la racha.

`agy usage` imprime líneas separadas por tabuladores (verificado):

```text
Gemini Models	Weekly Limit Remaining	99%	2026-12-27T00:39:43Z
Gemini Models	Five Hour Limit Remaining	100%	2026-12-20T22:25:33Z
Claude and GPT models	Weekly Limit Remaining	30%	2026-12-26T13:42:30Z
Claude and GPT models	Five Hour Limit Remaining	100%
```

- [ ] **Step 1: Write the failing tests**
  - `test_parse_usage_takes_min`: con la salida de arriba → `{"gemini": 99, "claude": 30}`.
  - `test_reserve_blocks_claude_pool`: revisor `claude-opus-5-5-high` con `usage={"gemini":99,"claude":30}` y `reserva_agy_claude=40` → `(False, …)`. El motivo contiene `30` y `40`.
  - `test_pick_role_falls_back_to_subscription`: revisor con claude al 30 % y `subs_used_today=0` → devuelve la alternativa `motor='claude'`. Con `subs_used_today=4` → `(None, motivo)`, y el motivo menciona la suscripción.
  - `test_pick_role_never_gemini_for_decisions`: con claude al 0 % y tope 0 → `None` (no hay ningún modelo `gemini-*`).
  - `test_usage_unreadable_blocks`: `read_agy_usage` con `code=1` → `None`, y `can_launch` → `False`.
  - `test_window`: `in_window(05:30)` es True, `in_window(07:00)` es False, `in_window(01:59)` es False.
  - `test_day_roundtrip`: `save_day` y después `load_day` devuelven el mismo `DayState`. Un día inexistente devuelve un `DayState` vacío con esa fecha.
  - `test_lock_second_holder_fails`: con dos `RunLock` sobre el mismo archivo, el segundo lanza `AlreadyRunning`.
  - `test_consecutive_needs_human`: 2 issues ayer y 1 hoy (sin integrados en medio) → `3`. Si hay un integrado después del primero → `1`.
- [ ] **Step 2: Run** `… -k "quota or state"` → FAIL.
- [ ] **Step 3: Implement.** `eventos` guarda en orden cronológico `"integrado"` o `"humano"`. `consecutive_needs_human` cuenta los `"humano"` finales recorriendo los días hacia atrás.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(auto): quota reserves, day state, window and run lock`

### Task 4: GitHub (`gh`)

**Files:**
- Create: `auto/orbit_auto/gh.py`, `auto/tests/test_gh.py`

**Interfaces:**
- Consumes: `Runner`
- Produces (todas reciben `runner` y `repo: str` y lanzan `GhError(msg)` si `code != 0`):
  - `@dataclass Issue(number: int, title: str, body: str, labels: list[str])`
  - `list_auto_issues(runner, repo) -> list[Issue]`: abiertos con la etiqueta `auto` y sin `necesita-humano`, en orden de número ascendente (`gh issue list --label auto --state open --json number,title,body,labels --limit 200`).
  - `deps_of(issue: Issue) -> list[int]`: números de la línea `Depende de: #12, #13`. Sin línea → `[]`.
  - `next_ready(issues, runner, repo) -> Issue | None`: el primero cuyas dependencias estén todas cerradas (`gh issue view N --json state`).
  - `create_issue(runner, repo, title, body, labels) -> int`
  - `open_pr(runner, repo, branch, title, body) -> int`: `gh pr create --base develop --head <branch>`; el número se saca de la URL.
  - `wait_checks(runner, repo, pr, timeout_min=60) -> bool`: `gh pr checks <pr> --watch --fail-fast`; con `code == 0` → True.
  - `pr_diff(runner, repo, pr) -> str`
  - `merge_pr(runner, repo, pr) -> None`: `gh pr merge <pr> --merge --delete-branch`. Antes de implementar, comprueba en el historial de `develop` que los PRs anteriores (#15, #16) se integraron con commit de merge; si no, usa el mismo método que ellos.
  - `add_labels(runner, repo, number, labels)`, `comment(runner, repo, number, text)`
  - `paused(runner, repo) -> str`: `""` si no hay pausa. Si no, el motivo: existe `auto/PAUSA` en `origin/develop` (`gh api repos/{repo}/contents/auto/PAUSA?ref=develop`; un 404 significa que no) o hay un issue abierto con la etiqueta `pausa`.
  - `unpromoted_count(runner, repo) -> int`: commits de `develop` que no están en `stage` (`gh api repos/{repo}/compare/stage...develop` → `ahead_by`).
  - `ensure_labels(runner, repo)`: crea las 4 etiquetas si faltan (`gh label create … --force`).

- [ ] **Step 1: Write the failing tests**
  - `test_deps_parsing`: el cuerpo `"x\nDepende de: #3, #7\ny"` → `[3, 7]`; un cuerpo sin esa línea → `[]`.
  - `test_next_ready_skips_blocked`: los issues #5 (depende de #4, abierto) y #6 (sin dependencias) → devuelve #6.
  - `test_open_pr_parses_number`: stdout `https://github.com/o/r/pull/42\n` → `42`. El comando contiene `--base` seguido de `develop`.
  - `test_wait_checks_false_on_failure`: `code=1` → False.
  - `test_paused_by_file_and_by_label`: si la API de contenidos devuelve 0 → el motivo contiene `auto/PAUSA`. Si da 404 y la lista de issues `pausa` no está vacía → el motivo contiene `pausa`. Si da 404 y la lista está vacía → `""`.
  - `test_gh_error_raises`: `code=1, stderr="HTTP 401"` en `list_auto_issues` → `GhError` cuyo mensaje contiene `401`.
- [ ] **Step 2: Run** `… -k gh` → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(auto): GitHub operations through gh`

### Task 5: Git: clon, worktrees, comprobaciones y push

**Files:**
- Create: `auto/orbit_auto/git_ops.py`, `auto/tests/test_git_ops.py`

**Interfaces:**
- Consumes: `Runner` (el real, con git real en los tests)
- Produces:
  - `ensure_clone(runner, clon: Path, url: str) -> None`: si falta, `git clone`; si existe, `git fetch --prune origin`.
  - `new_worktree(runner, clon, branch: str, base="origin/develop") -> Path`: crea `clon/.worktrees/<branch con / → ->` con `git worktree add -B <branch> <ruta> <base>`. Si la ruta existe, la borra antes con `git worktree remove --force`.
  - `remove_worktree(runner, clon, path) -> None`
  - `has_new_commits(runner, wt: Path, base="origin/develop") -> bool`
  - `slugify(title: str) -> str`: minúsculas, ASCII sin tildes (`unicodedata`), `[a-z0-9-]`, como mucho 40 caracteres.
  - `@dataclass CheckResult(ok: bool, failed_step: str, tail: str)`: `tail` son las últimas 150 líneas de la salida del paso que falló.
  - `run_checks(runner, wt) -> CheckResult`: los 3 comandos de Global Constraints en orden; se para en el primero que falla.
  - `push(runner, wt, branch) -> None`: `git push -u origin <branch>`. Rechaza con `ValueError` las ramas `main`, `stage` y `develop`.

- [ ] **Step 1: Write the failing tests** (cada test monta un repo "origin" bare en un tmpdir con un commit en `develop` y un clon)
  - `test_new_worktree_from_develop`: el worktree existe, la rama es la indicada y `has_new_commits` es False. Tras un commit en el worktree, es True.
  - `test_new_worktree_replaces_stale`: crear dos veces el mismo worktree no falla.
  - `test_slugify`: `"Cámaras: seguir al jugador (F6)"` → `"camaras-seguir-al-jugador-f6"`.
  - `test_push_refuses_protected`: `push(…, "main")` lanza `ValueError`.
  - `test_run_checks_stops_at_first_failure`: con un FakeRunner donde fmt da 0 y clippy da 1 (`stderr` de 200 líneas) → `ok False`, `failed_step == "clippy"`, y `tail` tiene 150 líneas. No se ejecuta `cargo test`.
- [ ] **Step 2: Run** `… -k git_ops` → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(auto): clone, worktrees, checks and guarded push`

### Task 6: Prompts y esquemas de salida

**Files:**
- Create: `auto/prompts/{planificador,godot,trabajador,correccion,revisor}.md`, `auto/prompts/schemas/{planificador,trabajador,revisor}.json`
- Modify: `auto/orbit_auto/engine.py` (añadir `render_prompt`)
- Test: `auto/tests/test_engine.py`

**Interfaces:**
- Produces:
  - `render_prompt(name: str, **values: str) -> str`: lee `auto/prompts/<name>.md` y sustituye `{clave}`. Lanza `KeyError` si falta un valor que usa la plantilla.
  - Esquemas (JSON Schema, `additionalProperties: false`):
    - `planificador.json`: `{"funcionalidad": str, "diseno": str (ruta), "plan": str (ruta), "issues": [{"titulo": str, "cuerpo": str, "depende_de": [int índice 0-based en esta lista]}]}`. Los issues van en el orden del plan.
    - `trabajador.json`: `{"hecho": bool, "resumen_usuario": str (una frase en español, en forma de tú, sin jerga, de lo que puede hacer ahora una persona en Studio o un agente por MCP), "notas": str}`
    - `revisor.json`: `{"veredicto": "aprobado"|"cambios", "problemas": [str]}`

Contenido obligatorio de cada plantilla (el implementador escribe el texto):
- **Todas:** leer `CLAUDE.md` y la sección 1 de `docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md`. Trabajar solo dentro del directorio actual. No hacer push, no usar `gh` y no tocar `main` ni `stage`.
- **planificador** `{roadmap}`, `{hechas}`, `{en_curso}`: elegir la siguiente funcionalidad según la sección 3 de la hoja de ruta, saltándose las de `{hechas}` y `{en_curso}`. Si ya tiene diseño o plan en `docs/superpowers/`, reutilizarlo. Escribir el diseño y el plan con el formato de los existentes, en español. Partirlo en issues que quepan en un PR de menos de 90 minutos de trabajo, cada uno con criterios de aceptación y archivos afectados. Hacer commit de los documentos.
- **godot** `{roadmap}`: comparar la hoja de ruta con las funcionalidades de Godot 4 y añadir a la sección que toque lo que falte, con el mismo formato. Regla: portar algoritmos pequeños con licencia MIT y aviso, nunca subsistemas. Hacer commit.
- **trabajador** `{issue_numero}`, `{issue_titulo}`, `{issue_cuerpo}`: TDD. Pasar las 3 comprobaciones antes de terminar. Commits convencionales (`feat(core): …`) que terminen con la línea `Refs #{issue_numero}`.
- **correccion** `{problemas}`: arreglar exactamente esa lista (fallos de comprobación o de revisión) en el worktree y hacer commit.
- **revisor** `{issue_cuerpo}`, `{diff}`: comprobar los criterios de aceptación del issue, las reglas de `CLAUDE.md` (DSL completo, serializador canónico, parches atómicos, determinismo, Studio sin tocar `World`, claves por `KeyStore`, textos de Studio en español) y que haya tests. Solo `cambios` por fallos reales, no por gustos.

- [ ] **Step 1: Write the failing tests**
  - `test_render_prompt_fills_values`: `render_prompt("trabajador", issue_numero="7", issue_titulo="t", issue_cuerpo="c")` contiene `Refs #7` y `CLAUDE.md`, y no le quedan `{` sin sustituir de marcadores conocidos.
  - `test_render_prompt_missing_value`: sin `issue_cuerpo` → `KeyError`.
  - `test_schemas_are_valid_json`: los 3 archivos cargan con `json.load` y tienen `"type": "object"`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** las plantillas, los esquemas y `render_prompt`. **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(auto): role prompts and output schemas`

### Task 7: El día completo (`pipeline`)

**Files:**
- Create: `auto/orbit_auto/pipeline.py`, `auto/tests/test_pipeline.py`

**Interfaces:**
- Consumes: todo lo anterior.
- Produces:
  - `run_day(cfg: Config, runner: Runner, now: Callable[[], datetime], engine=run_session) -> DayState`
  - `ROADMAP_PATH = "docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md"`
  - Toda sesión elegida por `pick_role` se lanza con `allow_claude=True`: el tope de la suscripción ya lo controló `pick_role`.

Algoritmo (el orden importa):

```text
con RunLock(estado/orbit-auto.lock):
  st = load_day(hoy)
  si no in_window(now): nota "fuera de horario"; guardar; salir
  ensure_labels; ensure_clone
  motivo = paused() → si hay: st.pausa = motivo; informes; salir
  si consecutive_needs_human >= 3: crear issue "pausa" con explicación; st.pausa; informes; salir
  si es domingo y no se hizo hoy: sesión godot (`pick_role(planificador)`) → PR docs → revisar/merge (igual que abajo)
  mientras in_window(now) y st.tareas_hechas < tareas_por_dia:
    issues = list_auto_issues
    si no hay listos y st.planificador_usado < planificador_por_dia:
        planificar() → crea issues con "Depende de: #n" traducido de índices y etiqueta auto
        continue
    issue = next_ready(...) o salir del bucle
    pick_role(trabajador) → si None: st.limite = motivo; salir del bucle
    procesar(issue)   # ver abajo
    write_estado tras cada paso (Task 8)
  escribir diario y semanal (Task 8); guardar
```

`procesar(issue)`, con como mucho 2 intentos en total por issue y día:
1. `new_worktree(feature/auto-<n>-<slug>)`. Sesión `trabajador` con esquema. Si `limit_hit`, guardar `st.limite` y parar el día.
2. Sin commits nuevos → fallo. `run_checks`; si falla → sesión `correccion` con `tail` y volver a comprobar. Si falla otra vez → fallo.
3. `push`, `open_pr` (cuerpo con `Closes #n` y `resumen_usuario`), `wait_checks`. Si fallan → `correccion` con el log de `gh run view --log-failed`, que trae Windows y macOS, push, y esperar otra vez.
4. `pick_role(revisor)`. Si devuelve None, el PR queda abierto con la CI en verde, se guarda en `st.abiertos` con el motivo "esperando revisión de Claude" y se pasa al siguiente issue. Al empezar cada noche, **antes** de tomar issues nuevos, se revisan los PRs `auto` abiertos con la CI en verde (`gh pr list --label auto --state open`). Si la sesión usa la suscripción, `st.sesiones_suscripcion += 1`. Sesión `revisor` con `pr_diff`. (Para que el PR lleve la etiqueta, `open_pr` añade `--label auto`.) Si devuelve `cambios` → `correccion` con `problemas`, push, esperar CI y revisar una vez más.
5. Aprobado y CI verde → `merge_pr`; `st.integrados` += …; evento `"integrado"`; `tareas_hechas += 1`.
6. Cualquier fallo que agote los intentos → `add_labels(necesita-humano)`, un comentario en el issue con el motivo en español, `st.necesita_humano` += …, evento `"humano"`.
7. Siempre: `remove_worktree`. Cada sesión deja un `SessionRecord` en `st.sesiones`.

`planificar()`: `pick_role(planificador)` (si None, nota y no se planifica); worktree `feature/auto-plan-<fecha>` y sesión `planificador` con `{roadmap}` (el archivo), `{hechas}` (títulos de los issues `auto` cerrados y nombres de las especificaciones existentes) y `{en_curso}` (títulos de los PRs abiertos). Con commits → `run_checks` no aplica (solo documentos); se hace push, PR, revisión y merge como en los pasos 4 y 5. Los issues se crean **después** del merge del PR de documentos, en orden, con el número real de cada dependencia.

- [ ] **Step 1: Write the failing tests** (engine falso inyectado que devuelve `SessionResult` con guion y hace commits reales en el worktree; FakeRunner para `gh` y `agy usage`; git real)
  - `test_happy_path_merges_one_issue`: un issue listo, el trabajador hace un commit, las comprobaciones dan 0, CI verde y revisor `aprobado` → se llama a `gh pr merge`; `st.integrados[0]["resumen_usuario"]` es el del trabajador; `tareas_hechas == 1`.
  - `test_review_changes_then_approved`: el revisor dice `cambios` y luego `aprobado` → se lanza una sesión `correccion` y se hace merge.
  - `test_two_failures_mark_needs_human`: las comprobaciones fallan dos veces → `gh issue edit … --add-label necesita-humano`, un comentario y nunca `pr merge`.
  - `test_limit_hit_stops_day`: el trabajador devuelve `limit_hit` → no se lanzan más sesiones y `st.limite` no está vacío.
  - `test_outside_window_does_nothing`: `now` a las 09:00 → ninguna llamada a `gh` ni a `agy`; queda la nota `fuera de horario`.
  - `test_pause_file_stops`: `paused` devuelve el motivo → ninguna sesión y `st.pausa` relleno.
  - `test_planner_creates_issues_with_real_numbers`: sin issues, el planificador devuelve 2 issues y el segundo `depende_de: [0]`. Tras el merge del PR de documentos, el segundo `gh issue create` lleva `Depende de: #<número del primero>`.
  - `test_respects_tareas_por_dia`: con 5 issues listos y `tareas_por_dia = 3` → exactamente 3 merges.
  - `test_sunday_runs_godot_once`: un domingo con `godot_hecho=False` → una sesión con la plantilla `godot` y `godot_hecho=True`. Una segunda llamada ese mismo día no la repite.
  - `test_reviewer_uses_subscription_when_agy_claude_low`: `agy usage` con claude al 30 % → la sesión del revisor se lanza con `motor='claude'`, `modelo='opus'`, y `st.sesiones_suscripcion == 1`.
  - `test_no_claude_leaves_pr_waiting`: claude al 30 % y tope 0 → no hay `pr merge`; el PR está en `st.abiertos` con `esperando revisión`. La noche siguiente (con cuota) se revisa y se fusiona antes de tomar issues nuevos.
  - `test_planner_skipped_without_claude`: sin issues y sin Claude disponible → ninguna sesión de planificador, y queda una nota que lo explica.
- [ ] **Step 2: Run** `… -k pipeline` → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(auto): daily pipeline with review, retries and merge`

### Task 8: Informes (`estado.md`, diario y semanal) y CLI

**Files:**
- Create: `auto/orbit_auto/reports.py`, `auto/orbit_auto/__main__.py`, `auto/tests/test_reports.py`
- Modify: `auto/orbit_auto/pipeline.py` (llamar a los informes)

**Interfaces:**
- Consumes: `DayState`, `Config`, `unpromoted_count`
- Produces:
  - `write_estado(cfg, st: DayState, now: datetime, proximo: str) -> Path`
  - `write_diario(cfg, st) -> Path` → `informes/diario/<fecha>.md`
  - `write_semanal(cfg, hoy: str, roadmap_progress: str) -> Path`: une los últimos 7 `DayState` guardados.
  - `roadmap_progress(clon: Path, issues_cerrados: list[str]) -> str`, por ejemplo `"Fase A: 5 de 8 · Fase B: 1 de 9 · Fase C: 0 de 8"`. Lee las líneas `### F<n>.` de la hoja de ruta y las fases de su sección 3. Una funcionalidad cuenta como hecha si existe su PR integrado (título que contiene `(F<n>)`) en `develop`.
  - CLI: `python3 -m orbit_auto run` → `run_day`. `python3 -m orbit_auto informes` → regenera el diario y el semanal de hoy sin IA. `python3 -m orbit_auto estado` → imprime `estado.md`. `python3 -m orbit_auto prueba-modelos <issue> <modelo>...` (Task 10).

Formato fijo del diario (texto plano con emojis que Telegram muestra bien; sin Markdown que haga falta interpretar):

```text
🛰 Orbit Engine · resumen del 2026-12-21

✅ Integrado en develop (2)
• #31 Cámaras que siguen al jugador — Ahora puedes hacer que la cámara siga a un personaje.
…
⚠️ Necesita tu ayuda (1)
• #33 Zoom con la rueda — No pasó las pruebas en Windows después de 2 intentos.
⏭ Mañana: #34 Sacudida de cámara
📊 Consumo: 7 sesiones · 412 turnos · 1,9 M tokens · Gemini 81 % libre · Claude 28 % libre
📦 develop tiene 6 cambios sin pasar a stage: revísalos cuando puedas.
```

Si `st.limite`, `st.pausa` o no hubo sesiones, sale una línea que lo explica (por ejemplo: "😴 Esta noche no se trabajó: el PC estaba apagado o fuera de horario."). `estado.md` empieza por "🔧 Trabajando en #n …" o "💤 En espera hasta las 02:00", seguido de `Hoy: X de Y tareas`, la cuota, la pausa, los últimos integrados, los que necesitan ayuda y el siguiente. El semanal lleva los totales de 7 días, la lista de integrados y `roadmap_progress`.

- [ ] **Step 1: Write the failing tests**
  - `test_diario_lists_merged_and_help`: un `DayState` con 2 integrados y 1 humano → el texto contiene `Integrado en develop (2)`, los dos `resumen_usuario` y `Necesita tu ayuda (1)`.
  - `test_diario_explains_empty_night`: un `DayState` vacío → contiene `no se trabajó`.
  - `test_diario_warns_unpromoted`: `unpromoted=6` y `max_sin_promocionar=5` → contiene `6 cambios sin pasar a stage`. Con `unpromoted=3` no aparece.
  - `test_semanal_sums_seven_days`: con 8 días guardados, solo suma los últimos 7, en sesiones y en integrados.
  - `test_estado_working`: con `trabajando_en="#31 Cámaras"` → empieza por `🔧 Trabajando en #31`.
  - `test_roadmap_progress`: con una hoja de ruta mínima en un tmpdir (fases A: F1, F2; B: F9) y un PR integrado `(F2)` → `"Fase A: 1 de 2 · Fase B: 0 de 1"`.
  - `test_diario_published_as_issue`: `publish_diario(cfg, runner, st)` llama a `gh issue create` con `--label resumen-diario` y el título `Resumen del <fecha>`; el cuerpo es el texto del diario.
- [ ] **Step 2: Run** `… -k reports` → FAIL. **Step 3: Implement**, y en `pipeline.run_day` llama a `write_estado` tras cada cambio de `trabajando_en` y, al final, a `write_diario`, `write_semanal` y `publish_diario(cfg, runner, st) -> None` (la copia de respaldo en GitHub del diseño 4.5; si `gh` falla, solo se añade una nota). **Step 4: Run** todos → PASS.
- [ ] **Step 5: Commit** `feat(auto): daily, weekly and status reports`

### Task 9: Bot de Telegram en JobOps

Proyecto aparte, sin git: `~/Descargas/Home Test/jobops-n8n`. Antes de tocar nada, copia de seguridad: `cp -a src workflows scripts docker-compose.yml /tmp/jobops-backup-$(date +%s)/`.

**Files:**
- Modify: `scripts/setup.sh`, `docker-compose.yml`, `src/build.mjs`, `src/code.mjs`, `README.md`
- Create (generado): `workflows/orbit-informes.json`

**Interfaces:**
- Consumes: los archivos de la Task 8 en `~/.local/state/orbit-auto/informes/`
- Produces: el workflow `OrbitInformes001` "Orbit – Informes" y las rutas `orbit-status` y `orbit-semanal` del Router.

- [ ] **Step 1: Medir los gastos antes.** `docker compose exec -T n8n n8n export:workflow --id=JobOpsTelegram01 --output=/tmp/tg-antes.json` y luego, dentro del contenedor, contar con `node -e` los gastos en `staticData` (la clave que usa `GASTOS` en `src/code.mjs`, línea ~781). Anota el número.
- [ ] **Step 2: Conservar `staticData` en `setup.sh`.** Antes de `import:workflow`, exporta cada workflow existente y, en una copia temporal de `/workflows` dentro del contenedor, inyecta su `staticData` en el JSON generado con el mismo `id`. Importa desde esa copia. Así cualquier reimportación futura conserva los gastos y el estado de la búsqueda.
- [ ] **Step 3: Montar la carpeta.** En `docker-compose.yml`, servicio `n8n`, añade `- ${HOME}/.local/state/orbit-auto/informes:/home/node/.n8n-files/orbit:ro`. Crea la carpeta en el host si no existe (lo hace también `auto/instalar.sh`).
- [ ] **Step 4: Router.** En `ROUTER` (`src/code.mjs`), después de `/buscar`: `/status` → `[{json:{route:'orbit-status', chatId}}]`; `/semanal` → `route:'orbit-semanal'`. En `HELP` añade el bloque `'Orbit Engine:'`, `'/status  qué está haciendo el desarrollo automático'`, `'/semanal  resumen de los últimos 7 días'`.
- [ ] **Step 5: Workflow "Orbit – Informes"** en `build.mjs` (`IDS.orbit = 'OrbitInformes001'`), con dos entradas:
  - `scheduleTrigger` a las 08:00, zona `TZ` → Code "Elegir diario", que pone `archivo = /home/node/.n8n-files/orbit/diario/<hoy AAAA-MM-DD>.md` y `chatId = $env.TELEGRAM_ALLOWED_CHAT_ID`.
  - `subTrigger` (desde el Router, con `route` y `chatId`) → Code "Elegir informe": `orbit-status` usa `estado.md` y `orbit-semanal` usa `semanal.md`.
  - Ambas ramas → `readFiles` (con `alwaysOutputData`) → `extractText` → Code `ORBIT_CHUNKS`. Si no hay archivo, manda "😴 Todavía no hay informe: el desarrollo automático no ha trabajado hoy (¿el PC estaba apagado?)". Escapa `& < >` para HTML y parte en trozos de ≤ 4000 caracteres, cortando en saltos de línea → `tg` (el helper existente, `parse_mode: 'HTML'`), un mensaje por trozo.
  - En "JobOps – Telegram", dos `if` sobre `route` (`orbit-status` y `orbit-semanal`) → `executeWorkflow` a `OrbitInformes001`, igual que "Lanzar búsqueda".
  - Añade `OrbitInformes001` a la lista de `publish:workflow` de `setup.sh`.
- [ ] **Step 6: Test del troceo** en `src/code.mjs`: exporta la función pura `chunkTelegram(text, max=4000)`. Ejecútala con `node -e`: un texto de 9000 caracteres con `<b>&_` da 3 trozos, cada uno de ≤ 4000, con `&lt;`, `&amp;` y `_` sin cambiar.
- [ ] **Step 7: Generar e importar.** `node src/build.mjs && docker compose up -d && ./scripts/setup.sh`.
- [ ] **Step 8: Verificar los gastos después.** Repite el Step 1: el número de gastos tiene que ser **el mismo**. Si no, restaura con `n8n import:workflow --input=/tmp/tg-antes.json` y arregla el Step 2 antes de seguir.
- [ ] **Step 9: Verificar en Telegram.** Escribe un `estado.md` y un `semanal.md` de prueba en la carpeta de informes. Comprueba que `/status` y `/semanal` responden con su contenido y que `/gastos` sigue mostrando lo mismo. Para comprobar las 08:00, ejecuta el workflow a mano desde el editor de n8n.
- [ ] **Step 10: README** de JobOps: añade la sección "Orbit Engine" con los dos comandos, el resumen de las 08:00 y la carpeta montada.

### Task 10: Instalación, systemd, reglas del repo, CI y prueba de modelos

**Files:**
- Create: `auto/instalar.sh`, `auto/systemd/orbit-auto.service`, `auto/systemd/orbit-auto.timer`, `auto/README.md`
- Modify: `CLAUDE.md`, `CONTRIBUTING.md`, `.github/workflows/build.yml`, `.gitignore` (si hace falta, para `auto/**/__pycache__`)

- [ ] **Step 1: systemd.** `orbit-auto.timer`: `OnCalendar=*-*-* 02:00:00`, `Persistent=false` (las noches perdidas no se recuperan). `orbit-auto.service`: `Type=oneshot`, `WorkingDirectory=%h/.local/share/orbit-auto/repo/auto`, `ExecStart=/usr/bin/python3 -m orbit_auto run`, `TimeoutStartSec=6h`, y `Environment=PATH=%h/.local/bin:%h/.cargo/bin:/usr/local/bin:/usr/bin`.
- [ ] **Step 2: `instalar.sh`** (idempotente, mensajes en español): comprueba que existan `git`, `gh` (con sesión iniciada: `gh auth status`), `agy`, `cargo` y `python3 >= 3.11`. Clona en `~/.local/share/orbit-auto/repo`. Si falta `~/.config/orbit-auto/config.toml`, copia `config.ejemplo.toml`. Crea las carpetas de estado e informes. Ejecuta `python3 -m orbit_auto` con un subcomando `etiquetas` que llama a `ensure_labels` (añádelo a la CLI). Instala y habilita el timer (`systemctl --user enable --now orbit-auto.timer`) y ejecuta `loginctl enable-linger $USER` para que corra sin sesión abierta. Al final muestra cómo pausar.
- [ ] **Step 3: `auto/README.md`** en español: qué hace, instalar, cambiar el presupuesto, pausar y reanudar, ver lo que hace (`journalctl --user -u orbit-auto`), comandos de Telegram y qué hacer con un issue `necesita-humano`.
- [ ] **Step 4: Reglas del repo.** En `CLAUDE.md` (Git workflow) y en `CONTRIBUTING.md`, la frase sobre que los merges necesitan el OK del dueño pasa a: "Merging and promotions need the repository owner's OK, except the automatic merges into `develop` made by `auto/` (see `auto/README.md`); `stage` and `main` always need it." Añade a la tabla de `CLAUDE.md` una fila para `auto/`.
- [ ] **Step 5: CI.** En `.github/workflows/build.yml`: `push.branches` pasa a `[main, stage]`. Añade un paso, solo en `ubuntu-latest`, que ejecuta `python3 -m unittest discover -s auto/tests -t auto`.
- [ ] **Step 6: Verificación completa.** `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && python3 -m unittest discover -s auto/tests -t auto` → todo en verde.
- [ ] **Step 7: Prueba de modelos.** Implementa `prueba-modelos <issue> <modelo>...`: por cada modelo crea un worktree, lanza la sesión `trabajador` sobre ese issue **sin push ni PR**, ejecuta `run_checks` y escribe en `informes/prueba-modelos.md` una tabla: modelo, comprobaciones (✅/❌ y el paso que falló), turnos, minutos y tokens. Crea un issue de prueba pequeño y real (por ejemplo, una sonda o un mensaje de error del DSL que falte) y ejecuta la prueba con los niveles más altos de `agy models` (`gemini-4-neon-xhigh`, `gemini-helium-xhigh`, `gemini-4-hydrogen-xhigh`, `gemini-4-carbon-high`). Pon los ganadores en `config.ejemplo.toml` (`[planificador]` y `[trabajador]`) y en la configuración local. La tabla incluye también los tokens de entrada de una sesión casi vacía (`agy -p "ok"`, unos 14.800 el 2026-12-20): es la carga fija por sesión que pide el diseño 4.3.
- [ ] **Step 8: Primera noche en seco.** `python3 -m orbit_auto run` a mano con `horario` ampliado temporalmente y `tareas_por_dia = 1`. Comprueba que se integra 1 PR en `develop` y que `/status` y el diario lo muestran. Restaura el horario.
- [ ] **Step 9: Commit** `feat(auto): installer, systemd timer, repo rules and CI` y abre el PR de `feature/desarrollo-automatico` hacia `develop`.
