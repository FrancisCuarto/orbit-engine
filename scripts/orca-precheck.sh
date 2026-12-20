#!/usr/bin/env bash
# Orca runs this before each scheduled port run; a non-zero exit skips the run (no tokens spent).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
MAX_OPEN_PRS="${MAX_OPEN_PRS:-1}"
git fetch -q origin develop
grep -q '^- \[ \]' <<<"$(git show origin/develop:PORTING.md 2>/dev/null)" || { echo "No pending tasks"; exit 1; }
open=$(gh pr list --label godot-port --state open --json number --jq length)
[ "$open" -lt "$MAX_OPEN_PRS" ] || { echo "$open port PR(s) awaiting review"; exit 1; }
echo "OK"
