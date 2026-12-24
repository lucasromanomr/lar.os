# Installing LarOS on a Raspberry Pi

## Goal

The installed `lar` binary prints its version with `--version` or `-V`, and usage with `--help` or `-h`. Unrecognized arguments exit with status 2 before any server files are touched. To start the server, run `lar` without arguments.

Use a trial to preview migration on a supported server. LarOS listens on a separate port, uses its own data and Files directories and restricts changes to shared services.

For a fresh installation, `install.sh --standalone` selects the standard settings described in the [installation guide](../install.md). The installer refuses this mode if it detects a previous installation.

## Checking app support

The one-line installer reports the Docker client, the local Engine and the Compose plugin separately. Both client and Engine must report version 24 or later. The Engine must answer on the local Unix socket. Compose must support the pull policy and health-check wait options used when starting apps. A working remote context does not establish local readiness.

These are optional checks. A missing client, old Engine, permission error or unreachable daemon produces a warning. LarOS can serve files and settings without Docker. The check and the install preview do not start services or change permissions. They avoid waking an idle Docker socket. An unprivileged user may lack socket access even when the system service can reach it.

## Preparing apps on a new server

Before selecting ports, a first standalone installation can prepare Docker Engine and Compose on amd64 or arm64 running Debian 12 or 13, a corresponding release of Raspberry Pi OS, or Ubuntu LTS 22.04, 24.04 or 26.04. The helper uses signed packages from official distribution and Docker sources, removes no packages, and checks the local socket and Compose afterwards. A failure is reported and LarOS installation continues.

Skip preparation on upgrades, migrations, trials or machines with an existing LarOS installation, service, settings or state. Existing container software, data, configuration and managed firewalls are also left alone. Use `--skip-docker` to opt out on a new machine. With `--dry-run`, the preparation helper only describes its plan. It makes no changes or network requests. The one-line installer still downloads and verifies the LarOS package for its preview.

## What gets installed

| Path | What | On upgrade | On uninstall |
|---|---|---|---|
| `/opt/lar/bin/lar` | the server (one arm64 binary, linked to glibc) | replaced atomically | removed |
| `/opt/lar/web/` | the built web UI | replaced | removed |
| `/opt/lar/{uninstall.sh,backup-legacy.sh,INSTALL.md,VERSION,lar.env.example}` | tools and this guide | replaced | removed |
| `/etc/lar/lar.env` | settings (`LAR_*`), mode 600 | **kept** | kept (`--purge` removes) |
| `/var/lib/lar/` | database, certificates, trash, saved mount passwords; in trial mode also the Files root and the Samba include | **kept** | kept (`--purge` removes) |
| `/etc/systemd/system/lar.service` | the service (`deploy/lar.service`) | replaced | removed |

The service runs as root (Docker socket, `smartctl`, mounts, NetworkManager), restarts on failure, stops with SIGINT so background tasks end cleanly, and is capped by `MemoryHigh=200M` / `MemoryMax=400M`. Every directive is commented in `deploy/lar.service`, including the hardening options left out on purpose (they would hide LarOS's mounts from the host or block disk access).

## 1. Build (on the Mac or a Linux machine, never on the Pi)

```sh
scripts/build-pi.sh
```

It builds the web UI (`npm ci && npm run build`), cross-compiles the server with `cargo zigbuild --release --target aarch64-unknown-linux-gnu -p lar-server` (installing zig through `pip install ziglang` and `cargo-zigbuild` when they are missing), checks that the binary really is arm64, and writes:

```
dist/lar-<version>-aarch64.tar.gz
dist/lar-<version>-aarch64.tar.gz.sha256
```

## 2. Copy to the Pi

```sh
scp dist/lar-0.1.0-aarch64.tar.gz* pi@<pi-address>:/tmp/
ssh pi@<pi-address>
cd /tmp && sha256sum -c lar-0.1.0-aarch64.tar.gz.sha256
tar -xzf lar-0.1.0-aarch64.tar.gz && cd lar-0.1.0-aarch64
```

## 3. Back up the existing installation (required)

The installer refuses to run on a machine with a detected installation unless it is given a finished, verified backup. Use an external disk when possible:

```sh
sudo ./backup-legacy.sh /media/usb            # add --all-data to include all of /DATA
```

This writes `/media/usb/legacy-backup-<UTC time>/` (see `docs/features/migration.md` for its contents). Running apps from the existing installation are stopped while their data is copied and started again at the end.

## 4. Install

```sh
sudo ./install.sh --backup-dir /media/usb/legacy-backup-20261210T120000Z
```

Order of work; nothing is changed until every check passes:

1. Root, Linux, arm64 or x86_64, `systemd` and `curl` present, and `bin/lar` built for this CPU (read from the ELF header).
2. **Existing installation.** Check the installation directory, service unit and local containers, including stopped ones. Keep this decision through the install. If the container list is unavailable, report the uncertainty and still honor any other evidence of a previous installation. If detected, require `--backup-dir` and refuse `--standalone`. Verify the manifest header, required database dump, configuration archive, volume list and checksums. The installer skips `files.tar` because of its size. Verify the full backup separately.
3. **Apps and port.** Prepare Docker only on an eligible new server, then choose port 80 if available for a standalone server or the first free port from 3100 to 3199. A trial always starts looking at 3100. On an upgrade, keep the port already in `lar.env`.
4. Program and web UI copied to `/opt/lar` (binary written next to the old one and renamed over it).
5. `/etc/lar/lar.env` written from `lar.env.example` **only if missing**, with the chosen port.
6. `/var/lib/lar`, `/var/lib/lar/files` and `/var/lib/lar/samba` created (mode 700).
7. Unit installed, `systemctl enable lar` and `systemctl restart lar`.
8. Waits up to 30 s for `GET /api/health`, then prints the IPv4 address and port. Prefer the server address used by the SSH session when available, then the default network interface. Skip container bridges. If a LAN address cannot be determined, give a local URL and instructions for remote access.

`--dry-run` prints every action instead of doing it (and allows running without root), so the plan can be read first:

```sh
./install.sh --backup-dir /media/usb/legacy-backup-... --dry-run
```

Running `install.sh` again with a newer release upgrades in place; settings and data are kept.

## 5. Open

Open the printed address, for example `http://192.168.1.20:3100`, create the account, or first preview what would come over from the previous installation. The command needs the service's settings (`/etc/lar/lar.env`, which systemd loads for the service but `sudo` does not); without them it would look at `./data` instead of `/var/lib/lar`:

```sh
sudo bash -c 'set -a; . /etc/lar/lar.env; cd /var/lib/lar && exec /opt/lar/bin/lar migrate legacy'
```

Adding `--apply --backup <dir>` (same command) takes the previous installation's apps over right away; read "Trial mode limits" first.

Useful commands:

```sh
systemctl status lar
journalctl -u lar -f
sudo systemctl restart lar          # after editing /etc/lar/lar.env
```

## 6. Uninstall

```sh
sudo /opt/lar/uninstall.sh          # removes the service and /opt/lar; keeps /etc/lar and /var/lib/lar
sudo /opt/lar/uninstall.sh --purge  # also removes settings and data
```

`--purge` first stops LarOS (and stops there if it does not stop, so a mount it is still making cannot appear later), then refuses to go on while anything is mounted at or under `/var/lib/lar` (disks or shares mounted through LarOS), because deleting the folder would delete their contents. Unmount and run it again. The uninstaller preserves the previous installation.

Both forms remove the Cloudflare connector, the one container that belongs to LarOS itself. Without `--purge` the tunnel stays saved, and a LarOS installed again over the same data starts the connector on its own.

## Trial settings

`/etc/lar/lar.env` starts as:

| Variable | Trial value | Why | Real setup |
|---|---|---|---|
| `LAR_ADDR` | `0.0.0.0:3100` (or next free) | the previous installation keeps 80, 443 and 3000 | `0.0.0.0:80` |
| `LAR_HTTPS_ADDR` | empty | no HTTPS listener, the previous installation keeps 443 | `0.0.0.0:443` |
| `LAR_DATA_DIR` | `/var/lib/lar` | LarOS's own state | same |
| `LAR_WEB_DIR` | `/opt/lar/web` | the installed UI | same |
| `LAR_FILES_ROOT` | `/var/lib/lar/files` | nothing LarOS's Files app does (rename, move, trash, upload) can reach the previous installation's `/DATA` | `/DATA` |
| `LAR_SAMBA_CONF` | `/var/lib/lar/samba/lar.conf` | LarOS writes its share list here; Samba ignores it because `smb.conf` has no `include` for it | `/etc/samba/lar.conf`; LarOS adds `include = /etc/samba/lar.conf` to `smb.conf` itself once trial mode is off |
| `LAR_LEGACY_ENV` | `/opt/home-server/.env` | read only, for the migration preview | same, until the previous installation is removed |
| `LAR_TRIAL` | `1` | refuses machine-wide changes (see "Trial mode limits") | `0` |
| `RUST_LOG` | `info` | | same |

## Switching from trial to real

Do this after the migration is applied and the previous installation is stopped (`sudo systemctl disable --now home-server`), never while both serve the same files or ports.

1. Edit `/etc/lar/lar.env`: `LAR_TRIAL=0`, `LAR_ADDR=0.0.0.0:80`, `LAR_HTTPS_ADDR=0.0.0.0:443`, `LAR_FILES_ROOT=/DATA`, `LAR_SAMBA_CONF=/etc/samba/lar.conf`.
2. If Samba shares should be served by LarOS: remove the previous installation's share sections from `/etc/samba/smb.conf` (the backup holds the old file). LarOS adds its own `include =` line by itself when it starts outside trial mode (see `shares.md`, "Setting Samba up").
3. Files uploaded during the trial are in `/var/lib/lar/files`; move what you want to keep into `/DATA`.
4. `sudo systemctl restart lar`.

Going back: stop LarOS (`sudo systemctl stop lar`), start the previous installation (`sudo systemctl start home-server`), and if needed restore with the backup's `RESTORE.md`.

## Trial mode limits

Settings keep LarOS's **files, Samba include, ports and HTTPS** away from the previous installation. Features that act on the machine itself are switched off by `LAR_TRIAL=1` (the trial default): the server answers `403` with `{ "code": "trial_mode", "error": "disabled in trial mode to protect the existing installation" }`, and `GET /api/v1/system/summary` reports `"trial": true` so the UI can say why. A request without a session still gets `401` first.

Refused in trial mode (one list, `crates/api/src/trial.rs`, plus the time-zone rule in the settings use case):

- **Network**: every write: Wi-Fi connect, disconnect, forget, Wi-Fi on/off, primary link and confirm. A Wi-Fi scan (`POST /api/v1/network/wifi/scan`) only asks the radio for a fresh list and stays allowed.
- **Power**: restart, shut down and changing the power schedule. A schedule saved before trial mode does not run either; it is kept for normal mode. Wake-on-LAN devices and energy prices are LarOS's own records and stay allowed.
- **Shares** remain read-only. Changing shares or Time Machine settings would reload the shared Samba configuration. Password changes would affect the host user database.
- **Settings › time zone**: `PATCH /api/v1/settings` with a `timezone` different from both the saved one and the zone the machine already runs on (`/etc/localtime`). The other fields, the same zone sent again and the machine's own zone still save (so the first-run wizard works), and the machine's zone is never touched.

What trial mode does not block, and why:

| Feature | What it changes on the host | Impact on existing services |
|---|---|---|
| Terminal | Root shell on the host. | Anything typed there. |
| Apps | LarOS lists existing Docker containers as unmanaged. App controls only apply to managed apps. | No changes to unmanaged containers. |
| Disks | USB partitions can be mounted under `/var/lib/lar/files/Volumes`. Already mounted partitions (the previous installation's `/DATA` disk) are refused, but in trial mode `/DATA` is not on the protected list, which only covers `/`, the data folder and the Files root. | Only if a disk the previous installation expects is unmounted at the time. |
| Certificates | Let's Encrypt HTTP-01 needs port 80, which the previous installation holds, so only the Cloudflare DNS-01 challenge works in trial mode. The local CA works. | No. |
| Migration `--apply` | `lar migrate legacy --apply --backup <dir>` imports the account and transfers eligible apps to LarOS. It stops and renames existing containers and reuses their images, volumes and `/DATA` folders. | Yes. This command can interrupt running apps even in trial mode. For a read-only preview, omit `--apply`. |
| Tailscale | Installing or starting Tailscale adds a system package and service. | Check the current network configuration first. |
| Memory limits | Terminal sessions are children of the service and count against `MemoryHigh`/`MemoryMax`. | No. |

At start, LarOS still rewrites its own Samba include file and asks Samba to reload once, and re-applies a primary network link only if one was chosen before trial mode (the default, "automatic", does nothing). Installs made before `LAR_TRIAL` existed keep their `/etc/lar/lar.env`; add `LAR_TRIAL=1` there by hand.
