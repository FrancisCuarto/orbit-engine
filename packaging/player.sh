#!/usr/bin/env bash
# Prepares the player that exported games of one system carry (see crates/motor-export).
# Usage: player.sh <windows|linux|macos> <target triple> <motor-player binary> <players folder>
set -euo pipefail
system=$1 target=$2 binary=$3
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$4/$system"
out=$(cd "$4/$system" && pwd)
case $system in
windows) install -m755 "$binary" "$out/motor-player.exe" ;;
linux) install -m755 "$binary" "$out/motor-player" ;;
macos)
    # A whole app signed ad hoc, with details and resources: exporting only replaces their hashes.
    # It must stay ad hoc, also when Studio is signed with a certificate.
    app=$out/Player.app/Contents
    mkdir -p "$app/MacOS" "$app/Resources"
    install -m755 "$binary" "$app/MacOS/motor-player"
    echo "The game goes here." >"$app/Resources/data.txt"
    cat >"$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>online.ivorbitgames.player</string>
  <key>CFBundleExecutable</key><string>motor-player</string>
  <key>CFBundlePackageType</key><string>APPL</string>
</dict>
</plist>
PLIST
    codesign --force --sign - --digest-algorithm=sha256 "$out/Player.app"
    codesign --verify --strict "$out/Player.app"
    ;;
esac
cd "$here/.."
python3 packaging/licenses.py "$target" "$out/third-party.txt" motor-player
cat NOTICE LICENSE "$out/third-party.txt" >"$out/LICENSES.txt"
rm "$out/third-party.txt"
