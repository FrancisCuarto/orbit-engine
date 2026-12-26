#!/usr/bin/env bash
# Builds the .deb and the .AppImage. Usage: build.sh <dir with binaries> <staged files> <version> <dist>
set -euo pipefail
bin=$1 files=$2 version=$3 dist=$4
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/root

install -Dm755 -t "$root/usr/bin" "$bin/motor-studio" "$bin/motor-cli"
install -Dm644 "$here/orbit-engine.desktop" "$root/usr/share/applications/orbit-engine.desktop"
install -Dm644 "$here/orbit-engine.xml" "$root/usr/share/mime/packages/orbit-engine.xml"
install -Dm644 "$here/../assets/orbit-engine.svg" "$root/usr/share/icons/hicolor/scalable/apps/orbit-engine.svg"
install -Dm644 "$here/../assets/orbit-engine-256.png" "$root/usr/share/icons/hicolor/256x256/apps/orbit-engine.png"
mkdir -p "$root/usr/share/doc/orbit-engine"
cat "$files/NOTICE.txt" "$files/LICENSE.txt" "$files/THIRD-PARTY-LICENSES.txt" >"$root/usr/share/doc/orbit-engine/copyright"
install -Dm644 "$files/Guia.md" "$root/usr/share/doc/orbit-engine/Guia.md"
install -Dm644 "$files/Guide.md" "$root/usr/share/doc/orbit-engine/Guide.md"
mkdir -p "$root/usr/share/orbit-engine"
cp -r "$files/examples" "$files/players" "$root/usr/share/orbit-engine/"
chmod -R u=rwX,go=rX "$root"
desktop-file-validate "$root/usr/share/applications/orbit-engine.desktop"

# AppImage: the runtime followed by a squashfs of the app folder
app=$work/app
cp -r "$root" "$app"
install -m755 "$here/AppRun" "$app/AppRun"
cp "$here/orbit-engine.desktop" "$here/../assets/orbit-engine-256.png" "$app/"
mv "$app/orbit-engine-256.png" "$app/orbit-engine.png"
ln -s orbit-engine.png "$app/.DirIcon"
mksquashfs "$app" "$work/app.squashfs" -root-owned -noappend -comp zstd -quiet -no-progress
cat "$APPIMAGE_RUNTIME" "$work/app.squashfs" >"$dist/OrbitEngine-Linux.AppImage"
chmod 755 "$dist/OrbitEngine-Linux.AppImage"

# .deb (Studio loads the window, keyboard and Vulkan libraries when it starts)
mkdir "$root/DEBIAN"
cat >"$root/DEBIAN/control" <<CONTROL
Package: orbit-engine
Version: $version
Architecture: amd64
Maintainer: IV Orbit <https://ivorbitgames.online>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= 2.35), libgcc-s1, libudev1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libvulkan1
Recommends: mesa-vulkan-drivers | vulkan-icd, xdg-desktop-portal
Section: devel
Priority: optional
Homepage: https://ivorbitgames.online/herramientas/orbit-engine
Description: Create 2D and 3D games without programming
 Orbit Engine Studio is a visual game editor with a built-in AI assistant.
 Includes motor-cli, which lets AI agents build and play-test games (MCP).
CONTROL
dpkg-deb --root-owner-group --build "$root" "$dist/OrbitEngine-Linux.deb" >/dev/null
