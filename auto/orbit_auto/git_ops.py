"""Git clone, worktree lifecycle, Rust workspace checks, and guarded push helpers."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import re
import shutil
import unicodedata

from orbit_auto.runner import CmdResult, Runner

_PROTECTED_BRANCHES: frozenset[str] = frozenset({"main", "stage", "develop"})
_MAX_SLUG_LENGTH = 40
_TAIL_LINES = 150
_GIT_TIMEOUT_SECONDS = 300
_CHECK_TIMEOUT_SECONDS = 1800
_NON_ALNUM_RE = re.compile(r"[^a-z0-9]+")

_CHECKS: tuple[tuple[str, list[str]], ...] = (
    ("fmt", ["cargo", "fmt", "--all", "--", "--check"]),
    (
        "clippy",
        ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"],
    ),
    ("test", ["cargo", "test", "--workspace"]),
)


@dataclass
class CheckResult:
    """Outcome of running the workspace quality checks in a worktree."""

    ok: bool
    failed_step: str
    tail: str


def _run_git(
    runner: Runner,
    args: list[str],
    cwd: Path | None = None,
    timeout: float | None = _GIT_TIMEOUT_SECONDS,
) -> CmdResult:
    cmd = ["git", *args]
    res = runner.run(cmd, cwd=cwd, timeout=timeout)
    if res.timed_out:
        raise RuntimeError(f"tiempo agotado ejecutando {' '.join(cmd[:3])}")
    if res.code != 0:
        detail = res.stderr.strip() or res.stdout.strip() or f"código {res.code}"
        raise RuntimeError(f"git falló (código {res.code}): {detail}")
    return res


def _is_protected_branch(branch: str) -> bool:
    for part in branch.split(":"):
        normalized = part.strip().lstrip("+")
        if normalized.startswith("refs/heads/"):
            normalized = normalized[len("refs/heads/") :]
        if normalized in _PROTECTED_BRANCHES:
            return True
    return False


def ensure_clone(runner: Runner, clon: Path, url: str) -> None:
    """Clone the repository if missing, or fetch and prune origin if already present."""
    clon_path = Path(clon)
    if (clon_path / ".git").exists():
        _run_git(runner, ["fetch", "--prune", "origin"], cwd=clon_path)
        return

    clon_path.parent.mkdir(parents=True, exist_ok=True)
    _run_git(runner, ["clone", url, str(clon_path)])


def new_worktree(
    runner: Runner,
    clon: Path,
    branch: str,
    base: str = "origin/develop",
) -> Path:
    """Create a clean worktree on branch starting from base, replacing any stale one.

    Fetches first, so each task starts from what is on GitHub now (an issue that depends on
    one merged earlier the same night sees that work).
    """
    clon_path = Path(clon)
    _run_git(runner, ["fetch", "--prune", "origin"], cwd=clon_path)
    wt_root = clon_path / ".worktrees"
    wt_path = wt_root / branch.replace("/", "-")

    if wt_path.exists():
        remove_worktree(runner, clon_path, wt_path)
    else:
        runner.run(
            ["git", "worktree", "prune"],
            cwd=clon_path,
            timeout=_GIT_TIMEOUT_SECONDS,
        )

    wt_root.mkdir(parents=True, exist_ok=True)
    _run_git(
        runner,
        ["worktree", "add", "-B", branch, str(wt_path), base],
        cwd=clon_path,
    )
    return wt_path


def remove_worktree(runner: Runner, clon: Path, path: Path) -> None:
    """Force-remove a worktree and prune stale git worktree metadata."""
    clon_path = Path(clon)
    wt_path = Path(path)

    res = runner.run(
        ["git", "worktree", "remove", "--force", str(wt_path)],
        cwd=clon_path,
        timeout=_GIT_TIMEOUT_SECONDS,
    )
    if res.code != 0:
        if wt_path.exists():
            shutil.rmtree(wt_path)
        runner.run(
            ["git", "worktree", "prune"],
            cwd=clon_path,
            timeout=_GIT_TIMEOUT_SECONDS,
        )


def has_new_commits(
    runner: Runner,
    wt: Path,
    base: str = "origin/develop",
) -> bool:
    """Return True if HEAD in wt is ahead of base by at least one commit."""
    res = _run_git(runner, ["rev-list", "--count", f"{base}..HEAD"], cwd=Path(wt))
    try:
        count = int(res.stdout.strip())
    except ValueError as exc:
        raise RuntimeError(
            f"salida inesperada de git rev-list: {res.stdout!r}"
        ) from exc
    return count > 0


def slugify(title: str) -> str:
    """Convert a title into a lowercase ASCII branch slug of at most 40 characters."""
    normalized = unicodedata.normalize("NFKD", title)
    ascii_text = normalized.encode("ascii", "ignore").decode("ascii").lower()
    slug = _NON_ALNUM_RE.sub("-", ascii_text).strip("-")
    if len(slug) > _MAX_SLUG_LENGTH:
        slug = slug[:_MAX_SLUG_LENGTH].rstrip("-")
    return slug


def run_checks(runner: Runner, wt: Path) -> CheckResult:
    """Run fmt, clippy, and workspace tests in order, stopping at the first failure."""
    wt_path = Path(wt)
    for step_name, cmd in _CHECKS:
        res = runner.run(cmd, cwd=wt_path, timeout=_CHECK_TIMEOUT_SECONDS)
        if res.code != 0 or res.timed_out:
            lines = res.stdout.splitlines() + res.stderr.splitlines()
            if lines:
                tail = "\n".join(lines[-_TAIL_LINES:])
            elif res.timed_out:
                tail = f"tiempo agotado en {step_name}"
            else:
                tail = f"{step_name} falló con código {res.code}"
            return CheckResult(ok=False, failed_step=step_name, tail=tail)
    return CheckResult(ok=True, failed_step="", tail="")


def push(runner: Runner, wt: Path, branch: str) -> None:
    """Push a non-protected branch to origin and set its upstream."""
    cleaned = branch.strip()
    if not cleaned:
        raise ValueError("el nombre de la rama no puede estar vacío")
    if _is_protected_branch(cleaned):
        raise ValueError(
            f"rama protegida: no se permite hacer push automático a {branch!r}"
        )
    _run_git(runner, ["push", "-u", "origin", cleaned], cwd=Path(wt))
