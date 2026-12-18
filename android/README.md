# LarOS for Android ARM64

Run LarOS and Docker locally on an ARM64 phone or tablet. The launcher starts
a private Linux VM and opens the LarOS dashboard in the device's browser.
The test APK is designed for stock Android with no root, separate terminal
app, or remote server. Validation on physical Android devices is pending.

[Project website](https://lucasromanomr.github.io/lar.os/) · [0.4.1 test APK](https://github.com/lucasromanomr/lar.os/releases/download/v0.4.1/laros-android-0.4.1-test-arm64.apk) · [SHA-256](https://github.com/lucasromanomr/lar.os/releases/download/v0.4.1/laros-android-0.4.1-test-arm64.apk.sha256) · [Corresponding sources](https://github.com/lucasromanomr/lar.os/releases/download/v0.4.1/laros-android-0.4.1-sources.tar)

## Install and try

1. Check for Android 9 or newer with a 64-bit Android system that supports
   `arm64-v8a`, and at least 2 GiB free for initial setup. The guest uses
   1–3 GiB of RAM and its virtual disk can grow to 12 GiB.
2. Download the APK and checksum. Verify the hash before installing and
   follow the [device installation guide](../docs/android.md) to allow
   installation from your download app.
3. Open **LarOS**, allow notifications, and select **Start server**. Once
   startup completes, select **Open panel** and create the owner account
   right away.
4. Open **Store** and try installing an ARM64 app such as Memos. Use the
   launcher or ongoing notification to stop the server. Start it manually
   after a device restart.

<img src="../docs/images/home-phone.webp" width="260" alt="LarOS dashboard in a phone-sized browser, showing app icons and compact widgets">

The screenshot shows the browser dashboard. The [device guide](../docs/android.md)
covers backup, APK upgrades, and troubleshooting.

## Build

Use a fresh build directory outside the repository. The build uses Debian 13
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

The output is `$work/laros-arm64-test.apk`. Without release credentials, packaging uses a local evaluation key with a
well-known password. Use that APK for development only. The [Android CI
workflow](../.github/workflows/android.yml) builds and tests the guest and
APK. Public test releases use a separate release signing process. See the
[runtime guide](runtime/README.md) for the Android build and Linux-only smoke
test.

For a release build, check out the matching release commit. Put both Linux
release archives and their `.sha256` files in a directory and run
`python3 scripts/prepare-hosts.py android /path/to/release-assets` in that
checkout before the build. This updates the guest pins to the verified
release packages. The checked-in pins can target an older version for tests.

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
uninstalling or clearing the app storage. Both remove the private server disk.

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
relinking rights and licenses for the selected components. Release assets
include a corresponding source bundle.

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
