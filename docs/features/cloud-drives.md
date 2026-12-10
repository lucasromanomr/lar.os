# Cloud drives (Google Drive)

## Goal
Connect a Google Drive account so its "My Drive" shows up in the Files app as a folder under `Volumes/`, next to USB disks and network shares. Files are read straight from Google; files written from Lar (Files app, Samba, apps) are uploaded in the background.

Lar runs no service of its own for this. It drives [rclone](https://rclone.org) (MIT), an outside program, the same way it drives `mount` or `smbclient`: `rclone authorize` for the sign-in and `rclone mount` (FUSE) for the folder. Only Google Drive is offered; the provider is an enum so OneDrive or Dropbox (other rclone backends) can follow.

## How the sign-in works, and why

Lar is a headless server: the browser the user signs in with runs on another device (a laptop, a phone). OAuth for "installed apps" needs a redirect the browser can reach. Options considered:

| Option | Verdict |
|---|---|
| Google's device flow (enter a code on google.com/device) | **Not possible.** Google allows only `drive.file` and `drive.appdata` for this flow, which would see only files Lar itself created, not the user's Drive. ([Google: OAuth for limited-input devices, allowed scopes](https://developers.google.com/identity/protocols/oauth2/limited-input-device)) |
| Out-of-band copy/paste code (`urn:ietf:wg:oauth:2.0:oob`) | **Gone.** Google no longer supports it. ([Google: OAuth for installed apps](https://developers.google.com/identity/protocols/oauth2/native-app)) |
| (a) User runs `rclone authorize "drive"` on their own computer and pastes the token | Works, but asks a non-technical user to install rclone and use a terminal. Kept as the **fallback**. ([rclone: remote setup](https://rclone.org/remote_setup/)) |
| (b) Loopback redirect `http://127.0.0.1:<port>/` + the user copies the final address back into Lar | **Chosen.** Loopback is Google's recommended redirect for desktop clients. Lar does not even run the OAuth exchange itself: it runs `rclone authorize` on the server and only *delivers* the copied answer to it. |
| rclone's shared OAuth client | **Not usable.** rclone's docs say its shared Google Drive client is being retired and stops working during 2026, so a client of the user's own is now required. ([rclone: making your own client_id](https://rclone.org/drive/#making-your-own-client-id)) |

So Google Drive needs the user's **own OAuth client** ("Desktop app" type). Creating it is a one-time step in the Google Cloud console; after that, connecting is: open a link, sign in, copy one address. Google says a Desktop client secret is not confidential (desktop apps are public clients), which is why Lar can keep it in its database.

### What happens under the hood
1. Lar starts `rclone authorize drive <client id> <client secret> --auth-no-open-browser`. rclone listens on `127.0.0.1:53682` (on the server) and prints a link with a random `state`.
2. Lar asks that local link where it leads (a redirect to `https://accounts.google.com/...`), checks the prefix, and hands the Google address to the user.
3. The user signs in and allows access. Google sends their browser to `http://127.0.0.1:53682/?state=…&code=…`. On the user's device nothing listens there, so the page fails to load; the address bar holds the answer.
4. The user pastes that address into Lar. Lar checks it (host `127.0.0.1` or `localhost`, port `53682`, the same `state`, a plausible `code`), rebuilds the query from the checked values only, and sends it to rclone on the server's loopback.
5. rclone trades the code for a token with Google and prints it. Lar reads it, writes the drive's rclone config and mounts the drive.

Only one sign-in runs at a time, because rclone's port is fixed. Starting another (for any drive) cancels the first. An unfinished sign-in is abandoned after 10 minutes.

## User steps (for the connect screen)

### Once: create your own Google OAuth client
Following [rclone's guide](https://rclone.org/drive/#making-your-own-client-id), in [console.cloud.google.com](https://console.cloud.google.com):
1. Create a project (any name).
2. *APIs & Services → Library*: enable **Google Drive API**.
3. *Google Auth Platform → Branding/Audience*: app name and your e-mail, audience **External**; add yourself as a **test user**.
4. *Data access*: add the scope `https://www.googleapis.com/auth/drive`.
5. *Clients → Create client*: type **Desktop app**. Copy the **client id** and **client secret**.
6. *Audience → Publish app*. In "Testing" Google revokes the access after **7 days**; a published personal-use app needs no verification, Google only shows an "unverified app" warning at sign-in (choose *Advanced → Go to …*).

### Connect
1. In Lar: *Add Google Drive*, type a folder name, paste the client id and secret → `POST /api/v1/cloud-drives`.
2. Open the returned `signIn.authUrl` in a new tab, sign in, allow access.
3. The tab ends on a page that does not load (`127.0.0.1 refused to connect`). Copy the **whole address** from the address bar (on a phone: tap the address bar, select all, copy).
4. Paste it in Lar → `POST /api/v1/cloud-drives/{id}/authorize` with `redirectUrl`. The drive is mounted right away.

### Fallback: paste a token
On a computer with rclone: `rclone authorize "drive" "<client id>" "<client secret>"`, sign in in the browser that opens, copy what rclone prints between `--->` and `<---End paste` (pasting the whole output is fine too) → `POST /{id}/authorize` with `token`.

## Routes
All under `/api/v1/cloud-drives`, session required. Errors use the usual body `{ "error": "...", "code": "invalid" }`.

| Route | What it does |
|---|---|
| `GET /` | Drives with their live state, plus packages that are missing. |
| `POST /` | Saves a drive and starts its sign-in. `201`. |
| `POST /{id}/connect` | Starts the sign-in again (retry, expired, or access revoked). Optional body replaces the OAuth client. |
| `POST /{id}/authorize` | Finishes the sign-in (copied address or pasted token), saves the token and mounts. |
| `POST /{id}/mount` | Mounts a connected drive. |
| `POST /{id}/unmount[?force=true]` | Unmounts, keeps the account connected. |
| `PATCH /{id}` | Renames or changes options; a mounted drive is mounted again when needed. |
| `DELETE /{id}[?force=true]` | Unmounts and forgets the drive and its token. `204`. |

### `GET /`
```json
{
  "missingPackages": [],
  "drives": [{
    "id": 1, "name": "Google Drive", "provider": "googleDrive",
    "clientId": "1234-abc.apps.googleusercontent.com",
    "readOnly": false, "autoMount": true,
    "state": "mounted", "mountPoint": "/DATA/Volumes/Google Drive",
    "error": null, "missingPackages": []
  }]
}
```
`missingPackages` (top level and per drive) lists `rclone` and/or `fuse3` when not installed. Neither the token nor the client secret is ever returned.

### `POST /`
```json
{ "name": "Google Drive", "clientId": "…apps.googleusercontent.com", "clientSecret": "GOCSPX-…",
  "provider": "googleDrive", "readOnly": false, "autoMount": true }
```
- `name`: the folder under `Volumes/`; one path component (no `/`, `\`, control characters, leading `.`), at most 64 characters, unique among cloud drives.
- `clientId` / `clientSecret`: required for Google Drive (`400` without them). Letters, digits, `.`, `_`, `-` only; not starting with `-` or `.`.
- `provider` defaults to `googleDrive`; `readOnly` to `false`; `autoMount` to `true`.

Reply `201`:
```json
{
  "drive": { "id": 1, "state": "notConnected", "...": "..." },
  "signIn": { "authUrl": "https://accounts.google.com/o/oauth2/auth?…", "expiresInSeconds": 600 },
  "signInError": null
}
```
When the sign-in cannot start, the drive is still saved: `signIn` is `null` and `signInError` says why (for example `rclone is not available on this machine`). Call `POST /{id}/connect` once fixed.

### `POST /{id}/connect`
Body optional: `{ "clientId": "…", "clientSecret": "…" }` (both or neither; replaces the stored client). Reply `200` `{ "authUrl": "…", "expiresInSeconds": 600 }`. `503` (`unavailable`) when rclone is missing; `409` when the previous rclone process has not let go of its port yet (retry).

### `POST /{id}/authorize`
Exactly one of:
```json
{ "redirectUrl": "http://127.0.0.1:53682/?state=…&code=…&scope=…" }
{ "token": "<what rclone authorize printed>", "clientId": "…", "clientSecret": "…" }
```
- `redirectUrl` is matched against the sign-in started for **this** drive: another host or port, another `state`, a missing `code` → `400`; Google's `error=access_denied` → `400` with that reason. A wrong address keeps the sign-in waiting, so the user can paste again.
- `409` when no sign-in waits for this drive (never started, expired, cancelled by another, or already used).
- Google refusing the code (or a sign-in that expired meanwhile) → `400`; start again.
- `token` must be JSON with a non-empty `access_token` and `refresh_token`. `clientId`/`clientSecret` are optional; when given they replace the stored client (the token only refreshes with the client that made it).
- On success the drive is mounted at once and the reply is the drive (`200`). A failed mount is still `200`, with `state: "error"`. A drive that was mounted (or restarting with a revoked token) is detached first.

### `PATCH /{id}`
`{ "name"?: string, "readOnly"?: boolean, "autoMount"?: boolean }`. A mounted drive whose name or `readOnly` changes is unmounted (never forced: busy → `409`, nothing changes), saved and mounted again. If saving fails (name taken), the old settings are mounted again and the error is returned.

### Mount, unmount, delete
- `POST /{id}/mount`: `409` when already mounted, mounting, or not connected. A failed attempt is `200` with `state: "error"` / `"helperMissing"`.
- `POST /{id}/unmount[?force=true]`: `409` when not mounted, or when busy without `force`.
- `DELETE /{id}[?force=true]`: unmount (busy → `409` unless `force`), cancel its sign-in, delete the rclone config (the token) and the cache, forget the drive. The access stays listed in the Google account (*myaccount.google.com → Security → Third-party connections*) until the user removes it there.

### States
| `state` | Meaning |
|---|---|
| `notConnected` | No token yet: finish (or restart) the sign-in. |
| `connected` | Token saved, not mounted. |
| `mounting` | rclone is starting, or restarting after a crash (with back-off). |
| `mounted` | In the live mount table at `mountPoint` **and** its rclone process is running. |
| `error` | The last attempt failed; `error` holds rclone's message (for example `couldn't fetch token: invalid_grant` when access was revoked: reconnect). |
| `helperMissing` | `rclone` or `fusermount3` is missing; `missingPackages` names the packages (`rclone`, `fuse3`). Lar keeps working. Install with `apt install rclone fuse3` (or rclone's own installer for a newer version). Lar never installs anything itself. |

## Behavior

### Where things live
- Mount folder: `<LAR_FILES_ROOT>/Volumes/<name>`, claimed with the same atomic `mkdirat` and held by descriptor like USB disks and network shares (see "Mount folders held by descriptor" in `disks.md`) (`<name> 2` … when taken), so the three can never share a folder. A previous folder is reused after a restart only when it is directly under `Volumes/`, a plain empty directory, and any dead FUSE mount on it could be detached.
- rclone config: `<LAR_DATA_DIR>/cloud-drives/<id>.conf`, one file per drive, in a `0700` directory (a symlink in its place is refused), written atomically (fresh `0600` temporary file, renamed). One file per drive because rclone rewrites its config when it refreshes the token; with a shared file two processes could overwrite each other's fresh tokens.
- VFS cache: `<LAR_DATA_DIR>/cloud-drives/cache/<id>/`, removed with the drive.
- Database `cloud_drives_entries`: name, provider, the OAuth client id and secret, options and the last mount folder. **No token.**

### The config file
Rendered by a pure function from validated values only:
```
[lar]
type = drive
scope = drive
token = {"access_token":"…","refresh_token":"…","expiry":"…"}
client_id = …
client_secret = …
```
The token is re-serialised as compact JSON (always one line, newlines inside values stay escaped); the client values are limited to `[A-Za-z0-9._-]`; the user's folder name never appears. Unit tests show a token value with `\n[evil]` stays on its line.

### The mount process
`rclone mount lar: <folder> --config <file> --cache-dir <cache> --vfs-cache-mode writes --vfs-cache-max-size 2G --vfs-cache-max-age 24h --dir-cache-time 5m --allow-other --log-level NOTICE [--read-only]`, no shell, separate arguments, `LC_ALL=C`, killed when dropped. Every path is absolute, so none can be read as an option.
- `--vfs-cache-mode writes`: files opened for writing are staged locally and uploaded when closed, so normal programs can write; reads stream from Google.
- The cache is capped so a large copy cannot fill the SD card.
- `--allow-other`: the mount is made by root; without it apps in containers and Samba users could not open it. Files show as owned by root with rclone's default permissions.
- rclone stays in the foreground (no `--daemon`) so Lar supervises it.
- A new mount must appear in `/proc/self/mountinfo` as `fuse.rclone` within 30 seconds. If rclone exits first, the mount fails with rclone's last error line and is **not** restarted (it would only fail again, for example with a bad token). The folder is removed.

### Supervision
- Once mounted, a crashed rclone is restarted with back-off: 1 s, 2 s, 4 s … doubling up to 5 minutes; a run of at least 60 seconds resets it. Before each restart the dead FUSE mount is detached lazily (`umount2` with `MNT_DETACH | UMOUNT_NOFOLLOW`), since a dead mount answers "transport endpoint is not connected" and blocks a new one. While restarting, the state is `mounting`.
- rclone's output is read line by line; each line is scrubbed (control characters removed, capped at 300 characters, anything that looks like a token, refresh token or client secret, such as `access_token`, `ya29.`, `1//`, `GOCSPX`, or anything after `token =`, replaced by `[redacted]`) before it is logged or kept as the error message. The last 20 lines explain an exit.

### Unmounting
- The folder must be directly under `Volumes/` (`403` otherwise).
- Lar marks the process as "stopping", then detaches the folder with `umount2` and `UMOUNT_NOFOLLOW` through the held `Volumes` descriptor (15 s limit). rclone exits by itself once its mount is gone, and the supervisor does not restart it.
- Busy (or no answer): `409` unless `force`; the process is left running and unmarked. With `force`, or after a clean unmount, the supervisor is cancelled: it detaches lazily what is left, waits up to 5 seconds for rclone to exit, then kills it.
- The folder is removed when empty.
- A dead mount left without a process (Lar crashed) is detached lazily on delete and before reuse of its folder.

### Auto-mount at startup
A background task mounts every connected drive with `autoMount` that is not mounted: three passes, 30 seconds apart (the network may not be up at boot), one drive at a time under the same lock as user actions, re-reading each drive under the lock. Shutdown is checked between drives and passes.

### Shutdown
Every supervisor's token is a child of the server's shutdown token. At shutdown each mount is detached lazily and its rclone process gets its grace period; the server waits up to 10 seconds in total.

## Concurrency
- Every action that mounts, unmounts or rewrites a drive (connect finish, mount, unmount, update, delete, auto-mount) runs under one async lock, separate from the USB and network-share locks: a slow Google answer must not hold those up. Eight simultaneous mount requests mount once; seven get `409` (tested).
- The token exchange (`rclone authorize` talking to Google, up to 60 s) runs **before** that lock is taken; the drive is read again under the lock, so a drive deleted meanwhile answers `404` and nothing is written.
- Sign-ins: one slot behind a plain mutex (held only to look at, put or take the slot, never across an await) plus an async lock that serialises starts. Without that lock two starts could each wait for the port the other's rclone holds. Eight simultaneous starts leave exactly one sign-in, the other seven rclone processes stopped (tested). The rclone process of a sign-in is owned by its own task, which holds the port lock until the process is reaped; dropping the pending sign-in fires a drop guard that stops it (tested: the next sign-in gets the port).
- A pasted address is checked against the slot without taking it; a wrong one leaves the sign-in waiting. A right one is taken out atomically, so two requests cannot both finish one sign-in.
- Supervisors are tasks with a `watch` channel for their state and an `AtomicBool` "stop requested" flag set during an unmount, so an exit caused by our own unmount is not taken for a crash; it is cleared again when the unmount is refused as busy. The running supervisors sit in a plain mutex held only to insert or remove a handle.
- Handlers that change state run the use case in its own task, so a client hanging up cannot cancel it halfway (with a sign-in taken but its token not saved, or rclone started but not recorded).
- Listing takes no lock.
- Supervisor restart, back-off reset, stop-with-grace, kill of a stuck process, cancel during back-off and "exit during unmount is not a crash" are tested with a fake process and paused Tokio time.

## Edge cases
- If recording the mount folder in the database fails after a successful mount, the drive is detached again so it never becomes invisible to unmount and delete.
- Entry ids are never reused (`AUTOINCREMENT`): config files, caches and error messages are keyed by id.
- Reconnecting a mounted drive (for example after access was revoked and rclone keeps restarting) detaches it first, writes the new token and mounts again.
- Changing the OAuth client needs a new sign-in (a token only refreshes with the client that issued it), so the client changes only through `connect` or a pasted token.
- The client secret is passed to `rclone authorize` as an argument, visible in `ps` to local users during the sign-in. Acceptable because Google treats Desktop client secrets as non-confidential and Lar's machine has no other users; the token itself never appears on a command line.
- A file left in a mount folder after unmounting keeps the folder; a person should look at it.

## Not done yet
- Other providers (OneDrive, Dropbox): the enum, the config renderer and the authorizer take the provider; each needs its backend name, sign-in prefix and tests.
- Shared drives (Team Drives), choosing a sub-folder as root, per-drive cache size.
- Revoking the token at Google on delete (not attempted; rclone has no revoke step for Drive that Lar relies on); the user removes access in their Google account.
- Not tested against a real Google account or a real FUSE mount in CI (no root, no network); the adapters are tested with a fake `rclone` script, a fake rclone listener and a fake `/proc/self/mountinfo`.
