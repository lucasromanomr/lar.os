# Credits

LarOS is a new project, written from scratch in Rust. It draws on ideas and features from two projects, which we thank:

- **[CasaOS](https://github.com/IceWhaleTech/CasaOS)** and **ZimaOS**, by IceWhale Technology: the idea of a personal cloud system with a Docker app store. CasaOS is Apache-2.0; if any part of it is reused, it comes with its original copyright notice and license, and is listed here.
- **[Home io](https://github.com/doctor-io/homeio)**, by doctor-io: the in-browser desktop experience, the way features are organised and many of the functions LarOS intends to offer. Home io is AGPL-3.0, so **none of its code, styles, text or translations is copied** here: it serves only as a behavioural reference (see `docs/adr/0002-clean-room-rewrite.md`).

Third-party material included in this repository:

| What | Source | License |
|---|---|---|
| `.claude/skills/*` | see `.claude/skills/README.md` | MIT, BSD-3-Clause, CC BY-SA 4.0 |
| `crates/infrastructure/tests/fixtures/casaos/Apps/*/docker-compose.yml` (4 apps, tests only) | [IceWhaleTech/CasaOS-AppStore](https://github.com/IceWhaleTech/CasaOS-AppStore), © IceWhale Technology | Apache-2.0 (see `LICENSE` in the same folder) |

## CasaOS AppStore
The store catalog is read from [IceWhaleTech/CasaOS-AppStore](https://github.com/IceWhaleTech/CasaOS-AppStore), Apache-2.0, © IceWhale Technology. LarOS downloads the catalog at run time; the only files from that repository kept here are four test samples, listed in the table above.
