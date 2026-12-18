# Reviewing a public Android test build

Pull request CI builds and checks a local evaluation
APK and discards it. A passing check does not clear the package for distribution.

## Check the exact candidate

1. Record the commit, the server package hash in `guest/build.sh`, the final
   APK hash and the signing certificate fingerprint. Protect a dedicated test
   signing key so testers can update without uninstalling and losing the disk.
   Never use the generated local evaluation key for a public channel.
2. Inspect `assets/runtime-notices/inventory.json` from the signed file. Compare
   its library hashes, versions and package hashes to the retained archives.
   Record every applicable license and copyright notice, including any
   separately licensed components of a package. Inspect statically linked
   inputs such as the ARM64 setjmp code separately.
3. Keep LarOS terms scoped to LarOS. QEMU runs as a separate executable and the
   guest runs its own Linux processes. Verify the licensing of each combination
   separately, including the libraries linked into QEMU. Keep any required
   modification, replacement and relinking rights. Verify that a recipient can
   rebuild with a replacement library, repackage and sign a local copy.
4. Check `assets/guest-notices/` and the Debian inventory. Include the kernel
   source and patches behind the signed image. Review the historical build
   references in `guest/historical-sources.json`. A static build reference alone
   does not determine which obligations apply. The 16 historical references map to the signed Debian snapshot in
   `guest/historical.sha256`. Check the actual files, license
   texts and notices. Review the server and web dependencies as well. Images
   of Store applications downloaded after installation are outside the APK.
5. Provide the corresponding sources alongside the binary wherever required.
   Include exact source archives, patches, configuration, build and packaging
   scripts, toolchain instructions and notices. Verify checksums from a clean
   download and test the rebuild. Retain this material for each published build.
   A link to a rolling repository or a list of hashes is insufficient.

## Why the runtime is built separately

The [initial Android build](https://github.com/lucasromanomr/lar.os/actions/runs/49034535763)
included QEMU → JACK → Berkeley DB 18.1.40-6. The [database recipe](https://github.com/termux/termux-packages/blob/1e6ed3cb18671944a9fc546e1f0febb84a0a848f/packages/libdb/build.sh)
declares AGPL-3.0-only. Other paths included OpenSSL 3 via curl and SSH.
The server does not need these emulator features. Do not distribute that
build. The [reduced build](https://github.com/lucasromanomr/lar.os/actions/runs/49035195607)
contains nine native ELF files, down from 70. The packaging script now checks the SHA-256 of both GLib and
libandroid-support, compares GLib imports with the latter's exports and
removes the unused dependency with patchelf. Only the resulting eight
ELF objects ship. The runtime inventory hashes the modified GLib and
identifies its original package. The ARM64 setjmp code carries its own
BSD-style notices alongside its sources. The launcher communicates with
the separate emulator over process and socket interfaces.

## Replace a library in a private build

Extract the APK as a ZIP. Replace the desired file under lib/arm64-v8a
with a compatible ARM64 library using the same filename, SONAME and
16 KiB page alignment. Remove old signatures and repack the contents.
For example, in the extracted directory, with Android build tools on PATH,
use the following commands with your own private key.

```sh
zip -q -r ../local.apk . -x 'META-INF/*'
zipalign -P 16 -f 4 ../local.apk ../aligned.apk
apksigner sign --ks /path/to/local.keystore --out ../local-signed.apk ../aligned.apk
apksigner verify --verbose ../local-signed.apk
```

Use a separate test device or profile. Android requires the same certificate
for an in-place update. Uninstallation erases the private disk. Inventories in
a public build describe that original build only and do not enforce an app
startup check on locally changed libraries.

## Primary references

- [QEMU license](https://github.com/qemu/qemu/blob/v11.1.4/LICENSE)
- [GPL version 2, especially sections 2 and 3](https://www.gnu.org/licenses/old-licenses/gpl-2.0.en.html)
- [LGPL version 2.1, especially sections 4 and 6](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.en.html)
- [GNU license list on Apache 2.0](https://www.gnu.org/licenses/license-list.en.html#apache2)
- [Debian source archive](https://snapshot.debian.org/)
- [LarOS licensing](../LICENSING.md)

## Collecting source archives

On Debian trixie with sqv and the Debian archive keyring, run
`python3 android/guest/historical.py "$work"` to verify historical source
hashes from the archive at the time of the Compose build. Then run
`python3 android/collect_sources.py "$work" "$archive"` on the original
build machine, with a dedicated archive directory and room for all sources.
The collector checks the selected native version records against the source
map, retrieves the pinned native and Debian archives and verifies SHA-256.
It reuses verified files and returns a failure for unavailable archives
or checksum mismatches. Store the Termux recipes
and patches from the same build separately, including any packages whose
source lives in the recipe tree. Keep LarOS and Android packaging scripts
from the exact commit. Never include signing keys, credentials or private
user disks with published sources.
