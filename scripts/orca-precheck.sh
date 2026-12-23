#!/usr/bin/env bash
# Orca runs this before each scheduled port run; a non-zero exit skips the run (no tokens spent).
# May write to GitHub: see scripts/orca-next.py.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
git fetch -q origin develop
n=$(gh issue list --author "@me" --label godot-port-blocked --state open --json number --jq length)
[ "$n" -eq 0 ] || { echo "$n port issue(s) waiting for a human"; exit 1; }
git show origin/develop:scripts/orca-next.py | python3 -I - port 2>&1
