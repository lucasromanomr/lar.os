#!/usr/bin/env bash
# A minimal fabricated Android ELF graph exercises packaging without an Android host.
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
prefix=termux/unpacked/data/data/com.termux/files/usr
mkdir -p "$prefix"/{bin,lib/pulseaudio}
touch termux/packages.sha256
mkdir -p "$prefix/share/LICENSES" "$prefix/share/doc/libhelper"
echo "Test license" > "$prefix/share/LICENSES/fixture.txt"
ln -s ../../LICENSES/fixture.txt "$prefix/share/doc/libhelper/copyright"
echo '.global _start
_start: ret' | aarch64-linux-gnu-as -o start.o
linker=(aarch64-linux-gnu-ld -z max-page-size=16384 --no-as-needed)
"${linker[@]}" -shared -o "$prefix/lib/pulseaudio/libpulsecommon-test.so" start.o
"${linker[@]}" -shared -soname libslirp.so -rpath /data/data/com.termux/files/usr/lib/pulseaudio -o "$prefix/lib/libslirp.so" start.o -L"$prefix/lib/pulseaudio" -lpulsecommon-test
"${linker[@]}" -pie --dynamic-linker=/system/bin/linker64 -o "$prefix/bin/qemu-system-aarch64" \
    -rpath-link="$prefix/lib/pulseaudio" start.o "$prefix/lib/libslirp.so"
mkdir -p termux/archives termux/unpacked/DEBIAN
chmod 0755 termux/unpacked/DEBIAN
printf 'Package: test-lib\nVersion: 1\nArchitecture: arm64\nMaintainer: Test <test@example.org>\nDescription: Test fixture\n' >termux/unpacked/DEBIAN/control
dpkg-deb --root-owner-group --build termux/unpacked termux/archives/fixture.deb
python3 -B "$src/termux_stage.py" "$work"
grep -q '"package": "test-lib"' runtime-notices/inventory.json
(
    cd runtime/lib/arm64-v8a
    sha256sum --check "$work/runtime-notices/runtime.sha256"
    cmp libqemu.so "$work/$prefix/bin/qemu-system-aarch64"
    cmp libpulsecommon-test.so "$work/$prefix/lib/pulseaudio/libpulsecommon-test.so"
    cmp libslirp.so "$work/$prefix/lib/libslirp.so"
    cmp "$work/runtime-notices/libhelper.txt" "$work/runtime-notices/license-fixture.txt"
    test ! -e libloader.so
)
mv "$prefix/lib/pulseaudio/libpulsecommon-test.so" "$work/outside"
ln -s "$work/outside" "$prefix/lib/pulseaudio/libpulsecommon-test.so"
if python3 -B "$src/termux_stage.py" "$work" 2>error; then exit 1; fi
grep -q 'Invalid package file' error
