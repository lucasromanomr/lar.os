# Architecture

## Layers

| Crate | Responsibility | May depend on |
|---|---|---|
| `lar-domain` | System rules and vocabulary; ports | `thiserror`, `async-trait` |
| `lar-application` | Use cases (one per file) | `lar-domain` |
| `lar-infrastructure` | Real-world adapters (one per port) | `lar-domain`, I/O crates |
| `lar-api` | HTTP: routes, DTOs, HTTP errors | `lar-application`, `lar-domain`, axum |
| `lar-server` | Composition root and the `lar` binary | all |

The compiler enforces the direction of dependencies between crates; `scripts/check-architecture.sh` makes sure frameworks do not leak inward.

## Example slice: system summary

A `GET /api/v1/system/summary` request goes through every layer:

1. `api/system/get_summary.rs` receives the request and calls the use case.
2. `application/system/get_system_summary.rs` asks the `SystemProbe` port.
3. `infrastructure/system/procfs_probe.rs` reads `/proc/uptime`, `/proc/loadavg`, `/proc/meminfo` and `/etc/hostname`.
4. The handler converts `SystemSummary` into `SystemSummaryDto` (camelCase JSON).

Every new feature copies this shape: entity and port in the domain, use case, adapter, handler and tests in each layer.

## Planned crate map

| Area | Crate |
|---|---|
| HTTP, WebSocket, SSE | axum, tower-http |
| Database | sqlx + SQLite (WAL) |
| Docker | bollard; `docker compose` as a process |
| Terminal | portable-pty |
| Network, systemd | zbus |
| Disks | `smartctl --json` as a process |
| HTTPS | instant-acme, rustls |
| E-mail, webhooks | lettre, reqwest |
| MCP | rmcp |
| Passwords, 2FA | argon2, totp-rs |
| Images | image, fast_image_resize |
| Types for the interface | ts-rs or specta |

## Interface

Web application (React + Vite + TypeScript) in `web/`, written from scratch and served as static files by the binary. It uses only permissively licensed libraries (Radix, shadcn/ui, xterm.js, hls.js). See `docs/adr/0003-web-ui.md`.
