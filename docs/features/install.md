# Installing LarOS on a Raspberry Pi

## Goal

The installed `lar` binary prints its version with `--version` or `-V`, and usage with `--help` or `-h`. Unrecognized arguments exit with status 2 before any server files are touched. To start the server, run `lar` without arguments.
Try LarOS on the Pi 5 that already runs Home io 2.0, **side by side**, without changing Home io. The first install is a *trial*: LarOS gets its own port, its own data folder and its own Files root, so turning it off (or removing it) leaves the machine exactly as Home io had it. Once LarOS has taken over, the same install switches to the *real* setup by editing one settings file.

This page is about the Pi that runs Home io. On a machine **without** Home io, `install.sh --no-homeio` (what `deploy/get.sh` runs) writes the normal setup instead of the trial one: port 80 when free (else the first free from 3100), HTTPS on 443 when free, `LAR_FILES_ROOT=/DATA`, `LAR_SAMBA_CONF=/etc/samba/lar.conf`, `LAR_TRIAL=0`. The user guide for that case is [`docs/install.md`](../install.md). `install.sh --upgrade` (used by the in-app updater and by `get.sh` on a machine that already has LarOS) skips the Home io checks, keeps the running version as `/opt/lar/bin/lar.previous` and `/opt/lar/web.previous`, and puts them back when the new version does not answer `/api/health` within 60 s.

## What gets installed

| Path | What | On upgrade | On uninstall |
|---|---|---|---|
| `/opt/lar/bin/lar` | the server (one arm64 binary, linked to glibc) | replaced atomically | removed |
| `/opt/lar/web/` | the built web UI | replaced | removed |
| `/opt/lar/{uninstall.sh,backup-homeio.sh,INSTALL.md,VERSION,lar.env.example}` | tools and this guide | replaced | removed |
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

## 3. Back up Home io (required)

The installer refuses to run on a machine with Home io unless it is given a finished, verified backup. Use an external disk when possible:

```sh
sudo ./backup-homeio.sh /media/usb            # add --all-data to include all of /DATA
```

This writes `/media/usb/homeio-backup-<UTC time>/` (see `docs/features/migration.md` for its contents). Running Home io apps are stopped while their data is copied and started again at the end.

## 4. Install

```sh
sudo ./install.sh --backup-dir /media/usb/homeio-backup-20261210T120000Z
```

Order of work; nothing is changed until every check passes:

1. Root, Linux, arm64 or x86_64, `systemd` and `curl` present, and `bin/lar` built for this CPU (read from the ELF header).
2. **Home io check.** Home io counts as present when `/opt/home-server` exists, the `home-server` unit is active, or a container named `homeio*` runs. Then `--backup-dir` is required and the backup must have a `MANIFEST` with the `lar-backup homeio 1` header that lists `database.dump`, `config.tar.gz` and `system/volumes.txt`, and every file in it must match its sha256 (`files.tar` is skipped: it can be hundreds of GB and Home io can be restored without it). Without Home io, `--no-homeio` must be passed to confirm there is nothing to back up; with Home io, `--no-homeio` is refused.
3. **Port.** On a first install, the first free port from 3100 to 3199 (Home io holds 80, 443 and 3000). On an upgrade, the port already in `lar.env`.
4. Program and web UI copied to `/opt/lar` (binary written next to the old one and renamed over it).
5. `/etc/lar/lar.env` written from `lar.env.example` **only if missing**, with the chosen port.
6. `/var/lib/lar`, `/var/lib/lar/files` and `/var/lib/lar/samba` created (mode 700).
7. Unit installed, `systemctl enable lar` and `systemctl restart lar`.
8. Waits up to 30 s for `GET /api/health`, then prints the address.

`--dry-run` prints every action instead of doing it (and allows running without root), so the plan can be read first:

```sh
./install.sh --backup-dir /media/usb/homeio-backup-... --dry-run
```

Running `install.sh` again with a newer release upgrades in place; settings and data are kept.

## 5. Open

Open the printed address, for example `http://192.168.1.20:3100`, create the account, or first preview what would come over from Home io. The command needs the service's settings (`/etc/lar/lar.env`, which systemd loads for the service but `sudo` does not); without them it would look at `./data` instead of `/var/lib/lar`:

```sh
sudo bash -c 'set -a; . /etc/lar/lar.env; cd /var/lib/lar && exec /opt/lar/bin/lar migrate homeio'
```

Adding `--apply --backup <dir>` (same command) takes Home io's apps over right away; read "Trial mode limits" first.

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

`--purge` first stops LarOS (and stops there if it does not stop, so a mount it is still making cannot appear later), then refuses to go on while anything is mounted at or under `/var/lib/lar` (disks or shares mounted through LarOS), because deleting the folder would delete their contents. Unmount and run it again. Home io is never touched.

## Trial settings

`/etc/lar/lar.env` starts as:

| Variable | Trial value | Why | Real setup |
|---|---|---|---|
| `LAR_ADDR` | `0.0.0.0:3100` (or next free) | Home io keeps 80, 443 and 3000 | `0.0.0.0:80` |
| `LAR_HTTPS_ADDR` | empty | no HTTPS listener, Home io keeps 443 | `0.0.0.0:443` |
| `LAR_DATA_DIR` | `/var/lib/lar` | LarOS's own state | same |
| `LAR_WEB_DIR` | `/opt/lar/web` | the installed UI | same |
| `LAR_FILES_ROOT` | `/var/lib/lar/files` | nothing LarOS's Files app does (rename, move, trash, upload) can reach Home io's `/DATA` | `/DATA` |
| `LAR_SAMBA_CONF` | `/var/lib/lar/samba/lar.conf` | LarOS writes its share list here; Samba ignores it because `smb.conf` has no `include` for it | `/etc/samba/lar.conf`; LarOS adds `include = /etc/samba/lar.conf` to `smb.conf` itself once trial mode is off |
| `LAR_HOMEIO_ENV` | `/opt/home-server/.env` | read only, for the migration preview | same, until Home io is removed |
| `LAR_TRIAL` | `1` | refuses machine-wide changes (see "Trial mode limits") | `0` |
| `RUST_LOG` | `info` | | same |

## Switching from trial to real

Do this after the migration is applied and Home io is stopped (`sudo systemctl disable --now home-server`), never while both serve the same files or ports.

1. Edit `/etc/lar/lar.env`: `LAR_TRIAL=0`, `LAR_ADDR=0.0.0.0:80`, `LAR_HTTPS_ADDR=0.0.0.0:443`, `LAR_FILES_ROOT=/DATA`, `LAR_SAMBA_CONF=/etc/samba/lar.conf`.
2. If Samba shares should be served by LarOS: remove Home io's share sections from `/etc/samba/smb.conf` (the backup holds the old file). LarOS adds its own `include =` line by itself when it starts outside trial mode (see `shares.md`, "Setting Samba up").
3. Files uploaded during the trial are in `/var/lib/lar/files`; move what you want to keep into `/DATA`.
4. `sudo systemctl restart lar`.

Going back: stop LarOS (`sudo systemctl stop lar`), start Home io (`sudo systemctl start home-server`), and if needed restore with the backup's `RESTORE.md`.

## Trial mode limits

Settings keep LarOS's **files, Samba include, ports and HTTPS** away from Home io. Features that act on the machine itself are switched off by `LAR_TRIAL=1` (the trial default): the server answers `403` with `{ "code": "trial_mode", "error": "disabled in trial mode while Home io runs on this machine" }`, and `GET /api/v1/system/summary` reports `"trial": true` so the UI can say why. A request without a session still gets `401` first.

Refused in trial mode (one list, `crates/api/src/trial.rs`, plus the time-zone rule in the settings use case):

- **Network**: every write: Wi-Fi connect, disconnect, forget, Wi-Fi on/off, primary link and confirm. A Wi-Fi scan (`POST /api/v1/network/wifi/scan`) only asks the radio for a fresh list and stays allowed.
- **Power**: restart, shut down and changing the power schedule. A schedule saved before trial mode does not run either; it is kept for normal mode. Wake-on-LAN devices and energy prices are LarOS's own records and stay allowed.
- **Shares**: every write. Creating, changing or deleting a share and Time Machine settings make Samba reload its whole configuration (Home io's too); the SMB password route writes the system Samba user database Home io shares. Listing shares stays allowed.
- **Settings › time zone**: `PATCH /api/v1/settings` with a `timezone` different from both the saved one and the zone the machine already runs on (`/etc/localtime`). The other fields, the same zone sent again and the machine's own zone still save (so the first-run wizard works), and the machine's zone is never touched.

What trial mode does not block, and why:

| Feature | What it changes on the host | Affects Home io |
|---|---|---|
| Terminal | Root shell on the host. | Anything typed there. |
| Apps | LarOS lists every Docker container, Home io's included, as loose containers. Start/stop/restart only work for apps installed through LarOS, so Home io's containers are read-only today. | Not today; revisit when loose-container controls land. |
| Disks | USB partitions can be mounted under `/var/lib/lar/files/Volumes`. Already mounted partitions (Home io's `/DATA` disk) are refused, but in trial mode `/DATA` is not on the protected list, which only covers `/`, the data folder and the Files root. | Only if a disk Home io expects is unmounted at the time. |
| Certificates | Let's Encrypt HTTP-01 needs port 80, which Home io holds, so only the Cloudflare DNS-01 challenge works in trial mode. The local CA works. | No. |
| Migration `--apply` | `lar migrate homeio --apply --backup <dir>` creates LarOS's account from Home io's; it also takes every Home io app over: its containers are stopped and renamed (never deleted) and the app is started under LarOS with the same images, volumes and `/DATA` folders. | Yes, at once: every Home io app stops running under Home io. `LAR_TRIAL` does not block this command, because it is the switch, not the trial. While trying LarOS out, run only the preview (without `--apply`), which only reads. |
| Tailscale | Installing or starting Tailscale adds a system package and service. | Only its own service; Home io does not use Tailscale. |
| Memory limits | Terminal sessions are children of the service and count against `MemoryHigh`/`MemoryMax`. | No. |

At start, LarOS still rewrites its own Samba include file and asks Samba to reload once, and re-applies a primary network link only if one was chosen before trial mode (the default, "automatic", does nothing). Installs made before `LAR_TRIAL` existed keep their `/etc/lar/lar.env`; add `LAR_TRIAL=1` there by hand.
