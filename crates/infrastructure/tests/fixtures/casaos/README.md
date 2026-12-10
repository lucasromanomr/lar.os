# CasaOS catalog samples

The files in `Apps/*/docker-compose.yml` are unmodified copies of four apps from
[IceWhaleTech/CasaOS-AppStore](https://github.com/IceWhaleTech/CasaOS-AppStore)
(commit `07178f6d2c2797bd93e4260ba72f3ee972b1041e`, 2026-11-11),
© IceWhale Technology, distributed under the Apache-2.0 license (text in `LICENSE`).

They are only test fixtures for the store adapter (`crates/infrastructure/src/store/`)
and were picked because each covers a different case:

| App | What it covers |
|---|---|
| `RDTClient` | no `main`, `release_notes` as plain text, no description or tagline |
| `dispatcharr` | short port syntax (`"9191:9191"`) |
| `Qui` | two services (app + PostgreSQL), networks and `healthcheck` |
| `DuckDNS` | `network_mode: host`, no `port_map`, empty fields, `pt_BR` tagline |
