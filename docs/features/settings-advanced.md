# Settings > Advanced

## Goal
One place for the low-level tools a person reaches for when something goes wrong or needs
tuning: logs, diagnostics, remote shell access, DNS and a factory reset. Everyday pages stay
simple; anything that needs care lives here.

## What other systems offer (December 2026)
- umbrelOS: Settings > Troubleshoot shows the system log and each app's log; Advanced settings
  has the beta program, Cloudflare DNS on/off and factory reset.
- ZimaOS: Settings > Developer mode turns SSH and the web terminal on and off and joins the beta.
- Home io 2.0 and CasaOS: logs per app and a terminal; no single advanced page.

## Page layout
The page (`web/src/apps/settings/advanced/AdvancedPage.tsx`) is a column of groups, each a
component in the same folder with no props, rendered in this order:

1. **App logs** (`AppLogsGroup`): one row per installed app. A row opens the Apps window at that
   app's logs (`openAppSettings(id, "logs")`), which already reads, follows, filters and
   downloads them. Nothing is duplicated here.
2. **System logs**: the LarOS service's own log and the kernel log, read from the system journal
   (next slice).
3. **Diagnostics**: a support report to download and a restart of the LarOS service (next slice).
4. **SSH** (`SshGroup`, `docs/features/ssh.md`) and **DNS** (`DnsGroup`, `docs/features/dns.md`):
   the SSH server on/off and tailnet-only; the server's own DNS servers.
5. **Factory reset** (`FactoryResetGroup`), always last: erases accounts, settings and apps
   after the password, keeps the files and a backup of the old state
   (`docs/features/factory-reset.md`).

## Rules
- Every group reads through its own API; a group that fails to load says so in its footer and
  never blocks the rest of the page.
- Actions that cannot be undone ask for confirmation first.
- All text in `en` and `pt-BR`.
