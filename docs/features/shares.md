# Network shares (SMB) and Time Machine

## Goal
Offer folders of the files root (`LAR_FILES_ROOT`) to computers and phones on the local network over SMB, using Samba, and give Macs a Time Machine backup destination. LarOS decides what is shared; Samba does the serving.

## Model
- **Share**: a name, a folder, read-only or not, guest access (off by default) and the LarOS users allowed to sign in.
  - Name: 1 to 32 characters of letters, digits, space, `_` or `-`, trimmed. `global`, `homes`, `printers` and `print$` are reserved. Names are unique without case (`Media` and `media` are the same share for SMB clients), and the Time Machine destination's name counts too.
  - Folder: a path relative to the files root (`""` is the root itself). Absolute paths, `..` and empty segments are refused; the folder must exist when it is set, and its real location (symlinks followed) must stay inside the files root.
  - Without guest access, at least one user is required. With guest access, anyone on the LAN may **read** without a password; guests never write. Listed users can still sign in, and they may write unless the share is read-only.
  - Users are LarOS accounts. A username that starts with `-`, `.` or `_`, or that is `root`, `nobody` or `daemon`, cannot be used for sharing.
- **Time Machine destination**: on/off, name (default `Time Machine`), folder (default `TimeMachine`, never the whole root, also not through a link that leads back to it), optional quota in GB (1 to 1,000,000) and the users allowed. Enabled, it needs at least one user and an existing folder; disabled, the folder need not exist yet.
- **Share password**: SMB clients cannot use LarOS's own sign-in, so each user gets a separate share password (8 to 127 characters, no control characters). It is handed only to Samba, which keeps its own hash; LarOS never stores it, logs it or returns it.

## How the configuration is applied
- LarOS owns **one** Samba include file, `LAR_SAMBA_CONF` (production `/etc/samba/lar.conf`; development `./data/samba/lar.conf`). It is rendered entirely from the database by a pure function, so it can always be rebuilt.
- `smb.conf` must contain, in its `[global]` section, `include = <LAR_SAMBA_CONF>`. That line is the **only** change LarOS ever makes to Samba's own `smb.conf`; it adds it by itself (see "Setting Samba up"). The status reports `needsInclude` while it is missing (comment lines and includes in other sections do not count).
- Every share is written with `force user = root` / `force group = root`, modes `0664`/`0775` and `wide links = no`: files under the root belong to root, as when LarOS writes them itself; Samba still checks who signs in (`valid users`), and guest shares are `read only` with a `write list` of the listed users. Every other share writes an empty `write list`, so one in `smb.conf`'s `[global]` cannot override `read only`. The file ends with a `[global]` header, so whatever `smb.conf` has after the `include` line is global again.
- When there is a guest share, the file adds its own `[global]` section with `map to guest = Bad User`. When Time Machine is on, that section also loads `catia fruit streams_xattr` with `fruit:aapl = yes` for every share (Macs negotiate Apple extensions on their first connection); the Time Machine share sets `fruit:time machine = yes` and, with a quota, `fruit:time machine max size = <N>G`.
- Macs find the destination by mDNS: Samba registers itself with Avahi (`multicast dns register`, on by default) and advertises the Time Machine share (`_adisk._tcp`). That needs `avahi-daemon` running; LarOS writes no Avahi service file.
- **Values cannot inject configuration**: `smb.conf` has no quoting, so instead of escaping, any value with a control character (line breaks included), `%` (macros), `\` (line continuation), `"` or surrounding whitespace is refused, both in the requested path and in the folder's real location. Names only allow the characters above. A share whose folder disappears later is left out of the file (with a warning) rather than blocking every other change.

## Order of a change
Every change (create, update, delete, Time Machine, share password, start-up sync) holds one async lock from start to end, so changes run one at a time and the file always matches the database:
1. Check the input and the rules (unique name, known users, existing folder).
2. Render the file for the new state and, when Samba is installed, check it with `testparm -s` on a temporary copy. A rejected file is `Invalid` and nothing is saved.
3. Save to the database.
4. Write the file to a temporary sibling, `fsync`, and `rename` it over the old one (readers see the old or the new file, never half).
5. Ask Samba to reload (`smbcontrol smbd reload-config`). A server that is not running reads the file when it starts, so a failed reload is only logged.
6. Close open connections (`smbcontrol smbd close-share <name>`) to every share that is gone or reads differently than in the last file written, since a reload leaves open connections on the old rules. Clients reconnect under the new ones.

If writing the file fails after the database was saved, the next change (or the start-up sync) first rewrites the file from the database, so a retried request (a DELETE that now answers 404) cannot leave the old share served.

Handlers run the change in its own task, so a client that disconnects cannot stop it halfway. At start-up LarOS rewrites the file from the database once (in the background; skipped without Samba) and sets Samba up when needed (see below).

## Setting Samba up
Nobody should have to edit `smb.conf` by hand. LarOS adds its `include =` line:
- **At start-up**, which happens on every install and update: after rewriting its include file, the start-up sync adds the line when Samba is installed and the line is missing. Skipped in trial mode (below). A failure is only logged; the Sharing page then offers the button.
- **On request**: `POST /api/v1/shares/setup` ("Set up automatically" on the Sharing page) does the same at any time. It is safe to repeat; a second run only rewrites the include file and reloads Samba, which is also how "Try again" retries a failed reload.

How the line is placed (a pure function, `with_include`):
- It goes after the last parameter of the `[global]` section, never in the middle: Samba keeps reading in whatever section the included file ended in, so a global parameter after it would land in LarOS's last share.
- Parameters before the first section count as `[global]`, as Samba reads them. Without a `[global]` section, one is created after those parameters (at the top of a usual file).
- Nothing changes when an equivalent line is already in `[global]`: the name `include` in any case, any spacing around `=`, continuation lines (`\`) joined; `#` and `;` lines are comments. Other sections, comments, includes of other files and `\r\n` line endings stay as they are.

How the file is changed (under the same lock as every share change):
1. Write LarOS's include file from the database (checked with `testparm` first), so the check below sees what will be included.
2. Read `smb.conf` (a symlink is followed and the real file changed). Missing is `NotFound`.
3. Write the new text to a hidden temporary file next to it, with the same mode and owner, and `fsync` it.
4. `testparm -s <temporary>` must accept it (`Invalid` otherwise; `Unavailable` without `testparm`). If `smb.conf` changed meanwhile, stop with `Conflict`.
5. Copy the old file to `smb.conf.lar-backup-<UTC time>` next to it; only the newest three such backups are kept.
6. `rename` the temporary file over `smb.conf`. Any failure before this step leaves `smb.conf` untouched (and removes the temporary file).
7. Reload Samba (`smbcontrol smbd reload-config`); if that fails, typically because `smbd` is not running, `systemctl restart smbd`. If both fail the setup still succeeds with `reloaded: false`: the line is in place, Samba just is not serving it yet.

The Sharing page shows, in order: Samba running; Samba needs setup, with **Set up automatically**; the setup running; a failed setup, with a translated reason (no `smb.conf`, refused by Samba's check, Samba's tools missing, Samba would not reload), **Try again**, and the manual line only as a last resort in a collapsed "Set it up by hand"; Samba stopped; Samba not installed.

### Trial mode
In trial mode the previous installation still serves its shares from the same `smb.conf`, so LarOS leaves it alone: the start-up sync does not add the line and `POST /api/v1/shares/setup` answers 403 `trial_mode` like every share change. The Sharing page explains that the previous installation is serving the shares and LarOS takes over once it leaves trial mode, with no button and no manual line.

## Without Samba
On a machine without Samba (`smbd` not found), every route still works: shares and the Time Machine destination are saved, the status says `installed: false`, nothing is written to `/etc/samba` and nothing is reloaded. The file is written at the next change or start-up once Samba is installed. Setting a share password needs Samba and answers `Unavailable` (503). LarOS never installs packages.

## Share passwords
`PUT /api/v1/shares/users/{username}/password`:
1. The user must be a LarOS account (`NotFound` otherwise) with a usable name.
2. Samba needs a system account of the same name; when missing, LarOS creates one with `useradd --system --no-create-home --shell /usr/sbin/nologin` (it cannot log in; files are still written as root).
3. `smbpasswd -s -a <user>` receives the password twice on its standard input, never as an argument.

All tools run without a shell, with separate arguments, `LC_ALL=C`, a time limit and the child killed if the call is dropped.

## API
All routes require a session.
- `GET /api/v1/shares` → `{ shares: ShareDto[], status: { installed, running, needsInclude, configPath } }`.
- `POST /api/v1/shares` with `{ name, path, readOnly?, guestAccess?, users? }` → 201 and the share.
- `PATCH /api/v1/shares/{id}` with any of those fields → the share after the change. The folder is checked again only when `path` changes.
- `DELETE /api/v1/shares/{id}` → 204. The folder and its files stay.
- `PUT /api/v1/shares/users/{username}/password` with `{ password }` → 204.
- `POST /api/v1/shares/setup` → `{ changed, reloaded }`. Errors: `smb.conf` missing `not_found` (404), refused by `testparm` `invalid` (400), Samba or `testparm` missing `unavailable` (503), trial mode `trial_mode` (403), anything else `internal` (500).
- `GET /api/v1/shares/time-machine` and `PUT /api/v1/shares/time-machine` with `{ enabled, name, path, quotaGb?, users? }` (the whole destination).

Errors: bad input `Invalid` (400), name taken `Conflict` (409), unknown id or user `NotFound` (404), Samba missing for passwords `Unavailable` (503).

## Storage
- `shares_items`: one row per share; `name` is `UNIQUE COLLATE NOCASE`; users as a JSON array.
- `shares_time_machine`: at most one row; missing means the defaults (off).
- A row that no longer meets the rules (edited by hand) is skipped with a warning instead of breaking the list.

## Not covered yet
- Per-user permissions per share beyond read-only/read-write, and Unix ownership per user (everything is written as root).
- Removing a user's Samba account when the LarOS user is deleted.
- Real-hardware checks: `testparm`, `smbcontrol`, `systemctl restart smbd`, `smbpasswd` and Time Machine discovery are only exercised on a machine with Samba (the Pi); tests stand in for them with `true`/`false` and fakes.
- Undoing the setup: LarOS never removes its `include =` line; the backups next to `smb.conf` hold the file as it was.
