# ADR 0006: Product name LarOS, internal identifiers stay `lar`

- Status: accepted
- Date: 2026-12-10

## Context
Lucas chose **LarOS** as the product name, once a check found no known software using it (`laros` and `lar-os` are free on crates.io and npm). The project started as "Lar", and that name is in user-visible text and in many internal identifiers.

## Decision
1. **Everything a person reads says LarOS**: UI text in both languages, page title, home-screen name, sign-in pages served by the gateway, certificate and profile names, log messages, README, `docs/`, `AGENTS.md`, comments.
2. **Internal identifiers keep `lar`**, because renaming them breaks installed systems or other people's work for no visible gain:
   - crates `lar-*` and the binary `lar`;
   - environment variables `LAR_*`;
   - the session cookie `lar_session` (renaming signs everyone out);
   - paths `/opt/lar`, `/etc/lar`, `/var/lib/lar` and the systemd unit `lar.service`;
   - Docker project names `lar-<app>` and labels `lar.*` (renaming orphans installed apps);
   - database table prefixes and migration file names.
3. The GitHub repository is renamed from `lucasromanomr/lar` to `lucasromanomr/laros` when possible; GitHub redirects the old URL, so clones keep working.

## Consequences
- One brand everywhere people look, with no migration for existing installs.
- New identifiers keep the `lar` prefix for consistency; the mismatch is documented here.
