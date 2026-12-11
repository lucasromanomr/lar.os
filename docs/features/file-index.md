# File search index

## Goal
Searching files by name (the Files app search bar and the global ⌘K search) answers at once on large disks, instead of walking every folder on each search.

## Behaviour
- The server keeps the name, kind, size and change date of every item under the files root in SQLite (`files_index_items`), with an FTS5 table using the `trigram` tokenizer (`files_index_names`) over the folded name, so "contains" searches use the index. Two-character queries fall back to a `LIKE` over the same table.
- Matching is the same as the walk: names that contain the text, case and Latin accents ignored, filters (kind, size, age) applied the same way, the same result cap, items below the asked folder only, sorted by depth then folder then name.
- Until the first full pass has finished (`ready`), or while the index is off, searches keep walking the disk as before. A search that fails on the index also falls back to the walk.
- Settings › Files › Search has a switch "Search index" (on by default) that shows the state (scanning with a count, paused, number of items and when it was last updated) and an "Update" button that asks for a pass now. Turning it off empties the index.

## The background pass
- Runs in the server as one background task, one minute after start, then every 10 minutes, and soon after a search (at most once every 30 seconds) so recent changes show up.
- **Incremental by folder change time**: each folder's modification time is stored (`files_index_folders`). A folder whose time did not change is not read again; its known subfolders are still visited, because a change deep down does not touch its parents. Once a day the pass reads every folder again, to catch changes that keep a folder's time (an edited file inside it).
- Hidden names (starting with `.`) are skipped, links are never followed, and network or FUSE mounts (SMB/CIFS, NFS, rclone and other FUSE file systems) are not entered: reading them is slow and costs traffic.
- **Low priority**: the pass reads one folder at a time and rests 15 ms after each folder it reads (and every 200 unchanged ones). It **pauses** while the machine is busy, when the 1-minute load average is above 70% of the CPUs or a video is being transcoded or streamed (an `ffmpeg` process is running), checking again every 15 seconds. The state shows "Paused" meanwhile.
- `nice`/`ionice` are not used: the pass runs on tokio's shared blocking threads, so changing a thread's priority would leak to other work, and setting I/O priority needs a raw syscall (`unsafe` is forbidden in the workspace). Pacing and pausing give the same effect without either.
- Stopping the server cancels the pass; the next one carries on from the stored folder times.

## API
- `GET /api/v1/files/index` → `{ enabled, ready, activity: "idle"|"scanning"|"paused", items, lastPass }`.
- `PUT /api/v1/files/index` `{ enabled }` → the same body. Off clears the index; on starts a pass.
- `POST /api/v1/files/index/refresh` → 202, starts a pass. With the index off: 409 `file_index_off`.

## Members
- The index covers the whole files root, so its routes are for administrators only; members' searches walk their own home folder, and Settings › Files hides the group for them.

## Edge cases
- A folder that disappears takes its whole subtree out of the index on the next pass.
- Items changed between passes may be missing from results or show old sizes until the next pass; opening them always uses the live disk.
- Inotify is not used: watching every folder of a large disk costs kernel memory per folder and loses events on overflow, and change times already give cheap increments.
