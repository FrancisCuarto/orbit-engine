#!/usr/bin/env bash
# Usage: correr.sh <godot|orbit> <run number> <crear|cambiar>
set -u
B="$(cd "$(dirname "$0")" && pwd)"; engine=$1; n=$2; task=$3
dir="$B/$engine-$n"; mkdir -p "$dir" "$B/resultados"; cd "$dir"
common=(-p --model claude-sonnet-5-5 --effort medium --output-format json --setting-sources ""
  --strict-mcp-config --disable-slash-commands --permission-mode acceptEdits
  --tools "Read,Write,Edit,Glob,Grep,Bash" --max-budget-usd 2)
if [ "$engine" = orbit ]; then
  note="Usa Orbit Engine mediante sus herramientas MCP (mcp__orbit__*). La escena se guarda en juego.dsl."
  cfg="{\"mcpServers\":{\"orbit\":{\"command\":\"$B/bin/motor-cli\",\"args\":[\"mcp\"]}}}"
  extra=(--mcp-config "$cfg" --allowedTools "Read,Write,Edit,Glob,Grep,mcp__orbit,Bash(ls:*)")
else
  note="Usa Godot 4 (comando 'godot', instalado; usa siempre --headless). Crea y edita archivos con Write y Edit; Bash solo para ejecutar godot."
  extra=(--allowedTools "Read,Write,Edit,Glob,Grep,Bash(godot:*),Bash(timeout:*),Bash(ls:*)")
fi
printf '%s\n\n%s\n' "$note" "$(cat "$B/$task.txt")" |
  timeout 900 claude "${common[@]}" "${extra[@]}" > "$B/resultados/$engine-$n-$task.json" 2> "$B/resultados/$engine-$n-$task.err"
echo "$engine $n $task exit=$?"
jq -c '{ok:(.is_error|not), turns:.num_turns, cost:.total_cost_usd, models:(.modelUsage|keys), denied:(.permission_denials|length)}' "$B/resultados/$engine-$n-$task.json"
