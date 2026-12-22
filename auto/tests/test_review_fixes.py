"""Regression tests for the findings of the final whole-branch review."""

from __future__ import annotations

import json
import os
import subprocess
import tempfile
import unittest
from dataclasses import replace
from pathlib import Path

from orbit_auto import gh, git_ops
from orbit_auto.config import RoleConfig, load_config
from orbit_auto.engine import run_session
from orbit_auto.runner import CmdResult, Runner
from orbit_auto.state import DayState, consecutive_needs_human, save_day
from tests.fakes import FakeRunner

AGY_OK = json.dumps({"status": "SUCCESS", "response": "ok", "num_turns": 1,
                     "usage": {"input_tokens": 1, "output_tokens": 1}})


class SandboxEnvTests(unittest.TestCase):
    """C1: AI sessions must not be able to reach GitHub with the owner's credentials."""

    def _env_for(self, role: RoleConfig) -> dict[str, str]:
        out = AGY_OK if role.motor == "agy" else json.dumps(
            {"result": "ok", "is_error": False, "num_turns": 1, "usage": {}})
        runner = FakeRunner([(lambda c: True, CmdResult(0, out, "", False))])
        with tempfile.TemporaryDirectory() as d:
            run_session(role, "p", Path(d), runner, 5, allow_claude=True)
        env = runner.envs[-1]
        self.assertIsNotNone(env)
        return env

    def test_agy_env_has_no_github_credentials(self) -> None:
        os.environ["GH_TOKEN"] = "secret"
        try:
            env = self._env_for(RoleConfig("agy", "gemini-4-neon-xhigh", "high"))
        finally:
            del os.environ["GH_TOKEN"]
        self.assertNotIn("GH_TOKEN", env)
        self.assertNotIn("GITHUB_TOKEN", env)
        self.assertEqual(env["GIT_CONFIG_GLOBAL"], os.devnull)
        self.assertEqual(env["GIT_TERMINAL_PROMPT"], "0")
        self.assertEqual(env["GIT_SSH_COMMAND"], "false")
        self.assertNotEqual(env["GH_CONFIG_DIR"], str(Path.home() / ".config/gh"))
        self.assertTrue(env.get("GIT_AUTHOR_NAME"))
        self.assertIn("PATH", env)

    def test_claude_env_also_sandboxed(self) -> None:
        env = self._env_for(RoleConfig("claude", "opus", "high"))
        self.assertEqual(env["GIT_CONFIG_GLOBAL"], os.devnull)


class FetchBeforeWorktreeTests(unittest.TestCase):
    """I1: each worktree starts from the develop that is on GitHub right now."""

    def test_new_worktree_sees_commits_pushed_after_clone(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            origin, a, clon = root / "o.git", root / "a", root / "clon"
            run = lambda *args, cwd=None: subprocess.run(args, cwd=cwd, check=True, capture_output=True)  # noqa: E731
            run("git", "init", "-q", "--bare", "-b", "develop", str(origin))
            run("git", "clone", "-q", str(origin), str(a))
            for k, v in (("user.name", "t"), ("user.email", "t@t")):
                run("git", "config", k, v, cwd=a)
            (a / "one").write_text("1")
            run("git", "add", "-A", cwd=a)
            run("git", "commit", "-qm", "one", cwd=a)
            run("git", "push", "-q", "origin", "HEAD:develop", cwd=a)
            run("git", "clone", "-q", str(origin), str(clon))
            (a / "two").write_text("2")
            run("git", "add", "-A", cwd=a)
            run("git", "commit", "-qm", "two", cwd=a)
            run("git", "push", "-q", "origin", "HEAD:develop", cwd=a)
            wt = git_ops.new_worktree(Runner(), clon, "feature/auto-1-x")
            self.assertTrue((wt / "two").exists())


class PauseStreakTests(unittest.TestCase):
    """I4: lifting an automatic pause resets the needs-human streak."""

    def test_pause_event_resets_streak(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            save_day(Path(d), DayState("2026-12-20", eventos=["humano"] * 3))
            save_day(Path(d), DayState("2026-12-21", eventos=["pausa"]))
            self.assertEqual(consecutive_needs_human(Path(d), "2026-12-22"), 0)


class WaitChecksTests(unittest.TestCase):
    """I9: right after a push GitHub may not have registered the checks yet."""

    def test_waits_until_checks_exist(self) -> None:
        answers = [CmdResult(1, "", "no checks reported on the 'x' branch", False),
                   CmdResult(0, "build pending", "", False)]
        calls = []

        def checks(args: list[str]) -> bool:
            return args[:3] == ["gh", "pr", "checks"]

        class R(FakeRunner):
            def run(self, args, cwd=None, timeout=None, input=None, env=None):
                calls.append(list(args))
                if "--watch" in args:
                    return CmdResult(0, "", "", False)
                return answers.pop(0)

        ok = gh.wait_checks(R([(checks, CmdResult(0, "", "", False))]), "o/r", 5,
                            sleep=lambda s: None)
        self.assertTrue(ok)
        self.assertEqual(sum(1 for c in calls if "--watch" not in c), 2)

    def test_no_checks_ever_is_failure(self) -> None:
        runner = FakeRunner([(["gh", "pr", "checks"],
                              CmdResult(1, "", "no checks reported", False))])
        self.assertFalse(gh.wait_checks(runner, "o/r", 5, sleep=lambda s: None))


class LimitPatternTests(unittest.TestCase):
    """M1 (regraded): '429' inside ordinary text is not a quota limit."""

    def test_line_number_429_is_not_limit(self) -> None:
        out = json.dumps({"status": "ERROR", "response": "", "error": "parse error at line 429",
                          "num_turns": 0, "usage": {}})
        runner = FakeRunner([(["agy"], CmdResult(1, out, "", False))])
        with tempfile.TemporaryDirectory() as d:
            res = run_session(RoleConfig("agy", "gemini-4-neon-xhigh", "high"), "p",
                              Path(d), runner, 5)
        self.assertFalse(res.limit_hit)


class DecidingRolesAreClaudeTests(unittest.TestCase):
    """M3 (regraded): Gemini never plans or approves, even by configuration."""

    def test_gemini_reviewer_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "c.toml"
            p.write_text('[revisor]\nmotor = "agy"\nmodelo = "gemini-4-neon-xhigh"\n')
            with self.assertRaises(ValueError) as ctx:
                load_config(p)
            self.assertIn("revisor", str(ctx.exception))

    def test_gemini_planner_alternative_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "c.toml"
            p.write_text('[planificador]\nalternativa = { motor = "agy", modelo = "gemini-helium-xhigh" }\n')
            with self.assertRaises(ValueError):
                load_config(p)


class ClaudeSchemaTests(unittest.TestCase):
    """Shift 2026-12-20: claude -p got no output format, so the reviewer's problems were lost."""

    def test_claude_prompt_includes_schema(self) -> None:
        out = json.dumps({"result": '{"veredicto":"aprobado","problemas":[]}', "is_error": False,
                          "num_turns": 1, "usage": {}})
        runner = FakeRunner([(["claude"], CmdResult(0, out, "", False))])
        from orbit_auto.engine import PROMPTS_DIR
        with tempfile.TemporaryDirectory() as d:
            res = run_session(RoleConfig("claude", "opus", "high"), "revisa", Path(d), runner, 5,
                              schema_path=PROMPTS_DIR / "schemas" / "revisor.json", allow_claude=True)
        prompt = runner.calls[0][runner.calls[0].index("-p") + 1]
        self.assertIn('"veredicto"', prompt)
        self.assertIn("JSON", prompt)
        self.assertEqual(res.data["veredicto"], "aprobado")


if __name__ == "__main__":
    unittest.main()
