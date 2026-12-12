# Files app: gaps and roadmap

Priorities for improving Files on phones, tablets and desktop computers.

## Already in LarOS (December 2026)
Icon and list views with sort, search in the folder, multi-selection with keyboard
shortcuts, editable sidebar (favourites, volumes, cloud drives, Connect to Server for SMB/NFS),
full context menus (rename, copy/cut/paste, duplicate, compress/extract, Get Info, share on
the network, public link, add to sidebar), upload with progress and drop zone, trash with
restore, share links with a public page, photo import from volumes with progress, Google
Drive, thumbnails (PDF, photos, videos), photo viewer with zoom, video player with the
folder's playlist and server conversion (GPU when present), audio in the shell player.

## Gaps, by priority

### P1: visible daily
| # | Gap | Plan |
|---|---|---|
| 1 | Shared folders do not look shared | Badge on the folder icon (network and public link), a **Shared** place in the sidebar listing network shares and public links, share status in Get Info, "Stop Sharing" in the menu. Data from `GET /api/v1/shares` and `/api/v1/share-links`. |
| 2 | No Files settings | Settings > Files: default view, default sort, show hidden files, folders first, thumbnails (on/off, videos), confirm before moving to Trash, empty Trash after N days, open videos converted always/when needed. Device-local preferences in `localStorage`, server ones (trash retention, thumbnails) in the settings API. |
| 3 | Micro-interactions are uneven | Audit of every state with the motion tokens: hover/press on items, selection, rename field, list insert/remove (new folder, paste, delete), view switch (icons/list) as a cross-fade, sheets and dialogs, upload card, drag-over highlight, long press on touch, reduced motion respected. |
| 4 | Drag to move or copy between folders and to the sidebar | Drag items onto a folder, a sidebar place or a volume; Alt/Option copies; spring-loaded folders; touch drag with long press. |
| 5 | "Open with" for unknown files | Server detects the type by content (magic bytes) and the sheet describes it and offers viewer, text editor, installed app, download, link, info. |
| 6 | Text and code preview/editor | Done: editor with syntax highlighting, save guarded by modified time, New Text File. |
| 7 | PDF preview | The browser's PDF viewer in the preview window. |

### P2: power features
| # | Gap | Plan |
|---|---|---|
| 8 | Recursive search with filters | Server endpoint walking the root with limits; filters by kind, size, date; results view. |
| 9 | Column view and gallery view | Column view done (parent columns + preview). Gallery for photo folders still open. |
| 10 | Tags / colours and Favourites by file | Done: colour tags kept with the file (xattr), Tags… dialog, dots in lists, sidebar Tags section. |
| 11 | Recents | Recently opened and changed files. |
| 12 | Folder upload and resumable uploads | Done: folder upload (drop and picker) and resumable uploads in 8 MB parts. |
| 13 | Background tasks panel | Copy/move/compress/extract run as jobs with progress, cancel, and a tasks list. |
| 14 | Conflict dialog | Keep both / replace / skip, apply to all, on paste and upload. |
| 15 | Quick Look (space bar) | Space opens the preview of the selection; arrows move through it. |
| 16 | Permissions and owner in Get Info | Show owner, group, mode; change for a folder. |
| 17 | Folder sizes and disk usage view | Optional folder sizes in list view, cached. |

### P3: later
| # | Gap | Plan |
|---|---|---|
| 18 | Versions / snapshots | Done for administrators. See [Previous versions](file-versions.md). |
| 19 | Other cloud drives (OneDrive, Dropbox, WebDAV, S3) | Same rclone path as Google Drive. |
| 20 | Photos timeline and albums | Apps from the Store; Files keeps the viewer. |
| 21 | Offline files on iPhone | PWA cache of pinned files. |
| 22 | Subtitles and audio track choice in the video player | Sidecar .srt/.vtt and track selection. |

## Order of work
1. Shared folders in Files (gap 1).
2. Settings > Files (gap 2).
3. Motion audit (gap 3).
4. Drag to move/copy (gap 4).
5. "Open with" + text and PDF preview (gaps 5–7).
6. P2 in the order listed.

Each item is its own PR, with its section added to `files-app.md`.
