#!/usr/bin/env bash
# Orca runs this before each scheduled port run; a non-zero exit skips the run (no tokens spent).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
MAX_OPEN_PRS="${MAX_OPEN_PRS:-1}"
git fetch -q origin develop
# Same rule as the skill: some `[ ]` task whose deps are all `[x]`.
awk '/^- \[x\] /{done[$3]=1}
     /^- \[ \] / && match($0, /deps: [^ ,]+(, [^ ,]+)*/){deps[++n]=substr($0, RSTART+6, RLENGTH-6)}
     END{for(i=1;i<=n;i++){k=split(deps[i],a,", "); ok=1
           for(j=1;j<=k;j++) if(a[j]!="—" && !(a[j] in done)) ok=0
           if(ok) exit 0}
         exit 1}' <<<"$(git show origin/develop:PORTING.md 2>/dev/null)" || { echo "No task ready"; exit 1; }
open=$(gh pr list --label godot-port --state open --json number --jq length)
[ "$open" -lt "$MAX_OPEN_PRS" ] || { echo "$open port PR(s) awaiting review"; exit 1; }
echo "OK"
