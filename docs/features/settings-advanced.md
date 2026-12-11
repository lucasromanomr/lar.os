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
2. **System logs** (`SystemLogsGroup`): a switch between **LarOS** (the `lar.service` unit),
   **Kernel** and **Whole system**, over the same viewer the app logs use. It shows a local
   timestamp, severity, target and structured fields. Date markers divide local days.
   Consecutive identical entries from the same origin on the same day share a row with a count
   and a time range. Entries from systemd and the kernel carry a System label.
   The viewer follows new entries, can pause, and searches with next and previous controls.
   Severity and origin filters determine the lines available to copy or download. Copy is
   available for individual rows too. Text exports include every visible occurrence.
3. **Diagnostics** (`DiagnosticsGroup`):
   - **Support report**: one text file (`laros-report-<host>-<UTC time>.txt`) built in the browser
     from the APIs that already exist: version, system summary, resources and disks, each app's
     state and containers, the last 500 LarOS log entries and 200 kernel entries. A part that
     cannot be read is marked instead of failing the report. It holds no passwords, keys or app
     logs. Its contents are technical and stay in English, like the logs they carry.
   - **Restart LarOS**: after a confirmation, `POST /api/v1/system/restart` answers 202 and a
     second later LarOS stops gracefully with the exit code its service restarts on (the same
     signal the factory reset uses). Apps keep running. The page waits for the server to go away
     and come back, then reloads; after 60 s it offers a reload button.
4. **SSH** (`SshGroup`, `docs/features/ssh.md`) and **DNS** (`DnsGroup`, `docs/features/dns.md`):
   the SSH server on/off and tailnet-only; the server's own DNS servers.
5. **Factory reset** (`FactoryResetGroup`), always last: erases accounts, settings and apps
   after the password, keeps the files and a backup of the old state
   (`docs/features/factory-reset.md`).

## System logs API
`GET /api/v1/system/logs?source=lar|kernel|system&tail=500[&follow=true]`
- `source` defaults to `lar`; `tail` is 1 to 5000 (default 500); anything else is 400 `invalid`.
- Without `follow`: a JSON array, oldest first, of `{ at, priority, identifier, message, target, fields }`;
  `at` is RFC 3339 UTC, `priority` one of `error` (syslog 0 to 3), `warning`, `notice`, `info`,
  `debug`; `identifier` is the program (`SYSLOG_IDENTIFIER`, else `_COMM`).
- With `follow=true`: server-sent events, one `entry` event per entry, live; the stream ends when
  the client leaves (journalctl is killed) or the server shuts down.
- Read by running `journalctl --output=json --lines=N` with separate arguments (`--unit=lar.service`
  for LarOS, `--dmesg` for the kernel). No journalctl answers 503 `unavailable`; a journalctl that
  fails reads as an empty log. Lines that are not journal entries are skipped; messages journald
  stores as bytes are decoded leniently. ANSI control sequences are stripped from every source.
  For tracing lines from LarOS, the tracing level sets the priority, the journal supplies the
  timestamp, and the target and ordered key/value fields are separate from the message.
  Other entries have a null target and an empty field list. LarOS writes colour only to a
  terminal and leaves the timestamp to systemd when it runs with `JOURNAL_STREAM`.
- Needs a session, like everything under `/api/v1`. The whole-system journal can hold other
  services' details, which is fine for LarOS's single administrator.

## Rules
- Every group reads through its own API; a group that fails to load says so in its footer and
  never blocks the rest of the page.
- Actions that cannot be undone ask for confirmation first.
- All text in `en` and `pt-BR`.
