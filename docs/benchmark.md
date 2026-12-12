# LarOS feature inventory

This inventory preserves the item numbers used by [the plan](plan.md) and the feature guides.
The plan tracks current implementation status. Effort estimates refer to the original scope.

## Local features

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
| L24 | Complete migration from an existing installation (not only users and apps: shortcuts, tunnels, stores, notifications, backups) | Migration | M | Read the source database and `.env`; test on the Pi with a way back |
| L25 | WireGuard server with a QR code for the phone | Remote access/HTTPS | M | `wg` and `ip` as external processes with separate arguments; keys in 0600 files |
| L26 | Text and code editor in Files | UI | M | CodeMirror (MIT) loaded on demand; save with a version check |

## Product improvements

| # | Differentiator | What it is | Value | Effort | Track |
|---|---|---|---|---|---|
| D1 | **Truly light** | Everything running below 60 MB, fitting a 1 GB Pi or a Pi Zero 2; a Monitor card with LarOS's own usage | High | S (already done, needs showing) | Core |
| D2 | **Timeline with undo** | One log of every change (install, compose edit, setting, update, agent action), with who did it, what changed and an Undo button when reversible | High | M | Core |
| D3 | **App update with automatic rollback** | Copies volumes and compose before updating; if the app is not healthy within N minutes, rolls back on its own and notifies | High | M | Apps/Store |
| D4 | **Remote access in one place** | A "Reach from outside" screen combining Tailscale, Cloudflare Tunnel, own domain, WireGuard and DDNS, with a "can I open it from outside?" test and the state of each path | High | M (L1–L7 and L25) | Remote access/HTTPS |
| D5 | **Exposure panel** | Answers "what is open to the internet?": published ports, tunnel hostnames, apps without sign-in in front, default passwords, images with CVEs (Trivy/Grype per container), each with a fix button | High | M | Remote access/HTTPS |
| D6 | **Automatic restore test** | Every month restores the backup into a temporary directory, starts the apps isolated and checks they respond; sends a report | High | M | Core (backup) |
| D7 | **Migrate from anyone** | Support multiple installation formats by reading existing containers and volumes, without reinstalling | High | M | Migration |
| D8 | **"When, then" automations** | Triggers (disk above 90%, app down, backup failed, time, webhook, phone joined the network) and actions (stop app, run task, notify, call webhook) | High | M | Core + UI |
| D9 | **Phone as a remote control** | Push with actions (approve the agent, restart app, postpone update), widgets, Siri Shortcuts, through Tauri | Medium | M to L | UI |
| D10 | **Passkeys and single sign-on for apps** | Sign in with Face ID; protect any app with the same sign-in (builds on L6) | Medium | M | Core + Remote access |
| D11 | **Per-app scoped agent and dry-run mode** | MCP key limited to specific apps or folders; a mode that shows what the agent would do without doing it; all logged in D2 | Medium | M | Core |
| D12 | **Health in plain language** | A home screen card with short sentences ("2 apps without backup", "disk 3 runs hot at night") and a Fix button on each | Medium | S to M | UI |
| D13 | **Power and cost in reais** | Estimated consumption or read from a smart plug, monthly cost from the tariff, disk spin-down | Medium | S to M | Disk/settings |
| D14 | **Built-in copilot** | Chat inside LarOS (local Ollama or own key) that reads metrics, logs and the timeline, explains and proposes a fix with approval | Medium | L | Core + UI |
| D15 | **Backup between friends** | Two LarOS servers keep each other's encrypted backup over the tailnet | Medium | M | Core (backup) |
| D16 | **Brazilian catalog** | A store section with apps and guides useful in Brazil, all in Portuguese | Low | S | Apps/Store |

## Out of scope

LarOS runs on the existing Linux host. It does not ship an operating system, run a paid
remote relay, or require a cluster. Plan updates, storage and remote access around a single
home server and its available memory.
