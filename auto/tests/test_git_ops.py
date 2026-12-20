"""Tests for git clone, worktree, check, and guarded push operations."""

from __future__ import annotations

from pathlib import Path
import re
import shutil
import tempfile
import unittest

from orbit_auto.git_ops import (
    CheckResult,
    ensure_clone,
    has_new_commits,
    new_worktree,
    push,
    remove_worktree,
    run_checks,
    slugify,
)
from orbit_auto.runner import CmdResult, Runner
from tests.fakes import FakeRunner


def _git(runner: Runner, cwd: Path | None, *args: str) -> str:
    res = runner.run(["git", *args], cwd=cwd)
    if res.code != 0 or res.timed_out:
        raise AssertionError(
            f"git {' '.join(args)} failed (code={res.code}): {res.stderr or res.stdout}"
        )
    return res.stdout.strip()


def _make_bare_origin_and_clone(
    runner: Runner, tmp: Path
) -> tuple[Path, Path, Path]:
    """Create a bare origin repo with a develop branch, a seed repo, and a clone."""
    origin = tmp / "origin.git"
    seed = tmp / "seed"
    clon = tmp / "clon"

    _git(runner, None, "init", "--bare", str(origin))
    _git(runner, None, f"--git-dir={origin}", "symbolic-ref", "HEAD", "refs/heads/develop")

    seed.mkdir()
    _git(runner, seed, "init")
    _git(runner, seed, "config", "user.name", "Orbit Test")
    _git(runner, seed, "config", "user.email", "orbit-test@example.com")
    _git(runner, seed, "checkout", "-b", "develop")
    (seed / "README.md").write_text("initial\n", encoding="utf-8")
    _git(runner, seed, "add", "README.md")
    _git(runner, seed, "commit", "-m", "chore: initial commit")
    _git(runner, seed, "remote", "add", "origin", str(origin))
    _git(runner, seed, "push", "-u", "origin", "develop")

    ensure_clone(runner, clon, str(origin))
    _git(runner, clon, "config", "user.name", "Orbit Test")
    _git(runner, clon, "config", "user.email", "orbit-test@example.com")

    return origin, seed, clon


class GitOpsTests(unittest.TestCase):
    def test_ensure_clone_clones_and_fetches_updates(self) -> None:
        runner = Runner()
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            origin, seed, clon = _make_bare_origin_and_clone(runner, tmp)

            before_sha = _git(runner, clon, "rev-parse", "origin/develop")

            (seed / "extra.txt").write_text("more\n", encoding="utf-8")
            _git(runner, seed, "add", "extra.txt")
            _git(runner, seed, "commit", "-m", "feat: add extra")
            _git(runner, seed, "push", "origin", "develop")

            ensure_clone(runner, clon, str(origin))
            after_sha = _git(runner, clon, "rev-parse", "origin/develop")
            expected_sha = _git(runner, seed, "rev-parse", "HEAD")

            self.assertNotEqual(before_sha, after_sha)
            self.assertEqual(after_sha, expected_sha)

    def test_new_worktree_from_develop(self) -> None:
        runner = Runner()
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            _, _, clon = _make_bare_origin_and_clone(runner, tmp)

            branch = "feature/auto-7-camaras"
            wt = new_worktree(runner, clon, branch)

            self.assertTrue(wt.is_dir())
            self.assertEqual(wt, clon / ".worktrees" / "feature-auto-7-camaras")
            self.assertEqual(_git(runner, wt, "branch", "--show-current"), branch)
            self.assertFalse(has_new_commits(runner, wt))

            (wt / "feature.txt").write_text("hello\n", encoding="utf-8")
            _git(runner, wt, "add", "feature.txt")
            _git(runner, wt, "commit", "-m", "feat: add feature")

            self.assertTrue(has_new_commits(runner, wt))

    def test_new_worktree_replaces_stale(self) -> None:
        runner = Runner()
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            _, _, clon = _make_bare_origin_and_clone(runner, tmp)

            branch = "feature/auto-8-stale"
            first_wt = new_worktree(runner, clon, branch)
            (first_wt / "untracked.txt").write_text("leftover\n", encoding="utf-8")

            second_wt = new_worktree(runner, clon, branch)

            self.assertEqual(second_wt, first_wt)
            self.assertTrue(second_wt.is_dir())
            self.assertFalse((second_wt / "untracked.txt").exists())
            self.assertFalse(has_new_commits(runner, second_wt))

    def test_new_worktree_recovers_after_manual_dir_removal(self) -> None:
        runner = Runner()
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            _, _, clon = _make_bare_origin_and_clone(runner, tmp)

            branch = "feature/auto-10-pruned"
            first_wt = new_worktree(runner, clon, branch)
            shutil.rmtree(first_wt)

            second_wt = new_worktree(runner, clon, branch)
            self.assertEqual(second_wt, first_wt)
            self.assertTrue(second_wt.is_dir())

    def test_remove_worktree_removes_directory_and_is_idempotent(self) -> None:
        runner = Runner()
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            _, _, clon = _make_bare_origin_and_clone(runner, tmp)

            wt = new_worktree(runner, clon, "feature/auto-9-cleanup")
            self.assertTrue(wt.is_dir())

            remove_worktree(runner, clon, wt)
            self.assertFalse(wt.exists())

            # Calling again on an already-removed worktree should not fail.
            remove_worktree(runner, clon, wt)

    def test_slugify(self) -> None:
        self.assertEqual(
            slugify("Cámaras: seguir al jugador (F6)"),
            "camaras-seguir-al-jugador-f6",
        )
        self.assertEqual(slugify("Diseño de señal ñandú"), "diseno-de-senal-nandu")

        long_slug = slugify(
            "Una funcionalidad extremadamente larga con palabras y símbolos para superar cuarenta caracteres"
        )
        self.assertLessEqual(len(long_slug), 40)
        self.assertRegex(long_slug, re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$"))

    def test_push_refuses_protected(self) -> None:
        fake = FakeRunner([])
        for protected in (
            "main",
            "stage",
            "develop",
            "refs/heads/main",
            "HEAD:develop",
            "",
        ):
            with self.subTest(branch=protected):
                with self.assertRaises(ValueError):
                    push(fake, Path("/tmp/wt"), protected)
        self.assertEqual(fake.calls, [])

    def test_push_feature_branch_to_origin(self) -> None:
        runner = Runner()
        with tempfile.TemporaryDirectory() as tmp_str:
            tmp = Path(tmp_str)
            origin, _, clon = _make_bare_origin_and_clone(runner, tmp)

            branch = "feature/auto-12-push"
            wt = new_worktree(runner, clon, branch)
            (wt / "pushed.txt").write_text("ok\n", encoding="utf-8")
            _git(runner, wt, "add", "pushed.txt")
            _git(runner, wt, "commit", "-m", "feat: push test")

            push(runner, wt, branch)

            remote_sha = _git(
                runner, None, f"--git-dir={origin}", "rev-parse", f"refs/heads/{branch}"
            )
            local_sha = _git(runner, wt, "rev-parse", "HEAD")
            self.assertEqual(remote_sha, local_sha)

    def test_run_checks_stops_at_first_failure(self) -> None:
        stderr_200 = "\n".join(f"warning/error line {i}" for i in range(1, 201))
        runner = FakeRunner(
            [
                (["cargo", "fmt"], CmdResult(0, "", "", False)),
                (["cargo", "clippy"], CmdResult(1, "", stderr_200, False)),
            ]
        )

        res = run_checks(runner, Path("/tmp/wt"))

        self.assertEqual(
            res,
            CheckResult(
                ok=False,
                failed_step="clippy",
                tail="\n".join(f"warning/error line {i}" for i in range(51, 201)),
            ),
        )
        self.assertEqual(len(res.tail.splitlines()), 150)
        self.assertEqual(len(runner.calls), 2)
        self.assertFalse(any(call[:2] == ["cargo", "test"] for call in runner.calls))

    def test_run_checks_all_pass(self) -> None:
        runner = FakeRunner(
            [
                (["cargo", "fmt"], CmdResult(0, "", "", False)),
                (["cargo", "clippy"], CmdResult(0, "", "", False)),
                (["cargo", "test"], CmdResult(0, "ok\n", "", False)),
            ]
        )

        res = run_checks(runner, Path("/tmp/wt"))

        self.assertEqual(res, CheckResult(ok=True, failed_step="", tail=""))
        self.assertEqual(
            runner.calls,
            [
                ["cargo", "fmt", "--all", "--", "--check"],
                [
                    "cargo",
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ],
                ["cargo", "test", "--workspace"],
            ],
        )


if __name__ == "__main__":
    unittest.main()
