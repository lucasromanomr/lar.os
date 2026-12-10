# Benchmark: LarOS against other home server systems

Surveyed on 2026-12-10. Goal: know what LarOS needs to replace Home io 2.0 on Lucas's Pi, and where it can get ahead of all of them.

Sources are listed at the end. Versions and dates are the ones the sources show on that date; anything I could not confirm is marked "?".

## Summary

1. **The basic package is now standard.** Docker app store, HTTPS, remote access, photos with local AI, GPU for apps, virtual machines and an MCP server for AI agents: umbrelOS 2.0, ZimaOS 1.8 and Home io 2.0 already have nearly all of it. Having these does not set LarOS apart, but lacking them rules it out.
2. **LarOS needs all of Home io 2.0 except `name.homeio.me`** (their paid remote service). That is about 70 items; today LarOS has sign-in, monitor, processes, files (API), terminal and the first UI. The plan already covers most of them in stages 3 to 7, but 26 items are in no stage yet (list in section 4).
3. **Remote access and HTTPS are mandatory, and LarOS can do them better than anyone.** Tailscale, Cloudflare Tunnel, own domain with Let's Encrypt, per-app reverse proxy and HTTPS on the local network, all inside the binary itself, with no separate nginx, Caddy or Traefik. No competitor combines all five.
4. **Performance is the advantage LarOS already has.** LarOS uses 10 MB of RAM; Home io 2.0 uses about 370 MB (Node + Postgres) and builds on the Pi at every update. The others also carry Node, Postgres, MongoDB or a whole operating system.
5. **Where nobody has arrived:** trust (timeline with undo, app updates with automatic rollback, backup restore tests), native automations, an internet exposure panel, migration from another system, and the phone as a remote control. These are the differentiators proposed in section 5.

## 1. Who was compared

| System | Version (date) | Base and license | Audience | Strength | Weakness |
|---|---|---|---|---|---|
| **Home io 2.0** (upstream) | 2.0.0, Dec 2026 | Next.js/Node + PostgreSQL + nginx + Go upload service; AGPL-3.0 | People who want a server "desktop" in the browser | Desktop UI, very complete 2.0 package, adopts stray containers | Heavy (≈370 MB idle, 1.6 GB installed), builds on the device at every update, no phone layout on the web, no i18n, single user until 2.2 |
| **umbrelOS** | 2.0.0 (Sep 22), 2.1.0-beta.4 (Dec 8) | Full OS on Debian, Node.js + Docker; PolyForm (non-commercial) | Non-technical users with an Umbrel Home or a Pi | Polish, multi-user, FailSafe (RAID and RAID-Z), Rewind, automatic GPU, per-agent MCP tokens, iOS/Mac/Android/Windows apps | Heavy on a Pi with several apps (reports of 85% RAM on a Pi 5), restrictive license, no automations |
| **ZimaOS** | 1.8.1 (Dec 2) | Immutable OS by IceWhale, Go services; free edition and paid Plus (US$ 29) | Zima hardware owners and x86 home NAS | RAID 0/1/5/6, Gallery with search, A/B updates, fan control, Zima Client | Some features paid, focus on own hardware, code not fully open |
| **CasaOS** | 0.4.15 (Dec 2024) | Go services on Debian/Ubuntu; Apache-2.0 | People who want something light on an existing Linux | Light, large catalog (the store had a 2.0.0 release in Jul 2026) | Core stalled for almost 2 years; IceWhale moved its effort to ZimaOS |
| **Cosmos Server** | 0.24.1 (Nov 29) | Go binary + MongoDB; own license with paid parts | Security-minded technical homelab | Reverse proxy with HTTPS, SSO/OpenID for any app, Constellation VPN (Nebula), SmartShield (rate limit, bot blocking), Restic backup | Technical UI, authentication bypass CVE fixed in 0.22.19 |
| **Runtipi** | 4.12.0 (Oct 31) | Node + PostgreSQL + queue + Traefik; GPL-3.0 | One user on a VPS or NUC | App update with rollback on failure, app migrations with a backup first, local HTTPS with its own CA; MCP in research | No mobile, simple monitoring, store closed to deep customization |
| **YunoHost** | 12.x (12.0 in Nov 2024) | Debian distribution, Python, native packages (no Docker); AGPL-3.0 | Self-hosting email, sites and web apps | SSO and user portal, full email, huge catalog | Slow to evolve, no containers, no media or NAS focus |
| **TrueNAS 26** | beta.2 (Jun 2026), stable not confirmed | Debian + ZFS; GPL | Serious NAS | ZFS, LXC with GPU, WebShare with search, ransomware protection, MCP in preview | x86 only, steep learning curve |
| **Unraid** | 7.4.x (2026) | Slackware; paid | Home NAS with mixed-size disks | Parity with mixed disks, internal boot since 7.3, per-container memory limits, API and SSO | Paid, x86 only |
| **Olares** | 2026 | Kubernetes; AGPL-3.0 | Local AI on own hardware | GPU shared across nodes, agents with local models, built-in Tailscale/Headscale/Cloudflare/FRP | Kubernetes on a Pi is too heavy |
| **StartOS** | 0.4.0 (Jul 2026) | Own distribution; MIT | Bitcoin and privacy | Encrypted backups, Tor access, StartTunnel (own WireGuard) | Narrow catalog |

Also looked at, outside the matrix: **HexOS** (UI on top of TrueNAS, with a planned "Buddy Backup" between friends), **Pangolin** (tunnel with a reverse proxy hosted on your own VPS, an alternative to Cloudflare Tunnel) and **Talome** (AI as the main interface).

## 2. Performance and delivery

| System | Idle RAM | Install | How it updates | Pi (arm64) |
|---|---|---|---|---|
| **LarOS** (today) | **10 MB** (28 MB peak) | 6.7 MB binary + 664 KB UI | prebuilt binary, atomic swap with rollback (stage 7) | yes, main target |
| Home io 2.0 | ≈370 MB (Node 224 + Postgres 145, measured) | ≈1.6 GB | `git pull` + build on the device; rolls back if the build fails | yes |
| umbrelOS | ? (full OS + Node; uses zram) | OS image | OTA image | yes |
| ZimaOS | ? (Go, lighter) | OS image | A/B with rollback | x86 focus |
| CasaOS | low (Go) | script on Debian | script | yes |
| Cosmos | Go + MongoDB (Mongo is the heavy part) | container | container | yes |
| Runtipi | Node + Postgres + queue + Traefik | containers | CLI | yes |
| YunoHost | medium (Python + nginx + services) | distribution | apt | yes |
| TrueNAS / Unraid | high (ZFS, VMs) | OS | image | no |

Numbers marked "?" were not measured by me. LarOS's budget is to stay below 60 MB with everything on (`AGENTS.md`, section 10). That number should become a visible argument: a card in the Monitor showing how much LarOS itself uses.

## 3. Feature matrix

Legend: ● has it · ◐ partial or paid · — does not have it · ? not confirmed.
**LarOS** column: ✅ done · 🔄 in progress · ⏳N planned in stage N of `docs/plan.md` · ➕ **not in the plan** (proposal).
Columns: **H** Home io 2.0 · **U** umbrelOS 2.0/2.1 · **Z** ZimaOS 1.8 · **C** CasaOS · **Co** Cosmos · **R** Runtipi · **Y** YunoHost · **N** TrueNAS/Unraid.

### 3.1 Remote access, HTTPS and exposure (essential for Lucas)

| Feature | H | U | Z | C | Co | R | Y | N | LarOS |
|---|---|---|---|---|---|---|---|---|---|
| Tailscale: install, join the tailnet and see status from the UI | ● | ◐ (app) | ◐ (app) | — | — | ◐ (app) | — | ◐ (plugin/app) | ⏳5b.1 |
| SSH accepted only over the tailnet | ● | — | — | — | — | — | — | — | ➕ |
| HTTPS inside the tailnet (`*.ts.net` certificate, `tailscale serve`) | — | — | — | — | — | — | — | — | ⏳5b.1 |
| Cloudflare Tunnel with the token pasted in the UI | ● | ◐ (app) | ◐ (app) | — | — | ◐ | — | ◐ | ⏳5b.2 |
| Publish an app on a public Tunnel hostname (DNS + rule created through the API) | ● | — | — | — | — | — | — | — | ⏳5b.2 |
| Own domain with Let's Encrypt (HTTP-01) | ● | — | ◐ (SSL 1.5) | — | ● | ● | ● | ● | ⏳5a.2 |
| Wildcard certificate via DNS-01 (Cloudflare and others) | ? | — | — | — | ● | ● | — | ◐ | ⏳5a.2 |
| Built-in reverse proxy, one subdomain per app | ● (nginx) | ● | — | — | ● | ● (Traefik) | ● | ◐ | ✅ (5a.1) |
| HTTPS on the local network with its own CA (no browser warning once the CA is installed) | — | ● (automatic HTTPS) | — | — | ◐ | ● | — | — | ⏳5a.2 |
| Dynamic DNS (DDNS) | — | — | — | — | ● | — | ● | ◐ | ➕ |
| Own WireGuard server with a QR code for the phone | — | — | — | — | — (Constellation is Nebula) | — | — | ◐ | ➕ |
| Public app behind the server sign-in, with a per-address limit | ● | — | — | — | ● (SmartShield) | — | ● (SSO) | — | ✅ (5a.1, sign-in gate) |
| Single sign-on (SSO/OpenID) for installed apps | — | — | — | — | ● | — | ● | ◐ (Unraid) | ➕ |
| Fixed IP that undoes itself if the server becomes unreachable | ● | — | — | — | — | — | — | — | ⏳4 |
| Wake-on-LAN for other machines | ● | — | — | — | — | — | — | ◐ | ⏳4 |
| Vendor's own remote service (`name.homeio.me`, Zima relay) | ● | — | ◐ | — | — | — | — | ◐ (Unraid Connect) | **out of scope** |

### 3.2 Core, accounts and security

| Feature | H | U | Z | C | Co | R | Y | N | LarOS |
|---|---|---|---|---|---|---|---|---|---|
| First visit creates the administrator | ● | ● | ● | ● | ● | ● | ● | ● | ✅ |
| First-run wizard (time zone, disk, remote access, 2FA, first app, restore backup) | ● | ● | ● | — | ● | — | ● | ● | ➕ |
| TOTP 2FA with backup codes | ● | ● | — | — | ● | ● | — | ● | ⏳5 |
| Passkeys (Face ID, Windows Hello) | — | — | — | — | — | — | — | — | ➕ |
| Several users with a personal folder and shared apps | — (2.2) | ● | ◐ | — | ● | — | ● | ● | ⏳5 |
| Signed-in devices, recent sign-ins, password asked again before an irreversible action | ● | ◐ | — | — | — | — | — | ◐ | ⏳5 |
| Alert on repeated failed sign-ins | ● | — | — | — | ● | — | ● (fail2ban) | — | ⏳5 |
| Export and import settings in a password-protected file | ● | — | — | — | ● | — | ● | ● | ➕ |
| Self-update with automatic rollback | ● | ● | ● (A/B) | — | — | — | — | ● | ⏳7 |
| Beta update channel | ● | ● | ● | — | ● | ● | ● | ● | ➕ |
| UI translated (pt-BR) | — | ● (17+) | ● | ● | ◐ | ● | ● | ◐ | ✅ (pt-BR, en) |
| Low enough memory for a 1 GB Pi | — | — | ? | ● | — | — | ◐ | — | ✅ |

### 3.3 Interface

| Feature | H | U | Z | C | Co | R | Y | N | LarOS |
|---|---|---|---|---|---|---|---|---|---|
| Desktop with windows, Dock, snapping | ● | ◐ (no windows) | ◐ | — | — | — | — | — | 🔄3 |
| Phone and tablet layout on the web | — (closed app only) | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ | ◐ | ✅ (base) / 🔄3 |
| Native app (iOS/Android) | ● (closed) | ● (iOS, Mac, Android, Windows) | ● (Zima Client) | — | — | — | — | — | ⏳ (Tauri, no stage) |
| Global search (⌘K) | ● | ● (content search) | ● (Spotlight) | — | — | — | — | — | ➕ |
| Monitor with 1 h and 1 day history | ● | ● | ● | ◐ | ● | ◐ | — | ● | ◐ (live ✅, history ➕) |
| Server processes | ● | — | — | — | — | — | — | ◐ | ✅ |
| Terminal in the browser | ● | ● | ● | ● | ● | — | — | ● | ✅ (API) / 🔄3 |
| Notification center, do not disturb | ● | ● | ● | ◐ | ● | ◐ | — | ● | ⏳3 |
| Link shortcuts on the desktop | ● | ● | — | ● | ● | — | ● | — | ➕ |
| Wallpaper, theme, accent color, 24-hour clock, weather location | ● | ● | ● | ● | — | — | ◐ | — | 🔄3 |

### 3.4 Apps and Store

| Feature | H | U | Z | C | Co | R | Y | N | LarOS |
|---|---|---|---|---|---|---|---|---|---|
| Own reviewed store | ● | ● | ● | ● | ● | ● | ● | ● | 🔄3 (CasaOS catalog) |
| Extra stores (CasaOS and others) | ● | ● (community stores) | ● | ● | ● | ● | — | ◐ | 🔄3 |
| Custom app from Compose, URL, `docker run` or a form, validated before writing | ● | ◐ | ● | ● | ● | ● | — | ● | ➕ |
| Containers the system did not install: name, icon, link, start/stop, logs | ● | — | ● | ◐ | ● | — | — | ● | 🔄3 |
| Live logs with level and filter | ● | ● | ● | ◐ | ● | ● | ● | ● | 🔄3 |
| Automatic app updates (off by default) | ● | ● | ● | — | ● | ◐ | ● | ◐ | ➕ |
| App update with a copy first and automatic rollback if the app does not come up | — | — | — | — | — | ● (4.10) | ● (backup first) | — | ➕ |
| Per-app restart policy, memory limit, read-only folders | ● | — | ◐ | ◐ | ● | — | — | ● (Unraid 7.4) | ➕ |
| App network (own or the server's) | ● | — | ◐ | ◐ | ● | — | — | ● | ➕ |
| GPU passed automatically to Jellyfin, Ollama, Immich | ◐ | ● (NVIDIA, AMD, Intel, eGPU) | ◐ | — | ◐ | ◐ | — | ● | ➕ |
| Pre-install check (architecture, RAM, ports) | ◐ | ● | ● | ◐ | — | ◐ | ● | — | 🔄3 (architecture and ports) |
| Per-app storage (move an app to another disk, external folder) | ◐ | ● | ◐ | — | ◐ | — | — | ● | ➕ |

### 3.5 Files, media and photos

| Feature | H | U | Z | C | Co | R | Y | N | LarOS |
|---|---|---|---|---|---|---|---|---|---|
| File manager with streaming upload, trash, move, rename | ● | ● | ● | ● | — | — | — | ● | ✅ (API) / 🔄3 |
| Text and code editor | ● | ● (2.1: documents) | ● | ◐ | — | — | — | ◐ | ➕ |
| PDF and image preview | ● | ● | ● | ◐ | — | — | — | ◐ | 🔄3 |
| Share links | ● | ◐ | ● (1.8.1) | — | — | — | — | ● (WebShare) | ➕ |
| Video and music in the browser (ffmpeg, HLS), music that keeps playing | ● | ● | ● | ◐ | — | — | — | — | ⏳6 |
| Photos with faces, map and content search | ● | ● | ● | — | — | — | — | — | ⏳6 |
| Import photos from a USB stick, copy the whole stick | ● | — | ◐ | — | — | — | — | ◐ | ➕ |
| Google Drive as a location in the file manager | ● | ◐ (coming soon) | ● | — | — | — | — | — | ➕ |
| Sync with Dropbox, OneDrive, iCloud, WebDAV (rclone) | — | ● | ● | — | — | — | — | ● (Cloud Sync) | ➕ |
| Indexed search by name and content | ◐ | ● | ● | — | — | — | — | ● | ➕ |
| Samba sharing | ● | ● | ● | ● | — | — | ◐ | ● | ⏳4 |
| Time Machine over the network | — | ● | ● | — | — | — | — | ● | ➕ |
| Mount an SMB/NFS share from another machine | ● | ● | ● | ● | ◐ | — | — | ● | ➕ |
| Serve WebDAV (mount LarOS as a drive in Finder/Explorer) | — | ◐ (Mac app) | ◐ (Zima Client) | — | — | — | ◐ | ● | ➕ |

### 3.6 Disks, network and hardware

| Feature | H | U | Z | C | Co | R | Y | N | LarOS |
|---|---|---|---|---|---|---|---|---|---|
| List, partition, format, mount and wipe disks | ● | ● | ● | ◐ | ◐ | — | — | ● | ⏳4 |
| SMART health with alerts | ● | ● | ● | — | — | — | — | ● | ⏳4 |
| USB: mount, eject, format | ● | ● | ● | ● | — | — | — | ● | ⏳4 |
| Pool disks with fault tolerance (RAID, MergerFS + SnapRAID) | — | ● (FailSafe, RAID-Z) | ● (RAID 0/1/5/6) | — | ● (MergerFS + parity) | — | — | ● | ➕ |
| Wi-Fi and cable, main connection, DNS and hostname | ● | ● | ● | — | — | — | ◐ | ● | ⏳4 |
| Fan control, per-sensor temperature | ◐ | ◐ (Intel thermal limits) | ● | ◐ | — | — | — | ● | ➕ |
| Reboot, shut down, schedule | ● | ● | ● | ● | ● | ● | ● | ● | ⏳4 |
| Virtual machines (Home Assistant OS in a few clicks, USB passthrough) | ● | ● | ● | — | — | — | — | ● | ⏳6 |
| LXC containers | — | — | — | — | — | — | — | ● | — (not planned) |

### 3.7 Backup

| Feature | H | U | Z | C | Co | R | Y | N | LarOS |
|---|---|---|---|---|---|---|---|---|---|
| Scheduled backup and restore (database, settings, apps) | ● | ● | ● | — | ● | ● | ● | ● | ⏳5 |
| Encrypted, to a network share | ● | ● | ● | — | ● | — | — | ● | ⏳5 |
| Encrypted, to S3, B2, SFTP (Restic or Kopia) | — | ◐ | ◐ | — | ● | — | ◐ | ● | ⏳5 |
| Versions with a timeline and in-place restore (Rewind) | — | ● | — | — | ◐ | — | — | ● (snapshots) | ➕ |
| Backup profiles and excluded folders (built in the fork) | ◐ (fork) | — | — | — | — | — | — | ● | ➕ |
| Automatic restore test | — | — | — | — | — | — | — | — | ➕ |
| Backup between friends (each keeps the other's) | — | — | — | — | — | — | — | ◐ (HexOS, planned) | ➕ |

### 3.8 Notifications, automation and AI

| Feature | H | U | Z | C | Co | R | Y | N | LarOS |
|---|---|---|---|---|---|---|---|---|---|
| Email (SMTP) and webhook notifications (Discord, Slack, Home Assistant) | ● | ◐ | ◐ | — | ● | — | ● (email) | ● | ⏳3 |
| Quiet hours | ● | — | — | — | — | — | — | — | ⏳3 |
| Scheduled tasks (command, restart app, backup, pull images) | ● | — | — | — | ● | — | — | ● (cron/User Scripts) | ➕ |
| "When this, do that" automations | — | — | — | — | — | — | — | ◐ (plugin) | ➕ |
| MCP server with read and act keys, approval for each action | ● | ● (per-agent token) | — | — | — | ◐ (research) | — | ◐ (preview) | ⏳6 |
| Semantic search in files and photos | ◐ (photos) | ● | ● | — | — | — | — | ● | ⏳6 (photos) |
| Built-in agent that diagnoses and proposes a fix | — | — | — | — | — | — | — | — | ➕ |

## 4. What the plan is missing to cover Home io 2.0 and the essentials

Items Home io 2.0 has (or that Lucas asked for as essential) that were **in no stage** of `docs/plan.md` on the survey date. Effort: **S** days, **M** 1 to 3 weeks, **L** more than a month.

Update: right after this survey, stage 5 was split and started (5a.1 gateway merged, 5a.2 certificates, 5b.1 Tailscale, 5b.2 Cloudflare Tunnel, 5e.1 screens with the exposure panel). That covers L1 to L6 and part of D4 and D5. Still missing in remote access: L5's SSH-only-over-the-tailnet, L7 DDNS and L25 WireGuard.

| # | Item | Track | Effort | Technical note |
|---|---|---|---|---|
| L1 | Reverse proxy built into the binary, one subdomain per app | Remote access/HTTPS | M | `hyper` + `rustls` inside `lar-server`; no nginx or Caddy. Routes come from the installed apps |
| L2 | Wildcard certificate via DNS-01 (Cloudflare first) | Remote access/HTTPS | S | `instant-acme` supports it; Cloudflare token stored encrypted |
| L3 | HTTPS on the local network with its own CA and an "install certificate" button for iPhone/Mac | Remote access/HTTPS | S | `rcgen` creates the CA; `.mobileconfig` profile for the iPhone |
| L4 | Publish an app on Cloudflare Tunnel (DNS + ingress rule through the API) | Remote access/HTTPS | S | `cloudflared` as a process or container; catch-all rule always last |
| L5 | Tailscale: SSH only over the tailnet and `*.ts.net` HTTPS (`tailscale serve`/`cert`) | Remote access/HTTPS | S | CLI calls with separate arguments; auth key in a 0600 file |
| L6 | Public app behind the LarOS sign-in (forward auth) with a per-address limit | Remote access/HTTPS | M | Lives in the L1 proxy. The `lar_session` cookie never reaches app subdomains: the proxy issues a narrowly scoped cookie per app (it only unlocks that app) and strips LarOS cookies before forwarding the request |
| L7 | DDNS (Cloudflare, DuckDNS) | Remote access/HTTPS | S | Background task with a `CancellationToken` |
| L8 | First-run wizard | UI + core | M | Time zone, disk, remote access, 2FA, first app and backup restore |
| L9 | Export and import settings with a password | Core | S | `age` or AES-GCM; includes extra stores, shortcuts, tunnels |
| L10 | Beta update channel | Core | S | Together with stage 7 |
| L11 | Global ⌘K search (apps, files, settings) | UI | M | File index in SQLite FTS5 |
| L12 | Monitor history (1 h and 1 day) | Core | S | One sample every 5 s in an in-memory ring; fits the RAM budget |
| L13 | Link shortcuts on the desktop | UI | S | Name, address, optional icon |
| L14 | Custom app from Compose, URL, `docker run` or a form | Apps/Store | M | Validate before writing; check port conflicts |
| L15 | Automatic app updates, restart policy, memory limit, read-only folders, app network | Apps/Store | M | Fields of the installed app, written to the compose YAML (`restart`, `mem_limit`, `:ro` volumes, `network_mode`) |
| L16 | GPU passed to apps (NVIDIA, AMD, Intel; on the Pi, `/dev/dri` and V4L2) | Apps/Store | M | Detect and inject `devices`/`runtime` into the compose file |
| L17 | File share links | Disk/settings (files) | S | Random token with expiry, optional password |
| L18 | Import photos from a USB stick and copy the whole stick | Disk/settings | S | Together with 4a |
| L19 | Google Drive as a location in Files | Disk/settings (files) | M | Or through rclone in L20 |
| L20 | Mount SMB/NFS from another machine | Disk/settings | S | `mount` with separate arguments, credentials in a 0600 file |
| L21 | Scheduled tasks | Core | M | Base for automations (D8) |
| L22 | Time Machine over the network | Disk/settings | S | Samba option (4b) |
| L23 | Music that keeps playing, PDF thumbnails | UI | S | Together with 6a |
| L24 | Full Home io 2.0 migration (not only users and apps: shortcuts, tunnels, stores, notifications, backups) | Migration | M | Read the Home io database and `.env`; test on the Pi with a way back |
| L25 | WireGuard server with a QR code for the phone | Remote access/HTTPS | M | `wg` and `ip` as external processes with separate arguments; keys in 0600 files |
| L26 | Text and code editor in Files | UI | M | CodeMirror (MIT) loaded on demand; save with a version check |

## 5. Where LarOS can get ahead

Gaps that **no competitor covers well**, prioritized by value and effort. The order follows dependencies: the timeline and automatic rollback come before letting an AI act.

| # | Differentiator | What it is | Closest competitor | Value | Effort | Track |
|---|---|---|---|---|---|---|
| D1 | **Truly light** | Everything running below 60 MB, fitting a 1 GB Pi or a Pi Zero 2; a Monitor card with LarOS's own usage | CasaOS (stalled) | High | S (already done, needs showing) | Core |
| D2 | **Timeline with undo** | One log of every change (install, compose edit, setting, update, agent action), with who did it, what changed and an Undo button when reversible | Nobody | High | M | Core |
| D3 | **App update with automatic rollback** | Copies volumes and compose before updating; if the app is not healthy within N minutes, rolls back on its own and notifies | Runtipi (partial) | High | M | Apps/Store |
| D4 | **Remote access in one place** | A "Reach from outside" screen combining Tailscale, Cloudflare Tunnel, own domain, WireGuard and DDNS, with a "can I open it from outside?" test and the state of each path | Nobody combines all five | High | M (L1–L7 and L25) | Remote access/HTTPS |
| D5 | **Exposure panel** | Answers "what is open to the internet?": published ports, tunnel hostnames, apps without sign-in in front, default passwords, images with CVEs (Trivy/Grype per container), each with a fix button | Cosmos (partial) | High | M | Remote access/HTTPS |
| D6 | **Automatic restore test** | Every month restores the backup into a temporary directory, starts the apps isolated and checks they respond; sends a report | Nobody | High | M | Core (backup) |
| D7 | **Migrate from anyone** | Imports Home io, CasaOS, umbrelOS and Runtipi by reading existing containers and volumes, without reinstalling | Home io adopts stray containers | High | M | Migration |
| D8 | **"When, then" automations** | Triggers (disk above 90%, app down, backup failed, time, webhook, phone joined the network) and actions (stop app, run task, notify, call webhook) | Nobody natively | High | M | Core + UI |
| D9 | **Phone as a remote control** | Push with actions (approve the agent, restart app, postpone update), widgets, Siri Shortcuts, through Tauri | Umbrel and Zima have apps, without actions | Medium | M to L | UI |
| D10 | **Passkeys and single sign-on for apps** | Sign in with Face ID; protect any app with the same sign-in (builds on L6) | Cosmos and YunoHost have SSO; passkeys, nobody | Medium | M | Core + Remote access |
| D11 | **Per-app scoped agent and dry-run mode** | MCP key limited to specific apps or folders; a mode that shows what the agent would do without doing it; all logged in D2 | Umbrel (per-agent token, no dry run) | Medium | M | Core |
| D12 | **Health in plain language** | A home screen card with short sentences ("2 apps without backup", "disk 3 runs hot at night") and a Fix button on each | Partial everywhere | Medium | S to M | UI |
| D13 | **Power and cost in reais** | Estimated consumption or read from a smart plug, monthly cost from the tariff, disk spin-down | Unraid (spin-down) | Medium | S to M | Disk/settings |
| D14 | **Built-in copilot** | Chat inside LarOS (local Ollama or own key) that reads metrics, logs and the timeline, explains and proposes a fix with approval | Talome | Medium | L | Core + UI |
| D15 | **Backup between friends** | Two LarOS servers keep each other's encrypted backup over the tailnet | HexOS (promised) | Medium | M | Core (backup) |
| D16 | **Brazilian catalog** | A store section with apps and guides useful in Brazil, all in Portuguese | Nobody | Low | S | Apps/Store |

### Suggested sequence

1. **Now (stage 3 in progress):** D1 (usage card), L13 shortcuts, L12 Monitor history, L14 and L15 in the Store.
2. **Stage 5 moved up to right after stage 3**, because Lucas said it is essential: L1–L7 and L25 together as D4, plus 2FA. Ready before disks and network.
3. **Safety net:** D2 timeline, D3 update with rollback, D6 restore test.
4. **Stage 4** (disks, Samba, Wi-Fi), including L17, L18, L20, L22 and D13.
5. **Security and automation:** D5, D8 (on top of L21), D10.
6. **Media, photos, VMs and MCP** (stage 6), with D11.
7. **Delivery and migration** (stage 7), with D7 and L24.
8. **Later:** D9, D14, D15, D16.

## 6. Out of scope

- **Own paid remote service** (`name.homeio.me`, Zima relay, Unraid Connect): Lucas asked to leave it out. Tailscale and Cloudflare Tunnel cover the same case without a server of ours.
- **Own operating system with A/B updates** (ZimaOS, umbrelOS): LarOS runs on Raspberry Pi OS/Debian; the atomic binary swap with rollback gives the same result for what is ours.
- **ZFS and LXC** (TrueNAS): too heavy for the Pi; MergerFS + SnapRAID or `mdadm` cover the home case, if Lucas wants a disk pool.
- **Kubernetes** (Olares): does not fit the memory budget.

## Sources

- Home io 2.0: upstream `CHANGELOG.md` and `ROADMAP.md` (read in the `lucasromanomr/homeio` fork, only to understand the features); RAM measured in the project.
- umbrelOS: [GitHub releases](https://github.com/getumbrel/umbrel/releases) (2.0.0 to 2.1.0-beta.4); [report of 85% RAM on a Pi 5](https://community.umbrel.com/t/rpi-5-8gb-ram-running-all-time-at-85/23508); [performance guide](https://umbrel.com/support/troubleshooting/performance-troubleshooting).
- ZimaOS: [GitHub releases](https://github.com/IceWhaleTech/ZimaOS/releases) (1.7.0 to 1.8.1); [1.8 on Notebookcheck](https://www.notebookcheck.com/ZimaOS-1-8-bringt-eine-private-Google-Fotos-Alternative-auf-das-eigene-NAS.1425206.0.html); [1.5 goes paid](https://www.notebookcheck.net/ZimaOS-1-5-0-goes-paid-community-reacts-with-dissapointment.1122850.0.html).
- CasaOS: [development status (Zima page)](https://shop.zimaspace.com/pt/pages/is-casaos-abandoned-development-status).
- Cosmos: [releases](https://github.com/azukaar/Cosmos-Server/releases); [URLs and proxy docs](https://cosmos-cloud.io/docs/urls); [CVE-2026-49446](https://osv.dev/vulnerability/CVE-2026-49446).
- Runtipi: [releases](https://github.com/runtipi/runtipi/releases) (4.10.2 to 4.12.0).
- YunoHost: [12.0 on AlternativeTo](https://alternativeto.net/news/2024/11/yunohost-12-0-released-with-debian-12-base-and-reworked-sso-system-and-user-portal).
- TrueNAS: [26 BETA.2](https://www.truenas.com/blog/truenas-26-beta2-next-step/); [plans for 2026](https://www.truenas.com/blog/truenas-plans-for-2026).
- Unraid: [7.4.0 release notes](https://docs.unraid.net/unraid-os/release-notes/7.4.0/); [7.3.0 on Notebookcheck](https://www.notebookcheck.net/Unraid-OS-7-3-0-comes-with-critical-security-updates-and-a-setup-wizard-redesign.1295625.0.html).
- Olares: [README](https://github.com/beclab/olares). StartOS: [docs](https://docs.start9.com/). HexOS: [2026-05-13 notes](https://docs.hexos.com/release-notes/command-deck/2026-05-13.html). Pangolin: [comparison with Cloudflare Tunnel and Tailscale](https://contabo.com/blog/pangolin-vs-cloudflare-tunnels-vs-tailscale/).
- Earlier project analyses: "Home io: gaps against Umbrel and ZimaOS" (2026-12-09) and "Home io: differentiator ideas" (2026-12-10).
