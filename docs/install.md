# Install, update and remove LarOS

LarOS turns a Raspberry Pi or a small PC into a home server: apps from a Store, your files, shared folders, remote access and a system monitor, all from a web page that works on a computer, iPhone and iPad.

## Minimum requirements

| | Minimum | Recommended |
|---|---|---|
| Machine | Raspberry Pi 4, or any 64-bit x86 PC | Raspberry Pi 5 with 8 GB, or a mini PC |
| CPU | 64-bit **arm64** (aarch64) or **x86_64** | |
| Memory | 1 GB | 4 GB or more (apps use most of it; LarOS itself idles at about 10 MB) |
| Storage | 2 GB free for LarOS and Docker | an SSD or external disk for your files and apps |
| System | 64-bit Linux with **systemd** and glibc 2.31 or newer | Raspberry Pi OS (Bookworm or newer, 64-bit), Debian 12+, Ubuntu 22.04+ |
| Network | wired or Wi-Fi on your home network | wired |
| Browser | a current Safari, Chrome, Edge or Firefox | |

32-bit systems (armv7, i386) are not supported. LarOS runs as a system service as `root`, because it manages disks, mounts, network and Docker.

The glibc requirement applies to the server binary. On systems with older
versions of `lsblk`, LarOS uses `findmnt` to read additional mount points.
Usage figures are shown as unknown when the filesystem size and usage columns
are unavailable. See [disk inventory](features/disks.md#which-disks-show-up).

### Programs LarOS uses when they are present

LarOS runs as one program. On eligible new servers the installer also prepares Docker for apps. Some other features call programs already on your system.

| Feature | Needs | Install on Debian, Ubuntu or Raspberry Pi OS |
|---|---|---|
| Apps and the Store | Docker Engine 24 or newer, with Compose | [Automatic setup](#docker-for-apps) or [Docker Engine installation guide](https://docs.docker.com/engine/install/) |
| Shared folders (SMB, Time Machine) | Samba | `sudo apt install samba` |
| Disk health | smartmontools | `sudo apt install smartmontools` |
| Network and Wi-Fi settings | NetworkManager | preinstalled on Raspberry Pi OS Bookworm; `sudo apt install network-manager` |
| Video and music playback, thumbnails | ffmpeg | `sudo apt install ffmpeg` |
| Cloud drives | rclone | `sudo apt install rclone` |
| Smaller in-app updates | zstd and GNU gzip | `sudo apt install zstd gzip` (complete downloads work without zstd) |
| Backups | restic (0.14 or later) | `sudo apt install restic` if the available version is 0.14 or newer |
| Tailscale remote access | Tailscale | see tailscale.com/download |
| — always | `curl` and the system CA certificates | `sudo apt install curl ca-certificates` |

## Check your machine

Run the official read-only checks on the machine where LarOS will run. This
command runs without `sudo` and prints a compatibility report:

```sh
curl -fsSL https://raw.githubusercontent.com/lucasromanomr/lar.os/main/deploy/get.sh | bash -s -- --check
```

The report checks the operating system, CPU and userspace, PID 1, glibc,
available memory, free space for the program and state, required tools and the
release's package and checksum for your CPU. A memory warning near the minimum
asks you to confirm the installed RAM because Linux reserves some for hardware.
Docker and Compose are optional for LarOS itself. The report checks their
client, local Engine and Compose capabilities separately. A socket permission
warning means the current user cannot confirm the Engine. This check does not start it. Use `--json` with `--check` for a structured report. A failed check
returns exit status 1. Add `--beta` to include pre-releases, or use
`--version` to check a specific version.

## Install

Run this on the server as a user that can use `sudo`. The default channel is **Stable**. If no stable release is available yet, use the Beta command below only if you want a pre-release.

```sh
curl -fsSL https://raw.githubusercontent.com/lucasromanomr/lar.os/main/deploy/get.sh | sudo bash
```

The script:

1. checks that the machine is 64-bit Linux with systemd;
2. downloads the newest release for your CPU from GitHub Releases on the selected channel, and checks its SHA-256;
3. [prepares Docker and Compose](#docker-for-apps) on an eligible new server unless you pass `--skip-docker`;
4. installs the program to `/opt/lar`, writes the settings file `/etc/lar/lar.env`, creates `/var/lib/lar` (LarOS's data) and `/DATA` (your files), and starts the `lar` service;
5. prints the address to open, for example `http://192.168.1.20`.

To include pre-releases, use the same command with `sudo bash -s -- --beta` after the pipe.

Open that address in a browser on the same network. The first visit asks you to create the owner account and walks through language, name, time zone and appearance.

Options follow `sudo bash -s --` in the install command.

| Option | What it does |
|---|---|
| `--beta` | install the newest version from the beta channel (newer features, less tested) |
| `--version 0.2.0` | install one exact version |
| `--skip-docker` | install LarOS without preparing Docker |
| `--dry-run` | download and verify the release, then preview the install steps |

To explicitly opt into Beta, run

```sh
curl -fsSL https://raw.githubusercontent.com/lucasromanomr/lar.os/main/deploy/get.sh | sudo bash -s -- --beta
```

LarOS listens on port **80** when it is free, otherwise on the first free port from 3100. HTTPS on port 443 is turned on when that port is free; Settings › Remote access explains certificates.

### Docker for apps

Starting with LarOS 0.2.0, a new standalone installation can prepare Docker Engine
and the Compose plugin from Docker's signed APT repository. This starts a system
service and can add networking and firewall rules. Docker publishes app ports on
the host, so only allow access from networks you trust. See [Docker networking and
firewalls](https://docs.docker.com/engine/network/packet-filtering-firewalls/).

Automatic setup targets clean 64-bit Debian 12/13, Raspberry Pi OS based on those
releases, and Ubuntu 22.04/24.04/26.04 LTS. Existing container software, settings,
storage or a managed firewall can prevent automatic setup. Upgrades, trials and
migrations leave Docker alone. Use `--dry-run` to preview or `--skip-docker` to
opt out. Removing LarOS leaves Docker and its data in place.

If preparation is skipped or fails, the rest of LarOS remains usable. Check the
installer message, then follow the [Docker Engine guide](https://docs.docker.com/engine/install/)
for your distribution if needed. Check `docker version` for a local **Server**
version of at least 24 and `docker compose version` for the plugin. Restart
LarOS after installing Docker separately.

### Manual install

Download `lar-<version>-<arch>.tar.gz` and its `.sha256` from the [Releases page](https://github.com/lucasromanomr/lar.os/releases) (`aarch64` for Raspberry Pi and other arm64 machines, `x86_64` for PCs), then:

```sh
sha256sum -c lar-<version>-<arch>.tar.gz.sha256
tar -xzf lar-<version>-<arch>.tar.gz && cd lar-<version>-<arch>
sudo ./install.sh --standalone          # add --dry-run first to see the plan
```

### Trial mode and migration

If the installer detects a supported existing installation, create and verify a backup
before continuing. LarOS uses a separate port and files directory and restricts changes
to shared services during the trial. Follow the [migration checklist](features/install.md)
to preview the switch and keep a recovery path.

## Update

- **From the web**: Settings › Software update shows the current version and the newest one on your channel. In 0.4.0 and earlier, find it under General. Choose **Update now**, or turn on **Install automatically** to update between 3 and 5 a.m.
- **Channel**: **Stable** gets only tested releases; **Beta** also gets pre-releases, such as `0.3.0-beta.1`. Switching back to Stable keeps the version you have until a newer stable one comes out.
- **From the terminal**: run the install command again. On a machine with LarOS it upgrades in place.

An update downloads the release, checks its SHA-256, replaces the program and the web page, and restarts LarOS. Your settings (`/etc/lar/lar.env`), data (`/var/lib/lar`) and files are kept. If the new version does not start within a minute, the previous one is put back automatically (`/opt/lar/bin/lar.previous`). Apps keep running during the update.

## Remove

```sh
sudo /opt/lar/uninstall.sh            # removes the service and /opt/lar; keeps settings and data
sudo /opt/lar/uninstall.sh --purge    # also deletes /etc/lar and /var/lib/lar
```

Both disconnect the Cloudflare tunnel of this machine. Neither touches `/DATA`, your Docker apps or their data; remove those yourself if you want them gone (`docker ps -a --filter name=lar-` lists them).

## Where things are

| Path | What |
|---|---|
| `/opt/lar/` | the program, web page, `uninstall.sh`, `VERSION` |
| `/etc/lar/lar.env` | settings (`LAR_*`, explained in the file); restart after editing: `sudo systemctl restart lar` |
| `/var/lib/lar/` | database, certificates, trash, downloaded updates |
| `/DATA/` | your files (the Files app's root) |
| `journalctl -u lar -f` | logs |

## Problems

- **The page does not open**: `systemctl status lar` and `journalctl -u lar -n 50`. Check the port in `/etc/lar/lar.env` (`LAR_ADDR`).
- **Forgot the address**: `hostname -I` on the machine gives its IP.
- **Apps or the Store say Docker is missing**: install Docker (table above) and restart LarOS.
- **Report a bug**: [open an issue](https://github.com/lucasromanomr/lar.os/issues/new/choose) with the version and `journalctl -u lar -n 100`.
