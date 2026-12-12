#!/usr/bin/env bash
# Cross-compile just the emulator in the pinned upstream package builder.
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
mkdir -p "${1:?pass a new work directory}"
work=$(realpath "$1")
revision=1e6ed3cb18671944a9fc546e1f0febb84a0a848f
builder=ghcr.io/termux/package-builder@sha256:a58b8997261502293853b8e59005de40c8f691e05ec04dc4dd48b7bbc6f5072b
mkdir "$work/recipes"
cd "$work/recipes"
git init -q
git fetch --no-tags --depth 1 https://github.com/termux/termux-packages.git "$revision"
git checkout -q --detach "$revision"
mkdir packages/laros-qemu
cp -R packages/qemu-system-x86-64-headless/{*.patch,setjmp-aarch64} packages/laros-qemu/
# Reuse the original checksums, Android patches and ARM64 setjmp workaround.
sed -n '1,/^TERMUX_PKG_SHA256=/p; /^termux_step_pre_configure()/,/^}/p' \
    packages/qemu-system-x86-64-headless/build.sh > packages/laros-qemu/build.sh
cat "$src/minimal.recipe" >> packages/laros-qemu/build.sh
# In this disposable container, copy the NDK instead of mounting a FUSE overlay.
toolchain=scripts/build/toolchain/termux_setup_toolchain_30.sh
sed -i '/if ! mountpoint -q/,/^[[:space:]]*fi$/c\    cp -a "$NDK/toolchains/llvm/prebuilt/linux-x86_64/." "$TERMUX_STANDALONE_TOOLCHAIN/"' "$toolchain"
bash -n "$toolchain"
# Export only the resulting package. Keep the builder's own tree private.
mkdir "$work/output"
docker run --rm -v "$PWD:/recipes:ro" -v "$work/output:/output" "$builder" bash -ec '
    cp -R /recipes/. .
    ./build-package.sh -a aarch64 -i laros-qemu
    sudo cp output/laros-qemu_*_aarch64.deb /output/
'
