"""Tests for AI engine session execution (agy and claude)."""

from __future__ import annotations

import json
from pathlib import Path
import unittest

from orbit_auto.config import RoleConfig
from orbit_auto.engine import LIMIT_PATTERNS, SessionResult, run_session
from orbit_auto.runner import CmdResult
from tests.fakes import FakeRunner


class _RecordingFakeRunner(FakeRunner):
    """FakeRunner that also records cwd and timeout for each call."""

    def __init__(self, script):
        super().__init__(script)
        self.cwds: list[Path | None] = []
        self.timeouts: list[float | None] = []

    def run(
        self,
        args: list[str],
        cwd: Path | None = None,
        timeout: float | None = None,
        input: str | None = None,
        env: dict[str, str] | None = None,
    ) -> CmdResult:
        self.cwds.append(cwd)
        self.timeouts.append(timeout)
        return super().run(args, cwd=cwd, timeout=timeout, input=input)


class EngineTests(unittest.TestCase):
    def test_limit_patterns_match_spec(self) -> None:
        self.assertEqual(
            LIMIT_PATTERNS,
            (
                "quota",
                "rate limit",
                "usage limit",
                "limit reached",
                "resource_exhausted",
                "too many requests",
            ),
        )

    def test_agy_success_parses_usage(self) -> None:
        payload = {
            "conversation_id": "conv-123",
            "status": "SUCCESS",
            "response": "ok\n",
            "duration_seconds": 7.83,
            "num_turns": 1,
            "usage": {
                "input_tokens": 14778,
                "output_tokens": 22,
                "thinking_tokens": 20,
                "cache_read_tokens": 0,
                "total_tokens": 14800,
            },
        }
        runner = _RecordingFakeRunner(
            [(["agy"], CmdResult(0, json.dumps(payload), "", False))]
        )
        role = RoleConfig(motor="agy", modelo="gemini-4-neon", esfuerzo="high")
        cwd = Path("/tmp/worktree")

        result = run_session(role, "say ok", cwd, runner, timeout_min=30)

        self.assertIsInstance(result, SessionResult)
        self.assertTrue(result.ok)
        self.assertFalse(result.limit_hit)
        self.assertEqual(result.text, "ok\n")
        self.assertIsNone(result.data)
        self.assertEqual(result.turns, 1)
        self.assertEqual(result.input_tokens, 14778)
        self.assertEqual(result.output_tokens, 22)
        self.assertAlmostEqual(result.seconds, 7.83)
        self.assertEqual(result.error, "")

        self.assertEqual(len(runner.calls), 1)
        cmd = runner.calls[0]
        self.assertEqual(cmd[:3], ["agy", "-p", "say ok"])
        effort_idx = cmd.index("--effort")
        self.assertEqual(cmd[effort_idx + 1], "high")
        fmt_idx = cmd.index("--output-format")
        self.assertEqual(cmd[fmt_idx + 1], "json")
        # Unattended sessions must be able to run cargo and git commit (accept-edits cannot).
        self.assertIn("--dangerously-skip-permissions", cmd)
        self.assertNotIn("--mode", cmd)
        self.assertEqual(cmd[cmd.index("--print-timeout") + 1], "30m")
        self.assertIn("--disable-slash-commands", cmd)
        self.assertNotIn("--json-schema", cmd)
        self.assertEqual(runner.cwds, [cwd])
        self.assertEqual(runner.timeouts, [30 * 60 + 60])

    def test_agy_effort_omitted_when_model_has_level(self) -> None:
        payload = {
            "conversation_id": "conv-456",
            "status": "SUCCESS",
            "response": "ok\n",
            "duration_seconds": 1.5,
            "num_turns": 1,
            "usage": {"input_tokens": 100, "output_tokens": 10},
        }
        models_with_level = [
            "gemini-4-neon-low",
            "gemini-4-neon-medium",
            "claude-opus-5-5-high",
            "gemini-4-neon-xhigh",
            "claude-opus-5-5-max",
        ]
        for model in models_with_level:
            with self.subTest(model=model):
                runner = FakeRunner(
                    [(["agy"], CmdResult(0, json.dumps(payload), "", False))]
                )
                role = RoleConfig(motor="agy", modelo=model, esfuerzo="high")

                result = run_session(role, "prompt", Path("/tmp"), runner, timeout_min=10)

                self.assertTrue(result.ok)
                self.assertEqual(len(runner.calls), 1)
                self.assertNotIn("--effort", runner.calls[0])

    def test_agy_schema_flag_and_data(self) -> None:
        payload = {
            "conversation_id": "conv-schema",
            "status": "SUCCESS",
            "response": '{"veredicto":"aprobado","problemas":[]}',
            "duration_seconds": 3.2,
            "num_turns": 2,
            "usage": {"input_tokens": 500, "output_tokens": 30},
        }
        runner = FakeRunner([(["agy"], CmdResult(0, json.dumps(payload), "", False))])
        role = RoleConfig(motor="agy", modelo="claude-opus-5-5-high", esfuerzo="high")
        schema = Path("/tmp/revisor.json")

        result = run_session(
            role,
            "review this",
            Path("/tmp"),
            runner,
            timeout_min=15,
            schema_path=schema,
        )

        self.assertTrue(result.ok)
        self.assertEqual(result.data, {"veredicto": "aprobado", "problemas": []})
        cmd = runner.calls[0]
        schema_idx = cmd.index("--json-schema")
        self.assertEqual(cmd[schema_idx + 1], str(schema))

    def test_agy_non_json_output_is_failure(self) -> None:
        runner = FakeRunner([(["agy"], CmdResult(2, "panic: boom", "", False))])
        role = RoleConfig(motor="agy", modelo="gemini-4-neon-xhigh", esfuerzo="high")

        result = run_session(role, "do work", Path("/tmp"), runner, timeout_min=10)

        self.assertFalse(result.ok)
        self.assertFalse(result.limit_hit)
        self.assertIn("boom", result.error)

    def test_agy_quota_text_sets_limit_hit(self) -> None:
        payload = {
            "conversation_id": "conv-err",
            "status": "ERROR",
            "response": "RESOURCE_EXHAUSTED: weekly quota",
            "duration_seconds": 0.4,
            "num_turns": 0,
            "usage": {"input_tokens": 0, "output_tokens": 0},
        }
        runner = FakeRunner([(["agy"], CmdResult(1, json.dumps(payload), "", False))])
        role = RoleConfig(motor="agy", modelo="gemini-4-neon-xhigh", esfuerzo="high")

        result = run_session(role, "do work", Path("/tmp"), runner, timeout_min=10)

        self.assertFalse(result.ok)
        self.assertTrue(result.limit_hit)
        self.assertIn("RESOURCE_EXHAUSTED", result.error)

    def test_agy_error_includes_error_and_finished_reason(self) -> None:
        raw_error = (
            '{"conversation_id":"","status":"ERROR","response":"",'
            '"error":"invalid model selection ...","duration_seconds":0,'
            '"num_turns":0,"usage":{"input_tokens":0,"output_tokens":0,'
            '"thinking_tokens":0,"cache_read_tokens":0,"total_tokens":0},'
            '"finished_reason":"error"}'
        )
        runner = FakeRunner([(["agy"], CmdResult(1, raw_error, "", False))])
        role = RoleConfig(motor="agy", modelo="gemini-4-neon-xhigh", esfuerzo="high")

        result = run_session(role, "do work", Path("/tmp"), runner, timeout_min=10)

        self.assertFalse(result.ok)
        self.assertFalse(result.limit_hit)
        self.assertIn("invalid model selection", result.error)
        self.assertIn("finished_reason", result.error)
        self.assertIn("error", result.error)

    def test_timeout_is_failure(self) -> None:
        runner = FakeRunner([(["agy"], CmdResult(-1, "", "", True))])
        role = RoleConfig(motor="agy", modelo="gemini-4-neon-xhigh", esfuerzo="high")

        result = run_session(role, "long task", Path("/tmp"), runner, timeout_min=90)

        self.assertFalse(result.ok)
        self.assertFalse(result.limit_hit)
        self.assertIn("tiempo", result.error.lower())

    def test_claude_disabled_runs_nothing(self) -> None:
        runner = FakeRunner([])
        role = RoleConfig(motor="claude", modelo="opus", esfuerzo="high")

        result = run_session(
            role, "plan", Path("/tmp"), runner, timeout_min=20, allow_claude=False
        )

        self.assertFalse(result.ok)
        self.assertFalse(result.limit_hit)
        self.assertEqual(result.error, "suscripción de Claude desactivada")
        self.assertEqual(runner.calls, [])

    def test_claude_success(self) -> None:
        payload = {
            "result": "hecho",
            "is_error": False,
            "num_turns": 4,
            "usage": {"input_tokens": 10, "output_tokens": 5},
        }
        runner = FakeRunner([(["claude"], CmdResult(0, json.dumps(payload), "", False))])
        role = RoleConfig(motor="claude", modelo="opus", esfuerzo="high")

        result = run_session(
            role, "review", Path("/tmp"), runner, timeout_min=20, allow_claude=True
        )

        self.assertTrue(result.ok)
        self.assertFalse(result.limit_hit)
        self.assertEqual(result.text, "hecho")
        self.assertIsNone(result.data)
        self.assertEqual(result.turns, 4)
        self.assertEqual(result.input_tokens, 10)
        self.assertEqual(result.output_tokens, 5)
        self.assertEqual(result.error, "")

        cmd = runner.calls[0]
        self.assertEqual(cmd[:3], ["claude", "-p", "review"])
        self.assertEqual(cmd[cmd.index("--model") + 1], "opus")
        self.assertEqual(cmd[cmd.index("--output-format") + 1], "json")
        self.assertIn("--max-turns", cmd)
        self.assertEqual(cmd[cmd.index("--permission-mode") + 1], "acceptEdits")
        allowed = cmd[cmd.index("--allowedTools") + 1]
        for tool in ("Bash(cargo:*)", "Bash(git add:*)", "Bash(git commit:*)", "Read", "Edit", "Write"):
            self.assertIn(tool, allowed)
        self.assertNotIn("git push", allowed)
        self.assertNotIn("Bash(gh", allowed)
        self.assertIn("--strict-mcp-config", cmd)

    def test_extracts_last_json_block_without_schema(self) -> None:
        payload = {
            "conversation_id": "conv-json",
            "status": "SUCCESS",
            "response": (
                'Primer bloque {"a": 1} y texto {roto\n'
                '```json\n{"hecho": true, "meta": {"n": 2}}\n```\n'
            ),
            "duration_seconds": 2.0,
            "num_turns": 2,
            "usage": {"input_tokens": 20, "output_tokens": 15},
        }
        runner = FakeRunner([(["agy"], CmdResult(0, json.dumps(payload), "", False))])
        role = RoleConfig(motor="agy", modelo="gemini-4-neon-xhigh", esfuerzo="high")

        result = run_session(role, "work", Path("/tmp"), runner, timeout_min=10)

        self.assertTrue(result.ok)
        self.assertEqual(result.data, {"hecho": True, "meta": {"n": 2}})

    def test_claude_error_with_limit_sets_limit_hit(self) -> None:
        payload = {
            "result": "Usage limit reached, try again later",
            "is_error": True,
            "num_turns": 1,
            "usage": {"input_tokens": 50, "output_tokens": 10},
        }
        runner = FakeRunner([(["claude"], CmdResult(0, json.dumps(payload), "", False))])
        role = RoleConfig(motor="claude", modelo="opus", esfuerzo="high")

        result = run_session(
            role, "review", Path("/tmp"), runner, timeout_min=20, allow_claude=True
        )

        self.assertFalse(result.ok)
        self.assertTrue(result.limit_hit)
        self.assertIn("Usage limit", result.error)

    def test_success_mentioning_quota_is_not_limit_hit(self) -> None:
        payload = {
            "conversation_id": "conv-ok",
            "status": "SUCCESS",
            "response": "Added quota handling for HTTP 429 rate limit errors.",
            "duration_seconds": 4.0,
            "num_turns": 3,
            "usage": {"input_tokens": 100, "output_tokens": 40},
        }
        runner = FakeRunner([(["agy"], CmdResult(0, json.dumps(payload), "", False))])
        role = RoleConfig(motor="agy", modelo="gemini-4-neon-xhigh", esfuerzo="high")

        result = run_session(role, "work", Path("/tmp"), runner, timeout_min=10)

        self.assertTrue(result.ok)
        self.assertFalse(result.limit_hit)


if __name__ == "__main__":
    unittest.main()
