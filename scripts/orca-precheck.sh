#!/usr/bin/env bash
# Orca runs this before each scheduled port run; a non-zero exit skips the run (no tokens spent).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
git fetch -q origin develop
n=$(gh pr list --label godot-port-blocked --state open --json number --jq length)
[ "$n" -eq 0 ] || { echo "$n port PR(s) waiting for a human"; exit 1; }
n=$(gh pr list --label godot-port --state open --json number --jq length)
[ "$n" -eq 0 ] || { echo "OK: resume the open port PR"; exit 0; }
# Tasks whose PR a human closed without merging are skipped (same rule as the skill).
rejected=$(gh pr list --label godot-port --state closed --limit 500 --json headRefName,mergedAt \
  --jq '.[] | select(.mergedAt == null) | .headRefName | ltrimstr("port/")' | tr '\n' ' ')
# Same rule as the skill: some `[ ]` task whose deps are all `[x]`.
awk -v rej=" $rejected " '
  /^- \[x\] /{done[$3]=1}
  /^- \[ \] / && /deps: /{d=$0; sub(/.*deps: /, "", d); sub(/ — .*/, "", d); gsub(/ /, "", d)
                       id[++n]=$4; deps[n]=d}
  END{for(i=1;i<=n;i++){if(index(rej, " " id[i] " ")) continue
        k=split(deps[i],a,","); ok=1
        for(j=1;j<=k;j++) if(a[j]!="—" && !(a[j] in done)) ok=0
        if(ok) exit 0}
      exit 1}' <<<"$(git show origin/develop:PORTING.md 2>/dev/null)" || { echo "No task ready"; exit 1; }
echo "OK"
