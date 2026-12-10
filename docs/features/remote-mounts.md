# Remote mounts (SMB and NFS)

## Goal
Mount shared folders of other machines on the network (a NAS, another PC, a Mac) so their contents show up in the Files app, next to USB disks. Two protocols are supported: SMB (Windows, Samba, macOS sharing, most NAS) and NFS (Linux servers and NAS).

Each remote mount is saved, so it can be mounted again with one click and, if the user wants, automatically when LarOS starts.

## Routes
All of them live under `/api/v1/remote-mounts` and require a session.

| Route | What it does |
|---|---|
| `GET /` | Saved mounts with their live state, plus whether the SMB and NFS helpers are installed. |
| `POST /` | Saves a new mount and mounts it right away. `201` even if mounting fails (see *States*). |
| `PATCH /{id}` | Changes settings. A mounted share is unmounted and mounted again with the new settings. |
| `DELETE /{id}[?force=true]` | Unmounts (if mounted) and forgets the mount. |
| `POST /{id}/mount` | Mounts a saved entry. `409` when it is already mounted. |
| `POST /{id}/unmount[?force=true]` | Unmounts and keeps the settings. `409` when it is not mounted, or busy without `force`. |
| `POST /discover` | `{ "host": "nas.local", "kind": "smb" }` → `{ "shares": ["Photos", "Backup"] }`. |

### Create
```json
{
  "name": "Family NAS", "kind": "smb", "host": "nas.local", "share": "Photos",
  "username": "lucas", "password": "…", "version": "3.0", "readOnly": false, "autoMount": true
}
```
- `name`: the folder under `Volumes/`. One path component: no `/`, `\` or control characters, no leading `.`, at most 64 characters. Unique among remote mounts.
- `kind`: `smb` or `nfs`. It cannot be changed later (delete and create again).
- `host`: a host name or IPv4 address. ASCII letters, digits, `.`, `-` and `_`, starting with a letter or digit, at most 253 characters. IPv6 literals are not accepted yet.
- `share`: for SMB the share name, optionally with a sub-folder (`Photos/2024`; backslashes and leading slashes are normalised). For NFS the absolute export path (`/srv/photos`). No `,`, control characters, empty, `.` or `..` parts.
- `username` / `password`: SMB only. Without a username the share is mounted as guest. A password without a username is refused. The password may contain any printable character (commas and `=` included) but no line breaks.
- `version`: optional. SMB: `1.0`, `2.0`, `2.1`, `3`, `3.0`, `3.1.1`. NFS: `3`, `4`, `4.0`, `4.1`, `4.2`. Without it the client and server negotiate.
- `readOnly` defaults to `false`; `autoMount` to `true`.

### Update
Same fields, all optional; missing fields keep their value. `"username": ""` switches to guest access and drops the stored password; `"version": ""` goes back to negotiating; leaving `password` out keeps the stored one. The whole result is validated again.

If the share is mounted and anything other than `autoMount` changes, LarOS unmounts it (never forced: a busy share answers `409` and nothing changes), saves, and mounts again. If saving fails (for example the new name is taken), the old settings are mounted again and the error is returned.

### List
```json
{
  "smbAvailable": true, "nfsAvailable": false,
  "mounts": [{
    "id": 1, "name": "Family NAS", "kind": "smb", "host": "nas.local", "share": "Photos",
    "username": "lucas", "hasPassword": true, "version": "3.0", "readOnly": false, "autoMount": true,
    "state": "mounted", "mountPoint": "/DATA/Volumes/Family NAS", "error": null, "missingPackage": null
  }]
}
```
The password is never returned; `hasPassword` only says whether a non-empty one is stored.

### States
| `state` | Meaning |
|---|---|
| `mounted` | In the live mount table at `mountPoint`. |
| `unmounted` | Not mounted, and the last attempt (if any) did not fail. |
| `error` | The last attempt failed; `error` holds the first line of the tool's message (for example `mount error(13): Permission denied`). |
| `helperMissing` | `mount.cifs` or `mount.nfs` is not installed; `missingPackage` names the package (`cifs-utils`, `nfs-common`). LarOS keeps working. |

A failed mount is not an HTTP error: create answers `201` and mount answers `200`, and the state says what happened. This keeps the saved entry so the user can fix it with an update.

"Mounted" is always read from `/proc/self/mountinfo` (with the kernel's `\040`-style escapes decoded), never only from the database. The database keeps the last mount point so a restart of LarOS (without a reboot) still knows where each share is. After a reboot the stored folder is stale and counts as unmounted. Error messages live in memory only; after a restart the auto-mount fills them again.

## Behavior

### Where shares are mounted
- Under `<LAR_FILES_ROOT>/Volumes/<name>`, the same folder USB disks use, so the Files app shows both.
- The folder is always a brand-new directory created with an atomic `mkdirat` and held by descriptor until the mount (see "Mount folders held by descriptor" in `disks.md`); if the name is taken (by a USB disk, a leftover folder or a symlink) LarOS tries `<name> 2` … `<name> 99`. The USB mounter uses the same function, so a USB disk and a network share can never end up in the same folder.
- After a reboot, the folder of an earlier mount is used again only if it is still an empty plain directory directly under `Volumes/` (itself a plain directory, not a link), with nothing mounted on it. Renaming an entry that is not mounted forgets its old folder, so the next mount uses the new name. This avoids `NAS 2`, `NAS 3` … piling up after each reboot.
- On unmount, and after a failed attempt, the folder is removed if it is empty. If the kernel finished a mount after `mount` timed out, it is detached lazily before the folder goes.

### The mount command
- `mount -t cifs //host/share <folder> -o <options>` and `mount -t nfs host:/export <folder> -o <options>`, run without a shell, with separate arguments, `LC_ALL=C`, and killed after 30 seconds.
- Options are built by a pure function from validated values only:
  - always `rw` or `ro`, plus `nosuid,nodev,noexec` (nothing on a remote share may run as a program, act as a device or gain privileges);
  - SMB: `soft,echo_interval=10,iocharset=utf8`, `vers=…` when chosen, then `credentials=<file>` or `guest`;
  - NFS: `soft,timeo=100,retrans=2,retry=0`, `vers=…` when chosen.
- No user-typed text ever reaches the option string: versions are fixed lists, the username and password go to the credentials file, and host and share go into the source argument. Host and share cannot hold `,`; the host cannot hold `=`, `/`, `:` or spaces, and nothing may start with `-`. Unit tests prove that a password such as `x,uid=0,setuid` leaves the option string unchanged.
- `soft` mounts: when the server disappears, file operations fail after a timeout instead of hanging LarOS forever. Expect the Files app to wait up to about 30 seconds on a dead server before showing an error. The system monitor skips network filesystems, so it never waits on them.

### SMB credentials
- The login is passed to `mount.cifs` through a credentials file (`username=` and `password=` lines), never on the command line, where any user could read it with `ps`.
- The file is `<LAR_DATA_DIR>/remote-mounts/<id>.credentials`, in a directory set to `0700` (a symlink in its place is refused). It is written atomically: a fresh temporary file created with mode `0600` (an old temporary file is deleted first, never reused) and renamed into place. If writing or renaming fails, the temporary file is deleted too.
- The file exists only while `mount` runs: the kernel keeps the login for reconnects, so LarOS deletes the file right after, whether the mount worked or not.
- **Passwords are stored in plain text** in the `remote_mounts_entries` table of `lar.db`. This is on purpose: `mount.cifs` needs the real password at every mount (after a reboot, for auto-mount), exactly like the credentials files people reference from `/etc/fstab`. Hashing is impossible and encrypting with a key stored next to it would add nothing. The protection is the same as for those files: LarOS runs as root and sets `LAR_DATA_DIR` to mode `0700` at startup, so only root can read the database. The API never returns a password, and the domain type that holds it prints `[redacted]` in logs.

### Unmounting
- `umount2` with `UMOUNT_NOFOLLOW` on the folder, reached through the held `Volumes` descriptor, 15-second limit. The folder must be directly under `Volumes/` and be the recorded, live mount point of that entry; anything else is refused.
- If the share is busy, or the server does not answer within the limit, the answer is `409` unless `force=true`, in which case LarOS detaches it lazily (`MNT_DETACH`: detached now, cleaned up by the kernel once nothing uses it).

### Auto-mount at startup
- A background task mounts every entry with `autoMount` that is not mounted yet, one at a time.
- The network may not be ready at boot, so entries that fail are tried again: three passes, 30 seconds apart. After that the state shows the error and the user can retry.
- It takes the same lock as user actions, one entry at a time, and reads each entry again under the lock, so an entry changed or deleted meanwhile is handled correctly.
- On shutdown it stops between entries and between passes, and checks again once it holds the lock. A mount already running is allowed to finish (bounded by its own timeout) so it never leaves a half-made folder; the server waits for it, and for mounts started by requests, before it exits.

### Mount helpers
- LarOS looks for `mount.cifs` / `mount.nfs` in `/usr/sbin`, `/sbin`, `/usr/bin` and `/bin`. When one is missing, mounting that kind gives state `helperMissing` and the list reports `smbAvailable` / `nfsAvailable: false`. Install with `apt install cifs-utils` or `apt install nfs-common`.

### Discovery
- `POST /discover` helps fill in the form. SMB runs `smbclient -L //host -N -g` (anonymous) and keeps disk shares, leaving out hidden and administrative ones (`IPC$`, `C$`) and printers. NFS runs `showmount -e host` and keeps the export paths.
- 15-second limit. Missing `smbclient` / `showmount` (packages `smbclient`, `nfs-common`) answers `503`. A host that cannot be listed answers `400` with the tool's reason.
- Limits: SMB listing is anonymous only, so many NAS that refuse anonymous listing return nothing useful; type the share name instead. `showmount` does not escape spaces, so an export path with a space is cut at it. NFSv4-only servers may not answer `showmount` at all.

## Concurrency
- Every action that changes the mount table or an entry (create, update, delete, mount, unmount, auto-mount) runs under one async lock, so "is it mounted?" is still true when the action acts on it. Eight simultaneous mount requests for one entry mount it once; the other seven get `409` (tested).
- This lock is separate from the USB disks lock on purpose: a dead NAS that takes 30 seconds to time out must not block USB mounts. Folder names cannot clash between the two because both claim folders with the same atomic `create_dir`.
- Handlers that change state run the use case in its own task, so a client that disconnects cannot cancel it halfway (between `mount` and recording where it went, or with the credentials file still on disk).
- Listing and discovery take no lock. A mount in progress shows as not mounted yet.
- The in-memory error messages sit behind a plain mutex held only for a map lookup or insert, never across an `await`.

## Edge cases
- If recording the mount point in the database fails after a successful mount, the share is detached again so it never becomes invisible to unmount and delete.
- Entry ids are never reused (`AUTOINCREMENT`), because credentials files and error messages are keyed by id.
- A folder under `Volumes/` with files left in it is never removed; a person should look at it.
- Renaming a mounted share moves it to a new folder (unmount, mount under the new name).

## Not done yet
- IPv6 literal hosts, Kerberos (`sec=krb5`), SMB domain field (use `DOMAIN/user` as the username), custom `uid`/`gid` or file modes.
- Authenticated SMB discovery.
- Periodic health checks or reconnects after the first boot passes; the state is read live from the mount table whenever the list is requested.
