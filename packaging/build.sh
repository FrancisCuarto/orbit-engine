#!/usr/bin/env bash
# Builds the Linux and Windows installers into dist/. Needs only Docker.
# To export games for macOS too, they need target/players/macos, made on a Mac (macos/build.sh).
# MEMORY and JOBS limit what the build uses (default: 6 GB, 4 jobs).
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" != --inside ]; then
    docker build -t orbit-engine-packaging packaging
    mkdir -p target/packaging dist
    exec docker run --rm --user "$(id -u):$(id -g)" \
        --memory "${MEMORY:-6g}" --memory-swap "${MEMORY:-6g}" --cpus "${JOBS:-4}" \
        -v "$PWD:/work" -w /work -e HOME=/tmp -e CARGO_BUILD_JOBS="${JOBS:-4}" \
        -e CARGO_HOME=/work/target/packaging/cargo -e CARGO_TARGET_DIR=/work/target/packaging \
        orbit-engine-packaging packaging/build.sh --inside
fi

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=$CARGO_TARGET_DIR
linux=x86_64-unknown-linux-gnu windows=x86_64-pc-windows-gnu
for target in $linux $windows; do
    cargo build --locked --release --target $target -p motor-cli -p motor-studio -p motor-player
done
packaging/player.sh linux $linux "$out/$linux/release/motor-player" target/players
packaging/player.sh windows $windows "$out/$windows/release/motor-player.exe" target/players
for target in $linux $windows; do
    packaging/stage.sh $target "$out/files-$target"
done
packaging/linux/build.sh "$out/$linux/release" "$out/files-$linux" "$version" dist
makensis -V2 -DVERSION="$version" -DBIN="$PWD/target/packaging/$windows/release" \
    -DFILES="$PWD/target/packaging/files-$windows" -DOUT="$PWD/dist/OrbitEngine-Windows-Setup.exe" \
    packaging/windows/installer.nsi
ls -lh dist
