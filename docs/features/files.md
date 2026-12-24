# Files

## Goal
Give Lucas an in-browser file manager for the server's data folder: see what is in each folder, download and play files, upload large files from a phone or computer, organise (create folder, rename, move) and delete safely, with the option of going back through the trash.

## Root
- Everything happens inside a single root folder, `LAR_FILES_ROOT` (default `./data/files`; on the Pi, `/DATA`). It is created at startup if it does not exist.
- The client only speaks in **paths relative** to the root, separated by `/`. The empty path is the root itself.

## Path rules (the heart of the feature)
The server runs as root, so a badly resolved path would be an open door to the whole system. That is why there are two barriers:

1. **Path shape** (domain, without touching the disk). A path is rejected with `400 invalid` when it:
   - starts with `/` (absolute);
   - has a `..` or `.` segment;
   - has an empty segment (`a//b`);
   - contains the NUL character.
   A trailing slash is tolerated and ignored (`photos/` means `photos`).
   A **name** (the new name when renaming, the name of an upload) is a single segment: not empty, no `/`, no NUL, different from `.` and `..`, at most 255 bytes.
2. **Real path** (adapter). Before any operation the path is resolved on disk following symbolic links, and the result must remain inside the root. A link pointing outside (for example `shortcut -> /etc`) is rejected with `403 forbidden`, both for reading and for writing through it.
   - Operations on the item itself (rename, move, send to trash) resolve only the parent folder and act on the item without following it; that way a link is treated as a link, and its target is never touched.

## List
`GET /api/v1/files/list?path=<folder>` returns `{ path, entries }`. Each entry has `name`, `path` (relative to the root), `kind` (`file`, `dir` or `symlink`, without following the link), `sizeBytes` and `modified` (RFC 3339 in UTC). Folders come first; after that the order is by name, case-insensitive. Names that are not UTF-8 are left out. Very large listings are cut at a fixed limit.

## Download and play
`GET /api/v1/files/download?path=<file>`:
- The body is sent in chunks, without loading the file into memory.
- `Content-Type` comes from the extension; an unknown one becomes `application/octet-stream`.
- `Content-Disposition: attachment` with the name in `filename*` (RFC 5987, UTF-8) and an ASCII version in `filename`. With `&inline=1` the disposition is `inline`, to preview images and play video.
- Support for `Range: bytes=a-b`, `bytes=a-` and `bytes=-n` (a single range). Answers `206` with `Content-Range`; an unsatisfiable range (start beyond the end) answers `416` with `Content-Range: bytes */<size>`. Multiple ranges or a malformed header are ignored and the whole file is sent. Every response announces `Accept-Ranges: bytes`.
- Since files come from anywhere, the response carries `X-Content-Type-Options: nosniff` and `Content-Security-Policy: sandbox`, so that an uploaded HTML file cannot run scripts with the user's session.
- Only regular files download: folders, pipes (FIFOs), sockets and devices answer `400`. The type is checked before the file is opened, because opening a pipe would wait for a writer forever.
- The body never goes past the size announced in `Content-Length`, even if the file grows while it is sent (a log, for example).

## Identify
`GET /api/v1/files/identify?path=<file>` returns `{ kind, mime, extension }`, telling what a file holds by its content, not its name. The server reads at most the first 8 KB and matches known signatures; `kind` is one of `image`, `video`, `audio`, `archive`, `document`, `font`, `application`, `text` or `unknown`. PDF counts as `document`. Bytes without a signature are `text` (`text/plain`) when they are valid UTF-8 without control characters, otherwise `unknown` (`application/octet-stream`). Folders and the root answer `400`. The Files app uses it for the Open With sheet.

## Search
`GET /api/v1/files/search?path=<dir>&q=<text>[&kind=folder|image|video|audio|document|archive][&minBytes=N][&withinDays=N]` returns `{ entries, truncated }`: items below `dir` whose names contain `q` (2 to 200 characters; case and Latin accents ignored). The walk is breadth first, sorted by name within each folder, never follows links and skips names starting with `.`. Kinds other than `folder` are told by extension; `minBytes` keeps only files. It stops at 500 results, 300,000 items visited or 8 seconds, with `truncated: true`. Once the file index is built, the server answers from it instead of walking the disk (`docs/features/file-index.md`).

## Tags
Items carry colour tags: `red`, `orange`, `yellow`, `green`, `blue`, `purple`, `gray`. They are stored on the item itself as the extended attribute `user.lar.tags` (comma-separated names), so they follow renames and moves inside the same disk and need no database. Copies across disks and file systems without user xattrs (some FAT/exFAT and network mounts) lose them; setting tags there answers `409` with code `tags_unsupported`.
- `GET /api/v1/files/tags?path=<dir>` returns `{ items: [{ name, tags }] }` for the tagged children of `dir`; untagged items are left out. Unknown names on disk are ignored.
- `PUT /api/v1/files/tags` with `{ path, tags }` replaces the item's tags (an empty list removes the attribute); `204`. The root cannot be tagged; unknown colours answer `400`.
- `GET /api/v1/files/tagged?path=<dir>&color=<c>` returns `{ entries, truncated }` like search: every item below `dir` with that colour, walked with the same limits.

## Upload
`POST /api/v1/files/upload?dir=<folder>&name=<name>[&overwrite=1]`, with the raw file as the body:
- The body is written gradually inside a private `.lar-upload-*` folder on the destination filesystem. The final name appears only after the complete file is published atomically. A failed or interrupted upload removes its staging folder.
- New files are published with mode `0644`, even when the service uses a stricter umask. Replacing a regular file keeps its mode and, when LarOS can set it, its owner and group. The staging folder stays private while these permissions are applied.
- If the name already exists and there is no `overwrite=1`, it answers `409 conflict` before reading the body. A folder is never overwritten.
- There is no size limit on this route (the others keep the default limit).
- Answers `201` with the created entry.

## Resumable uploads
Large files arrive in parts, so a dropped connection costs one part, not the whole file.
- `POST /api/v1/files/uploads` with `{ dir, name, size, overwrite? }` checks the name first (`409` when taken without `overwrite`, or when it is a folder) and answers `201 { id, size, received: 0 }`.
- `PATCH /api/v1/files/uploads/{id}?offset=<n>` with the next bytes as the body. `offset` must equal `received` (`409` `upload_offset` otherwise); bytes past `size` are refused whole (`400` `upload_too_large`); a part arriving while another is still being written gets `409` `upload_busy`. Bytes that arrived before a connection dropped are kept. The answer is `{ received, entry: null }`, or `{ received, entry }` once the last byte arrived and the file was moved into its folder (all or nothing, like a plain upload). If that final move fails (for example a name taken meanwhile), the upload stays and an empty part at the end retries it.
- `GET /api/v1/files/uploads/{id}` answers `{ id, size, received }`, telling the client where to resume; `DELETE` cancels and frees the space (`204`, also when already gone).
- Ids are 32 random hex characters; anything else is `404`. `<LAR_DATA_DIR>/uploads/<scope>-<id>.json` describes each upload. Its bytes (`<scope>-<id>.part`) wait on the disk the file goes to, in the hidden folder `.lar-uploads` at the top of that disk, or in `<LAR_DATA_DIR>/uploads` when that is the system disk or a cloud drive (cloud drives cannot append to a file). So the finished file is renamed into place, without a second copy, except on cloud drives. An upload that does not fit is refused before it starts (`409` `files_disk_full`); the system disk always keeps 256 MB free. Uploads that received nothing for 24 hours are deleted when a new one starts; a slow upload that is still receiving is kept, however long it takes. The finished file uses the same atomic publication and permission rules as a plain upload.
- The server binds unfinished bytes to the Files view where the upload started. A member must resume, inspect or cancel in the same account, folder root and share grant. Returning to a personal home or switching grants cannot redirect a partial transfer. Older unscoped transfers must restart and expire under the existing cleanup policy.

## Organise
- `POST /mkdir { path }`: creates a folder (the parent must exist). `201` with the entry; `409` if it already exists.
- `POST /rename { path, newName }`: changes the name within the same folder. `200` with the entry; `409` if the name is taken.
- `POST /move { from, toDir }`: moves to another folder keeping the name. `200` with the entry; `409` if the name is taken at the destination; `400` when trying to move a folder into itself.
- `POST /copy { from, toDir }`: copies a file, link or whole folder into `toDir`. Links are copied as links, never followed. When `toDir` already has that name the copy is called "name copy.ext", then "name copy 2.ext" and so on (folders keep their dots, so "v1.2" becomes "v1.2 copy"). Setting `toDir` to the item's own folder is "Duplicate". `201` with the new entry; `400` when copying a folder into itself (also through a link that leads back inside it); `404` when the source is gone. A failed copy removes what it had written.
- `GET /info?path=`: "Get Info" numbers: `{ files, folders, bytes, truncated }`. Links count as files of their own size; the item itself is not counted as a folder. The walk stops after 200,000 items and sets `truncated` so a huge folder cannot keep the Pi busy. Unreadable sub-folders are skipped.
- The root cannot be renamed, moved, copied or sent to the trash (`400`).

## Compress and extract
- `POST /compress { paths }`: zips 1 to 1,000 items that share one folder into a new `.zip` in that folder: "<name>.zip" for one item, "Archive.zip" for several, with " copy" added when the name is taken. Folders go in whole and links go in as links. Media and archives (jpg, mp4, mp3, zip...) are stored as they are, everything else is deflated, so the Pi does not spend CPU on files that will not shrink. `201` with the new entry; `400` for an empty list, repeats, the root or items from different folders.
- `POST /extract { path }`: unpacks a `.zip`, `.tar`, `.tar.gz` or `.tgz` into a new folder next to it named after the archive ("Trip.zip" → "Trip", or "Trip copy" when taken). `201` with the folder; `400` for other files, damaged or encrypted archives, and archives that do not fit.
- Every name inside an archive is hostile: only plain relative names are written, so `../x` or `/etc/x` entries are skipped and nothing lands outside the new folder. Links, devices and other special entries are skipped too; files keep default permissions. At most 200,000 entries, and the bytes written stop at the disk's free space minus 256 MB, so a zip bomb cannot fill the disk.
- A failed compress or extract removes what it had written.

## Sidebar
- The folders pinned in the Files sidebar are kept on the server so every device shows the same list (table `files_sidebar`, one row with a JSON array).
- `GET /sidebar` answers `{ places: string[] | null }`; `null` means the list was never changed and the UI shows its own defaults.
- `PUT /sidebar { places }` replaces the whole list, in order. At most 32 folders, no repeats, every path checked like any other (`400` otherwise). A pinned folder that is later deleted stays in the list; the UI shows it as missing and lets the person remove it.

## Trash
- `POST /trash { path }`: moves the item to the trash of its own disk and records it in the database (table `files_trash`: id, original path, name, kind, size, when it was trashed and where it waits). On the system disk that is `<LAR_DATA_DIR>/trash/<id>`; on any other disk or cloud drive it is the hidden folder `.lar-trash` at the top of it, so deleting a large file is instant and never fills the system disk. Answers `{ id }`. A folder's size is the sum of the files inside it.
- `GET /trash`: lists the items, newest first.
- `POST /trash/{id}/restore`: returns the item to its original path, recreating parent folders that disappeared. `409` if something already exists there.
- `DELETE /trash/{id}`: deletes permanently (`204`, no body).
- `.lar-trash` and `.lar-uploads` belong to LarOS (mode `0700`): Files does not list them, a path through them answers `404`, and backups leave them out.
- An item whose disk is not connected stays in the list. Restoring or deleting it answers `409` `trash_disk_missing`.
- When a disk takes no hidden folder, the item goes to the trash on the system disk, unless that would leave it with less than 256 MB (`409` `files_disk_full`).
- Between two disks (that case, or moving a file to another disk) moving is not a simple rename: the free space is checked, the item is copied (links stay links) into a private hidden folder `.lar-move-*` next to the destination, published under its final name only when complete (never replacing something that appeared there meanwhile), and the original is deleted afterwards. Folder permissions are kept. A failed copy removes only its own hidden folder.
- If the copy completed but deleting the original failed, the trash keeps the item listed (and restorable) and the request answers with the error.
- While an item is moving into the trash, being restored or being deleted, it is hidden from the list and other requests on it answer `404`; so two requests never act on the same item at once. If LarOS stops in the middle, the next listing shows the item again when its copy is in the trash, or drops the record when it is not; a copy that cannot be checked (a read error other than "not found") keeps its record and the listing fails. Recovery never touches an item that another request has claimed in the meantime.
- Cloud drives, FAT and some network folders cannot rename without replacing. There LarOS checks that the name is free and then renames, so an item created with that name in the same instant would be replaced.
- A power cut can leave a half-made hidden folder (`.lar-move-*`, `.lar-upload-*`, `.lar-import-*`, `.lar-restore-*`). LarOS writes each one down in `<LAR_DATA_DIR>/staging` while it exists, and the next start removes the ones still written there. It never removes a folder it did not write down.

## Errors
LarOS's usual ones: `400 invalid`, `403 forbidden`, `404 not_found`, `409 conflict`, `500 internal` with no details for the client.

## Known limits
- Between the path check and the operation there is a short window in which a link could be swapped on disk. Only someone who can already write inside the root could do this; acceptable for a one-person server.
- Copies, compress and extract run inside the request: copying a very large folder keeps the request open until it ends.
- Rename and move never replace an existing item, even one that appears at the last moment (the kernel's no-replace rename). A file system that cannot do a no-replace rename (some FUSE mounts, such as ntfs-3g) fails the rename or move with `500` instead of risking an overwrite.
