# Files app: gaps and roadmap

What the Files app still lacks compared with macOS Finder, iOS/iPadOS Files, Home io 2.0,
umbrelOS, ZimaOS, CasaOS and Synology File Station, and the order in which it gets built.
Written from public descriptions and use of those products; nothing is copied from them.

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
| # | Gap | Who has it | Plan |
|---|---|---|---|
| 1 | Shared folders do not look shared | Finder, ZimaOS, CasaOS, Synology | Badge on the folder icon (network and public link), a **Shared** place in the sidebar listing network shares and public links, share status in Get Info, "Stop Sharing" in the menu. Data from `GET /api/v1/shares` and `/api/v1/share-links`. |
| 2 | No Files settings | Finder, Synology | Settings > Files: default view, default sort, show hidden files, folders first, thumbnails (on/off, videos), confirm before moving to Trash, empty Trash after N days, open videos converted always/when needed. Device-local preferences in `localStorage`, server ones (trash retention, thumbnails) in the settings API. |
| 3 | Micro-interactions are uneven | Finder, iOS Files | Audit of every state with the motion tokens: hover/press on items, selection, rename field, list insert/remove (new folder, paste, delete), view switch (icons/list) as a cross-fade, sheets and dialogs, upload card, drag-over highlight, long press on touch, reduced motion respected. |
| 4 | Drag to move or copy between folders and to the sidebar | Finder, iOS Files, Synology, Home io | Drag items onto a folder, a sidebar place or a volume; Alt/Option copies; spring-loaded folders; touch drag with long press. |
| 5 | "Open with" for unknown files | Finder, iOS Files | Server detects the type by content (magic bytes) and the sheet describes it and offers viewer, text editor, installed app, download, link, info. |
| 6 | Text and code preview/editor | Synology, CasaOS, Home io | Read-only preview for text/markdown/code/JSON up to a size, then a simple editor with save. |
| 7 | PDF preview | Finder Quick Look, iOS Files | The browser's PDF viewer in the preview window. |

### P2: power features
| # | Gap | Who has it | Plan |
|---|---|---|---|
| 8 | Recursive search with filters | Finder, Synology, Home io | Server endpoint walking the root with limits; filters by kind, size, date; results view. |
| 9 | Column view and gallery view | Finder | Column view done (parent columns + preview). Gallery for photo folders still open. |
| 10 | Tags / colours and Favourites by file | Finder, iOS Files | Done: colour tags kept with the file (xattr), Tags… dialog, dots in lists, sidebar Tags section. |
| 11 | Recents | Finder, iOS Files | Recently opened and changed files. |
| 12 | Folder upload and resumable uploads | Synology, Home io | Folder upload done (drop and picker). Resuming after a dropped connection (chunked) still open. |
| 13 | Background tasks panel | Synology, Home io | Copy/move/compress/extract run as jobs with progress, cancel, and a tasks list. |
| 14 | Conflict dialog | Finder, Synology | Keep both / replace / skip, apply to all, on paste and upload. |
| 15 | Quick Look (space bar) | Finder | Space opens the preview of the selection; arrows move through it. |
| 16 | Permissions and owner in Get Info | Synology, Finder | Show owner, group, mode; change for a folder. |
| 17 | Folder sizes and disk usage view | Finder (calculate sizes), Synology | Optional folder sizes in list view, cached. |

### P3: later
| # | Gap | Who has it | Plan |
|---|---|---|---|
| 18 | Versions / snapshots | Synology (Btrfs), Finder (Time Machine) | Depends on the backup front. |
| 19 | Other cloud drives (OneDrive, Dropbox, WebDAV, S3) | ZimaOS, CasaOS, Synology | Same rclone path as Google Drive. |
| 20 | Photos timeline and albums | umbrelOS (Immich app), Synology Photos | Apps from the Store; Files keeps the viewer. |
| 21 | Offline files on iPhone | iOS Files | PWA cache of pinned files. |
| 22 | Subtitles and audio track choice in the video player | Plex-like apps | Sidecar .srt/.vtt and track selection. |

## Order of work
1. Shared folders in Files (gap 1).
2. Settings > Files (gap 2).
3. Motion audit (gap 3).
4. Drag to move/copy (gap 4).
5. "Open with" + text and PDF preview (gaps 5–7).
6. P2 in the order listed.

Each item is its own PR, with its section added to `files-app.md`.
