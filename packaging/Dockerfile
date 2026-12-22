# Toolchain that builds the Linux and Windows installers (see build.sh).
# Ubuntu 22.04 on purpose: programs built here also run on every newer distribution.
FROM ubuntu:22.04
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      build-essential ca-certificates curl desktop-file-utils git mingw-w64 nsis pkg-config \
      python3 squashfs-tools \
      libudev-dev libwayland-dev libx11-dev libxkbcommon-dev \
 && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | CARGO_HOME=/opt/cargo sh -s -- -y --no-modify-path \
      --profile minimal --default-toolchain 1.100.1 --target x86_64-pc-windows-gnu
ENV APPIMAGE_RUNTIME=/opt/appimage-runtime
RUN curl -fsSL -o $APPIMAGE_RUNTIME \
      https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
 && echo "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d  $APPIMAGE_RUNTIME" | sha256sum -c
