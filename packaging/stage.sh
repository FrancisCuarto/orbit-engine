#!/usr/bin/env bash
# Collects the files every installer ships. Usage: stage.sh <target triple> <output dir>
set -euo pipefail
target=$1 out=$2
cd "$(dirname "$0")/.."
rm -rf "$out"
mkdir -p "$out"
cp -r examples "$out/examples"
rm -rf "$out"/examples/*/tools # the scripts that make their art and sounds
cp docs/studio.md "$out/Guia.md"
cp docs/studio.en.md "$out/Guide.md"
cp LICENSE "$out/LICENSE.txt"
cp NOTICE "$out/NOTICE.txt"
# The players of exported games, for every system: Studio exports for the three from any of them.
if [ -d target/players ]; then cp -RP target/players "$out/players"; fi
for system in windows linux macos; do
    [ -f "$out/players/$system/LICENSES.txt" ] || echo "WARNING: this installer cannot export games for $system" >&2
done
python3 packaging/licenses.py "$target" "$out/THIRD-PARTY-LICENSES.txt"
