# LarOS plan

Every stage ends with `main` working. Inside a stage, tracks run in parallel, each in its own worktree and branch, and become a reviewed PR that is squash-merged as soon as it is green (see `AGENTS.md`, section 9).

Legend: ✅ done · 🔄 in progress · ⏳ to do

The [feature inventory](benchmark.md) tracks local features L1–L26 and product improvements D1–D16. Vendor-operated relay services are outside the scope of LarOS.

Keep public documentation, installation instructions and UI messages focused on LarOS. List other home server products only in [Credits](../CREDITS.md).

## Fronts (owners)
Each front is a separate conversation that opens its own PRs. The core front reviews and squash-merges every PR.

| Front | Owns |
|---|---|
| Core | auth, system monitor, files and terminal backends, settings export, scheduled tasks, timeline, automations, MCP, backup, architecture, `AGENTS.md`, this plan, reviews and merges |
| Interface | `web/`: design system, desktop shell, handheld layout, app screens (with the feature fronts' APIs) |
| Files app | the Files (Finder) app in `web/src/apps/files` and file-related backend additions (share links, editor) |
| Apps and Store | `apps`, `store` modules, Docker, compose, custom apps, updates |
| Disk, network and settings | `settings`, `disks`, `network`, `shares`, `power` modules |
| Remote access and HTTPS | `gateway`, `certificates`, `tailscale`, `cloudflare`, DDNS, WireGuard |
| Migration | import existing installations and app data |

## Stage 0: Foundation ✅
Five-crate workspace, dependency rule enforced, first slice (`GET /api/v1/system/summary`), skills and plugins, credits and ADRs.

## Stage 1: Shared base ✅
`AGENTS.md`, `DomainError` with HTTP mapping, SQLite with timestamped migrations, `LAR_*` config, per-feature API state, `ts-rs` generated types, `scripts/ci.sh` (no GitHub Actions workflows).

## Stage 2: Core ✅
Merged on 2026-12-10 (PRs 3–8): sign-in with session cookie and rate limit, system monitor with SSE, files with ranges and trash, terminal over WebSocket, first web shell. Full server: 10 MB RSS, 28 MB peak, 6.7 MB binary.
- Terminal cleanup tests account for asynchronous process exit ✅.
- Public shares and sign-in load their own screens and the selected language before loading the desktop. Native zoom works on the handheld layout ✅.

## Stage 3: macOS-style UI, apps and Store 🔄
| Track | Branch | Front | Status |
|---|---|---|---|
| 3a Design system | `feature/design-system` | Interface | ✅ #11, continuous corner and spacing checks across the web app, switch geometry and interaction checks |
| 3a Desktop shell (menu bar, Dock, snapping windows, Mission Control, handheld home) | `feature/macos-shell` | Interface | ✅ #22 |
| 3b.1 Apps on the Docker Engine API | `feature/apps-docker` | Apps and Store | ✅ #19 |
| 3b.2 Store catalog from the default source | `feature/store-catalog` | Apps and Store | ⏳ |
| 3b.2a Built-in LarOS selection, screenshots and bilingual guides | `feature/laros-store` | Apps and Store | ✅ |
| 3b.3 Install, update, uninstall with progress and rollback | `feature/apps-install` | Apps and Store | Store image platform check ✅ |
| 3b.4 Docker space: usage, reviewed cleanup, weekly image cleanup | `feature/docker-cleanup` | Apps and Store | 🔄 |
| 3c Settings backend | `feature/settings` | Disk, network and settings | ✅ #16 |
| 3d Screens: System Settings, App Store, installed apps, Files, Terminal | `feature/macos-apps`, `feature/files-app` | Interface, Files app | 🔄 Settings search and grouped Appearance |
| 3d.1 [Save Store apps](features/store-saved.md), [filter installed apps](features/installed-filters.md), [select files and copy paths](features/file-selection.md), [manage shortcuts](features/links.md) | `feature/everyday-tools` | Interface | ✅ |

- Files remembers the sort field and direction per location. Settings can hide Recents, pause recording and clear history ✅.
- Desktop icons and widgets share the space above the Dock. Matching top pills show server and Tailscale status. Chromium covers saved overlaps, dragging and narrow tablet chrome ✅.
- Window and handheld headers use compact glyphs without shrinking the touch targets. The Dock sits one spacing unit above the safe area ✅.
| 3e Notifications: in-app center, email (`lettre`), webhooks | `feature/notifications` | Core | ✅ |

- App settings support per-service image tags, with a return to the Compose defaults. Background installs and settings jobs publish progress and one result in the notification center ✅.
- Uploads use private staging before atomic publication with the intended file mode ✅.
- [Automatic tags](features/upload-tags.md) match the final extension of completed uploads in a folder, including resumable transfers. A dry run tests draft rules before saving ✅.
- The shell shares one installed-app overview across desktop and handheld views, with app-event refresh and cleanup on sign-out. Chromium at 820 and 1440 px measured two overview requests for startup, opening the launcher and one app change, down from eight ✅.

## Stage 4: System 🔄
| Track | Front | Status |
|---|---|---|
| 4a Disks: usage, SMART, alerts, USB mount | Disk, network and settings | ✅ #17, legacy `lsblk` support |
| 4b Network shares (Samba), Time Machine over SMB (L22) | Disk, network and settings | ✅ #26 |
| 4c Network and Wi-Fi via NetworkManager with automatic rollback | Disk, network and settings | ✅ #20 |
| 4d Power: restart, shut down, schedule, Wake-on-LAN | Disk, network and settings | ⏳ |
| 4e.1 Mount SMB/NFS from other machines (L20) | Disk, network and settings | ✅ #27 |
| 4e.2 Import photos and copy a USB stick (L18) | Disk, network and settings | ⏳ |
| 4f Screens for disks, network, shares and power | Interface | ⏳ |
| 4g Settings › Advanced: app logs, system logs, diagnostics, SSH and DNS, factory reset (`docs/features/settings-advanced.md`) | Advanced settings | 🔄 page + app logs #184, factory reset #187, system logs #189, readable logs ✅, diagnostics |

## Stage 5: Access and data 🔄
Overview in `docs/features/remote-access.md`; decision in `docs/adr/0004-built-in-gateway.md`.

| Track | Front | Status |
|---|---|---|
| 5a.1 Gateway: name-based reverse proxy, sign-in gate (L1, L6) | Remote access | ✅ #14 |
| 5a.2 Certificates: HTTPS listener and local CA with iOS profile (L3) | Remote access | ✅ #23 |
| 5a.3 Let's Encrypt HTTP-01 and DNS-01 on Cloudflare (L2) | Remote access | ✅ feature/acme |
| 5b.1 Tailscale, SSH only over the tailnet, `ts.net` HTTPS (L5) | Remote access | ✅ #35 + exposures; turn off and back on keeping the options and key; "SSH only over the tailnet" in Settings > Advanced (`docs/features/ssh.md`) |
| 5b.2 Cloudflare Tunnel with per-app hostnames (L4) | Remote access | ✅ #49 connector + client IP, publishing (ingress + DNS) |
| 5b.2a Connect Cloudflare with one API token | Remote access | 🔄 Server API, discovery, reuse, provisioning and guided connection screen ✅. Next: a route to forget a pasted Cloudflare key. Disconnecting the tunnel keeps the key ([feature](features/cloudflare-connect.md)) |
| 5b.2b Cloudflare OAuth sign-in | Remote access | 🔄 The client is registered and sign-in is on for members of the owning Cloudflare account. Other accounts can sign in once the client is made public on Cloudflare ([feature](features/cloudflare-connect.md)) |
| 5b.2c Custom app addresses and per-app control | Remote access | 🔄 Server API, Settings list, app details and install result for [app addresses](features/app-addresses.md). Direct Cloudflare names appear beside the LarOS address. |
| 5b.3 DDNS (L7) and WireGuard server with QR code (L25) | Remote access | 🔄 WireGuard server + screen in Settings › Remote access (`docs/features/wireguard.md`); wg-easy import next; DDNS ✅ DuckDNS, Cloudflare and custom update links (`docs/features/ddns.md`) |
| 5c Encrypted scheduled backups, profiles (system, app settings, full, custom), manual/daily/weekly/monthly schedules, encrypted downloads and Google Drive exports, failure notices, restore tests and recovery on a fresh installation from an existing repository ✅ (`docs/features/backups.md`) | Core | ✅ |
| 5d Account security: TOTP 2FA, devices, failed sign-in alerts, several users with folder permissions | Core | 🔄 Settings › Account: profile, photo, password change, sessions (`docs/features/account.md`); Settings › Users: administrators and members (`docs/features/users.md`); TOTP two-factor with recovery codes (`docs/features/two-factor.md`); passkeys (`docs/features/passkeys.md`); members' Files home folder (`docs/features/member-home.md`); per-app access (`docs/features/app-access.md`); folders shared with members (`docs/features/shared-folders.md`) |
| 5e Screens for all of the above | Interface | 🔄 Settings › Remote access (certificates, domain, Tailscale, tunnel, publications, guided [app addresses](features/app-addresses.md)); gateway routes screen next |

## Stage 6: Local server features ⏳
Functions the server can provide locally.

| Item | What | Front |
|---|---|---|
| L8 | First-run wizard — language, name, time zone, appearance and shortcuts to Files, the Store, Backups and searchable tutorials ✅. Disk, remote access and 2FA setup remain open. | Interface + Core |
| L9 | Export and import settings with a password ✅ (Settings › Advanced, `docs/features/settings-transfer.md`) | Core |
| L10 | Beta update channel ✅ (stable/beta from GitHub Releases, `docs/features/updates.md`) | Disk, network and settings (with stage 8) |
| L11 | Global ⌘K search (apps, files, settings) with SQLite FTS5 — ✅ search on desktop and handheld (`docs/features/global-search.md`), FTS5 file index with background pass (`docs/features/file-index.md`) | Core + Interface |
| L12 | Monitor history (1 hour, 1 day and 1 week) ✅ (`docs/features/system-monitor.md#history`), x86 CPU temperature via hwmon ✅ | Core |
| L13 | Link shortcuts on the desktop ✅ | Interface |
| L13a | Window choices for shortcuts and apps ✅ (`docs/features/shortcut-windows.md`) | Interface |
| L14 | Custom app from Compose, URL, `docker run` or a form ✅ | Apps and Store |
| L15 | Auto-update per app, restart policy, memory limit, read-only folders, app network and per-service Compose defaults in installed app settings ✅ | Apps and Store |
| L16 | GPU passed to apps (`/dev/dri`, V4L2 on the Pi) ✅ | Apps and Store |
| L17 | File share links with expiry and password | Files app |
| L17a | Private file requests with expiring upload links, limits and QR codes ✅ | Files app |
| L19 | Cloud drive as a location in Files (via rclone) | Files app |
| L21 | Scheduled tasks ✅ (daily and periodic automations, `docs/features/automations.md`) | Core |
| L21a | Verified copies to an external volume (`docs/features/volume-archive.md`) | Core |
| L23 | Music that keeps playing, PDF thumbnails ✅ | Files app |
| L26 | Text and code editor in Files (CodeMirror, on demand) | Files app |
| — | Restore a previous version of a file as a separate copy from Files ✅ | Files app |
| — | Video and music in the browser (ffmpeg, HLS) | Files app |
| — | UPS through NUT: power-cut alerts and clean shutdown on low battery ✅ (`docs/features/ups.md`) | Core |
| — | Finder actions: copy, duplicate, Get Info, compress and extract, full context menu, editable sidebar kept on the server, "Connect to Server" (SMB/NFS), "Open with" sheet with content-based type detection (copy, Get Info, sidebar, compress and extract API ⏳) | Files app |
| — | Photos with search and faces (Immich ML container) | Apps and Store |
| — | Virtual machines (libvirt) ✅: support check, list, power, delete, create (ISO, Home Assistant OS), browser console | Apps and Store |
| — | MCP with per-agent keys and action approval (API tokens, MCP, approvals 🔄) | Core |
| — | Credential redaction for approval previews and cleanup of stored payloads ✅ | Core |
| — | Reject API token requests whose approval preview cannot show the change ✅ | Core |

## Stage 7: Migration 🔄
| Track | Front | Status |
|---|---|---|
| 7a Prepare migration: backup script, preview, import the first account (L24) | Migration | ✅ #13 |
| 7b Complete migration: take apps over (park, install, restore) 🔄; shares, time zone, shortcuts, tunnels, stores, notifications, backups | Migration | 🔄 |
| 7c Additional import formats (D7) | Migration | ⏳ |
| 7d Switch Lucas's Pi to LarOS, with a verified full backup first and a way back | Core + Migration | ⏳ |

## Stage 8: Delivery 🔄
- Installer and systemd service ✅: `scripts/build-release.sh` (arm64 and x86_64 tarballs), `deploy/install.sh` (normal setup, trial mode with a verified backup, `--upgrade` with rollback), one-line `deploy/get.sh`, `deploy/lar.service`, `deploy/uninstall.sh`; see `docs/install.md` and `docs/features/install.md`.
- Read-only installer readiness checks, JSON output, and a bilingual prompt that uses the check ✅.
- Release package checks, an isolated x86_64 startup test in the release workflow, and an ARM64/x86_64 hardware checklist ✅.
- Binary version, help and argument validation ✅.
- Update by prebuilt binary with atomic swap and automatic rollback ✅: in-app check, download, SHA-256 check and detached `install.sh --upgrade` (`docs/features/updates.md`); the swap and rollback live in `install.sh`.
- Conditional release checks and GitHub rate-limit handling in Settings ✅.
- Public release ✅ in the repository, settings pending: PolyForm Strict license + CLA, CONTRIBUTING, SECURITY, issue forms, CI and release workflows (skipped while private), `scripts/release.sh`, `docs/releasing.md`; last steps in `docs/going-public.md`.
- Persistent self-update progress and rollback outcome in Settings and the dashboard ✅.
- Full-release differential downloads for matching installed versions, with complete package verification and fallback.
- Optional web-only OTA with exact server compatibility and a way back to the bundled interface ✅.
- Bilingual public project site with requirements, a blog and live GitHub release notes ✅; see `docs/features/project-site.md`.
- Copyable bilingual prompt for checking a machine and installing LarOS with an AI assistant ✅.
- Public site redesign using LarOS design tokens and product screenshots ✅.
- Bilingual blog comparison with five home server alternatives and dated sources ✅.
- Publish releases with packages for both processors and offer updates only when the running processor's archive and checksum are available ✅.
- Dependency checks for advisories, licenses, bans and sources (`cargo deny`) ✅.
- Full `rust-review` before the first version.
- Extract reusable crates per ADR 0005 when their criteria hold.
- Bring the app crates to `#![warn(missing_docs)]`.

## Stage 9: Differentiators ⏳
After parity. Order follows value and effort in the benchmark.

| Item | What | Front |
|---|---|---|
| D1 | Monitor card with LarOS's own resource usage ✅ | Core |
| D2 | Timeline of every change with Undo — 🟡 timeline done (`docs/features/activity.md`); Undo to do | Core |
| D3 | App update with automatic rollback | Apps and Store |
| D3a | Optional app recovery points before updates and tag changes, with coverage review and confirmed recovery | Apps and Store ✅ |
| D4, D5 | Remote access in one place; exposure panel | Remote access |
| D6 | Automatic monthly restore test reports the repository check and whether a copy was restored ✅ | Core |
| D8 | "When, then" automations ✅ (`docs/features/automations.md`) | Core |
| D10 | Passkeys and single sign-on for apps | Core + Remote access |
| D11 | MCP scoped per app with dry-run mode | Core |
| D12 | Monitor overview shows storage, backup and configured public access checks with links to act ✅ | Interface |
| D13 | Power and cost | Disk, network and settings |
| D15 | Backup between friends over the tailnet | Core |
| D16 | Brazilian catalog section | Apps and Store |
| D9, D14 | Phone app with actions (Tauri); built-in copilot | later |

### Household workflows

| Area | Available now | Boundaries |
| --- | --- | --- |
| Store | [Reviewed images, download estimates and opening checks](features/store-readiness.md), [media library selection](features/app-libraries.md) and [startup dependencies](features/app-dependencies.md) | Verification is per recipe, version and architecture. Dependent starts need explicit permission. |
| Apps | [Recovery before updates](features/app-protection.md) and [moving managed data](features/app-data-moves.md) | Recovery in place requires a verified path and image. The first move targets a separate ext4 volume. |
| Backups | [Second encrypted repository](features/backup-replica.md) and [isolated startup test](features/backup-app-trial.md) | The automatic destination is Google Drive. The first startup test covers the default Memos database. |
| Files | [Previous versions](features/file-versions.md), [send-only requests](features/file-requests.md), [automatic tags](features/upload-tags.md) and [scheduled archives](features/volume-archive.md) | Previous versions use existing copies. Archiving leaves source files for review. |
| People | [Group grants](features/app-access.md), [space reminders](features/member-home.md) and [device guides](features/device-guides.md) | Reminders are advisory. Device transfers run in the corresponding client. |
