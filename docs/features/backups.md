# Backups

Encrypted copies of the LarOS settings, of every app (its data, its Compose file and its settings) and of chosen folders, kept in a folder the user picks: a folder on the server, an external disk, a network share or a cloud drive. Old copies are thinned out on a schedule, and any copy can be restored: an app back in place, or anything into a folder in Files. Plan rows 5c and D6.

## Goal

The user should never lose an app's data or the server's settings to a broken disk, a bad update or a mistake, and should be able to check, without risk, that the copies really restore.

## Engine

LarOS drives [restic](https://restic.net) (BSD-2-Clause), an outside program, the same way it drives `rclone` or `smartctl` (`sudo apt install restic`, version 0.14 or later). restic gives what a home server needs and is hard to get right alone:

- **Encryption**: every copy is encrypted (AES-256, authenticated) with the backup password before it leaves the server.
- **Deduplication and incremental copies**: only changed pieces are stored, so a daily copy of a large app costs only what changed.
- **Snapshots, retention and checks** (`snapshots`, `forget --prune`, `check`), and restore of a whole snapshot or single paths.

Without restic the Backups page says how to install it; nothing else changes.

## Where copies go

A **backup plan** has one destination: a folder inside the files root. Because external disks (`Volumes/<disk>`), SMB/NFS shares (`Volumes/<share>`) and cloud drives (`Volumes/<drive>`, mounted by rclone) all appear as folders there, the one kind of destination covers the local, external-disk, network and cloud cases. The folder holds a restic repository and nothing else:

- an empty or missing folder gets a new repository;
- a folder that already holds a restic repository is **opened** with the password given (how a reinstalled server finds its old copies); a wrong password is `backup_wrong_password`;
- any other non-empty folder is refused (`backup_folder_not_empty`), so a plan never mixes its copies with the user's files;
- the folder must lie inside the files root, never under the folders LarOS backs up itself.

Several plans may exist (for example a daily one on an external disk and a weekly one on a cloud drive: the 3-2-1 rule).

## The password

- Chosen by the user when the plan is created, at least 12 characters. LarOS cannot read any copy without it; losing it loses the copies, and the page says so.
- Stored in the LarOS database so scheduled copies can run, handed to restic only through its environment (never on a command line), and never returned by the API or written to logs.

## What a plan copies

Each run makes one restic snapshot per **item**, tagged so items can be listed, thinned and restored on their own:

| Item | Tag | Paths |
|---|---|---|
| LarOS settings | `lar-system` | the data folder (`LAR_DATA_DIR`) with a consistent copy of the database (SQLite `VACUUM INTO`) instead of the live file; without `backups/`, the restic cache and the files root when it sits inside |
| Each chosen app | `lar-app=<id>` | the app's folder (Compose file, settings) and its data: bind mounts inside `<files root>/AppData` and its named Docker volumes |
| Each chosen folder | `lar-folder=<path>` | that folder of Files |

Rules:

- **Apps**: all installed apps, or only those listed. An app's bind mounts outside `AppData` (a media library in `/DATA/Media`, `/etc/localtime`, the Docker socket) are left out and listed in the run report as `skipped`; the user adds the library as a folder item when they want it.
- **Consistent app copies**: with "stop apps while copying" on (the default), an app that was running is stopped for its own copy and started again right after, so databases inside it are copied at rest. Apps are copied one at a time, so only one is down at any moment.
- A plan's destination is never copied into itself: a folder item that contains the destination, or lies inside it, is refused (`backup_folder_overlaps_destination`).

## Runs

- One run at a time on the whole server (`backup_already_running`). A run copies the settings first, then the apps, then the folders. A failed item does not stop the others; the run ends `failed` if any item failed, `done` otherwise.
- Each item's result (`done`, `failed` with a code, or `skipped` paths) and the run's start, end and size added are kept; the last 50 runs of each plan are listed.
- After the copies, retention is applied per item (`forget --group-by tags --prune`).

## Retention

Keep the last `n` copies, plus one copy per day for `d` days, per week for `w` weeks and per month for `m` months (restic's `--keep-last/daily/weekly/monthly`). Defaults: last 3, 7 daily, 4 weekly, 6 monthly. Each value is 0 to 100 and at least one is above 0 (`backup_retention_empty`).

## Restore

- **App in place**: stops the app, restores each of its paths from the chosen snapshot next to the current one, moves the current folder aside as `<name>.before-restore-<UTC>` and the restored one into its place, then starts the app. The old data stays until the user deletes it, so a restore can itself be undone. Only `lar-app` snapshots restore in place, and only while the app is installed (`backup_app_not_installed`).
- **To a folder**: any snapshot (settings, app or folder) is restored under `Restored/<subject> <date>` in Files, keeping the original full paths below it (`Restored/LarOS 2026-12-11 04.45/var/lib/lar/...`), changing nothing else. This is how single files are recovered, and how settings are recovered by hand until the in-place settings restore of the first-run assistant exists.

## Later slices

- A schedule per plan (daily or weekly at a time), with a notice through the notifications feature when a run fails.
- **Restore test** (D6): monthly, restores the newest copy of every item into a temporary folder, checks it against the snapshot, runs `restic check` on a sample of the data, and reports.
- Restoring the settings in place from the first-run assistant (L8).

## API

Under `/api/v1/backups` (admins only; members never reach it):

| Route | Does |
|---|---|
| `GET /` | restic present, the plans with their last run, whether something runs, the last restore |
| `POST /plans` | create a plan (creates or opens the repository) |
| `PUT /plans/{id}` | change a plan (not its folder or password) |
| `DELETE /plans/{id}` | forget the plan; the copies stay in the folder |
| `POST /plans/{id}/run` | start a run now |
| `GET /plans/{id}/runs` | the plan's last runs |
| `GET /plans/{id}/snapshots` | the copies in the repository |
| `POST /plans/{id}/snapshots/{snapshot}/restore` | `{ "to": "app" }` or `{ "to": "folder" }` |
