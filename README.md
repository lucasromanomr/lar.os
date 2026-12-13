# LarOS

A home server in Rust for the Raspberry Pi and small PCs: Docker apps from a Store, your files, shared folders, remote access, disk and network settings and a system monitor, with a web interface that feels like macOS on a computer and like iOS/iPadOS on an iPhone or iPad. LarOS idles at about 10 MB of memory.

See [credits and third-party notices](CREDITS.md).

## Install

Install the latest stable release on a 64-bit Raspberry Pi OS, Debian or Ubuntu
machine with systemd. On eligible new servers the installer also prepares Docker
Engine and Compose for apps. To skip that step, use `sudo bash -s -- --skip-docker`
at the end of the command.

```sh
curl -fsSL https://raw.githubusercontent.com/lucasromanomr/lar.os/main/deploy/get.sh | sudo bash
```

Then open the address it prints. Check compatibility before installing and learn
how to update or remove LarOS in the [installation guide](docs/install.md).
See screenshots on the [project site](https://lucasromanomr.github.io/lar.os/).

On Windows 11, try the [Windows launcher and installation guide](windows/README.md).
It uses a dedicated WSL 2 distribution and includes Docker setup.
On Android, see the [ARM64 test build](docs/android.md) for phones and tablets.

## Develop

```sh
cargo run -p lar-server                 # API on :3000 (set LAR_ADDR to change it)
cd web && npm ci && npm run dev         # UI on :5173, proxying /api to :3000
scripts/test.sh                         # server and web tests
scripts/ci.sh                           # every check a pull request must pass
```

Contributions are welcome: read [CONTRIBUTING.md](CONTRIBUTING.md) first. Security problems: [SECURITY.md](SECURITY.md).

## Layout

```
crates/
  domain/          entities, value objects, ports (traits). No I/O.
  application/     use cases, one per file
  infrastructure/  adapters: /proc, Docker, SQLite, D-Bus...
  api/             HTTP routes (axum) and DTOs
  server/          `lar` binary: wires everything together and serves it
deploy/            one-line installer, systemd unit, installer and uninstaller
windows/           Windows launcher, WSL 2 setup and integration tests
docs/adr/          architecture decisions
.claude/           skills and plugins (ponytail, rust-analyzer) for agents
```

Details in [docs/architecture.md](docs/architecture.md), and rules for agents and people in [AGENTS.md](AGENTS.md). The staged plan is in [docs/plan.md](docs/plan.md).

## License

Source-available, not open source: [PolyForm Strict 1.0.0](LICENSE.md) with a permission to fork only to contribute. You may read the code and run LarOS for personal, noncommercial use; you may not reuse, redistribute or sell it. Plain-language summary in [LICENSING.md](LICENSING.md); contributions are accepted under the [CLA](CLA.md).
