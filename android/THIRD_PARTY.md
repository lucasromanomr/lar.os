# Third-party software in the Android test package

LarOS has its own license in `assets/guest-notices/laros`. Third-party software
keeps its own licenses. The LarOS terms do not restrict rights granted by
the respective third-party copyright holders.

Use a ZIP reader to open the APK and inspect the following directories.

- `assets/runtime-notices/` contains the inventory of native files, package
  notices, license texts and references to the exact upstream source archives.
  The ARM64 emulator is a separate QEMU executable compiled with TCG and
  user-mode networking. Its recipe, applied patches and ARM64 setjmp files
  are in `laros-qemu/`. QEMU is a trademark of Fabrice Bellard.
- `assets/guest-notices/` contains Debian package notices, common license
  texts and checksums for Debian sources. The Linux guest also keeps notices
  in `/usr/share/doc` and `/usr/share/common-licenses`.
- `assets/runtime-notices/laros/` contains third-party notices for the
  server and web client. `inventory.json` lists source locations, including
  the source package of the noVNC library under the Mozilla Public License
  2.0. Use its npm archive link to obtain the original JavaScript sources.
  The server's web image notices are in `/opt/lar/web/images/store/NOTICE.txt`
  inside the guest.

An inventory can include development tools, macros or other material absent
from the final executable. A package's declared license can differ from the
license of a particular file. See the individual copyright and license texts.

GLib 2.90.2 from the Termux package is modified for LarOS on 2026-12-13.
The packaging step removes the unused dependency on libandroid-support
from the shared object's dynamic section. GLib remains under LGPL 2.1 or
later. The exact transformation is in android/runtime/trim_glib.py.
You may replace third-party libraries and debug your modifications in
accordance with their licenses. See android/DISTRIBUTION.md.
