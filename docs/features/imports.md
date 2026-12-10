# Imports

Bring photos, videos or any files from a camera card, a phone or a USB stick
(anything under `Volumes/`, see `volumes.md`) into the files root, in the
background, with progress the UI can follow.

## Request

`POST /api/v1/imports` (session required):

```json
{
  "source": "Volumes/Camera",
  "destination": "Photos",
  "mode": "copy",            // or "move"
  "filter": "media",         // or "all"
  "organize": "by-date",     // or "none"
  "skipDuplicates": true     // optional, default true
}
```

Rules, checked before the job is saved:

- Both paths are relative to the files root (no `..`, no absolute paths) and
  both must be existing folders. The source cannot be the files root itself.
- The destination may not be the source or inside it, compared by name and
  again after resolving symlinks (a link inside the destination that points
  into the source is caught).

Answer: `202` with the queued job. `400` for a broken rule, `404` for a missing
folder, `409` when 32 jobs are already waiting.

## What a job does

1. **Scan** the source, recursively. Only regular files are taken: symlinks are
   never followed (not to folders, not to files), and sockets, devices, names
   that are not UTF-8 and LarOS's own `.lar-import-*` temp files are skipped. An
   unreadable sub-folder is skipped with a log line, but an error while reading
   a folder's entries fails the scan, so no file is left out unnoticed. A
   cancel is checked before each entry. At most 200,000 files.
2. **Filter**: `media` keeps photos and videos by extension, case-insensitive:
   jpg, jpeg, heic, heif, png, gif, webp, tif, tiff, avif, the raw formats dng,
   raw, cr2, cr3, nef, nrw, arw, srf, sr2, orf, rw2, raf, pef, srw, x3f, and
   the videos mp4, mov, m4v, avi, mts, m2ts, 3gp, mkv, insv, lrv. `all` keeps
   everything.
3. **Plan** each file's target:
   - `organize: none` keeps the sub-folders below the source
     (`Volumes/Camera/DCIM/100/a.jpg` → `Photos/DCIM/100/a.jpg`);
   - `organize: by-date` puts files in `YYYY/MM` folders: the month the photo
     was taken (EXIF `DateTimeOriginal`) when it can be read cheaply, else the
     month of the file's modification time (UTC), else `Undated`.
   - Two source files that would land on the same name become `name.ext`,
     `name (2).ext`, `name (3).ext`... in path order.
4. **Transfer** file by file:
   - if a file already sits at the target and `skipDuplicates` is on, same size
     and the same first and last 64 KiB (SHA-256) count as a duplicate: the
     file is skipped (and, for a move, the source is left in place);
   - otherwise the next free `name (n).ext` is used: nothing is ever overwritten;
   - the copy streams in 256 KiB chunks into a hidden `.lar-import-*` file in the
     target folder, is flushed to disk, gets the source's modification time and
     is renamed into place without replacing anything. A failure or a cancel
     deletes the temp file, so a half file is never visible;
   - for `move`, the source file is deleted only after its copy is complete,
     and only if it is still the file that was read: if something replaced
     the name meanwhile (say, an upload), the new file is kept and the item
     is recorded as failed.
5. A file that fails (unreadable, disk full, name clash in a race) is recorded
   as `path: reason` and the job goes on. A scan that fails fails the job.

### EXIF

Read with the `kamadak-exif` crate (BSD-2-Clause, pure Rust, one small
dependency). Only the first 256 KiB of a file are read, and only for image
extensions that can carry EXIF (JPEG, HEIF/HEIC, TIFF-based raws such as DNG,
CR2, NEF, ARW, plus PNG and WebP). Formats that keep the date further in (some
HEIF files, CR3, videos) fall back to the modification time. This costs one
small read per photo during the scan.

## One job at a time

Jobs go into a bounded queue (32) and one background worker runs them in
order, so two imports never compete for the same card or disk. Cancelling:

- `POST /api/v1/imports/{id}/cancel` → `202`. A running job stops after the
  current chunk and removes its partial file; files already copied stay. A
  queued job is marked cancelled when its turn comes, without touching any file.
  `409` for a finished job, `404` for an unknown one.
- At server shutdown the running job is cancelled the same way and awaited;
  queued jobs stop being tracked, so their event streams end at once.
- At start-up, jobs left `queued` or `running` by a previous run are marked
  `failed` with "interrupted by a server restart".

## Following progress

`GET /api/v1/imports` lists jobs newest first (running ones with live numbers).
The history keeps the last 100 finished jobs plus every open one.

`GET /api/v1/imports/{id}/events` is a Server-Sent Events stream of `job`
events: the current state at once, then one per change (at least once per file
and every 4 MiB copied), ending after the final state. A slow client skips
intermediate states but always gets the final one. For a finished job it sends
that state once and ends.

Job (`ImportJobDto`):

```json
{
  "id": 7, "source": "Volumes/Camera", "destination": "Photos",
  "mode": "copy", "filter": "media", "organize": "by-date", "skipDuplicates": true,
  "status": "running",            // queued | running | done | failed | cancelled
  "filesTotal": 120, "filesDone": 40, "filesSkipped": 3, "filesFailed": 1,
  "bytesTotal": 900000000, "bytesDone": 310000000,
  "currentFile": "Volumes/Camera/DCIM/100/IMG_0044.JPG",
  "errors": ["Volumes/Camera/DCIM/100/IMG_0012.JPG: ..."],   // at most 50
  "createdAt": "2026-12-10T21:00:00Z", "startedAt": "...", "finishedAt": null
}
```

`bytesDone` counts copied bytes plus the size of skipped duplicates, so it
reaches `bytesTotal` on a complete run. `filesTotal` is known once the scan ends.

## Limits and shortcuts

- The duplicate test reads only the ends of a file: two files of the same size
  that differ only in the middle are taken as duplicates. Camera files always
  differ in their headers, so this is safe in practice and keeps imports fast.
- `move` across filesystems is copy then delete, file by file; empty source
  folders are left behind.
- The destination must exist; date folders inside it are created as needed,
  one level at a time and each checked to be inside the files root.
