"""Runs the real Orca prechecks in a temporary repository, with a stubbed `gh` and `agy`."""

from __future__ import annotations

from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

SCRIPTS = Path(__file__).resolve().parents[2] / "scripts"
SYSTEMS = ("ubuntu-latest", "windows-latest", "macos-latest")
NO_RUNNER = "The job was not acquired by Runner of type hosted even after multiple attempts"
BILLING = "The job was not started because recent account payments have failed or your spending limit"
PORTING = """\
- [x] math.a — x — deps: — — notes
- [ ] curve.a — x — deps: math.a — notes
- [ ] curve.b — x — deps: curve.a — notes
"""
INDEPENDENT = "- [ ] ui.box — x — deps: — — notes\n"

GH_STUB = r'''#!/usr/bin/env python3
import json, os, subprocess, sys
args, db = sys.argv[1:], json.load(open(os.environ["GH_DB"]))
opt = lambda name: [args[i + 1] for i, a in enumerate(args) if a == name]
if args[:2] in (["pr", "list"], ["issue", "list"]):
    state, wanted = (opt("--state") or ["open"])[0], set(opt("--label"))
    out = [x for x in db[args[0]] if x["state"] == state
           and wanted <= {label["name"] for label in x["labels"]}]
elif args[:2] == ["pr", "view"]:
    out = next(x for x in db["pr"] if str(x["number"]) == args[2])
elif args[0] == "api" and "/actions/runs?" in args[1]:
    out = {"workflow_runs": [r for r in db["run"] if f"head_sha={r['sha']}&" in args[1]]}
elif args[0] == "api" and "/jobs" in args[1]:
    out = {"jobs": next(r for r in db["run"] if f"/runs/{r['id']}/" in args[1])["jobs"]}
elif args[0] == "api" and args[1].endswith("/annotations"):
    out = [{"message": m} for m in db["notes"].get(args[1].split("/")[-2], [])]
else:
    open(os.environ["GH_DB"] + ".log", "a").write(" ".join(args) + "\n")
    sys.exit(args[:2] == ["run", "rerun"] and db.get("rerun_fails", 0))
out = json.dumps(out)
if opt("--jq"):
    out = subprocess.run(["jq", "-r", opt("--jq")[0]], input=out, text=True, check=True, capture_output=True).stdout
print(out)
'''


def ago(**kw: float) -> str:
    return (datetime.now(timezone.utc) - timedelta(**kw)).strftime("%Y-%m-%dT%H:%M:%SZ")


class OrcaNextTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.repo, self.bin = self.root / "repo", self.root / "bin"
        self.bin.mkdir()
        shutil.copytree(SCRIPTS, self.repo / "scripts")
        self.db: dict = {"pr": [], "issue": [], "run": [], "notes": {}}
        self.write_bin("gh", GH_STUB)
        self.write_bin("agy", "#!/bin/sh\nprintf 'Gemini\\tWeekly Limit Remaining\\t99%%\\n'\n")
        usage = self.root / ".config/orca/orca-usage-readings.json"
        usage.parent.mkdir(parents=True)
        points = {"points": [[time.time(), 1, 0]]}
        usage.write_text(json.dumps({"series": {
            f"local|claude|default|{w}": points for w in ("session", "weekly")}}))
        self.git("init", "-q", "-b", "develop")
        self.git("remote", "add", "origin", ".")
        self.porting(PORTING + INDEPENDENT)

    def write_bin(self, name: str, text: str) -> None:
        (self.bin / name).write_text(text)
        (self.bin / name).chmod(0o755)

    def git(self, *args: str) -> None:
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args],
                       cwd=self.repo, check=True, capture_output=True)

    def porting(self, text: str) -> None:
        (self.repo / "PORTING.md").write_text(text)
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", "x")
        self.git("fetch", "-q", "origin", "develop")

    def pr(self, number: int, head: str, *labels: str, state: str = "open", draft: bool = False,
           files: tuple[str, ...] = (), updated: str | None = None) -> None:
        self.db["pr"].append({
            "number": number, "headRefName": head, "headRefOid": f"sha{number}", "isDraft": draft,
            "state": state, "mergedAt": None, "body": "", "labels": [{"name": x} for x in labels],
            "files": [{"path": f} for f in files], "updatedAt": updated or ago(hours=5)})

    def issue(self, number: int, body: str = "", *labels: str) -> None:
        self.db["issue"].append({"number": number, "body": body, "state": "open",
                                 "labels": [{"name": x} for x in labels or ("auto",)]})

    def ci(self, pr: int, mac: str = "success", note: str | None = None, attempt: int = 1,
           updated: str | None = None) -> None:
        """One finished CI run whose macOS job ends in `mac`; a `note` means it never started."""
        jobs = [{"id": pr * 10 + i, "name": f"build-and-test ({system}, x)", "status": "completed",
                 "conclusion": mac if i == 2 else "success",
                 "steps": [] if i == 2 and note else [{"name": "s"}]}
                for i, system in enumerate(SYSTEMS)]
        self.db["notes"][str(pr * 10 + 2)] = [note] if note else []
        self.db["run"].append({
            "id": pr * 100, "workflow_id": 1, "head_repository": {"full_name": "FrancisCuarto/orbit-engine"}, "sha": f"sha{pr}", "jobs": jobs,
            "status": "completed", "conclusion": "success" if mac == "success" else "failure",
            "run_attempt": attempt, "updated_at": updated or ago(hours=4)})

    def run_script(self, *cmd: str) -> tuple[int, str]:
        db = self.root / "db.json"
        db.write_text(json.dumps(self.db))
        env = {**os.environ, "PATH": f"{self.bin}:{os.environ['PATH']}", "GH_DB": str(db),
               "HOME": str(self.root)}
        res = subprocess.run(cmd, cwd=self.repo, env=env, text=True, capture_output=True)
        return res.returncode, res.stdout + res.stderr

    def check(self, script: str, code: int, text: str, writes: tuple[str, ...] = ()) -> None:
        got, out = self.run_script("bash", f"scripts/{script}")
        self.assertEqual(got, code, out)
        self.assertIn(text, out)
        log = self.root / "db.json.log"
        lines = log.read_text().splitlines() if log.exists() else []
        self.assertEqual(len(lines), len(writes), lines)
        for line, prefix in zip(lines, writes):
            self.assertTrue(line.startswith(prefix), line)

    def port(self, code: int, text: str, *writes: str) -> None:
        self.check("orca-precheck.sh", code, text, writes)

    def dev(self, code: int, text: str, *writes: str) -> None:
        self.check("orca-dev-precheck.sh", code, text, writes)

    # --- ports ---

    def test_port_nothing_waiting(self) -> None:
        self.port(0, "TASK curve.a")

    def test_port_waiting_with_independent_task(self) -> None:
        self.pr(1, "port/curve.a", "godot-port", "godot-port-blocked")
        self.port(0, "TASK ui.box")

    def test_port_waiting_with_only_dependent_tasks(self) -> None:
        self.porting(PORTING)
        self.pr(1, "port/curve.a", "godot-port", "godot-port-blocked")
        self.port(1, "depends on or overlaps a waiting pull request (#1)")

    def test_port_pile_up_limit(self) -> None:
        for n in (1, 2, 3):
            self.pr(n, f"port/z.{n}", "godot-port", "godot-port-blocked")
        self.port(1, "3 pull requests are waiting")

    def test_port_rejected_task_is_skipped(self) -> None:
        self.pr(1, "port/curve.a", "godot-port", state="closed")
        self.port(0, "TASK ui.box")

    def test_port_no_task_ready_asks_once(self) -> None:
        self.porting("- [!] a.a — x — deps: — — n\n- [ ] a.b — x — deps: a.a — n\n")
        self.port(1, "No task ready", "issue create -R FrancisCuarto/orbit-engine --label godot-port-blocked")

    def test_port_blocked_issue_pauses(self) -> None:
        self.issue(5, "", "godot-port-blocked")
        self.port(1, "waiting for a human")

    def test_port_backlog_finished(self) -> None:
        self.porting("- [x] a.a — x — deps: — — n\n")
        self.port(1, "No pending tasks")

    def test_port_resumes_open_draft(self) -> None:
        self.pr(1, "port/curve.a", "godot-port", draft=True)
        self.port(0, "RESUME 1")

    def test_port_resumes_when_green_even_at_the_limit(self) -> None:
        for n in (1, 2, 3):
            self.pr(n, f"port/z.{n}", "godot-port", "godot-port-blocked")
        self.pr(4, "port/curve.a", "godot-port")
        self.ci(4)
        self.port(0, "RESUME 4")

    def test_port_resumes_a_real_failure(self) -> None:
        self.pr(1, "port/curve.a", "godot-port")
        self.ci(1, "failure")
        self.port(0, "RESUME 1")

    # --- CI that never ran ---

    def test_no_runner_is_relaunched_and_other_work_goes_on(self) -> None:
        self.pr(1, "port/curve.a", "godot-port")
        self.ci(1, "cancelled", NO_RUNNER)
        self.port(0, "TASK ui.box", "run rerun 100 --failed")

    def test_no_runner_waits_between_retries(self) -> None:
        self.pr(1, "port/curve.a", "godot-port")
        self.ci(1, "cancelled", NO_RUNNER, updated=ago(hours=1))
        self.port(0, "TASK ui.box")

    def test_no_runner_stops_at_the_last_attempt(self) -> None:
        self.pr(1, "port/curve.a", "godot-port")
        self.ci(1, "cancelled", NO_RUNNER, attempt=6)
        self.port(0, "TASK ui.box", "pr edit 1 -R FrancisCuarto/orbit-engine --add-label godot-port-blocked",
                  "pr comment 1")

    def test_billing_goes_to_the_owner_without_retries(self) -> None:
        self.pr(1, "port/curve.a", "godot-port")
        self.ci(1, "failure", BILLING)
        self.port(0, "TASK ui.box", "pr edit 1", "pr comment 1")

    def test_a_blocked_pr_is_never_touched(self) -> None:
        self.pr(1, "port/curve.a", "godot-port", "godot-port-blocked")
        self.ci(1, "cancelled", NO_RUNNER)
        self.port(0, "TASK ui.box")

    def test_a_refused_relaunch_goes_to_a_human_and_other_work_goes_on(self) -> None:
        self.pr(1, "port/curve.a", "godot-port")
        self.ci(1, "cancelled", NO_RUNNER)
        self.db["rerun_fails"] = 1
        self.port(0, "TASK ui.box", "run rerun 100", "pr edit 1", "pr comment 1")

    def test_ci_of_a_fork_with_the_same_commit_is_ignored(self) -> None:
        self.pr(1, "port/curve.a", "godot-port")
        self.ci(1)
        self.db["run"][0]["head_repository"] = {"full_name": "someone/orbit-engine"}
        self.assertEqual(self.run_script(sys.executable, "scripts/orca-next.py", "ci", "1"), (0, "missing\n"))

    def test_ci_states(self) -> None:
        for n, (mac, note, want) in enumerate([
            ("success", None, "green"), ("failure", None, "failed"), ("cancelled", None, "failed"),
            ("cancelled", NO_RUNNER, "infra"), ("failure", BILLING, "billing"),
            ("skipped", None, "missing"),
        ], start=1):
            self.pr(n, "x")
            self.ci(n, mac, note)
            if mac == "skipped":
                self.db["run"][-1]["conclusion"] = "success"
            self.assertEqual(self.run_script(sys.executable, "scripts/orca-next.py", "ci", str(n)),
                             (0, want + "\n"))
        self.db["run"][0]["status"] = "in_progress"
        self.assertEqual(self.run_script(sys.executable, "scripts/orca-next.py", "ci", "1"),
                         (0, "pending\n"))
        self.pr(50, "x")
        self.assertEqual(self.run_script(sys.executable, "scripts/orca-next.py", "ci", "50"),
                         (0, "missing\n"))

    # --- continuous development ---

    def test_dev_nothing_waiting(self) -> None:
        self.issue(12, "Depende de: #11")
        self.issue(11, "Depende de: ninguna")
        self.dev(0, "ISSUE 11")

    def test_dev_plans_when_no_issue_is_left(self) -> None:
        self.dev(0, "PLAN")

    def test_dev_waiting_with_independent_issue(self) -> None:
        self.pr(1, "feature/auto-11-x", "auto", "necesita-humano", files=("crates/a/src/dsl.rs",))
        self.issue(11)
        self.issue(12, "Depende de: #11")
        self.issue(13, "- Modificar: `crates/a/src/types.rs`, `dsl.rs`\n\nDepende de: ninguna")
        self.issue(14, "- Modificar: `crates/a/src/sim.rs`\n\n**Depende de:** ninguna")
        self.dev(0, "ISSUE 14")

    def test_dev_waiting_with_only_dependent_issues(self) -> None:
        self.pr(1, "feature/auto-11-x", "auto", "necesita-humano")
        self.issue(11)
        self.issue(12, "**Depende de:** #11")
        self.dev(1, "depends on or overlaps a waiting pull request (#1)")

    def test_dev_does_not_plan_while_a_pr_waits(self) -> None:
        self.pr(1, "docs/auto-plan-x", "auto", "necesita-humano")
        self.dev(1, "waiting pull request (#1)")

    def test_dev_merged_issue_still_open_is_done(self) -> None:
        self.pr(1, "feature/auto-11-x", "auto", state="merged")
        self.issue(11)
        self.issue(12, "Depende de: #11")
        self.dev(0, "ISSUE 12")

    def test_dev_pile_up_limit(self) -> None:
        for n in (1, 2, 3):
            self.pr(n, f"feature/auto-{n}-x", "auto", "necesita-humano")
        self.issue(20)
        self.dev(1, "3 pull requests are waiting")

    def test_dev_no_issue_ready_asks_once(self) -> None:
        self.issue(9, "", "bug")
        self.issue(12, "Depende de: #9")
        self.dev(1, "No task ready", "issue create")
        (self.root / "db.json.log").unlink()
        self.issue(13, "", "auto", "necesita-humano")
        self.dev(1, "No task ready")

    def test_dev_relaunches_and_takes_other_work(self) -> None:
        self.pr(1, "feature/auto-11-x", "auto")
        self.ci(1, "cancelled", NO_RUNNER)
        self.issue(11)
        self.issue(12)
        self.dev(0, "ISSUE 12", "run rerun 100 --failed")

    def test_dev_pausa_stops_everything(self) -> None:
        self.pr(1, "feature/auto-11-x", "auto")
        self.ci(1, "cancelled", NO_RUNNER)
        self.issue(9, "", "pausa")
        self.dev(1, "Paused")

    def test_dev_run_still_working(self) -> None:
        self.pr(1, "feature/auto-11-x", "auto", draft=True, updated=ago(minutes=10))
        self.dev(1, "still working")

    def test_dev_fresh_comment_on_a_waiting_pr_is_not_a_run(self) -> None:
        self.pr(1, "feature/auto-11-x", "auto", "necesita-humano", updated=ago(minutes=10))
        self.issue(12)
        self.dev(0, "ISSUE 12")

    def test_dev_low_quota(self) -> None:
        self.issue(12)
        self.write_bin("agy", "#!/bin/sh\nprintf 'Gemini\\tWeekly Limit Remaining\\t3%%\\n'\n")
        self.dev(1, "NO  agy")


if __name__ == "__main__":
    unittest.main()
