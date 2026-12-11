# ADR 0005: Reusable library crates inside the monorepo

- Status: accepted
- Date: 2026-12-10

## Context
Lucas asked whether parts of LarOS should become separate, reusable modules, while keeping one monorepo. Several pieces solve general problems that have nothing to do with LarOS's domain: reading `/proc`, parsing the CasaOS store format, rendering Docker Compose files, talking to the Docker Engine, the reverse-proxy core, reading Home io / CasaOS / umbrelOS data for migration. Today they live inside `lar-infrastructure`, mixed with LarOS-specific adapters. That crate will keep growing with every feature, which slows builds and makes these pieces hard to reuse or test alone.

## Decision
1. **One monorepo, two kinds of crates.**
   - `crates/*`: the application, in the clean-architecture layers of `AGENTS.md` (domain, application, infrastructure, api, server). Unchanged.
   - `libs/*`: reusable libraries named `lar-<name>`, with `publish = false` for now.
2. **What a library may contain.** Code that would make sense in another project as is: a parser, a file format, a protocol client, a system reader, an importer of a foreign system's data. It exposes its own neutral types and its own error type (`thiserror`).
3. **Boundaries.**
   - A library never depends on any `lar-*` app crate (`scripts/check-architecture.sh` enforces it). Libraries may depend on other libraries.
   - `lar-domain` never depends on a library: the domain stays free of I/O and of foreign formats.
   - `lar-infrastructure` adapters wrap a library and implement a domain port, converting the library's types and errors to domain entities and `DomainError`. That conversion is the only place the two meet.
   - `lar-server` may use a library directly only for process-level concerns (for example the gateway listener).
4. **When to extract.** All of these must hold:
   - the code has no LarOS domain types and no LarOS configuration;
   - it has a stable, small public API (a handful of functions or one client type);
   - it is either large (roughly over 500 lines) or a second user exists or is planned.
   Small helpers stay where they are. Extraction is a dedicated `chore/extract-<name>` PR with no behaviour change.
5. The first extracted library adds `"libs/*"` to the workspace `members` (Cargo rejects an empty glob).
6. **Each library carries** a README (purpose, API, example), `#![warn(missing_docs)]`, its own tests and fixtures, and the same license and lint settings as the workspace.

## First candidates
| Library | Content today | Users |
|---|---|---|
| `lar-procfs` | `/proc` readers for CPU, memory, network, processes | system monitor, future LarOS usage card |
| `lar-compose` | Compose YAML model, variable substitution, path and port rewriting | apps install, custom apps, migration |
| `lar-casaos-store` | CasaOS AppStore archive and `x-casaos` parser | store, CasaOS migration |
| `lar-docker` | Docker Engine client wrapper (containers, stats, logs, events) | apps, migration (adopting containers) |
| `lar-importers` | Readers for Home io, CasaOS, umbrelOS and ZimaOS data | migration |
| `lar-proxy` | Host-based reverse proxy core and forward-auth hook | gateway |
| `lar-totp` | RFC 6238 one-time codes, base32 keys, `otpauth://` URIs | two-factor sign-in |
| `lar-webauthn` | WebAuthn registration and assertion checks, minimal CBOR, COSE keys (ring) | passkeys |
| `lar-mcp` | Model Context Protocol server side: JSON-RPC envelopes, `initialize`, `tools/list`, `tools/call` | MCP endpoint |

Each is extracted by the thread that owns the feature, when the criteria hold.

**Extracted so far:** `lar-totp` (two-factor sign-in), `lar-webauthn` (passkeys) and `lar-mcp` (the agents' endpoint, written as a library from the start) are complete. `lar-compose` started with the `docker run` and form converters for custom apps. The compose renderer stays in `lar-domain` for now, because its port moves, data paths and permission rules are Lar's own. The i18n catalogs stay in `web/` (they are TypeScript and UI-only).

## Consequences
- Faster incremental builds and smaller blast radius when a library changes.
- Libraries can be tested and documented alone, and could be published later if Lucas picks a license.
- One more boundary to respect; the architecture check covers it.
