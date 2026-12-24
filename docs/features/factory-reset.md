# Factory reset

## Goal
Start LarOS over as if it were just installed, without losing the person's files. Useful after a
messy experiment, before handing the machine to someone else, or when a setting broke sign-in
badly enough that fixing it by hand is not worth it.

## What it erases and what it keeps
Erased (LarOS's own state, everything in the data folder `LAR_DATA_DIR`):
- accounts and sessions, so the next visit opens the first-run setup;
- every setting: server name, appearance, wallpaper, energy, schedule, links, desktop layout;
- installed apps: their containers are taken down and LarOS forgets them;
- the Cloudflare connection: the connector container is removed, the tunnel token and API key are
  forgotten and a Cloudflare sign-in is revoked. The tunnel and its names stay on the Cloudflare
  account; delete them there if they are not wanted any more. A pasted API key also stays valid
  until it is deleted there;
- shares, share links, remote mounts, cloud drives, certificates, gateway routes, Tailscale
  settings, the Files trash and caches (store catalog, thumbnails, updates).

Kept:
- the files root (`LAR_FILES_ROOT`, `/DATA` in production), including each app's data folder
  there, and Docker named volumes (`docker compose down` without `--volumes`);
- the network connection, so the machine stays reachable at the same address;
- earlier backups in `<LAR_DATA_DIR>/backups/`;
- what was in the Files trash of other disks, in the hidden folder `.lar-trash` of each one. The new
  installation does not list those items; delete the folder on the disk to free its space.

## Backup
By default nothing is deleted, except the Cloudflare credentials above. The whole old state moves into
`<LAR_DATA_DIR>/backups/factory-reset-<UTC time>/` (database, compose files, certificates, trash
and the rest) with a rename, which is instant and needs no extra space. To go back: stop LarOS
(`systemctl stop lar`), move the contents of that folder back into the data folder and start it
again; the apps then need a start from the Apps window. Backups are never removed automatically.
A restored state needs Cloudflare connected again.

The backup holds secrets (password hashes, saved network passwords, certificates). To hand the
machine to someone else, turn on **Also erase the backup**: once the state is moved aside, that
folder and every earlier `backups/factory-reset-*` are deleted. Other content of `backups/` stays.

## Flow
1. Settings > Advanced > Factory reset asks for the signed-in user's password.
2. `POST /api/v1/factory-reset` with `{ "password": "…", "eraseBackup": false }` checks it against the signed-in account
   (a wrong one: 400 `factory_reset_wrong_password`) and writes the marker
   `<LAR_DATA_DIR>/factory-reset.pending` with the backup folder's name. It answers 202
   `{ "backup": "factory-reset-…" }`, or `null` when the backup is erased too. A second request while one runs: 409 `factory_reset_running`.
3. A second later, in the background, LarOS leaves Cloudflare: from here on a page opened through
   the public name stops answering. Then every installed app's containers are taken down. An app that
   will not stop is logged and skipped; its compose file is in the backup.
4. The server shuts down gracefully and exits with code 75. `lar.service` restarts on failure, so
   systemd starts it again about 3 seconds later. A development run just ends; start it again.
5. At start, before the database opens, a pending marker moves everything in the data folder
   except `backups/`, the marker and any folder holding the files root into the backup folder,
   then deletes the marker. LarOS then starts with an empty database.
6. The screen waits until the server went away and came back, then reloads into the first-run
   setup. After 3 minutes without the server it says so and offers a reload.

## Rules and edge cases
- The first-run setup is refused through Cloudflare (`docs/features/auth.md`), and a start without a
  saved tunnel removes a connector left behind, so a step that failed here does not leave a server
  without accounts on the internet.
- The marker is written before anything else happens. From then on the next start resets, even if
  the process dies while the apps stop.
- A start interrupted while moving the state finishes the move on the next start: moved entries
  stay moved, the rest follow.
- The marker's content is checked (letters, digits and `-` only), so a tampered marker cannot move
  the state anywhere else.
- In development the files root sits inside the data folder (`./data/files`); that folder is left
  where it is.
- Allowed in trial mode: it changes only LarOS's own data and LarOS's own app containers.
- No extra attempt limit on the password: only a signed-in user reaches the route and each guess
  costs a full argon2 check.
