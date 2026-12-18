# Catalog adapter fixtures

The files in `Apps/*/docker-compose.yml` are unmodified copies of four apps from
[the catalog identified in Credits](../../../../../CREDITS.md)
(commit `07178f6d2c2797bd93e4260ba72f3ee972b1041e`, 2026-11-11),
© IceWhale Technology, distributed under the Apache-2.0 license (see [`LICENSE`](LICENSE)).

The [Store adapter](../../../src/store/) tests use these fixed inputs to cover
different Compose metadata and networking layouts.

| App | What it covers |
|---|---|
| `RDTClient` | no `main`, `release_notes` as plain text, no description or tagline |
| `dispatcharr` | short port syntax (`"9191:9191"`) |
| `Qui` | two services (app + PostgreSQL), networks and `healthcheck` |
| `DuckDNS` | `network_mode: host`, no `port_map`, empty fields, `pt_BR` tagline |

Run `cargo test -p lar-infrastructure store` from the repository root.
Keep the upstream source revision and license with any fixture update.

[Store documentation](../../../../../docs/features/store.md) · [Project website](https://lucasromanomr.github.io/lar.os/)
