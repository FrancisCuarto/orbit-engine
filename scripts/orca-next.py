#!/usr/bin/env python3
"""Decides what an Orca automation does next. Used by the prechecks and by the agent they start.

  orca-next.py port|dev  Prints RESUME <pr>, TASK <PORTING.md id>, ISSUE <n> or PLAN (exit 0),
                         or why nothing can start (exit 1). It also relaunches CI jobs that GitHub
                         never started, and labels for a human the PRs that need the owner.
  orca-next.py ci <pr>   Prints green, failed, pending, missing, infra (GitHub gave no runner) or
                         billing (GitHub refuses to start jobs until the owner fixes the account).
"""

from datetime import datetime, timedelta, timezone
import json
from pathlib import PurePosixPath
import re
import subprocess
import sys

REPO = "FrancisCuarto/orbit-engine"
SYSTEMS = ("ubuntu-", "windows-", "macos-")
MAX_WAITING = 3  # open PRs waiting (for a human or for CI) before new work pauses
MAX_ATTEMPTS = 6  # CI attempts per commit, counting the first
RETRY_AFTER = timedelta(hours=3)
LABELS = {"port": ("godot-port", "godot-port-blocked"), "dev": ("auto", "necesita-humano")}


def run(*args):
    return subprocess.run(args, check=True, text=True, stdout=subprocess.PIPE).stdout


def gh(*args):
    return json.loads(run("gh", *args))


def listing(kind, fields, *args):
    return gh(kind, "list", "-R", REPO, "--author", "@me", "--limit", "500", "--json", fields, *args)


def names(item):
    return {label["name"] for label in item["labels"]}


def ci(sha):
    """State of the latest CI runs of a commit, and the runs with jobs that never started."""
    latest = {}
    runs = gh("api", f"repos/{REPO}/actions/runs?head_sha={sha}&event=pull_request&per_page=100")
    for r in runs["workflow_runs"]:  # newest first
        if (r["head_repository"] or {}).get("full_name") == REPO:  # a fork can hold the same commit
            latest.setdefault(r["workflow_id"], r)
    states, passed, unstarted = set(), set(), []
    for r in latest.values():
        found = set()
        for job in gh("api", f"repos/{REPO}/actions/runs/{r['id']}/jobs?per_page=100")["jobs"]:
            if job["status"] != "completed" or job["conclusion"] == "skipped":
                continue
            if job["conclusion"] == "success":
                passed |= {s for s in SYSTEMS if job["name"].startswith(f"build-and-test ({s}")}
                continue
            notes = "" if job["steps"] else " ".join(
                n["message"] for n in gh("api", f"repos/{REPO}/check-runs/{job['id']}/annotations"))
            if re.search("payments|spending limit|billing", notes, re.I):
                found.add("billing")
            elif re.search("not acquired|not started", notes, re.I):
                found.add("infra")
            else:
                found.add("failed")
        if "infra" in found:
            unstarted.append(r)
        if r["status"] != "completed":
            found.add("pending")
        elif r["conclusion"] != "success" and not found:
            found.add("failed")
        states |= found
    for state in ("billing", "failed", "pending", "infra"):
        if state in states:
            return state, unstarted
    return ("green" if len(passed) == len(SYSTEMS) else "missing"), unstarted


def leave_for_human(pr, label, why):
    run("gh", "pr", "edit", str(pr), "-R", REPO, "--add-label", label)
    run("gh", "pr", "comment", str(pr), "-R", REPO, "--body",
        f"Left for a human: {why} Then relaunch the failed checks and remove the label `{label}`: "
        "the next run merges the PR if it is approved and green.")
    print(f"PR #{pr} left for a human: {why}")


def retry(pr, runs, label):
    if any(r["run_attempt"] >= MAX_ATTEMPTS for r in runs):
        leave_for_human(pr, label, f"GitHub gave no runner in {MAX_ATTEMPTS} attempts. Wait until it has runners.")
        return
    for r in runs:
        if datetime.now(timezone.utc) - datetime.fromisoformat(r["updated_at"].replace("Z", "+00:00")) < RETRY_AFTER:
            continue
        try:
            run("gh", "run", "rerun", str(r["id"]), "--failed", "-R", REPO)
        except subprocess.CalledProcessError:
            leave_for_human(pr, label, "GitHub gave no runner and refuses to relaunch the job.")
            return
        print(f"PR #{pr}: relaunched CI, GitHub had given no runner (attempt {r['run_attempt'] + 1} of {MAX_ATTEMPTS})")


def port_task(prs):
    """First pending task with its deps done and no PR, open or rejected by a human."""
    tasks = re.findall(r"^- \[(.)\] (\S+) — .*deps: (.+?)(?: — .*)?$",
                       run("git", "show", "origin/develop:PORTING.md"), re.M)
    done = {name for mark, name, _ in tasks if mark == "x"} | {"—"}
    pending = [(name, deps) for mark, name, deps in tasks if mark == " "]
    if not pending:
        sys.exit("No pending tasks")
    closed = listing("pr", "headRefName,mergedAt", "--label", "godot-port", "--state", "closed")
    taken = {p["headRefName"] for p in prs + [c for c in closed if not c["mergedAt"]]}
    for name, deps in pending:
        if f"port/{name}" not in taken and set(re.split(r",\s*", deps)) <= done:
            return f"TASK {name}"
    return None


def issues_of(prs):
    """Numbers of the issues that these PRs implement."""
    return {n for p in prs for n in re.findall(r"^feature/auto-(\d+)-", p["headRefName"])
            + re.findall(r"Closes #(\d+)", p["body"])}


def dev_task(prs):
    """Oldest open issue with its deps closed that shares no file with an open PR."""
    # Merging into develop doesn't close the issue: one with a merged PR is done even if still open.
    done = issues_of(listing("pr", "headRefName,body", "--label", "auto", "--state", "merged"))
    issues = sorted((i for i in listing("issue", "number,labels,body", "--state", "open")
                     if str(i["number"]) not in done), key=lambda i: i["number"])
    still_open = {str(i["number"]) for i in issues} | {str(p["number"]) for p in prs}
    taken = issues_of(prs)
    touched = {PurePosixPath(f["path"]).name for p in prs for f in p["files"]}
    issues = [i for i in issues if "auto" in names(i) and "necesita-humano" not in names(i)]
    if not issues and not prs:
        return "PLAN"
    for i in issues:
        lines = re.findall(r"^\W*depende\s+de\W*:(.*)$", i["body"], re.I | re.M)
        deps = set(re.findall(r"#(\d+)", " ".join(lines)))
        # Issues name files in backticks, often without the folder: compare file names only.
        files = {PurePosixPath(f).name for f in re.findall(r"`([^`\n]+)`", i["body"])}
        if str(i["number"]) not in taken and not deps & still_open and not files & touched:
            return f"ISSUE {i['number']}"
    return None


def main(kind):
    label, blocked = LABELS[kind]
    prs = listing("pr", "number,isDraft,headRefName,headRefOid,labels,body,files", "--label", label, "--state", "open")
    resume = []
    for p in sorted(prs, key=lambda p: p["number"]):
        if blocked in names(p):
            continue
        state, runs = ("draft", []) if p["isDraft"] else ci(p["headRefOid"])
        if state == "infra":
            retry(p["number"], runs, blocked)
        elif state == "billing":
            leave_for_human(p["number"], blocked, "GitHub refuses to start CI until the account's billing is fixed.")
        elif state != "pending":
            resume.append(p["number"])
    if resume:
        return f"RESUME {resume[0]}"
    waiting = ", ".join(f"#{p['number']}" for p in prs)
    if len(prs) >= MAX_WAITING:
        sys.exit(f"{len(prs)} pull requests are waiting ({waiting}): no new work until one is merged or closed")
    task = port_task(prs) if kind == "port" else dev_task(prs)
    if task:
        return task
    if prs:
        sys.exit(f"Everything left depends on or overlaps a waiting pull request ({waiting})")
    if not listing("issue", "number", "--label", blocked, "--state", "open"):
        title, body = {
            "port": ("Godot porting: no task ready",
                     "Every pending task in PORTING.md depends on a blocked [!] or rejected task. "
                     "Unblock or remove those tasks, then close this issue."),
            "dev": ("Desarrollo continuo: ninguna tarea lista",
                    "Todos los issues `auto` abiertos dependen de otros que siguen abiertos. "
                    "Resuelve o corrige esas dependencias y cierra este issue."),
        }[kind]
        labels = ("--label", blocked) + (("--label", label) if kind == "dev" else ())
        run("gh", "issue", "create", "-R", REPO, *labels, "--title", title, "--body", body)
    sys.exit("No task ready: an open issue asks a human to look")


if __name__ == "__main__":
    try:
        if sys.argv[1] == "ci":
            print(ci(gh("pr", "view", sys.argv[2], "-R", REPO, "--json", "headRefOid")["headRefOid"])[0])
        else:
            print(main(sys.argv[1]))
    except subprocess.CalledProcessError as error:
        sys.exit(f"Failed: {' '.join(error.cmd[:4])}")
