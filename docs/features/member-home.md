# Members' home folders

## Goal
A member (a user who is not an administrator, see `users.md`) gets the Files app for their own
files, without seeing anyone else's or anything of the server.

## Behaviour
- Each member has a home folder at `Users/<username>` below the files root (`LAR_FILES_ROOT`,
  `/DATA` in production). It is created the first time the member opens Files.
- For a member, every `/api/v1/files/*` route works as usual, but with the home folder as its
  root: paths in requests and answers are relative to it, and nothing outside it can be named
  (the same path jail as the whole root: `..`, absolute paths and symlinks leaving it are refused).
- Administrators keep the whole files root, so they see every member's folder under `Users/`.
- The home folder itself cannot be moved to the Trash.
- **Trash**: there is one trash on the server. A member's Trash lists, restores and empties only
  the items that came from inside their home folder; ids of other items answer `404`. An
  administrator's Trash lists everything, members' items included.
- **Sidebar**: each member has their own list of pinned folders (`files_member_sidebar`);
  administrators share the one they had (`files_sidebar`).
- **Tags, search, recents, uploads, archives, previews and thumbnails** work inside the home
  folder like they do for administrators.
- **Not for members** (the UI hides them, the server answers `403`): public share links, network
  (Samba) shares, drives and network servers (Volumes), cloud drives, imports, the converted video
  stream (a video the browser cannot play directly offers the download) and the hardware
  acceleration setting.
- Settings › Files (device-local preferences) is open to members.

## Rules and edge cases
- Usernames never change and are already safe folder names (lowercase letters, digits, `_`, `.`,
  `-`), so the folder name is the username as is.
- Deleting a member keeps their folder: their files are not lost by accident, and an
  administrator can move or delete them in Files.
- An administrator who becomes a member sees only their home from then on; a member who becomes
  an administrator sees the whole root again.

## Implementation
- `lar_domain::files::home_folder` names the folder.
- `lar_api::files::Files` is the extractor every files handler takes: administrators get the
  server's `FilesState`; members get the one `HomeFolders::files_for` builds for them.
- `crates/server/src/files_wiring.rs` builds the use cases for any root, and `MemberHomes` builds
  and keeps one set per member. The shared trash, resumable uploads and thumbnail cache stay
  single (the cache is keyed by real path, so homes never mix entries).
- `lar_infrastructure::files::HomeTrash` is the member's filter over the shared trash.
- The member allow list (`auth::member_may`) lets every `/api/v1/files/*` request through.

## Personal space reminders

Settings → Users lets an administrator enter a warning threshold in MiB per member,
or clear it. An hourly background pass estimates the logical size of each private home
without following links. It uses the same 200,000-item limit as Get Info. A partial
measurement is marked as a lower bound. This includes writes via SMB, counts each
directory entry of a hard link and excludes the separate Trash. No disk quota is
enforced. A warning is sent to the administrative notification center on crossing the
threshold. A smaller complete measurement rearms the warning.

The read-only estimate is cached. Members can read only their own summary in File
settings. Only administrators can configure alerts or list the summaries of others.
No file names or credentials appear in the alert. A failed scan keeps the last reading.
