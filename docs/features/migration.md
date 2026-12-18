# Migrating from other systems

## Goal
Switch a supported existing installation to LarOS on the same host while retaining application data, settings and a way back.

Migration happens **on the same machine**: LarOS is installed next to the old system, reads its data, takes over its apps, and the old system is then turned off. Nothing is deleted from the old system, so going back is always possible.

Public commands use `lar migrate legacy`, `--standalone` and `backup-legacy.sh`.
Older commands, configuration variables, migration API clients and verified backup
manifests remain compatible. Never weaken the backup check to change the wording.

## Principles
1. **Read, never write, the source.** LarOS only reads the old system's database and files. The one action on the source is parking an app's containers when LarOS takes it over: they are stopped and renamed, never removed, and their volumes are untouched.
2. **Data stays where it is.** User files and app data are not copied. With `LAR_FILES_ROOT=/DATA`, every `/DATA/...` path keeps working.
3. **Backup first, preview before applying.** Nothing is applied without a verified backup, and every migration first shows what will happen to each item.
4. **Every item has a clear outcome**, with a reason code the interface translates:
   - `import`: LarOS brings it over when the migration is applied.
   - `done`: brought over by this run.
   - `keep`: stays as it is and keeps working (files, loose containers).
   - `later`: LarOS does not have the feature yet; it comes over once it does.
   - `manual`: the user has to act (for example, retype a password that cannot be read).
   - `skip`: not brought over (with the reason).
5. **Idempotent.** Running it again duplicates nothing: the account is only created when LarOS has none, and apps already in LarOS are skipped.
6. **Read data formats independently.** Implement importers using original code and documented data formats.

## Step 0: full backup (required)
For the existing installation:

```sh
sudo scripts/backup-legacy.sh /media/usb [--all-data] [--live]
```

Set `LEGACY_ENV` for a custom source file. The backup script reads the source `.env` without executing it and writes `legacy-backup-<UTC time>/` with:
- `database.dump`: `pg_dump` of Postgres, checked with `pg_restore --list`;
- `config.tar.gz`: `.env`, the stack folders (each app's compose and `.env`), service settings, Samba, cloudflared, the previous installation's systemd units, `fstab`, `hostname`, `timezone`;
- `appdata.tar`: app data folders (`STORE_APP_DATA_ROOT` and `<FILES_ROOT>/AppData`);
- `volumes/<name>.tar`: every Docker named volume;
- `files.tar`: the rest of `FILES_ROOT`, only with `--all-data` (can be huge; needs a destination outside `/DATA`);
- `system/`: `docker inspect`, container and volume lists, `crontab`, OS facts;
- `RESTORE.md`: how to restore, step by step;
- `MANIFEST`: written last, with the `sha256` of every file. No `MANIFEST` means the backup did not finish.

Script rules: requires root; refuses a destination inside what it copies; checks free space (with 10% to spare); warns when the destination is on the data disk (that protects against migration mistakes, not a failing disk). By default it stops running containers while app data is copied, so app databases are consistent, and starts them again at the end, even on failure; `--live` copies without stopping them.

`lar migrate legacy --apply --backup <dir>` only applies when the folder has a `MANIFEST` from this script and the database dump and config archive match their checksums.

## Where it runs
- From the command line, as root on the server: `lar migrate legacy` shows the preview; `lar migrate legacy --apply --backup <dir>` applies it. This is the installer's path and the only one that can create the account, because before the migration nobody can sign in to LarOS yet.
- From the API, with a session: `GET /api/v1/migration/legacy` returns the same preview, for the Settings screen.

## Native installation

### Finding it
- Native install (Lucas's): `/opt/home-server/.env` (`LAR_LEGACY_ENV` changes the path). It provides `DATABASE_URL` (local Postgres), `STORE_STACKS_ROOT` (default `/var/lib/home-server/stacks`), `STORE_APP_DATA_ROOT` (default `/DATA/Apps`) and `FILES_ROOT` (default `/DATA`).
- Container-only installations with an unpublished database port require a separate export and are outside the current importer.
- Missing file: the source answers "unavailable" and nothing happens.

The database is opened with a single connection, for a few seconds, in a read-only session.

### Mapping
| Source (table/file) | LarOS | Outcome |
|---|---|---|
| `users` (`username`, `password_hash`) | `auth_users` | `import` when LarOS has no account yet; the password stays the same (see below). Extra accounts: `skip` (LarOS has a single user for now). |
| `users.totp_enabled` | — | `manual`: LarOS has no 2FA yet; turn it on again when it arrives (stage 5d). |
| `app_stacks` (status other than `not_installed`) + compose on disk | installed app (`apps_installed`, `<LAR_DATA_DIR>/apps/<id>/`) | `later` until the apps feature is on `main`; `import` after that. |
| `custom_store_apps.compose_content` | same | Used when the compose file on disk is gone. |
| `container_customizations` (containers the previous installation did not create) | loose containers | `keep`: they keep running and show up as loose in LarOS. |
| `desktop_links` | link shortcuts | `later` (LarOS has no shortcuts yet). When imported, each address is stored exactly as the previous installation kept it (often with the LAN IP); the UI opens addresses of this server through the current one, see [`links.md`](links.md#opening-from-any-address). |
| `files_local_shares` (folders shared over SMB) | shares | `import` (see "Shares" below). |
| `files_network_shares` (mounted network folders) | mounts | `manual`: the password is encrypted with the previous installation's secret and is not read; the user types it again. |
| `settings.timezone` | Settings › time zone | `later` (stage 3c). |
| `app_stacks.tunnel_subdomain`, `public_access` + `settings.cloudflare_tunnel_*` | remote access | `later` (stage 5b). Domain and subdomains come over; the tunnel token is encrypted and must be pasted again (`manual`). |
| `custom_store_apps` with `source_url` (apps imported from a URL) and `STORE_TEMPLATE_URL` | extra stores | `later` (stage 3, phase B): the URLs become LarOS stores. |
| `settings.smtp_json`, `webhooks_secret`, `quiet_hours_json`, `do_not_disturb` | notifications | `later` (stage 3e). Server, port and sender come over; the SMTP password and webhooks are encrypted and stay `manual`. |
| `settings.offsite_json` + backup schedule | backup | `later` (stage 5c). Destination and schedule come over; the destination password is encrypted and stays `manual`. Old backups are not converted: they stay at the destination, restorable through the previous installation if needed. |
| `settings.domains_json` | HTTPS with own domain | `later` (stage 5a). |
| `settings.wake_devices_json` | Wake-on-LAN | `later` (stage 4d). |
| `file_share_links`, `photos`, `mcp_keys`, `scheduled_tasks` | — | `skip`, with the count, so the user knows what stays behind. |
| Files in `FILES_ROOT` | `LAR_FILES_ROOT` | `keep`: same folder. |

The secrets the previous installation stores encrypted (network share passwords, Cloudflare tokens, SMTP, backup) use a key derived from its `AUTH_SESSION_SECRET`. The first version does not decrypt them and asks again. Decrypting with the secret from `.env` is possible later if retyping everything turns out to be a nuisance.

### Password
The previous installation stores `salt:hash`, using scrypt (N=16384, r=8, p=1, 64 bytes) with the salt used as text. The importer rewrites it as a PHC string (`$scrypt$ln=14,r=8,p=1$<salt>$<hash>`), and LarOS's password check accepts that format next to Argon2id, so the user signs in with the same password. Next step: replace it with Argon2id on the first successful sign-in.

### Apps
For each app:
1. The compose file comes from `compose_path`; if missing, from `<STORE_STACKS_ROOT>/<app_id>/docker-compose.yml`; finally from `custom_store_apps`. With none of them: `manual` (the app keeps running under its old project).
2. `${NAME}` and `${NAME:-default}` variables are filled from the app folder's `.env` and the database's `env_json`, because the compose file moves to another folder and its `.env` does not follow. Unknown variables are left as they are.
3. **Named volumes** become `external: true` with their old name (`<project>_<volume>`); otherwise Docker would create new, empty volumes in project `lar-<id>`. Volumes with their own `name:` keep it.
4. `/DATA/...` paths stay the same, also in trial mode where LarOS's Files root is elsewhere: an imported app is installed with its host folders exactly as written. Relative paths (`./config`, `env_file: .env`) are anchored to the old stack folder, because the compose file moves. A filled value's own `$` is doubled so Compose does not expand it again.
5. LarOS's id comes from `app_id`, normalized to `[a-z0-9-]` (at most 63 characters); an id with no letter or digit is skipped with a warning. The name is cut to 64 characters, and an icon that is not an http(s) link is dropped (the previous installation also stores paths inside its own interface).
6. An app LarOS already has (same id) is `skip`; one without a compose file is `manual`; the rest are `import`.
7. **Images are pinned to the build that runs.** A tag can move: if `nginx:1` was pulled again after the old container started, the tag points to a newer build than the one the app's data was written with, and starting it could upgrade that data with no way back. So LarOS reads each old container's image by its **id** (Docker, label `com.docker.compose.service`), takes that image's registry digest for the same repository (`RepoDigests`, Docker Hub's `docker.io/library/` prefix ignored), and writes the service as `repository:tag@sha256:…`: the name the container was created from, or the file's when Docker only shows an id because the tag moved. Compose then starts exactly that build, and the tag stays as the version label. Services already pinned are left alone.
8. An image with no registry digest (built or loaded on this machine), or a service with no container, keeps its tag; the image id is not used, because LarOS's update path pulls and tags by name. The preview marks the app with note `imageNotPinned`, and the CLI also lists the services (`web (acme/tool:dev)`). An app taken over that way keeps the note on its `done` line. If Docker cannot be read during the preview, the app is not marked; taking it over then fails before anything is parked.

#### Taking an app over (`--apply`)
Apps are taken over one at a time, after the account. For each one:
1. The details LarOS will store (name, icon, web path) are checked first, so a bad value never stops the old app. Then the compose file is pinned to the running images (see 7 above), before anything is parked.
2. **Park** the old Compose project containers, newest first. Keep the original name, restart policy and retry limit in the parking suffix. Disable automatic restart and stop the containers. Preserve their volumes for rollback.
3. **Install** through `apps::InstallCustomApp` with the imported source marker, under project `lar-<id>`, and wait for the install job (checked every second, at most one hour). Images already on the machine are used as they are, not pulled again, so the app keeps the exact version it ran with and works offline; only missing images are downloaded.
4. If the install fails, **restore**: each parked container gets its restart policy back and is started, and only then its old name, so a restore that fails half way can simply be run again. The item becomes `manual` with note `adoptionFailed` and the reason, and the migration goes on with the next app.

Parked containers stay until someone removes them; once the app works in LarOS, `docker container prune` or Docker's own tools clean them up. Shortcut: restoring starts every parked container, also ones that were already stopped before parking.

### Shares
The previous installation shares a folder under a name, open to guests on the network. `source_path` is relative to the previous installation's `FILES_ROOT` (`/DATA` by default; e.g. `Download/torrents`), so it is joined with that root first; an absolute path is used as it is. LarOS keeps the same name and folder:
1. The folder must be inside LarOS's Files root, because a LarOS share is a path relative to it. In trial mode the root is `/var/lib/lar/files`, so shares of `/DATA/...` show `later` with note `outsideFilesRoot`; set `LAR_FILES_ROOT=/DATA` and run again.
2. A share whose name LarOS already has (ignoring case) is `skip`; a name LarOS does not accept is `manual`.
3. Applying creates the share through the shares feature (same checks as the UI: the folder must exist; a missing one is `manual` with the path in the reason, and nothing is created), with guest access (as on the previous installation) and write access for the matching LarOS account, which signs in with its SMB password (set it in LarOS Settings). A failure is `manual` with note `importFailed` and the reason.
4. In trial mode LarOS's Samba file is not included by `smb.conf`, so the previous installation keeps serving the shares; nothing changes for clients. When switching, add LarOS's include and remove the previous installation's user shares (`net usershare delete <name>`) and its bind mounts.

## Additional import formats (planned)

Future adapters may read Compose projects with a separate SQLite user database,
per-app YAML manifests, or JSON service definitions with user overrides. Preserve
data directories and resolve variables before installation. Check paths and port
mappings in the preview. Require a new password for unsupported password formats
or unavailable identity databases. Do not infer support from a directory name alone.

## Architecture
- `domain/migration`: the source's entities (`Snapshot` with accounts, apps, links, shares, mounts, time zone, leftovers), the `MigrationSource` port and the rules that build the `MigrationPlan`.
- `application/migration`: `PreviewMigration` (reads and builds the preview) and `RunMigration` (applies what is already possible and returns the list with `done`).
- `infrastructure/migration`: the source adapter (reads `.env`, Postgres and compose files; converts the password and compose). A new source is another adapter of the same port.
- `api/migration`: `GET /api/v1/migration/legacy`.
- `server`: the `lar migrate legacy [--apply --backup <dir>]` subcommand, the backup check and `LAR_LEGACY_ENV`.
- `scripts/backup-legacy.sh`: step 0's backup, in shell because it runs before LarOS is installed.

## Switching Lucas's Pi (runbook)
1. Backup: `sudo scripts/backup-legacy.sh <external disk>`; copy the folder to the Mac as well.
2. Install LarOS with `deploy/install.sh` (trial mode, port 3100), then set `LAR_FILES_ROOT=/DATA` in `/etc/lar/lar.env` and `systemctl restart lar`, so files and shares are the same folders.
3. Disable automatic updates and scheduled backup timers that could restart old stacks during migration.
4. Preview: `sudo bash -c 'set -a; . /etc/lar/lar.env; exec /opt/lar/bin/lar migrate legacy'`.
5. Apply: the same with `--apply --backup <dir>`: account (skipped if one exists), apps taken over one by one (each is down while its install runs), shares created.
6. Check: `lar-<id>` containers running, parked containers stopped; open each app; only then stop `home-server`.
7. Undo one app: `docker compose -p lar-<id> down` (never `-v`), then rename each parked container back, restore its restart policy and start it. Undo everything: the same for each app, `systemctl start home-server`, and if needed the backup's `RESTORE.md`.

## Edge cases
- The previous installation stopped: the database still answers (Postgres is a separate service). Postgres stopped: an "unavailable" error with a hint to start it.
- A source username LarOS does not accept (e.g. with a space): `manual`.
- An app whose port another LarOS app already uses: the apps feature refuses it and the item becomes `manual`.
- Running the migration twice: the account already exists (`skip`) and apps already present are skipped.
- An install that passes the one-hour limit: the old containers are restored, but the LarOS job may still finish; remove the app in LarOS before trying again.
- Going back to the old system: stop the app in LarOS, rename the parked containers back (drop the parking suffix) and start them; since volumes and folders are the same, nothing is lost.
