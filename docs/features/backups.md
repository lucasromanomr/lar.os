# Backups

Encrypted copies of the LarOS settings, of every app (its data, its Compose file and its settings) and of chosen files and folders, kept in a folder the user picks: a folder on the server, an external disk, a network share or a cloud drive. Old copies are thinned out on a schedule, and any copy can be restored: an app back in place, or anything into a folder in Files. Plan rows 5c and D6.

## Goal

The user should never lose an app's data or the server's settings to a broken disk, a bad update or a mistake, and should be able to check, without risk, that the copies really restore.

## Engine

LarOS drives [restic](https://restic.net) (BSD-2-Clause), an outside program, the same way it drives `rclone` or `smartctl` (`sudo apt install restic`, version 0.14 or later). restic gives what a home server needs and is hard to get right alone:

- **Encryption**: every copy is encrypted (AES-256, authenticated) with the backup password before it leaves the server.
- **Deduplication and incremental copies**: only changed pieces are stored, so a daily copy of a large app costs only what changed.
- **Snapshots, retention and checks** (`snapshots`, `forget --prune`, `check`), and restore of a whole snapshot or single paths.

The Backups page checks for restic using the same restricted system path as actual
backup commands. A private executable added only to an interactive shell cannot make
the page report the service as available. If the version probe fails or takes more
than ten seconds the page shows installation guidance.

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

New plans offer four profiles. **System settings only** copies the LarOS data and a consistent database copy, excluding managed app definitions and Files. **System and app settings** adds each managed app's LarOS-managed Compose and approval files, excluding mounted filesystems, without inspecting or copying app data or Docker volumes, and without stopping apps. App-settings snapshots use separate tags from full app snapshots so changing profiles does not merge their retention groups. **Everything** adds all managed app data and local Files. Every item excludes configured backup destinations. The Files copy also excludes AppData (already copied per app), Volumes and mounted filesystems including bind mounts; app bind mounts outside AppData remain reported as skipped by the app item, but local files under the Files root are included by the Files item unless excluded above. A destination that does not exist now (another plan's disk is unplugged) is skipped, since there is nothing there to copy by mistake. An inaccessible destination or mount table fails that item rather than risking recursion. **Custom** selects settings, apps, files and folders, retention and whether to stop apps individually, with configured backup destinations excluded even through aliases. Existing plans and clients that omit the profile retain their original behavior: their system item includes the managed apps directory. Switching a plan to a new profile opts into its new source rules.


Each run makes one restic snapshot per **item**, tagged so items can be listed, thinned and restored on their own:

| Item | Tag | Paths |
|---|---|---|
| LarOS settings | `lar-system` | the data folder (`LAR_DATA_DIR`) with a consistent copy of the database (SQLite `VACUUM INTO`) instead of the live file; without `backups/`, `trash/`, `uploads/` (unfinished uploads), `thumbnails/`, `updates/`, `cache/` (restic's cache, the restore test's scratch folder) and the files root when it sits inside |
| Each chosen app | `lar-app=<id>` | the app's folder (Compose file, settings) and its data: bind mounts inside `<files root>/AppData` and its named Docker volumes |
| App settings | `lar-app-settings=<id>` | managed Compose and approval files only |
| Local Files | `lar-files` | the Files root with mounts, AppData, Volumes and configured backup destinations excluded |
| Each chosen file or folder | `lar-folder=<path>` | that path in Files |

Rules:

- **Apps**: all installed apps, or only those listed. An app's bind mounts outside `AppData` (a media library in `/DATA/Media`, `/etc/localtime`, the Docker socket) are left out and listed in the run report as `skipped`; the user adds the library as a folder item when they want it.
- **Consistent app copies**: with "stop apps while copying" on (the default), an app that was running is stopped for its own copy and started again right after, so databases inside it are copied at rest. Apps are copied one at a time, so only one is down at any moment. The app is recorded before it stops: if LarOS stops in the middle of the copy, the next start of LarOS starts the app again. An app stopped for an interrupted *restore* stays off, because its data may be half replaced.
- A plan's destination is never copied into itself: a folder item that contains the destination, or lies inside it, is refused (`backup_folder_overlaps_destination`).

## Runs

- One run at a time on the whole server (`backup_already_running`). A run copies the settings first, then the apps, then the folders. A failed item does not stop the others; the run ends `failed` if any item failed, `done` otherwise.
- Each item's result (`done`, `failed` with a code, or `skipped` paths) and the run's start, end and size added are kept; the last 50 runs of each plan are listed.
- A restic that was killed (a power cut, a restart of LarOS) leaves a lock in the repository. When restic answers that the repository is locked, LarOS runs `restic unlock`, which removes only stale locks, and tries once more. A repository in use by another machine stays locked and the run fails.
- After the copies, retention is applied per item (`forget --group-by tags --prune`).

## Retention

Keep the last `n` copies, plus one copy per day for `d` days, per week for `w` weeks and per month for `m` months (restic's `--keep-last/daily/weekly/monthly`). Defaults: last 3, 7 daily, 4 weekly, 6 monthly. Each value is 0 to 100 and at least one is above 0 (`backup_retention_empty`).

## Restore

- **App in place**: stops the app, restores each of its paths from the chosen snapshot next to the current one, moves the current folder aside as `<name>.before-restore-<UTC>` and the restored one into its place, then starts the app. The old data stays until the user deletes it, so a restore can itself be undone. An app-settings snapshot can replace only its managed Compose and approval files, never directories, data or volumes. Only `lar-app` and `lar-app-settings` snapshots restore in place, and only while the app is installed (`backup_app_not_installed`).
- **To a folder**: snapshots keep their original full paths under `Restored/<subject> <date>-<snapshot-id>` in Files. Two snapshots from the same minute get separate folders. The folder appears when restic finishes restoring and verifying it. A failed attempt can be retried, and a completed folder is never overwritten. Open an existing repository with the recovery flow below to prepare settings for a fresh installation.

### Recover on another machine

1. Mount the disk or share that holds the repository. Open **Settings › Backups › Open backup**, enter the repository folder as seen in Files and supply the backup password. LarOS lists its copies without creating a plan, initializing the folder or saving the password.
2. For a folder snapshot, restore it and use **Open in Files** to find the original paths under `Restored/`. Move the individual files or folders that you want to keep.
3. For an app snapshot, restore it first, then locate its `docker-compose.yml` and data in the restored folder. Review that Compose file in **Apps › Add custom app**. Update its bind-mount paths for the new server and copy the staged files into those locations before installing the app. For named Docker volumes, copy the recovered data into the application’s corresponding volumes while its containers are stopped, preserving the ownership and permissions the app expects. The old backup may also list omitted paths in its run report. Restore those paths from their own folder snapshots if available.

For settings, LarOS prepares the consistent database copy in a private cache
directory on the new machine. Before installing apps, select the settings
copy and click **Prepare settings**. Run the commands shown in the result
from a terminal on the host. For a standard install they look like this,
with the actual prepared file path filled in by Backups.

```sh
sudo systemctl stop lar
sudo /opt/lar/bin/lar recover settings '/var/lib/lar/cache/recovery/.example/settings.db'
sudo systemctl start lar
```

The offline command transfers the same settings tables as the settings-file
importer in one transaction. It requires exclusive access to the data
directory and refuses to apply settings if apps are installed. Sign in with
the account in the recovered settings after restarting. Recover apps and set
up certificates and host networking for the new machine separately. Review the
recovered backup plans' destinations before enabling their schedules. Remove the
prepared private file after verifying the recovered settings.

## Schedule

- Each plan can run manually, every day, once a week on a chosen day, or monthly on a chosen day (using the last day in shorter months), at a time of day in the server's time zone (the same rules as the power schedule). New plans in the UI start with every day at 03:00; plans that existed before the schedule start with it off.
- The server looks once a minute, starting ten minutes after it boots (a Raspberry Pi without an RTC battery can boot with a wrong clock). A plan is owed a run when its newest scheduled moment is later than both its last run and the moment its timetable was last set; so a moment missed while the server was off is caught up once, and changing the timetable never starts a run for a moment that is already past.
- One thing runs at a time on the whole server: if two plans are owed, the second starts at a later look.
- A run that ends with any failed item sends the `backup_failed` notification (plan name, failed and total items) through the notifications feature.

## Restore test (D6)

Proof that copies can come back, not only that runs end without errors. A plan with the test on (the default) is tested once a month (30 days after the last test, or after the plan was made); any plan can also be tested from its menu once it has run.

1. `restic check --read-data-subset=5%`: the repository's structure, plus 5% of its data read back and checked against their hashes. Damage is `backup_repository_damaged`.
2. One copy is restored in full into `<data>/cache/restore-test` (outside Files, left out of the settings' copies) with `restic restore --verify`, then the folder is removed. The copy is the newest settings copy; for a plan without the settings, the smallest newest copy of an item that restic reports as at most 1 GiB (restic before 0.17 reports no sizes, so such plans skip this step and rely on the check). A failure is `backup_test_restore_failed`.
3. Every item the plan copies today must have a copy, and, with a schedule on, one no older than the gap between runs plus a day (2 days daily, 8 days weekly, 32 days monthly). Items that fail this are listed; the code is `backup_test_stale_items`.

The newest result is kept on the plan (when, passed or the first failure code, the restored item, the stale items) and shown in the plan's sheet. A successful repository check without a restored copy says so. A failed test sends the `backup_test_failed` notification.

## API

Under `/api/v1/backups` (admins only; members never reach it):

| Route | Does |
|---|---|
| `GET /` | restic present, the plans with their last run, next scheduled run and last restore test, whether something runs, which plan is being tested, the last restore |
| `POST /plans` | create a plan (creates or opens the repository) |
| `PUT /plans/{id}` | change a plan (not its folder or password) |
| `DELETE /plans/{id}` | forget the plan; the copies stay in the folder |
| `POST /plans/{id}/run` | start a run now |
| `POST /plans/{id}/test` | start a restore test now (`backup_never_run` before the first run) |
| `GET /plans/{id}/runs` | the plan's last runs |
| `GET /plans/{id}/snapshots` | the copies in the repository |
| `GET /plans/{id}/snapshots/{snapshot}/download` | download a tar containing a one-snapshot encrypted restic repository |
| `POST /plans/{id}/snapshots/{snapshot}/drive/{drive}` | upload one encrypted archive to a connected writable Google Drive and return its file name |
| `POST /plans/{id}/snapshots/{snapshot}/restore` | `{ "to": "app" }` or `{ "to": "folder" }` |
| `POST /recovery/snapshots` | list copies in an existing repository using its `folder` and `password` |
| `POST /recovery/snapshots/{snapshot}/restore` | accepts the same credentials and stages the selected copy in Files or prepares settings in a private directory |

See [Portable backups](backup-exports.md) for encrypted downloads, Google Drive transfers and recovery from a single exported snapshot.
