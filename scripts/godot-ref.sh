#!/usr/bin/env bash
# Checks out the pinned read-only Godot reference and builds its code graph (AST only, no LLM tokens).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
g=third_party/godot
git submodule update --init --depth 1 "$g"
# Only the code we port from; the rest is large and off-limits (thirdparty licences) or irrelevant.
printf '%s\n' thirdparty/ editor/ platform/ drivers/ modules/ doc/ misc/ main/ > "$g/.graphifyignore"
[ -f "$g/graphify-out/graph.json" ] || graphify update "$g"
