# LarOS

A personal home server in Rust: Docker apps, files, system monitor, network and backup, with a web interface designed for desktop, iPhone and iPad. Built to run lightly on a Raspberry Pi 5.

Private, early-stage project. Inspired by CasaOS/ZimaOS and Home io; see [CREDITS.md](CREDITS.md).

## Run

```sh
cargo run -p lar-server            # listens on 0.0.0.0:3000 (set LAR_ADDR to change it)
curl localhost:3000/api/v1/system/summary
```

## Try it on the Raspberry Pi

Next to an existing Home io, without changing it (details in [docs/features/install.md](docs/features/install.md)):

```sh
scripts/build-pi.sh                                    # on the Mac: dist/lar-<version>-aarch64.tar.gz
scp dist/lar-*-aarch64.tar.gz pi@<pi>:/tmp/            # copy, then on the Pi:
tar -xzf /tmp/lar-*-aarch64.tar.gz && cd lar-*-aarch64
sudo ./backup-homeio.sh /media/usb                     # required first
sudo ./install.sh --backup-dir /media/usb/homeio-backup-<time>   # http://<pi>:3100
```

## Check

```sh
scripts/ci.sh    # fmt, clippy, tests, architecture, generated types
```

## Layout

```
crates/
  domain/          entities, value objects, ports (traits). No I/O.
  application/     use cases, one per file
  infrastructure/  adapters: /proc, Docker, SQLite, D-Bus...
  api/             HTTP routes (axum) and DTOs
  server/          `lar` binary: wires everything together and serves it
deploy/            systemd unit, installer and uninstaller for the Pi
docs/adr/          architecture decisions
.claude/           skills and plugins (ponytail, rust-analyzer) for agents
```

Details in [docs/architecture.md](docs/architecture.md), and rules for agents and people in [AGENTS.md](AGENTS.md). The staged plan is in [docs/plan.md](docs/plan.md).

## License

All rights reserved for now. The final license will be chosen before any public release.
