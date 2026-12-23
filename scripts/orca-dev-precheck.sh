#!/usr/bin/env bash
# Orca runs this before each scheduled "Desarrollo continuo" run; non-zero skips it (no tokens spent).
# May write to GitHub: see scripts/orca-next.py.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
repo=FrancisCuarto/orbit-engine
n=$(gh issue list -R $repo --author "@me" --label pausa --state open --json number --jq length)
[ "$n" -eq 0 ] || { echo "Paused: an open issue has the 'pausa' label"; exit 1; }
# A run updates its draft PR as it goes; a PR touched in the last 90 min means a run is still working
# (not when it waits for a human: its run is over).
busy=$(gh pr list -R $repo --author "@me" --label auto --state open --json updatedAt,labels \
  --jq "[.[] | select((.updatedAt | fromdateiso8601) > (now - 5400)
    and ([.labels[].name] | index(\"necesita-humano\") | not))] | length")
[ "$busy" -eq 0 ] || { echo "A run is still working on its PR"; exit 1; }
git show origin/develop:scripts/orca-next.py | python3 -I - dev 2>&1
git show origin/develop:scripts/orca-quota.sh | bash -s -- 25
