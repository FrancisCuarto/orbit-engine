"""AI engine adapters for running non-interactive agy and claude sessions."""

from __future__ import annotations

from dataclasses import dataclass
import json
from pathlib import Path
import os
import re
import shutil
import subprocess
import tempfile

from orbit_auto.config import RoleConfig
from orbit_auto.runner import CmdResult, Runner

PROMPTS_DIR = Path(__file__).resolve().parent.parent / "prompts"

_PLACEHOLDER = re.compile(r"\{([a-z_]+)\}")


def render_prompt(name: str, **values: str) -> str:
    """Fill a role template from auto/prompts/<name>.md in a single pass.

    Placeholders are ``{lowercase_name}``. Substituted values are never re-expanded,
    so diffs or code containing braces pass through unchanged. A placeholder with no
    value raises KeyError.
    """
    template = (PROMPTS_DIR / f"{name}.md").read_text(encoding="utf-8")

    def _sub(match: re.Match[str]) -> str:
        key = match.group(1)
        if key not in values:
            raise KeyError(key)
        return str(values[key])

    return _PLACEHOLDER.sub(_sub, template)


LIMIT_PATTERNS: tuple[str, ...] = (
    "quota",
    "rate limit",
    "usage limit",
    "limit reached",
    "resource_exhausted",
    "too many requests",
)

_EFFORT_SUFFIXES: tuple[str, ...] = (
    "-low",
    "-medium",
    "-high",
    "-xhigh",
    "-max",
)

_DEFAULT_CLAUDE_MAX_TURNS = 80


@dataclass
class SessionResult:
    """Normalized outcome of an AI engine session."""

    ok: bool
    limit_hit: bool
    text: str
    data: dict | None
    turns: int
    input_tokens: int
    output_tokens: int
    seconds: float
    error: str


def _model_has_effort_suffix(model: str) -> bool:
    return model.lower().endswith(_EFFORT_SUFFIXES)


def _has_limit_pattern(*texts: str) -> bool:
    combined = "\n".join(text for text in texts if text).lower()
    return any(pattern in combined for pattern in LIMIT_PATTERNS)


def _as_str(value: object) -> str:
    if value is None:
        return ""
    if isinstance(value, str):
        return value
    return str(value)


def _safe_int(value: object) -> int:
    if isinstance(value, bool):
        return 0
    if isinstance(value, int):
        return value
    if isinstance(value, float):
        return int(value)
    return 0


def _safe_float(value: object) -> float:
    if isinstance(value, bool):
        return 0.0
    if isinstance(value, (int, float)):
        return float(value)
    return 0.0


def _extract_json_dict(text: str) -> dict | None:
    stripped = text.strip()
    if not stripped:
        return None
    try:
        parsed = json.loads(stripped)
        if isinstance(parsed, dict):
            return parsed
    except json.JSONDecodeError:
        pass

    decoder = json.JSONDecoder()
    last_dict: dict | None = None
    pos = 0
    while True:
        start = text.find("{", pos)
        if start == -1:
            break
        try:
            obj, end = decoder.raw_decode(text, start)
        except json.JSONDecodeError:
            pos = start + 1
            continue
        if isinstance(obj, dict):
            last_dict = obj
        pos = end
    return last_dict


_STRIPPED_ENV = ("GH_TOKEN", "GITHUB_TOKEN", "GH_ENTERPRISE_TOKEN", "GITHUB_ENTERPRISE_TOKEN",
                 "SSH_AUTH_SOCK")


def _git_identity(key: str, fallback: str) -> str:
    try:
        out = subprocess.run(["git", "config", "--global", key], capture_output=True,
                             text=True, timeout=10).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        out = ""
    return out or fallback


def sandbox_env(gh_config_dir: Path) -> dict[str, str]:
    """Environment for AI sessions: local git works, GitHub does not.

    No GitHub tokens, gh pointed at an empty config (not logged in), git without the global
    config (so no credential helper), no prompts and no ssh. Commits keep the owner's name.
    The orchestrator, which runs with the normal environment, is the only one that pushes.
    """
    env = {k: v for k, v in os.environ.items() if k not in _STRIPPED_ENV}
    name = _git_identity("user.name", "Orbit Engine auto")
    email = _git_identity("user.email", "auto@orbit-engine.invalid")
    env.update({
        "GH_CONFIG_DIR": str(gh_config_dir),
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_TERMINAL_PROMPT": "0",
        "GIT_ASKPASS": "false",
        "GIT_SSH_COMMAND": "false",
        "GIT_AUTHOR_NAME": name, "GIT_AUTHOR_EMAIL": email,
        "GIT_COMMITTER_NAME": name, "GIT_COMMITTER_EMAIL": email,
    })
    return env


def _build_agy_command(
    role: RoleConfig,
    prompt: str,
    timeout_min: int,
    schema_path: Path | None,
) -> list[str]:
    cmd = ["agy", "-p", prompt, "--model", role.modelo]
    if role.esfuerzo and not _model_has_effort_suffix(role.modelo):
        cmd.extend(["--effort", role.esfuerzo])
    cmd.extend(
        [
            "--output-format",
            "json",
            # accept-edits cannot run shell commands, and the implementer must run cargo and
            # git commit. The session runs with sandbox_env(): no GitHub credentials, so only
            # the orchestrator can push, open PRs and merge.
            "--dangerously-skip-permissions",
            "--print-timeout",
            f"{timeout_min}m",
            "--disable-slash-commands",
        ]
    )
    if schema_path is not None:
        cmd.extend(["--json-schema", str(schema_path)])
    return cmd


_CLAUDE_ALLOWED_TOOLS = " ".join(
    [
        "Read", "Edit", "Write", "Glob", "Grep",
        "Bash(cargo:*)",
        "Bash(git add:*)", "Bash(git commit:*)", "Bash(git status:*)",
        "Bash(git diff:*)", "Bash(git log:*)", "Bash(git show:*)",
        "Bash(ls:*)", "Bash(cat:*)",
    ]
)


def _build_claude_command(role: RoleConfig, prompt: str) -> list[str]:
    return [
        "claude",
        "-p",
        prompt,
        "--model",
        role.modelo,
        "--output-format",
        "json",
        "--max-turns",
        str(_DEFAULT_CLAUDE_MAX_TURNS),
        "--permission-mode",
        "acceptEdits",
        "--allowedTools",
        _CLAUDE_ALLOWED_TOOLS,
        "--strict-mcp-config",
    ]


def _parse_agy_payload(payload: dict, res: CmdResult) -> SessionResult:
    status = _as_str(payload.get("status"))
    text = _as_str(payload.get("response"))
    json_error = _as_str(payload.get("error")).strip()
    finished_reason = _as_str(payload.get("finished_reason")).strip()
    turns = _safe_int(payload.get("num_turns"))
    seconds = _safe_float(payload.get("duration_seconds"))
    usage = payload.get("usage")
    usage_dict = usage if isinstance(usage, dict) else {}
    input_tokens = _safe_int(usage_dict.get("input_tokens"))
    output_tokens = _safe_int(usage_dict.get("output_tokens"))

    ok = res.code == 0 and status == "SUCCESS"
    if ok:
        return SessionResult(
            ok=True,
            limit_hit=False,
            text=text,
            data=_extract_json_dict(text),
            turns=turns,
            input_tokens=input_tokens,
            output_tokens=output_tokens,
            seconds=seconds,
            error="",
        )

    parts: list[str] = []
    if json_error:
        parts.append(json_error)
    if finished_reason:
        parts.append(f"finished_reason={finished_reason}")
    if status and status != "SUCCESS":
        parts.append(f"status={status}")
    if text.strip():
        parts.append(text.strip())
    if res.stderr.strip():
        parts.append(res.stderr.strip())
    if not parts and res.code != 0:
        parts.append(f"código {res.code}")

    error = " | ".join(parts) if parts else "error desconocido de agy"
    limit_hit = _has_limit_pattern(text, json_error, finished_reason, res.stderr)
    return SessionResult(
        ok=False,
        limit_hit=limit_hit,
        text=text,
        data=None,
        turns=turns,
        input_tokens=input_tokens,
        output_tokens=output_tokens,
        seconds=seconds,
        error=error,
    )


def _parse_claude_payload(payload: dict, res: CmdResult) -> SessionResult:
    text = _as_str(payload.get("result"))
    is_error = bool(payload.get("is_error", False))
    json_error = _as_str(payload.get("error")).strip()
    turns = _safe_int(payload.get("num_turns"))
    if "duration_seconds" in payload:
        seconds = _safe_float(payload.get("duration_seconds"))
    elif "duration_ms" in payload:
        seconds = _safe_float(payload.get("duration_ms")) / 1000.0
    else:
        seconds = 0.0
    usage = payload.get("usage")
    usage_dict = usage if isinstance(usage, dict) else {}
    input_tokens = _safe_int(usage_dict.get("input_tokens"))
    output_tokens = _safe_int(usage_dict.get("output_tokens"))

    ok = res.code == 0 and not is_error
    if ok:
        return SessionResult(
            ok=True,
            limit_hit=False,
            text=text,
            data=_extract_json_dict(text),
            turns=turns,
            input_tokens=input_tokens,
            output_tokens=output_tokens,
            seconds=seconds,
            error="",
        )

    parts: list[str] = []
    if json_error:
        parts.append(json_error)
    if text.strip():
        parts.append(text.strip())
    if res.stderr.strip():
        parts.append(res.stderr.strip())
    if not parts and res.code != 0:
        parts.append(f"código {res.code}")

    error = " | ".join(parts) if parts else "error desconocido de claude"
    limit_hit = _has_limit_pattern(text, json_error, res.stderr)
    return SessionResult(
        ok=False,
        limit_hit=limit_hit,
        text=text,
        data=None,
        turns=turns,
        input_tokens=input_tokens,
        output_tokens=output_tokens,
        seconds=seconds,
        error=error,
    )


def _failure(error: str, *, limit_hit: bool = False, text: str = "") -> SessionResult:
    return SessionResult(
        ok=False,
        limit_hit=limit_hit,
        text=text,
        data=None,
        turns=0,
        input_tokens=0,
        output_tokens=0,
        seconds=0.0,
        error=error,
    )


def run_session(
    role: RoleConfig,
    prompt: str,
    cwd: Path,
    runner: Runner,
    timeout_min: int,
    schema_path: Path | None = None,
    allow_claude: bool = False,
) -> SessionResult:
    """Execute one agy or claude session and normalize its JSON output and errors."""
    if role.motor == "claude":
        if not allow_claude:
            return _failure("suscripción de Claude desactivada")
        if schema_path is not None:
            # claude -p has no --json-schema: put the required output format in the prompt.
            schema = Path(schema_path).read_text(encoding="utf-8")
            prompt = (f"{prompt}\n\nTermina tu respuesta con un único bloque JSON que cumpla "
                      f"exactamente este esquema (sin texto después):\n\n{schema}")
        cmd = _build_claude_command(role, prompt)
    elif role.motor == "agy":
        cmd = _build_agy_command(role, prompt, timeout_min, schema_path)
    else:
        return _failure(f"motor de IA desconocido: {role.motor}")

    gh_dir = Path(tempfile.mkdtemp(prefix="orbit-auto-gh-"))
    try:
        res = runner.run(cmd, cwd=cwd, timeout=timeout_min * 60 + 60, env=sandbox_env(gh_dir))
    except OSError as exc:
        return _failure(f"no se pudo ejecutar {role.motor}: {exc}")
    finally:
        shutil.rmtree(gh_dir, ignore_errors=True)

    if res.timed_out:
        return _failure(
            f"tiempo máximo de sesión agotado ({timeout_min} min)",
            text=res.stdout,
        )

    try:
        payload = json.loads(res.stdout)
    except json.JSONDecodeError:
        payload = None

    if not isinstance(payload, dict):
        detail = " | ".join(
            part for part in (res.stderr.strip(), res.stdout.strip()) if part
        )
        if detail:
            error = f"salida no válida de {role.motor} (código {res.code}): {detail}"
        else:
            error = f"salida vacía de {role.motor} (código {res.code})"
        return _failure(
            error,
            limit_hit=_has_limit_pattern(res.stdout, res.stderr),
            text=res.stdout,
        )

    if role.motor == "agy":
        return _parse_agy_payload(payload, res)
    return _parse_claude_payload(payload, res)
