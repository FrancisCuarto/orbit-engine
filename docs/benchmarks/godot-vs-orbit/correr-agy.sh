#!/usr/bin/env bash
# Usage: correr.sh <godot|orbit> <run number> <crear|cambiar>
# Same prompts as the Claude run; Antigravity CLI (agy), clean HOME per run, one pinned model.
set -u
A="$(cd "$(dirname "$0")" && pwd)"; B="$(dirname "$A")"; engine=$1; n=$2; task=$3
MODEL=${MODEL:-gemini-4-carbon-medium}
dir="$A/$engine-$n"; H="$A/home-$engine-$n-$task"
rm -rf "$H"; mkdir -p "$dir" "$A/resultados" "$H/.gemini/antigravity-cli"
printf '{"trustedWorkspaces":["%s"]}\n' "$dir" > "$H/.gemini/antigravity-cli/settings.json"
if [ "$engine" = orbit ]; then
  note="Usa Orbit Engine mediante sus herramientas MCP (servidor orbit). La escena se guarda en juego.dsl."
  HOME="$H" agy mcp add orbit "$B/bin/motor-cli" mcp >/dev/null
else
  note="Usa Godot 4 (comando 'godot', instalado; usa siempre --headless). Crea y edita archivos con tus herramientas de archivos; la terminal solo para ejecutar godot."
fi
cd "$dir"
start=$(date +%s)
HOME="$H" timeout 900 agy --no-server --model "$MODEL" --dangerously-skip-permissions --disable-slash-commands \
  --output-format json -p "$(printf '%s\n\n%s\n' "$note" "$(cat "$B/$task.txt")")" \
  > "$A/resultados/$engine-$n-$task.json" 2> "$A/resultados/$engine-$n-$task.err"
echo "$engine $n $task exit=$? wall=$(( $(date +%s)-start ))s"
