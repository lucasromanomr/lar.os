# LarOS Android 0.4.1 test build for ARM64

The APK uses separate programs and libraries. Each retains its own license
and notices. LarOS terms cover the original LarOS components only. All rights
to copy, modify, replace, relink, debug and redistribute third-party components
under their respective licenses are preserved. No signing credentials are
needed to build or sign your own copy.

## Contents

- laros/ is the matching LarOS Git source tree with the Android build scripts
  prepared for this release. The original tree is at the v0.4.1 tag. The
  preparation script records both Linux checksums and the server revision.
- upstream.tar contains native/ (QEMU, GLib and libraries), pool/ (Debian
  sources including kernel sources and patches) and historical/pool/ (Go
  build inputs). UPSTREAM.txt indexes it. Some tools and build inputs,
  including libandroid-support, are provided for completeness and are
  absent from the packaged runtime.
- termux-recipes.tar.gz contains the matching build scripts and patches from
  Termux commit 1e6ed3cb18671944a9fc546e1f0febb84a0a848f. Recipe and
  toolchain setup for the minimal QEMU build are in laros/android/runtime.
  Use the exact image digest in minimal.sh. The derived recipe and ARM64
  setjmp sources are also under assets/runtime-notices/laros-qemu in the APK.
- novnc-1.7.0.tgz is the corresponding npm source for the MPL web library.
- runtime-notices/ and guest-notices/ are extracted directly from the tested
  APK. The runtime inventory describes the eight native ELF objects after
  removing the unused GLib dependency. Each package's archive hash refers
  to its original input. The checksums under laros/android/guest apply to
  pool/ and historical/pool/ in the extracted upstream.tar.

## Build or replace

Extract the TAR into a fresh directory. Verify the checksum provided beside
the release. Consult laros/android/README.md, runtime/README.md and
DISTRIBUTION.md for toolchain requirements, tests and local signing.
The server source and scripts/build-release.sh are included. For a matching
release build, use the published Linux ARM64 archive and checksum. To build
a modified guest, change the hash in android/guest/build.sh to the hash of
your own archive and use your matching source revision for the notices.
For Debian packages use the matching .dsc, original tar and Debian patches
with dpkg-source and dpkg-buildpackage for arm64. The Termux recipes use
the matching archives under native/. Use the builder and target specified in
minimal.sh. Recipes from the pinned tree describe dependencies, configure
options and patches. GLib's only additional change is the removal of an
unused dynamic dependency in trim_glib.py. The launcher does not load QEMU
as a library and does not require a vendor signature to run modified builds.

For an individual shared library, follow the replacement and local signing
steps in laros/android/DISTRIBUTION.md. Use a compatible ABI, filename,
SONAME and page alignment. Use a test profile and back up your data first.
