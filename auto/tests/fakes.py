"""Test double for Runner that records calls and returns scripted results."""

from __future__ import annotations

from collections.abc import Callable
from pathlib import Path

from orbit_auto.runner import CmdResult, Runner


class FakeRunner(Runner):
    """Scripted Runner replacement that fails the test on unexpected commands."""

    def __init__(
        self,
        script: list[tuple[list[str] | Callable[[list[str]], bool], CmdResult]],
    ) -> None:
        self._script = list(script)
        self.calls: list[list[str]] = []

    def run(
        self,
        args: list[str],
        cwd: Path | None = None,
        timeout: float | None = None,
        input: str | None = None,
    ) -> CmdResult:
        """Record the call and return the first matching scripted result."""
        call = list(args)
        self.calls.append(call)
        for matcher, result in self._script:
            if callable(matcher):
                matched = bool(matcher(call))
            else:
                prefix = list(matcher)
                matched = call[: len(prefix)] == prefix
            if matched:
                return result
        raise AssertionError(f"Unexpected command in FakeRunner: {call!r}")
