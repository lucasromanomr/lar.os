# LarOS

LarOS turns a Raspberry Pi or a small PC into a home server you can manage in a browser. Install Docker apps, organize and share files, schedule backups, and monitor your machine from a desktop, tablet, or phone. The interface supports English and Brazilian Portuguese.

[Project website](https://lucasromanomr.github.io/lar.os/) · [Latest release](https://github.com/lucasromanomr/lar.os/releases/latest) · [Installation guide](docs/install.md) · [Release notes](https://lucasromanomr.github.io/lar.os/releases.html)

![LarOS desktop with the Files window open, showing folders and files alongside the system widgets and dock](docs/images/desktop-files.webp)

## What you can do

| Area | What LarOS provides |
| --- | --- |
| [App Store](docs/features/store.md) | Browse catalogs, install supported Docker apps in the background, and manage services and [image tags](docs/features/app-image-tags.md). |
| [Files](docs/features/files-app.md) | Browse and upload files, preview media, and share folders over [SMB](docs/features/shares.md) or send a [share link](docs/features/share-links.md). |
| [Backups](docs/features/backups.md) | Run scheduled or manual backups and choose whether to include settings, app data, or your files. |
| [Remote access](docs/features/remote-access.md) | Set up [Tailscale](docs/features/tailscale.md) or use a supported tunnel to reach your server from outside your home network. |
| [System monitoring](docs/features/system-monitor.md) | View CPU, memory, storage, and network activity. Manage [disks](docs/features/disks.md) and check for [software updates](docs/features/updates.md). |
| [Accounts](docs/features/account.md) | Create separate accounts, set up [passkeys](docs/features/passkeys.md) or [two-factor authentication](docs/features/two-factor.md), and control access to apps and folders. |
| [MCP](docs/features/mcp.md) | Connect compatible clients to inspect and manage the server through permission-scoped tools. |

The screenshots show LarOS with sample data. The desktop Store includes app descriptions, screenshots, and installation controls. The home screen adapts the dock and widgets for touch devices.

![LarOS Store open on a desktop, showing app cards and categories](docs/images/desktop-store.webp)

<p>
  <img src="docs/images/home-tablet.webp" width="480" alt="LarOS home screen in a tablet browser, with app icons, compact widgets, and a dock">
  <img src="docs/images/home-phone.webp" width="230" alt="LarOS home screen in a phone browser, with compact system widgets and the dock">
</p>

## Install LarOS

| Platform | Requirements and download |
| --- | --- |
| **Linux** | A 64-bit ARM64 or x86-64 machine with systemd, glibc 2.31+, at least 1 GB RAM, and 2 GB free storage. Use the [Linux installation guide](docs/install.md) for Raspberry Pi OS, Debian, or Ubuntu. Plan extra capacity for Docker apps. |
| **Windows** | A Windows 11 PC with virtualization, WSL 2, and at least 6 GiB free. The native launcher sets up a dedicated Linux distribution and Docker. Windows ARM64 remains experimental. [Windows launcher and guide](windows/README.md) |
| **Android · test build** | An ARM64 phone or tablet with Android 9 or newer and at least 2 GiB free to prepare the guest. The APK starts a local Linux VM with Docker. Physical-device validation is pending. [Android APK and guide](android/README.md) |

### Quick start on Linux

Check your machine first. This command reports compatibility without installing anything.

```sh
curl -fsSL https://raw.githubusercontent.com/lucasromanomr/lar.os/main/deploy/get.sh | bash -s -- --check
```

Install the current stable release.

```sh
curl -fsSL https://raw.githubusercontent.com/lucasromanomr/lar.os/main/deploy/get.sh | sudo bash
```

Open the address printed by the installer on your local network and create the owner account. On eligible Linux distributions, the installer also prepares Docker Engine and Compose. The [install guide](docs/install.md) covers manual installation, checksums, and the `--skip-docker` option.

For updates, open **Settings → Software update**. For the first session, follow the [setup guide](docs/features/first-run.md) and the [in-product tutorials](docs/features/tutorials.md).

## Develop and contribute

Use a Linux environment with Rust via rustup and Node.js 22 or newer. The repository pins the Rust toolchain.

Start the Rust API from the repository root.

```sh
LAR_ADDR=127.0.0.1:3000 cargo run -p lar-server
```

In another terminal, start the frontend. Vite prints the development URL and proxies API requests to port 3000.

```sh
cd web
npm ci
npm run dev
```

Run `scripts/test.sh` for tests and `scripts/ci.sh` for the full local check suite. The [testing guide](docs/testing.md) lists service prerequisites and integration commands.

| Directory | What lives there |
| --- | --- |
| [`crates/`](crates/) | Rust domain models, use cases, infrastructure adapters, HTTP API, and server binary. |
| [`libs/`](libs/) | Standalone libraries for [Compose conversion](libs/compose/README.md), [MCP](libs/mcp/README.md), [TOTP](libs/totp/README.md), and [WebAuthn](libs/webauthn/README.md). |
| [`web/`](web/README.md) | React and TypeScript dashboard, design system, and browser tests. |
| [`deploy/`](deploy/) | Linux installer, packaging, and systemd service. |
| [`windows/`](windows/README.md) and [`android/`](android/README.md) | Platform launchers, guest setup, and platform tests. |
| [`site/`](site/README.md) | Public website, blog, download links, and release notes. |
| [`docs/`](docs/) | [Architecture](docs/architecture.md), [feature guides](docs/features/), [decisions](docs/adr/), and [roadmap](docs/plan.md). |

Read the [contribution guide](CONTRIBUTING.md) and [repository conventions](AGENTS.md) before opening a pull request. Use [GitHub Issues](https://github.com/lucasromanomr/lar.os/issues) for bugs and feature requests. For vulnerabilities, follow the [security policy](SECURITY.md).

## License and credits

LarOS is source-available under [PolyForm Strict 1.0.0](LICENSE.md) with an additional permission to fork for contributions. The [licensing summary](LICENSING.md) explains allowed use and redistribution. Contributions are accepted under the [Contributor License Agreement](CLA.md). See [credits and third-party notices](CREDITS.md).
