"""GitHub CLI wrapper for issues, pull requests, checks, labels, and pause state."""

from __future__ import annotations

from collections.abc import Callable

from collections.abc import Iterable
from dataclasses import dataclass
import json
import re
import time

from orbit_auto.runner import CmdResult, Runner

_GH_TIMEOUT_SECONDS = 120
_DEPS_LINE_RE = re.compile(r"^\s*(?:\*\*)?depende\s+de(?:\*\*)?\s*:(.*)$", re.IGNORECASE)
_ISSUE_REF_RE = re.compile(r"#(\d+)")
_ISSUE_URL_RE = re.compile(r"/issues/(\d+)\b")
_PR_URL_RE = re.compile(r"/pull/(\d+)\b")

_REQUIRED_LABELS: tuple[tuple[str, str, str], ...] = (
    ("auto", "1D76DB", "Tarea gestionada por el desarrollo automático"),
    ("necesita-humano", "D93F0B", "Requiere intervención del dueño del repositorio"),
    ("pausa", "FBCA04", "Pausa el desarrollo automático mientras siga abierto"),
    ("resumen-diario", "0E8A16", "Resumen diario del desarrollo automático"),
)


class GhError(Exception):
    """Raised when a GitHub CLI command fails or returns unexpected output."""


@dataclass
class Issue:
    """Summary of an open GitHub issue tracked by the orchestrator."""

    number: int
    title: str
    body: str
    labels: list[str]


def _exec_gh(
    runner: Runner,
    args: list[str],
    timeout: float | None = _GH_TIMEOUT_SECONDS,
) -> CmdResult:
    try:
        return runner.run(args, timeout=timeout)
    except OSError as exc:
        raise GhError(f"no se pudo ejecutar gh: {exc}") from exc


def _raise_for_result(res: CmdResult, args: list[str]) -> None:
    if res.timed_out:
        cmd = " ".join(args[:3])
        raise GhError(f"tiempo agotado ejecutando {cmd}")
    if res.code != 0:
        detail = res.stderr.strip() or res.stdout.strip() or f"código {res.code}"
        raise GhError(f"gh falló (código {res.code}): {detail}")


def _run_gh(
    runner: Runner,
    args: list[str],
    timeout: float | None = _GH_TIMEOUT_SECONDS,
) -> CmdResult:
    res = _exec_gh(runner, args, timeout=timeout)
    _raise_for_result(res, args)
    return res


def _parse_json(stdout: str, context: str) -> object:
    try:
        return json.loads(stdout)
    except json.JSONDecodeError as exc:
        raise GhError(f"salida JSON no válida de gh ({context})") from exc


def _extract_label_names(raw_labels: object) -> list[str]:
    if not isinstance(raw_labels, list):
        return []
    names: list[str] = []
    for item in raw_labels:
        if isinstance(item, dict) and isinstance(item.get("name"), str):
            names.append(item["name"])
        elif isinstance(item, str):
            names.append(item)
    return names


def _is_not_found(res: CmdResult) -> bool:
    combined = f"{res.stderr}\n{res.stdout}"
    lowered = combined.lower()
    return "404" in combined or "not found" in lowered


def _parse_url_number(stdout: str, pattern: re.Pattern[str], kind: str) -> int:
    match = pattern.search(stdout)
    if not match:
        raise GhError(
            f"no se pudo obtener el número de {kind} en la salida de gh: {stdout.strip()!r}"
        )
    return int(match.group(1))


def list_auto_issues(runner: Runner, repo: str) -> list[Issue]:
    """List open 'auto' issues without 'necesita-humano', sorted by ascending number."""
    res = _run_gh(
        runner,
        [
            "gh",
            "issue",
            "list",
            "--author",
            "@me",
            "--label",
            "auto",
            "--state",
            "open",
            "--json",
            "number,title,body,labels",
            "--limit",
            "200",
            "--repo",
            repo,
        ],
    )
    payload = _parse_json(res.stdout, "issue list")
    if not isinstance(payload, list):
        raise GhError("se esperaba una lista de issues en la salida de gh")

    issues: list[Issue] = []
    for item in payload:
        if not isinstance(item, dict):
            continue
        raw_number = item.get("number")
        if isinstance(raw_number, bool) or not isinstance(raw_number, int):
            raise GhError("un issue devuelto por gh no tiene número válido")
        labels = _extract_label_names(item.get("labels"))
        if "necesita-humano" in labels:
            continue
        issues.append(
            Issue(
                number=raw_number,
                title=str(item.get("title") or ""),
                body=str(item.get("body") or ""),
                labels=labels,
            )
        )

    issues.sort(key=lambda issue: issue.number)
    return issues


def deps_of(issue: Issue) -> list[int]:
    """Extract dependency issue numbers from 'Depende de: #n, #m' lines."""
    deps: list[int] = []
    seen: set[int] = set()
    for line in issue.body.splitlines():
        match = _DEPS_LINE_RE.match(line)
        if not match:
            continue
        for ref in _ISSUE_REF_RE.findall(match.group(1)):
            number = int(ref)
            if number not in seen:
                seen.add(number)
                deps.append(number)
    return deps


def next_ready(
    issues: list[Issue],
    runner: Runner,
    repo: str,
) -> Issue | None:
    """Return the first issue whose dependencies are all closed, or None."""
    closed_cache: dict[int, bool] = {}

    for issue in issues:
        deps = deps_of(issue)
        ready = True
        for dep in deps:
            if dep not in closed_cache:
                res = _run_gh(
                    runner,
                    [
                        "gh",
                        "issue",
                        "view",
                        str(dep),
                        "--json",
                        "state",
                        "--repo",
                        repo,
                    ],
                )
                payload = _parse_json(res.stdout, f"issue view #{dep}")
                if not isinstance(payload, dict):
                    raise GhError(
                        f"se esperaba un objeto JSON al consultar el issue #{dep}"
                    )
                state = str(payload.get("state") or "").upper()
                closed_cache[dep] = state == "CLOSED"

            if not closed_cache[dep]:
                ready = False
                break

        if ready:
            return issue

    return None


def create_issue(
    runner: Runner,
    repo: str,
    title: str,
    body: str,
    labels: Iterable[str],
) -> int:
    """Create a GitHub issue with the given labels and return its number."""
    cmd = [
        "gh",
        "issue",
        "create",
        "--title",
        title,
        "--body",
        body,
    ]
    for label in labels:
        cmd.extend(["--label", label])
    cmd.extend(["--repo", repo])

    res = _run_gh(runner, cmd)
    return _parse_url_number(res.stdout, _ISSUE_URL_RE, "issue")


def open_pr(
    runner: Runner,
    repo: str,
    branch: str,
    title: str,
    body: str,
) -> int:
    """Open a pull request into develop labeled 'auto' and return its PR number."""
    res = _run_gh(
        runner,
        [
            "gh",
            "pr",
            "create",
            "--base",
            "develop",
            "--head",
            branch,
            "--title",
            title,
            "--body",
            body,
            "--label",
            "auto",
            "--repo",
            repo,
        ],
    )
    return _parse_url_number(res.stdout, _PR_URL_RE, "PR")


def wait_checks(
    runner: Runner,
    repo: str,
    pr: int,
    timeout_min: int = 60,
    sleep: Callable[[float], None] = time.sleep,
    appear_tries: int = 20,
) -> bool:
    """Wait for PR checks to finish and return True only if all succeed.

    Right after a push GitHub may not have registered the checks yet, and `--watch` would
    exit at once with "no checks reported". Wait for them to appear first.
    """
    for attempt in range(appear_tries):
        probe = _exec_gh(runner, ["gh", "pr", "checks", str(pr), "--repo", repo], timeout=120)
        if "no checks reported" not in (probe.stdout + probe.stderr).lower():
            break
        if attempt == appear_tries - 1:
            return False
        sleep(15)
    args = [
        "gh",
        "pr",
        "checks",
        str(pr),
        "--watch",
        "--fail-fast",
        "--repo",
        repo,
    ]
    res = _exec_gh(runner, args, timeout=timeout_min * 60)
    return res.code == 0 and not res.timed_out


def pr_diff(runner: Runner, repo: str, pr: int) -> str:
    """Return the unified diff of a pull request."""
    res = _run_gh(runner, ["gh", "pr", "diff", str(pr), "--repo", repo])
    return res.stdout


def merge_pr(runner: Runner, repo: str, pr: int) -> None:
    """Merge a pull request using squash merge (matching origin/develop history) and delete its branch."""
    _run_gh(
        runner,
        [
            "gh",
            "pr",
            "merge",
            str(pr),
            "--squash",
            "--delete-branch",
            "--repo",
            repo,
        ],
    )


def add_labels(
    runner: Runner,
    repo: str,
    number: int,
    labels: Iterable[str],
) -> None:
    """Add one or more labels to an issue or pull request."""
    label_list = list(labels)
    if not label_list:
        return
    cmd = ["gh", "issue", "edit", str(number)]
    for label in label_list:
        cmd.extend(["--add-label", label])
    cmd.extend(["--repo", repo])
    _run_gh(runner, cmd)


def close_issue(runner: Runner, repo: str, number: int, text: str) -> None:
    """Close an issue with a comment. Merging into develop does not close it ("Closes #n" only
    works on the default branch)."""
    _run_gh(runner, ["gh", "issue", "close", str(number), "--comment", text, "--repo", repo])


def comment(runner: Runner, repo: str, number: int, text: str) -> None:
    """Post a comment on an issue or pull request."""
    _run_gh(
        runner,
        [
            "gh",
            "issue",
            "comment",
            str(number),
            "--body",
            text,
            "--repo",
            repo,
        ],
    )


def paused(runner: Runner, repo: str) -> str:
    """Return a non-empty Spanish reason if automation is paused, else empty string."""
    file_args = ["gh", "api", f"repos/{repo}/contents/auto/PAUSA?ref=develop"]
    file_res = _exec_gh(runner, file_args)
    if file_res.timed_out:
        _raise_for_result(file_res, file_args)
    if file_res.code == 0:
        return "pausa activada por el archivo auto/PAUSA en develop"
    if not _is_not_found(file_res):
        _raise_for_result(file_res, file_args)

    issues_res = _run_gh(
        runner,
        [
            "gh",
            "issue",
            "list",
            "--author",
            "@me",
            "--label",
            "pausa",
            "--state",
            "open",
            "--json",
            "number,title",
            "--limit",
            "10",
            "--repo",
            repo,
        ],
    )
    payload = _parse_json(issues_res.stdout, "issue list pausa")
    if not isinstance(payload, list):
        raise GhError("se esperaba una lista de issues de pausa en la salida de gh")
    if not payload:
        return ""

    first = payload[0]
    if isinstance(first, dict) and first.get("number") is not None:
        title = str(first.get("title") or "").strip()
        if title:
            return f"pausa activada por el issue #{first['number']} ({title}) con etiqueta pausa"
        return f"pausa activada por el issue #{first['number']} con etiqueta pausa"
    return "pausa activada por un issue abierto con etiqueta pausa"


def unpromoted_count(runner: Runner, repo: str) -> int:
    """Return how many commits develop is ahead of stage."""
    res = _run_gh(
        runner,
        ["gh", "api", f"repos/{repo}/compare/stage...develop"],
    )
    payload = _parse_json(res.stdout, "compare stage...develop")
    if not isinstance(payload, dict):
        raise GhError("se esperaba un objeto JSON al comparar stage y develop")
    ahead_by = payload.get("ahead_by")
    if isinstance(ahead_by, bool) or not isinstance(ahead_by, int):
        raise GhError("no se encontró el campo numérico 'ahead_by' en la respuesta de gh")
    return ahead_by


def ensure_labels(runner: Runner, repo: str) -> None:
    """Create or update the four required automation labels on the repository."""
    for name, color, description in _REQUIRED_LABELS:
        _run_gh(
            runner,
            [
                "gh",
                "label",
                "create",
                name,
                "--color",
                color,
                "--description",
                description,
                "--force",
                "--repo",
                repo,
            ],
        )
