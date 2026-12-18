# Android ARM64 emulator runtime

This is an isolated command-line program for a Linux guest. The launcher never
loads its libraries into the Android process. Both builds use the same output
layout. Use a fresh directory for each variant.

| Build | Purpose |
| --- | --- |
| Android-native | Runs under Bionic on ARM64 Android and ships in the test APK. |
| Debian GNU/Linux | Boots the guest in the Linux smoke test. It uses the GNU loader and glibc. |

[Android downloads and build guide](../README.md) · [Device installation](../../docs/android.md) · [Project website](https://lucasromanomr.github.io/lar.os/)

## Native Android build

On a clean Linux x86_64 Docker host with git, apt, curl, binutils, dpkg,
patchelf, and Python 3, use the two runtime build steps in [the build guide](../README.md).
Run them as a regular user. Provide enough space for the cross compiler,
build tree and builder image. No privileged container or FUSE mounts are needed.

`minimal.sh` pins the upstream builder by digest and checks out
[the Termux recipe tree](https://github.com/termux/termux-packages/tree/1e6ed3cb18671944a9fc546e1f0febb84a0a848f/packages/qemu-system-x86-64-headless)
by commit. The generated `laros-qemu` recipe retains the QEMU source hash,
patches and ARM64 setjmp preparation. It selects one system target with
TCG, user networking and no audio or remote display. The custom Debian
archive in `output` comes from this build. It is not signed by Termux.

`termux.sh` uses an isolated apt state with the public keys from
[termux-keyring 3.15](https://github.com/termux/termux-packages/tree/1e6ed3cb18671944a9fc546e1f0febb84a0a848f/packages/termux-keyring)
pinned by SHA-256. Apt checks the signed release, indexes and library
archives. Package extraction does not run maintainer scripts. The build
checks the resulting ELF graph for unwanted dependencies, including JACK,
Berkeley DB and OpenSSL. Keep `recipes`, `output`, `termux/lists`,
`termux/archives` and `termux/packages.sha256` when reviewing the build.
The repository rolls forward. Check the source version and revision of
each library against the recipe for the version actually packaged.
Review all required notices and supply the complete corresponding sources.
The Debian source archive script below only covers the GNU development
emulator. It does not cover the Android runtime or Linux guest.

The Android executable uses `/system/bin/linker64`. It is staged as
`libqemu.so`. Unversioned libraries keep their names, even if they omit DT_SONAME.
Versioned dependencies use `libdep_<SONAME>.so`. For example, `libz.so.1` becomes `libdep_libz.so.1.so`.
The build uses `trim_glib.py` to remove an unused GLib dependency after
checking the input hashes and verifying that GLib imports none of its symbols.
The child process sets `LD_LIBRARY_PATH` to the
extracted native library directory and `LD_PRELOAD` to the sorted names of
the dependencies joined with colons. Bionic can then resolve their original
SONAMEs. See [the Android linker](https://android.googlesource.com/platform/bionic/+/refs/heads/main/linker/linker_main.cpp).
Do not include a GNU loader with this variant. Test the packaging rules
offline with `android/runtime/test.sh` and `binutils-aarch64-linux-gnu`.
This synthetic graph test does not execute an Android binary.

## Debian GNU/Linux build for the boot test

Use a fresh work directory on Debian with Python 3, binutils and dpkg installed.

```sh
python3 android/packages.py android/runtime/packages.json "$work/debs" "$work/runtime-root"
android/runtime/assemble.sh "$work"
python3 android/runtime/smoke.py "$work" /path/to/qemu-aarch64
```

The smoke test also needs the guest's ARM64 kernel and initrd in
`$work/assets`. It boots to the first console messages with a disposable
empty disk, probes QMP over a private Unix socket and exits. It never opens
the user's guest image.

Package the exact contents of `runtime/lib/arm64-v8a` as extracted native
files. Launch `libloader.so` with `--library-path`, the native library
directory, `--preload`, the colon-separated sorted basenames of
`libdep_*.so`, the absolute path to `libqemu.so` and the emulator arguments.
This preserves the original ELF objects, their versioned SONAMEs and all
symbol versions. Keep this directory private to the emulator process.
Do not link these objects into the launcher or the server.

## Debian distribution

The lock files use Debian trixie 13.8 main from 2026-11-21. The signed
InRelease identifies the following SHA-256 hashes.

- `main/binary-arm64/Packages.xz` — `5b9a010e6730e4019e90fcb81c92ad59f061955890d691b7d111637d3f8d3dab`
- `main/source/Sources.xz` — `b449439c113900c8607c1005f7a1ec0704d0f3b7376ba312b2150c79e4e4e06c`

`packages.json` pins binary archives from https://deb.debian.org/debian/.
`sources.sha256` pins every file in the corresponding source packages,
including Debian packaging and patches. When refreshing, verify InRelease
with the Debian archive keyring, verify both indexes against InRelease,
and match each binary's Source and source version to the Sources entry.
Retain verified archives locally as upstream versions rotate out.

QEMU is distributed under GPL-2.0 with separately licensed components.
The assembled `runtime-notices` contains Debian copyright files, common
license texts and both locks. Include it with the APK. Before redistributing
the APK, make the complete corresponding sources available alongside it,
including the packaging scripts, and preserve the applicable modification
and relinking rights. Run `android/runtime/sources.sh "$work/runtime-source"`
to download and verify the source archives. The lock and links alone do
not satisfy this obligation. Guest and launcher obligations are separate.

## Physical-device validation

Android app processes inherit a syscall allowlist. An ARM64 Linux trace of
the GNU/Linux build includes glibc's `set_robust_list` and probes for
`io_uring_setup`.
Both are missing from the [AOSP app policy inputs](https://android.googlesource.com/platform/bionic/+/refs/heads/main/libc/).
A device can terminate the child with SIGSYS before startup. Emulation on
Linux returns ENOSYS for some of these probes and cannot validate Android
behavior. Disabling optional glibc rseq registration does not address those
other calls. Test on Android with stock restrictions and check the exit
status before claiming device support. If blocked, use an Android-native
build of the emulator and dependencies. Never disable host protections.
