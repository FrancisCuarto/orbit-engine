"""Subprocess command runner with injectable test doubles."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path
import subprocess


@dataclass
class CmdResult:
    """Result of executing an external command."""

    code: int
    stdout: str
    stderr: str
    timed_out: bool = False


def _to_text(value: str | bytes | None) -> str:
    if value is None:
        return ""
    if isinstance(value, bytes):
        return value.decode("utf-8", errors="replace")
    return value


class Runner:
    """Executes external commands and captures stdout, stderr, and timeouts."""

    def run(
        self,
        args: list[str],
        cwd: Path | None = None,
        timeout: float | None = None,
        input: str | None = None,
        env: dict[str, str] | None = None,
    ) -> CmdResult:
        """Run a command and return its captured output and exit status."""
        try:
            completed = subprocess.run(
                args,
                cwd=cwd,
                timeout=timeout,
                input=input,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
                env=env,
            )
        except subprocess.TimeoutExpired as exc:
            return CmdResult(
                code=-1,
                stdout=_to_text(exc.stdout),
                stderr=_to_text(exc.stderr),
                timed_out=True,
            )
        return CmdResult(
            code=completed.returncode,
            stdout=completed.stdout,
            stderr=completed.stderr,
            timed_out=False,
        )
