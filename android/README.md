# Android ARM64 server experiment

One evaluation APK for phones and tablets that run Android 9 or newer and
support `arm64-v8a`. The launcher prepares a private Linux VM with LarOS
0.3.4, Docker and Compose and opens the original Store on the device.
No Android root, additional terminal app or remote server is required by
the design. This is a prototype. Android device validation is pending.

## Build

Use a fresh directory outside the repository. The build uses Debian 13
with Docker, git, bash, apt, patchelf, binutils, coreutils, curl, dpkg, cpio, kmod, e2fsprogs with
tar input, gzip, xz-utils, Python 3, zip, rustup, Node 22 with npm, JDK 17 or 21 and the Android SDK
(platform 36 and build-tools 36.0.0). Set ANDROID_HOME or supply ANDROID_JAR
and BUILD_TOOLS. The Linux integration test needs qemu-system-arm.

```sh
work=$(mktemp -d)
android/guest/build.sh "$work"
android/runtime/minimal.sh "$work"
android/runtime/termux.sh "$work"
android/test.sh "$work/assets/disk.gz"
python3 -B android/tests/guest.py "$work"
android/package.sh "$work"
```

The output is `$work/laros-arm64-test.apk`. The generated evaluation key
is local to this directory and uses a well-known test password. Keep it
private and never use it for a release. No production signing or publishing
is part of this experiment. For a Linux-only emulator test see
[runtime/README.md](runtime/README.md). The GNU loader is for development
and may terminate under Android syscall restrictions.

## What to verify on a phone

1. Install on an unmodified ARM64 device. Start from the foreground. Accept
   notifications for a persistent stop action. The first boot needs at least
   2 GiB of free space for preparation. Budget more for images and data.
   A 12 GiB sparse volume grows as it is used. The VM requests one third of
   physical RAM, clamped to 1024–3072 MiB. These are experimental defaults.
2. Open the panel, create the owner immediately and install Memos from the
   Store. Check DNS, TLS and the public registry on the actual Wi-Fi network.
   Create a note, stop from the notification and restart. Check the note.
3. Repeat with a multi-service application, screen off, network changes,
   low storage and an Android restart. Check power and thermal behavior.
   A foreground service can be stopped by Android. Starting again is manual.

Only loopback is exposed. Other apps on the same device can reach localhost.
Test on a trusted device with no sensitive data. The guest reports Docker
TCP ports above 1023. Reserved or occupied ports, UDP, LAN discovery, VPN,
USB, GPUs and host network settings require separate work. Android controls
its own kernel and devices. Do not assume features intended for a dedicated
Linux machine work inside this guest. Online updates of the guest OS and
in-place guest migrations are not implemented. Back up externally before
uninstalling. Uninstalling removes the server and all its data.

## Source and license handling

The guest uses the signed Debian trixie package index from 2026-11-21.
`guest/packages.json` pins binary package hashes. `guest/sources.sha256`
identifies their corresponding Debian source archives and patches.
Original package notices are in the APK under assets/guest-notices and inside the guest under /usr/share/doc and
/usr/share/common-licenses. The server package includes its own license.
QEMU and the guest run as separate programs. The emulator is built from source and its libraries
are resolved from the authenticated Termux index at build time. Retain that
build's hashes and notices. Before redistributing any APK, supply all
corresponding sources and build scripts and verify the applicable notices,
relinking rights and licenses for the selected components. CI does not
publish an APK.

The package download list is larger than the set of ELF objects shipped.
`runtime-notices/inventory.json` records each included ELF, its checksum,
the owning package and version, archive checksum and direct dependencies.
The build emits the same inventory for inspection without posting binaries.
`guest/lar_notices.py` matches the packaged server revision and version
to its source commit. It collects license texts and source links for the
normal ARM64 Cargo dependency tree and non-optional web dependencies.
The resulting list is conservative and can include build-time macros and
types. Update the pinned revision whenever changing the server archive.

For the guest, regenerate the source list from the authenticated Debian 13.8
ARM64 binary and source indexes with
`python3 android/guest/source_index.py Packages.xz Sources.xz`.
Include the source of the kernel behind the signed image, and the
`Built-Using` and `Static-Built-Using` records. The 16 historical versions used by Compose are identified in
`guest/historical-sources.json`. Their 49 source files are pinned in
`guest/historical.sha256` against a signed Debian snapshot. A checksum list alone is not a source offer.

See the [distribution review](DISTRIBUTION.md) before sharing a test build.
