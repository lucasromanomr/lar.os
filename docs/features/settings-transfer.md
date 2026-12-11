# Settings transfer

## Goal

Keep LarOS's settings as one file protected by a password, and load them back: to move to a new machine (a new Raspberry Pi, an SSD instead of a card), to start over after a reinstall, or to keep a copy aside before a risky change. Plan row L9.

It complements Backups: a backup copies apps, their data and folders on a schedule; this file is small, made on demand and carries only settings.

## Behaviour

- **Settings › Advanced › Settings file** has two rows: *Export settings* and *Import settings*.
- **Export** asks for a password for the file (at least 8 characters, typed twice) and saves `laros-settings-<date>.larsettings`.
- **Import** asks for the file and its password, warns that the accounts and settings in the file replace this server's, then replaces them. LarOS restarts a second later (exit code 75, like the factory reset) so every feature reads the new settings; the screen waits for it to come back and reloads into the sign-in screen. Everyone signs in again with the file's accounts.

## What travels

Accounts (with password hashes, two-factor, recovery codes and passkeys), profiles, API tokens, app access grants, settings values (name, appearance, language, update channel…), links, the desktop layout, Files sidebars and index settings, notification channels and delivery, automations, energy settings, power schedule, Wake-on-LAN devices, UPS settings, shares and Time Machine, share links, remote mounts, cloud drives, the Let's Encrypt and DNS token settings, Cloudflare Tunnel token, Tailscale exposures, dynamic DNS, the WireGuard server and its clients, Docker clean-up settings, disk alerts, backup plans and Store sources.

Stays with the machine: sessions (everyone signs in again), history, the activity log, notifications already received, the file index and the trash, installed apps and their gateway routes, certificates (their files live outside the database), imports, backup runs and the network connection. A custom wallpaper image is a file and does not travel; the setting falls back to a built-in one.

## Rules and edge cases

- File layout: the 16-byte magic `LAROS-SETTINGS1\n`, a 16-byte salt, a 24-byte nonce, then the settings encrypted with XChaCha20-Poly1305. The key comes from the password with Argon2id (19 MiB, 2 passes). The magic is the associated data. Nothing in the file is readable without the password.
- Inside is a SQLite database: a `VACUUM INTO` copy of LarOS's database with every table that does not travel dropped and vacuumed again, so nothing dropped stays in free pages.
- Import runs in one transaction: each travelling table is emptied (cascades remove the old sessions with the old accounts) and filled from the file using only the columns both sides know, so a file from an older LarOS still fits. A file from a newer LarOS (a migration this server does not have) is refused with `settings_transfer_newer`. Rows that do not fit (a required column the file lacks, a broken reference) roll everything back with `settings_transfer_incompatible`.
- Error codes: `settings_transfer_password_short` (param `min`), `settings_transfer_wrong_password` (also a damaged file: the tag check cannot tell them apart), `settings_transfer_not_a_file` (other format, not SQLite, no accounts, larger than 64 MiB), `settings_transfer_newer`, `settings_transfer_incompatible`, `settings_transfer_restarting`.
- Only names from LarOS's own list and its own schema go into SQL; tables are read from the file only when they are real tables there, never views.
- Temporary copies live in `<LAR_DATA_DIR>/cache/settings-transfer` and are removed as soon as the request ends.
- Members cannot reach the routes (`auth::limit_members`).

## API

| Route | Does |
|---|---|
| `POST /api/v1/settings-transfer/export` | `{ password }` → `{ file }` (base64) |
| `POST /api/v1/settings-transfer/import` | `{ file, password }` → 202 `{ tables }`, then a restart |

## Code

- Domain: `crates/domain/src/settings_transfer/` (`TransferPassword`, ports `SettingsSealer`, `SettingsSnapshot`).
- Application: `crates/application/src/settings_transfer/` (`ExportSettings`, `ImportSettings`).
- Infrastructure: `crates/infrastructure/src/settings_transfer/` (`PasswordSealer`, `SqliteSettingsSnapshot` with the list of travelling tables).
- Web: `web/src/apps/settings/advanced/transfer/`.
