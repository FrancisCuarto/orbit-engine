#!/usr/bin/env bash
# Builds a universal (Apple Silicon + Intel) app and its .dmg. Runs only on a Mac.
# Without signing variables the app is signed ad hoc and macOS warns the first time it opens.
# To sign and notarize: MACOS_SIGN_IDENTITY, plus APPLE_ID, APPLE_TEAM_ID, APPLE_APP_PASSWORD.
# "build.sh --player" only makes target/players/macos, which the other installers carry.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=11.0
target_dir=${CARGO_TARGET_DIR:-target}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# universal <package>... builds each one for both processors and joins them in $work
universal() {
    for t in aarch64-apple-darwin x86_64-apple-darwin; do
        rustup target add "$t"
        cargo build --locked --release --target "$t" "${@/#/-p}"
    done
    for b in "$@"; do
        lipo -create -output "$work/$b" \
            "$target_dir/aarch64-apple-darwin/release/$b" "$target_dir/x86_64-apple-darwin/release/$b"
    done
}

# LICENSES.txt is the last file of a finished player.
if [ "${1:-}" = --player ] || [ ! -f target/players/macos/LICENSES.txt ]; then
    rm -rf target/players/macos
    universal motor-player
    packaging/player.sh macos aarch64-apple-darwin "$work/motor-player" target/players
fi
if [ "${1:-}" = --player ]; then exit; fi

universal motor-studio motor-cli
app="$work/dmg/Orbit Engine Studio.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" dist
mv "$work/motor-studio" "$work/motor-cli" "$app/Contents/MacOS/"
packaging/stage.sh aarch64-apple-darwin "$work/files"
cp -RP "$work/files/"* "$app/Contents/Resources/"

iconset=$work/orbit-engine.iconset
mkdir "$iconset"
for s in 16 32 128 256 512; do
    sips -z $s $s packaging/assets/orbit-engine-1024.png --out "$iconset/icon_${s}x${s}.png" >/dev/null
    sips -z $((s * 2)) $((s * 2)) packaging/assets/orbit-engine-1024.png --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns -o "$app/Contents/Resources/orbit-engine.icns" "$iconset"

cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Orbit Engine Studio</string>
  <key>CFBundleIdentifier</key><string>online.ivorbitgames.orbit-engine</string>
  <key>CFBundleExecutable</key><string>motor-studio</string>
  <key>CFBundleIconFile</key><string>orbit-engine</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"

sign=(codesign --force --sign "${MACOS_SIGN_IDENTITY:--}")
if [ -n "${MACOS_SIGN_IDENTITY:-}" ]; then sign+=(--options runtime --timestamp); fi
"${sign[@]}" "$app/Contents/MacOS/motor-cli"
"${sign[@]}" "$app"
codesign --verify --deep --strict "$app"

ln -s /Applications "$work/dmg/Applications"
hdiutil create -volname "Orbit Engine" -srcfolder "$work/dmg" -format UDZO -ov dist/OrbitEngine-macOS.dmg
if [ -n "${MACOS_SIGN_IDENTITY:-}" ] && [ -n "${APPLE_ID:-}" ]; then
    xcrun notarytool submit dist/OrbitEngine-macOS.dmg --wait \
        --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD"
    xcrun stapler staple dist/OrbitEngine-macOS.dmg
fi
