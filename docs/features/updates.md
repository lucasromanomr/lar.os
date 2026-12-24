# Software updates

## Goal
LarOS updates itself from its own GitHub releases. The owner sees in Settings › Software update which version runs, which one is newest on the chosen channel and what changed, and installs it with one button, or lets the server install it on its own at night.

## Where releases come from
- The repository is `LAR_UPDATE_REPO` (`owner/name`, default `lucasromanomr/lar.os`). An empty value turns updates off: the status still answers (with `enabled: false`), while checking and installing answer 503 `updates_disabled`, and the screen says updates are off.
- The server asks `GET https://api.github.com/repos/<repo>/releases?per_page=30` without a token, with `User-Agent: LarOS-updater` and `Accept: application/vnd.github+json`.
- The feed keeps its last successful list and ETag in memory. Later requests send
  `If-None-Match`, and a `304` reuses that list. GitHub's anonymous quota is shared by clients
  using the same public IP address. GitHub guarantees quota exemption for a `304` on an
  authenticated request.
- GitHub responses `403` or `429` with an exhausted quota or a `Retry-After` header return
  `update_rate_limited`. LarOS waits until the reported reset or retry time before contacting
  GitHub again, and Settings displays that time in the browser's time zone. If GitHub gives
  no usable time, the feed waits one minute.
- A `404` answer counts as "no releases": the screen shows LarOS as up to date and nothing is logged as an error. GitHub answers `404` both when the repository has no releases and when it is **private**, because the request carries no token. The updater therefore only finds versions in a public repository; a private one would need a token for the list and for the asset downloads, which LarOS does not support (the release repository is meant to be public).
- Drafts are ignored, and so is any release whose tag is not `v<semver>` (`v0.2.0`, `v0.3.0-beta.1`).
- The updater only considers releases that list both package files for this processor. If none qualify, the screen shows LarOS as up to date.
- The **Stable** channel considers eligible releases with `prerelease == false`. The **Beta** channel considers all eligible releases. Both channels pick the highest version by semantic-version precedence. A pre-release is lower than its release (`0.3.0-beta.1` < `0.3.0`), numeric identifiers compare as numbers (`beta.2` < `beta.10`), and build metadata is ignored.
- The updater status keeps the newest stable release and the newest release overall, so switching channel needs no new check.
- Notes are the release body (Markdown), cut to 20 000 characters.
- The running version is the `lar-server` crate version (the workspace version). An update is available when the channel's newest version is strictly higher.

## Release contract
Each release carries, per processor (`aarch64` or `x86_64`, from the machine LarOS was built for):

- `lar-<version>-<arch>.tar.gz`, with a single top folder `lar-<version>-<arch>/` holding `bin/lar`, `web/`, `install.sh`, `lar.service`, `VERSION` and the other files of the install.
- `lar-<version>-<arch>.tar.gz.sha256`, one line: `<64 hex digits>  <file name>`.

Both files must have HTTPS download URLs.

## Installing
1. Only one install at a time: a second one answers 409 `update_in_progress`. A check while an install runs answers the same.
2. Before downloading, the server makes sure it can install at all: it must run from `/opt/lar` and `systemd-run` must exist. In development neither holds, so the answer is 409 `update_not_installable` and nothing is downloaded.
3. The checksum file is read first (1 KiB at most). The archive then streams to `<LAR_DATA_DIR>/updates/`, never whole into memory, hashed with SHA-256 on the way; progress (0..1) shows on the screen. A size limit of 512 MiB guards the disk.
4. A different hash removes the download and fails with `update_checksum_mismatch`.
5. The archive is unpacked into `<LAR_DATA_DIR>/updates/lar-<version>-<arch>/`, replacing an older unpack of the same name. Every entry must sit below the top folder: absolute paths, `..`, hard links and links that point outside the folder are refused (`update_package_invalid`), and nothing of that archive is kept.
6. The installer runs outside `lar.service`, so restarting LarOS does not stop it: `systemd-run --unit=lar-update --collect --quiet <unpacked>/install.sh --upgrade`, with each argument passed on its own (never a shell). `install.sh --upgrade` swaps `/opt/lar/bin` and `/opt/lar/web`, restarts LarOS, checks `/api/health` for up to 60 seconds and puts the old version back when that fails.
7. The download, checksum, installer and health check report into the same progress record. The atomic `<LAR_DATA_DIR>/updates/progress.json` snapshot and append-only `progress.log` live outside the program directory. The terminal result survives a restart. A rollback verifies that the restored release answers its own health check before reporting recovery. An interrupted preparation fails when the server returns. A detached install that leaves no result expires after 15 minutes.

Download or unpack failures leave the state `failed` with their code; the running version is never touched before step 6.

## Checking on its own and installing at night
- A background task checks 2 minutes after start and then every 30 minutes. Failures other than rate limits are logged and shown as `update_check_failed`.
- **Install automatically** (`autoInstallUpdates` in the settings, default off) lives with `updateChannel` in `/api/v1/settings`. When it is on and the channel has a newer version, the task installs it between 03:00 and 05:00 local time (the machine's time zone). The task looks every 10 minutes, using what the last check found, so the night window is never missed between two checks. It waits while a backup or restore runs, and no backup starts while it prepares the install.
- A version that was rolled back, or that failed once the installer had it, is not installed automatically again. **Update now** still tries it, and a newer version installs as usual.
- The task ends with the server (cancellation token).

## Trial mode
Updates replace LarOS's own program, not anything the previous installation uses, so checking and installing stay allowed under `LAR_TRIAL`.

## API
Every route needs a session.

- `GET /api/v1/updates`: the status.
- `GET /api/v1/updates/progress`: the last install or JSON `null`. It includes the source and target versions, the ordered step states, download percentage, final outcome and time, and the last 200 log lines for the attempt.
- `POST /api/v1/updates/check`: checks now and answers the status.
- `POST /api/v1/updates/install`: starts download, checks and install in the background and answers 202 with the status.

Status body:

```json
{
  "enabled": true,
  "currentVersion": "0.1.0",
  "channel": "stable",
  "latest": { "version": "0.2.0", "publishedAt": "2026-12-01T10:00:00Z", "notesUrl": "https://github.com/…", "notes": "…" },
  "updateAvailable": true,
  "autoInstall": false,
  "lastCheckedAt": "2026-12-10T12:00:00Z",
  "state": "idle",
  "progress": null,
  "errorCode": null,
  "retryAt": null
}
```

`state` is `idle`, `checking`, `downloading`, `installing` or `failed`; `progress` is a number from 0 to 1 only while downloading; `errorCode` explains `failed`, and `retryAt` is RFC 3339 UTC when the release feed is rate limited.

## Error codes
| Code | Status | When |
|---|---|---|
| `updates_disabled` | 503 | `LAR_UPDATE_REPO` is empty |
| `update_rate_limited` | 429 | GitHub is limiting the network; `params.retryAt` gives the retry time |
| `update_check_failed` | 503 | GitHub could not be reached or answered something unreadable |
| `update_in_progress` | 409 | an install is already running |
| `update_not_available` | 409 | install asked with no newer version on the channel |
| `update_not_installable` | 409 | not running from `/opt/lar`, or no `systemd-run` |
| `update_package_missing` | 409 | package metadata fails the final check before installation |
| `update_download_failed` | — (status) | the download broke or was too large |
| `update_checksum_mismatch` | — (status) | the archive's hash differs from its checksum file |
| `update_package_invalid` | — (status) | the archive has entries outside its top folder or no `install.sh` |
| `update_install_failed` | — (status) | `systemd-run` failed, or LarOS did not restart in 15 minutes |

## Screen
Settings › Software update shows the running version, the channel switch, the newest version on the channel with its notes ("What's new", Markdown shown as plain paragraphs and lists), **Check now**, **Update now** with a progress sheet, and the **Install automatically** switch. Errors are worded from their codes in English and Portuguese.

The signed-in administrator gets an activity banner for a newer server version.
The shell reads the cached status on entry, once a minute while visible, and
when the tab returns to the foreground. Only the server polls the release feed.
The banner opens the Software update section. Dismissing it, opening it, or
letting it close hides that version for the current shell session. Activity
from a running install takes precedence.

The progress sheet opens for a running install when the shell loads. Settings and the dashboard widget can reopen the latest result. The sheet polls once a second, retains its log while the API is unreachable, and offers a page reload after success to load the new web files.

Start the mock web server with `cd web && VITE_MOCK=1 npm run dev`. Dismiss the sample approval prompt with **Later** if it appears, then use **Check now** and **Update now**. Add `?update=rollback` to the page URL before starting the update to simulate a failed health check and rollback.

## Rollback and the database

`install.sh` rolls back to the previous binary when the new one fails its health check, but it
keeps the database the new one may already have migrated. The server therefore runs migrations
with `ignore_missing` (`infrastructure/src/db.rs`): an older binary starts on a newer schema.
That only holds while migrations keep the old columns working, so a migration never drops or
renames a column an older release still reads; a table rebuild keeps the same columns.

## Optional web-only OTA

Settings offers a separate interface update when the newest release on the selected channel
matches the running server and carries a higher web revision. A full update takes precedence.
Revision zero means the interface bundled with that server. A web update never runs an
installer, restarts LarOS, changes the database or follows the nightly automatic install switch.

The regular check discovers the highest complete HTTPS pair
`lar-<server version>-web.<revision>.tar.gz` and its `.sha256`. There is no second polling loop.
The optional `web` field in the status gives the active revision and the available revision
(or null). An authenticated `POST /api/v1/updates/web/<revision>` accepts only that exact
offer or zero to restore the bundled interface. It holds the full updater's install slot,
including during download. It answers with the revision after the swap. The user chooses
when to reload, so opening Settings never discards work.

Only the standard Linux installation with a matching web version marker supports OTA.
The server verifies the SHA-256, extracts bounded regular files into a private sibling of
the active directory, verifies the version, worker and entry assets and atomically exchanges
directories. The first exchange saves the bundled UI separately from full upgrade rollback.
A later revision keeps that original available. Reverting works without a network check.
An incompatible or damaged archive leaves the active files alone. The release publisher
is trusted to ship executable browser code, just as for the full package.

## Smaller full updates

When upgrading from a matching version and processor, prefer a differential download
for the entire release. This applies to both manual and scheduled updates. Keep the
ordinary full release and its checksum mandatory. Existing updaters ignore extra assets.

The publisher uses the previous release's server binary followed by its packaged web
files in bytewise path order as the zstd reference. The target is the complete tar,
including its installer. Publish the patch only when smaller, and verify an exact
round trip before publishing. Check the reference hash before transferring the patch.
Use the bundled interface as the reference after a web-only update.

The client checks the patch digest, reconstructs the archive in private temporary
storage with bounded sizes and time, then compares it to the ordinary release SHA-256.
Only an exact match enters normal unpacking, installation and rollback. Missing tools
(zstd and GNU gzip), a changed reference, unavailable patch or reconstruction failure
fall back to the complete download. Never modify the installed tree during reconstruction.
