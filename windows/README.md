# LarOS for Windows

[Download the Windows launcher](https://github.com/lucasromanomr/lar.os/releases/download/v0.4.1/LarOS-Windows-0.4.1.exe) · [SHA-256](https://github.com/lucasromanomr/lar.os/releases/download/v0.4.1/LarOS-Windows-0.4.1.exe.sha256) · [All releases](https://github.com/lucasromanomr/lar.os/releases) · [Project website](https://lucasromanomr.github.io/lar.os/)

This is a Windows release for a personal Windows 11 PC. The native
Windows launcher runs the LarOS 0.4.1 server, Docker Engine and Compose inside
a dedicated Ubuntu 24.04 distribution on WSL 2. Docker Desktop is unnecessary.
The integration test runs on Windows Server 2025 x64. ARM64 is experimental.
Validation on ARM64 covers the installation image.

<img src="../docs/images/windows-launcher.webp" width="480" alt="LarOS Windows launcher showing the server status and controls to open the dashboard or stop the server">

## Install

1. Use a trusted PC with virtualization enabled, internet access, at least
   6 GiB free on the system drive and additional space for apps and files.
   Use a current version of [WSL 2](https://learn.microsoft.com/windows/wsl/install).
2. Download the EXE and its checksum from the same release. The EXE is
   unsigned and SmartScreen may warn you. In PowerShell in your download
   folder, run `Get-FileHash .\LarOS-Windows-0.4.1.exe -Algorithm SHA256`.
   Compare the hash with the text in the `.sha256` file. Stop on a mismatch.
3. Open the EXE as your regular Windows user. If prompted, choose **Install WSL**
   and approve the Windows elevation prompt for WSL. Restart if requested
   and reopen the EXE.
4. Choose **Set up server**. Allow several minutes to download and verify
   Ubuntu and LarOS and install Docker. Leave Docker Desktop integration
   disabled for the **LarOS** distribution.
5. Select **Open panel** and create your owner account immediately. The
   panel opens at `http://127.0.0.1:3100` on this PC.

## Use and storage

Closing the window keeps the server running. Click the LarOS tray icon to
reopen it. Choose **Stop server** before shutting down the PC or backing up
the guest. Reopen the EXE and choose **Start server** after signing back in.
While Windows sleeps or is turned off, apps are unavailable.

Data lives in the LarOS WSL disk under `%LOCALAPPDATA%\LarOS\Linux`.
After stopping the server, run `wsl --export LarOS D:\LarOS-backup.tar`
with a destination on a drive you own that has enough free space. Protect
the export as it contains private files and credentials. Deleting the EXE
leaves the guest intact. Unregistering the distribution **deletes its data**.

## Limitations and troubleshooting

- Use a trusted network. The dashboard listens on loopback. Store apps can
  publish their own ports. Install only trusted apps. The owner has root
  access inside WSL, which shares resources with Windows.
- Disks, Wi-Fi, USB devices and power controls reflect what Linux can access
  inside WSL. Some apps require specific hardware or kernel features.
- If setup fails, check free space, run `wsl --update` and check `wsl -l -v`.
  A conflicting distribution named LarOS or an existing disk stops setup.
  Preserve that data before making any changes.
- If the panel fails to open, check port 3100, the firewall and WSL localhost
  forwarding. To inspect server logs while running, use
  `wsl -d LarOS -u root -- journalctl -u lar -n 50`.
- Server updates and launcher versions are separate. Keep a backup before
  upgrading. Windows builds appear on the [releases page](https://github.com/lucasromanomr/lar.os/releases).


## Build and test

Run the following from the repository root on Windows with PowerShell.
Run the smoke test in a clean, disposable Windows account with WSL 2 enabled.

```powershell
.\windows\build.ps1 -Layout -Smoke
```

The build writes `windows/LarOS.exe`. See the [Windows build workflow](../.github/workflows/windows.yml) for runner
prerequisites and desktop testing. For a release build, check out the
matching release commit and run
`python3 scripts/prepare-hosts.py windows /path/to/release-assets` with both
Linux archives and their checksums in that directory before building.
The [Windows feature guide](../docs/features/windows.md) describes the
launcher, storage, and guest lifecycle.
