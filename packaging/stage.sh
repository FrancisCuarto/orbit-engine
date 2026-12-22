#!/usr/bin/env bash
# Collects the files every installer ships. Usage: stage.sh <target triple> <output dir>
set -euo pipefail
target=$1 out=$2
cd "$(dirname "$0")/.."
rm -rf "$out"
mkdir -p "$out"
cp -r examples "$out/examples"
rm -rf "$out/examples/nova/herramientas" # the scripts that draw Nova's art
cp docs/studio.md "$out/Guia.md"
cp docs/studio.en.md "$out/Guide.md"
cp LICENSE "$out/LICENSE.txt"
cp NOTICE "$out/NOTICE.txt"
python3 packaging/licenses.py "$target" "$out/THIRD-PARTY-LICENSES.txt"
