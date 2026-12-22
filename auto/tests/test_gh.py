"""Tests for GitHub CLI operations in orbit_auto.gh."""

from __future__ import annotations

import json
import unittest

from orbit_auto.gh import (
    GhError,
    Issue,
    add_labels,
    comment,
    create_issue,
    deps_of,
    ensure_labels,
    list_auto_issues,
    merge_pr,
    next_ready,
    open_pr,
    paused,
    pr_diff,
    unpromoted_count,
    wait_checks,
)
from orbit_auto.runner import CmdResult
from tests.fakes import FakeRunner

REPO = "FrancisCuarto/orbit-engine"


class GhTests(unittest.TestCase):
    def test_deps_parsing(self) -> None:
        issue = Issue(number=10, title="T", body="x\nDepende de: #3, #7\ny", labels=[])
        self.assertEqual(deps_of(issue), [3, 7])

        no_deps = Issue(
            number=11,
            title="T",
            body="Implementar algo relacionado con #99\nsin dependencias",
            labels=[],
        )
        self.assertEqual(deps_of(no_deps), [])

    def test_list_auto_issues_filters_needs_human_and_sorts(self) -> None:
        payload = [
            {
                "number": 20,
                "title": "Later",
                "body": "",
                "labels": [{"name": "auto"}],
            },
            {
                "number": 12,
                "title": "Blocked for human",
                "body": "",
                "labels": [{"name": "auto"}, {"name": "necesita-humano"}],
            },
            {
                "number": 5,
                "title": "First",
                "body": "Depende de: #2",
                "labels": [{"name": "auto"}],
            },
        ]
        runner = FakeRunner(
            [(["gh", "issue", "list"], CmdResult(0, json.dumps(payload), "", False))]
        )

        issues = list_auto_issues(runner, REPO)

        self.assertEqual([i.number for i in issues], [5, 20])
        self.assertEqual(issues[0].title, "First")
        self.assertEqual(issues[0].labels, ["auto"])
        call = runner.calls[0]
        self.assertIn("--label", call)
        self.assertEqual(call[call.index("--label") + 1], "auto")
        # The repository is public: other people's issues are never work orders.
        self.assertEqual(call[call.index("--author") + 1], "@me")
        self.assertIn("--state", call)
        self.assertEqual(call[call.index("--state") + 1], "open")
        self.assertIn("--repo", call)
        self.assertEqual(call[call.index("--repo") + 1], REPO)

    def test_next_ready_skips_blocked(self) -> None:
        issues = [
            Issue(number=5, title="Blocked", body="Depende de: #4", labels=["auto"]),
            Issue(number=6, title="Ready", body="Sin dependencias", labels=["auto"]),
        ]
        runner = FakeRunner(
            [
                (
                    ["gh", "issue", "view", "4"],
                    CmdResult(0, json.dumps({"state": "OPEN"}), "", False),
                )
            ]
        )

        picked = next_ready(issues, runner, REPO)

        self.assertIsNotNone(picked)
        assert picked is not None
        self.assertEqual(picked.number, 6)

    def test_next_ready_accepts_closed_dependencies(self) -> None:
        issues = [
            Issue(
                number=5,
                title="Unblocked",
                body="Depende de: #3, #4",
                labels=["auto"],
            ),
            Issue(number=6, title="Other", body="", labels=["auto"]),
        ]
        runner = FakeRunner(
            [
                (
                    ["gh", "issue", "view", "3"],
                    CmdResult(0, json.dumps({"state": "CLOSED"}), "", False),
                ),
                (
                    ["gh", "issue", "view", "4"],
                    CmdResult(0, json.dumps({"state": "CLOSED"}), "", False),
                ),
            ]
        )

        picked = next_ready(issues, runner, REPO)

        self.assertIsNotNone(picked)
        assert picked is not None
        self.assertEqual(picked.number, 5)

    def test_next_ready_returns_none_when_all_blocked(self) -> None:
        issues = [
            Issue(number=5, title="Blocked", body="Depende de: #4", labels=["auto"]),
        ]
        runner = FakeRunner(
            [
                (
                    ["gh", "issue", "view", "4"],
                    CmdResult(0, json.dumps({"state": "OPEN"}), "", False),
                )
            ]
        )

        self.assertIsNone(next_ready(issues, runner, REPO))

    def test_create_issue_parses_number(self) -> None:
        runner = FakeRunner(
            [
                (
                    ["gh", "issue", "create"],
                    CmdResult(0, "https://github.com/o/r/issues/31\n", "", False),
                )
            ]
        )

        num = create_issue(runner, REPO, "Título", "Cuerpo", ["auto"])

        self.assertEqual(num, 31)
        call = runner.calls[0]
        self.assertEqual(call[call.index("--title") + 1], "Título")
        self.assertEqual(call[call.index("--body") + 1], "Cuerpo")
        self.assertEqual(call[call.index("--label") + 1], "auto")
        self.assertEqual(call[call.index("--repo") + 1], REPO)

    def test_open_pr_parses_number(self) -> None:
        runner = FakeRunner(
            [
                (
                    ["gh", "pr", "create"],
                    CmdResult(0, "https://github.com/o/r/pull/42\n", "", False),
                )
            ]
        )

        pr = open_pr(runner, REPO, "feature/auto-5-cam", "feat: cam", "Closes #5")

        self.assertEqual(pr, 42)
        call = runner.calls[0]
        self.assertIn("--base", call)
        self.assertEqual(call[call.index("--base") + 1], "develop")
        self.assertIn("--head", call)
        self.assertEqual(call[call.index("--head") + 1], "feature/auto-5-cam")
        self.assertIn("--label", call)
        self.assertEqual(call[call.index("--label") + 1], "auto")
        self.assertEqual(call[call.index("--repo") + 1], REPO)

    def test_wait_checks_true_on_success(self) -> None:
        runner = FakeRunner([(["gh", "pr", "checks", "42"], CmdResult(0, "", "", False))])

        self.assertTrue(wait_checks(runner, REPO, 42, timeout_min=30))
        call = runner.calls[-1]
        self.assertIn("--watch", call)
        self.assertIn("--fail-fast", call)

    def test_wait_checks_false_on_failure(self) -> None:
        runner = FakeRunner(
            [(["gh", "pr", "checks", "42"], CmdResult(1, "", "failed", False))]
        )

        self.assertFalse(wait_checks(runner, REPO, 42))

    def test_wait_checks_false_on_timeout(self) -> None:
        runner = FakeRunner(
            [(["gh", "pr", "checks", "42"], CmdResult(-1, "", "", True))]
        )

        self.assertFalse(wait_checks(runner, REPO, 42, timeout_min=1))

    def test_pr_diff_returns_stdout(self) -> None:
        diff_text = "diff --git a/a.rs b/a.rs\n+fn f() {}\n"
        runner = FakeRunner(
            [(["gh", "pr", "diff", "42"], CmdResult(0, diff_text, "", False))]
        )

        self.assertEqual(pr_diff(runner, REPO, 42), diff_text)

    def test_merge_pr_uses_squash_and_deletes_branch(self) -> None:
        runner = FakeRunner([(["gh", "pr", "merge", "42"], CmdResult(0, "", "", False))])

        merge_pr(runner, REPO, 42)

        call = runner.calls[0]
        self.assertIn("--squash", call)
        self.assertNotIn("--merge", call)
        self.assertIn("--delete-branch", call)
        self.assertEqual(call[call.index("--repo") + 1], REPO)

    def test_add_labels_and_comment(self) -> None:
        runner = FakeRunner(
            [
                (["gh", "issue", "edit", "9"], CmdResult(0, "", "", False)),
                (["gh", "issue", "comment", "9"], CmdResult(0, "", "", False)),
            ]
        )

        add_labels(runner, REPO, 9, ["necesita-humano"])
        comment(runner, REPO, 9, "Falló dos veces.")

        edit_call = runner.calls[0]
        self.assertEqual(edit_call[edit_call.index("--add-label") + 1], "necesita-humano")
        comment_call = runner.calls[1]
        self.assertEqual(comment_call[comment_call.index("--body") + 1], "Falló dos veces.")

    def test_paused_by_file_and_by_label(self) -> None:
        contents_endpoint = f"repos/{REPO}/contents/auto/PAUSA?ref=develop"

        runner_file = FakeRunner(
            [(["gh", "api", contents_endpoint], CmdResult(0, "{}", "", False))]
        )
        reason_file = paused(runner_file, REPO)
        self.assertIn("auto/PAUSA", reason_file)
        self.assertEqual(len(runner_file.calls), 1)

        runner_label = FakeRunner(
            [
                (
                    ["gh", "api", contents_endpoint],
                    CmdResult(1, "", "gh: Not Found (HTTP 404)", False),
                ),
                (
                    ["gh", "issue", "list"],
                    CmdResult(
                        0,
                        json.dumps([{"number": 77, "title": "Pausar esta semana"}]),
                        "",
                        False,
                    ),
                ),
            ]
        )
        reason_label = paused(runner_label, REPO)
        self.assertIn("pausa", reason_label.lower())

        runner_none = FakeRunner(
            [
                (
                    ["gh", "api", contents_endpoint],
                    CmdResult(1, "", "gh: Not Found (HTTP 404)", False),
                ),
                (["gh", "issue", "list"], CmdResult(0, "[]", "", False)),
            ]
        )
        self.assertEqual(paused(runner_none, REPO), "")

    def test_unpromoted_count(self) -> None:
        compare_endpoint = f"repos/{REPO}/compare/stage...develop"
        runner = FakeRunner(
            [
                (
                    ["gh", "api", compare_endpoint],
                    CmdResult(0, json.dumps({"ahead_by": 6}), "", False),
                )
            ]
        )

        self.assertEqual(unpromoted_count(runner, REPO), 6)

    def test_ensure_labels_creates_all_four_with_force(self) -> None:
        runner = FakeRunner([(["gh", "label", "create"], CmdResult(0, "", "", False))])

        ensure_labels(runner, REPO)

        self.assertEqual(len(runner.calls), 4)
        created = [call[3] for call in runner.calls]
        self.assertEqual(
            created, ["auto", "necesita-humano", "pausa", "resumen-diario"]
        )
        for call in runner.calls:
            self.assertIn("--force", call)
            self.assertEqual(call[call.index("--repo") + 1], REPO)

    def test_gh_error_raises(self) -> None:
        runner = FakeRunner(
            [(["gh", "issue", "list"], CmdResult(1, "", "HTTP 401", False))]
        )

        with self.assertRaises(GhError) as ctx:
            list_auto_issues(runner, REPO)

        self.assertIn("401", str(ctx.exception))

    def test_paused_raises_on_non_404_error(self) -> None:
        contents_endpoint = f"repos/{REPO}/contents/auto/PAUSA?ref=develop"
        runner = FakeRunner(
            [
                (
                    ["gh", "api", contents_endpoint],
                    CmdResult(1, "", "HTTP 500 Internal Server Error", False),
                )
            ]
        )

        with self.assertRaises(GhError) as ctx:
            paused(runner, REPO)

        self.assertIn("500", str(ctx.exception))


if __name__ == "__main__":
    unittest.main()
