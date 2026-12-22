#!/usr/bin/env bash
# Orca runs this before each scheduled port run; a non-zero exit skips the run (no tokens spent).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
git fetch -q origin develop
n=$(gh pr list --author "@me" --label godot-port-blocked --state open --json number --jq length)
n=$((n + $(gh issue list --author "@me" --label godot-port-blocked --state open --json number --jq length)))
[ "$n" -eq 0 ] || { echo "$n port PR(s)/issue(s) waiting for a human"; exit 1; }
n=$(gh pr list --author "@me" --label godot-port --state open --json number --jq length)
[ "$n" -eq 0 ] || { echo "OK: resume the open port PR"; exit 0; }
# Tasks whose PR a human closed without merging are skipped (same rule as the skill).
rejected=$(gh pr list --author "@me" --label godot-port --state closed --limit 500 --json headRefName,mergedAt \
  --jq '.[] | select(.mergedAt == null) | .headRefName | ltrimstr("port/")' | tr '\n' ' ')
# Same rule as the skill: some `[ ]` task whose deps are all `[x]`. Exit 0 ready, 1 none ready, 2 none pending.
rc=0
awk -v rej=" $rejected " '
  /^- \[x\] /{done[$3]=1}
  /^- \[ \] / && /deps: /{d=$0; sub(/.*deps: /, "", d); sub(/ — .*/, "", d); gsub(/ /, "", d)
                       id[++n]=$4; deps[n]=d}
  END{for(i=1;i<=n;i++){if(index(rej, " " id[i] " ")) continue
        k=split(deps[i],a,","); ok=1
        for(j=1;j<=k;j++) if(a[j]!="—" && !(a[j] in done)) ok=0
        if(ok) exit 0}
      exit (n ? 1 : 2)}' <<<"$(git show origin/develop:PORTING.md 2>/dev/null)" || rc=$?
[ "$rc" -ne 2 ] || { echo "No pending tasks"; exit 1; }
if [ "$rc" -ne 0 ]; then
  # Pending tasks wait on blocked or rejected ones: ask a human once (the open issue pauses runs).
  gh issue create --label godot-port-blocked --title "Godot porting: no task ready" \
    --body "Every pending task in PORTING.md depends on a blocked [!] or rejected task. Unblock or remove those tasks, then close this issue." >/dev/null
  echo "No task ready; opened an issue for a human"; exit 1
fi
echo "OK"
