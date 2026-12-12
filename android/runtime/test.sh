#!/usr/bin/env bash
# A minimal fabricated Android ELF graph exercises packaging without an Android host.
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
prefix=termux/unpacked/data/data/com.termux/files/usr
mkdir -p "$prefix"/{bin,lib}
touch termux/packages.sha256
echo '.global _start
_start: ret' | aarch64-linux-gnu-as -o start.o
linker=(aarch64-linux-gnu-ld -z max-page-size=16384 --no-as-needed)
"${linker[@]}" -shared -soname libhelper.so.1 -o "$prefix/lib/libhelper.so.1" start.o
"${linker[@]}" -shared -soname libslirp.so -o "$prefix/lib/libslirp.so" start.o "$prefix/lib/libhelper.so.1"
"${linker[@]}" -pie --dynamic-linker=/system/bin/linker64 -o "$prefix/bin/qemu-system-aarch64" \
    -rpath-link="$prefix/lib" start.o "$prefix/lib/libslirp.so"
python3 -B "$src/termux_stage.py" "$work"
(
    cd runtime/lib/arm64-v8a
    sha256sum --check "$work/runtime-notices/runtime.sha256"
    cmp libqemu.so "$work/$prefix/bin/qemu-system-aarch64"
    cmp libdep_libhelper.so.1.so "$work/$prefix/lib/libhelper.so.1"
    cmp libdep_libslirp.so.so "$work/$prefix/lib/libslirp.so"
    test ! -e libloader.so
)
mv "$prefix/lib/libhelper.so.1" "$work/outside"
ln -s "$work/outside" "$prefix/lib/libhelper.so.1"
if python3 -B "$src/termux_stage.py" "$work" 2>error; then exit 1; fi
grep -q 'Invalid package file' error
