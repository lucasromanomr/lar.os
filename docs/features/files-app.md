# Files app

LarOS's own description. The visual reference is the macOS Finder and the Home io 2.0 Files app as changed by our PRs; no code, CSS, icons or text come from there. The app uses the API in [`files.md`](files.md) and the design system ([`design-system.md`](design-system.md)).

## Goal
Browse, upload, download and organise the server's files from the browser, on desktop (a window) and on iPhone/iPad (full screen), feeling like a native file manager.

## Screen layout
- **Sidebar** (`SplitView` + `Sidebar`):
  - Favorites: pinned folders kept on the server (`GET/PUT /api/v1/files/sidebar`, shared by every device). Until the person changes them they are **Home** (the files root), **Documents**, **Downloads** and **Media**. "Add to Sidebar" on a folder pins it; each pinned folder's menu has Move Up, Move Down, Remove from Sidebar and Restore Default Sidebar. A change shows at once and goes back with a notice if the server refuses it.
  - **Locations**: USB drives and network shares from `GET /api/v1/volumes` (see `volumes.md`), refreshed every 15 seconds so a drive that was just plugged in shows up. USB drives get an orange icon and SMB/NFS shares a teal one; a share that is not mounted is greyed out with "Not mounted" and cannot be opened. The group always ends with **Connect to Server…**.
  - **Trash**.
  - At the bottom, disk usage: the biggest disk the system metrics report, with a bar and "x free of y". Known shortcut: the client does not know which disk holds the files root, so it shows the biggest one.
- **Collapsing the sidebar**: in a wide window the button at the top of the sidebar hides it and a toolbar button brings it back; the choice is remembered per device (`useSidebarOpen("files")`). A narrow window shows the sidebar as a floating panel that always starts closed.
- **Toolbar**: back and forward, the folder name (its menu jumps to any enclosing folder), search in the folder, view mode (icons or list), sort, new folder and upload.
- **Content**: an icon grid (images show a thumbnail) or a list with Name, Date Modified, Size and Kind columns. Clicking a column header sorts by it; clicking again flips the direction. By default folders come before files in either direction.

## Navigation
- History is a stack with a cursor: opening a folder drops the "forward" part; back and forward move along the stack.
- Desktop: click selects, double click (or Enter) opens. Touch: a tap opens, a long press opens the menu.
- Opening a folder enters it; opening an image shows the preview; opening any other file downloads it.
- A favourite folder that does not exist yet shows a notice with a **Create Folder** button.

## Selection and keyboard
- Click selects one item; Cmd/Ctrl + click adds or removes; clicking empty space clears.
- Enter on the focused item or Cmd/Ctrl + Down opens, Delete or Cmd/Ctrl + Backspace moves to the Trash, Cmd/Ctrl + Up goes to the enclosing folder, Cmd/Ctrl + [ and ] go back and forward.

## Context menus
- On an item: Open, Download (files only), Get Info, Rename / Duplicate, Compress, Extract Here (zip, tar, tar.gz) / Copy, Cut, Paste into Folder (folders, when something was copied) / Share Link, Share on Network and Add to Sidebar (folders) / Move to Trash. With a larger selection the group actions (Download, Duplicate, Compress, Copy, Cut, Move to Trash) apply to all of it and single-item ones are left out.
- On empty space: Paste (when something was copied), New Folder, Upload Files, Upload Folder, Refresh.
- The clipboard is shared by every Files window of the tab. Pasting cut items moves them (items already in the folder stay), copied items are copied with a free "copy" name; a folder is never pasted into itself. Steps run one at a time and the toolbar subtitle names the running one ("Compressing…").
- Shortcuts: Cmd/Ctrl + C, X, V, D (duplicate) and I (Get Info); menus show them as ⌘ on Apple devices and Ctrl elsewhere.
- **Get Info**: kind, size (a folder's size and item count come from `GET /files/info`), where and modified date.
- **Share on Network…**: creates an SMB share of the folder (name, read only, anyone on the network or only the signed-in user), or, when it is shared, shows its `smb://` and Windows addresses and Stop Sharing. Explains when Samba is not available.

## Connect to Server
- Protocol (SMB or NFS), server address (a pasted `smb://host/share` or `nfs://host/path` is split into its parts), **Find Shares** (lists the host's shares as suggestions), shared folder, user and password (SMB; empty user = guest) and the name under Volumes (defaults to the share's name).
- Connecting saves and mounts through `POST /api/v1/remote-mounts`. If the mount fails, the saved entry is removed again so a corrected try can reuse the name, and the dialog says why (wrong details, or `cifs-utils` / `nfs-common` missing).
- In the Trash: Put Back and Delete Immediately (with confirmation); Empty Trash in the toolbar.

## New folder and rename
- A dialog with the name prefilled ("untitled folder" or the current name, with the extension left out of the selection).
- The name is checked like the server does: not empty, no `/`, not `.` or `..`, at most 255 bytes. The button stays disabled while the name is invalid or unchanged.
- If the name is taken, the server's answer shows inside the dialog.

## Upload
- Dragging files from the computer over the content shows a "Drop to upload" frame. Dropped folders upload whole: their folder tree is created first (merging into folders that already exist, empty ones included), then the files queue as usual, each into its own folder. **Upload Folder…** does the same through the system folder picker (browsers leave empty folders out there). A folder with more than 10,000 items is refused with a notice.
- The Upload button opens the system file picker (several files at once).
- Each file becomes a task with a progress bar in a card in the corner, sent one at a time in order. A task can be cancelled.
- If the name already exists, the task stops and asks **Replace** or **Skip**.
- Files of 32 MB or more go in 8 MB parts. When the connection drops, the row says "Connection lost. Trying again…" and the app waits (1 s, 2 s, 4 s … up to 30 s, eight tries), asks the server how much it kept and continues from there. Cancelling, or giving up, deletes the half-sent bytes on the server.
- When an upload into the open folder finishes, the folder reloads. A batch that ended without problems clears itself after a few seconds.

## Image preview
- Images (jpg, jpeg, png, gif, webp, avif, bmp, svg) open in a dark layer over everything, with the name, the position ("2 of 6"), previous/next arrows over the images of the same folder, Download and Close. Esc closes; the arrow keys move.
- The image comes from `download?inline=1`, which the server already sends with `Content-Security-Policy: sandbox`.
- Grid thumbnails load the original file, so images over 8 MB show the kind icon instead (shortcut until the server makes thumbnails).
- PDFs show their first page in the grid, drawn by the server ([pdf-thumbnails.md](pdf-thumbnails.md)). Any error keeps the kind icon.

## Audio
- Audio files (mp3, flac, wav, ogg, m4a, aac, opus) open in the shell's audio player, with the folder's other audio files queued after them. Music keeps playing when the Files window closes; see [audio-player.md](audio-player.md).
- Photos open in a full-window viewer (double-click or pinch to zoom). Videos open in a player with the folder's other videos beside it (below on phones); the next one starts when one ends. Videos the browser cannot play are converted by the server while they play, on the GPU when there is one; see [video-conversion.md](video-conversion.md).

## Recents

- **Recents**, first under Favorites, lists the files opened on this device, newest first (up to 40). Each signed-in username has its own list in this browser. Folders are never recorded. Old shared history has no known owner and is never displayed or imported.
- Opening Recents lists each file's folder once to get fresh details; files that were moved, renamed or deleted drop out.
- It can be filtered with the search field and sorted like a folder; until a sort is picked it keeps the opening order. There is no New Folder or Upload there. The background menu and Settings > Files both offer **Clear Recents**, which leaves the files intact.
- Turning **Show Recents** off hides the shortcut, removes Recents from open windows and their navigation history, and stops recording new files. Existing history stays available when turned back on unless explicitly cleared.

## Search

- Typing in the search field filters the open folder at once. With **Subfolders Too** (the default) the server also searches every folder below it, a quarter of a second after typing stops; its results then replace the filtered folder.
- Case and accents are ignored ("relatorio" finds "Relatório"). Hidden items (names starting with `.`) are skipped and links are listed but never followed.
- While searching subfolders a bar under the field offers Kind (folders, pictures, videos, music, documents, archives), Size (over 10 MB, 100 MB, 1 GB) and Modified (last 24 hours, 7 days, 30 days, year), plus Clear Filters. The filters stay when moving to another folder; the text does not. On narrow screens the bar scrolls sideways.
- Results show as a list, nearest folders first, each row naming the folder it sits in. Everything the menus do works on results, and changes reload them.
- The server stops at 500 results, 300k items visited or 8 seconds and says so ("Type more to narrow the search").

## Open With

- Double-clicking a file that Files has no viewer for (by its name) opens the **Open With** sheet instead of downloading it. Every file also has **Open With…** in its menu.
- The sheet asks the server what the file really holds: `GET /api/v1/files/identify?path=` reads the first 8 KB and matches known signatures (magic bytes, via the `infer` crate). Bytes with no signature are called text when they are valid UTF-8 without control characters, otherwise unknown data.
- The sheet shows the kind and MIME type; when the name's extension disagrees with the content it says what the file looks like (".png", for a picture named `scan`).
- It offers the viewers that fit the content (picture, video, audio, text), then Download, Share link and Get Info. With no viewer, Download is the primary button.
- Text files (by name, or by content through the sheet) open in the text editor (below).

## Text editor

- Text and code files open in a full-window editor (CodeMirror 6, MIT, loaded only the first time a text file opens). Highlighting follows the file name: JavaScript/TypeScript, JSON, Markdown, HTML, CSS, Python, Rust, SQL, XML, YAML, shell, TOML, Dockerfile, INI/properties and nginx; anything else is plain text. Colours come from the `--syntax-*` tokens, so light and dark themes both work.
- The bar shows the language, "Edited" while there are unsaved changes, a line-wrap toggle, Download and **Save** (also ⌘S / Ctrl+S). Line numbers, folding, undo history and find/replace (⌘F) are built in.
- Files up to 5 MB open for editing; bigger ones and files that are not valid UTF-8 show a message with Download instead.
- Saving uses `PUT /api/v1/files/text?path=&expected=<time>`: the server writes only if the file's modified time is still the one the editor read (sent by downloads as `x-lar-modified`). If someone changed it meanwhile, a dialog offers **Reload** (lose mine) or **Keep mine** (save with `overwrite=1`). The write is atomic and keeps the file's owner and permissions, so a script stays executable.
- Closing with unsaved changes asks first (Discard or Cancel).
- The folder background menu has **New Text File**: it asks for a name ("untitled.txt"), creates the empty file (`PUT /files/text` without `expected` refuses to replace an existing one) and opens it in the editor.

## PDF

- PDFs open in a full-screen reader inside Files (also from "Open With" when the content is a PDF whatever the name). It uses pdf.js (Apache-2.0), loaded only the first time a PDF opens, so the rest of the app stays small.
- Pages sit in one scrolling column that fits the width, up to 1.5× the page size on wide screens. Each page is drawn on a canvas only while it is near the view; pdf.js reads the file with byte ranges and does not fetch the rest in the background, so a 500-page PDF opens as fast as a short one.
- The bar shows "page n of N" for the page at the middle of the view (the last page once the end is reached), zoom out/in in steps (also `-` and `+`), and Download. Escape closes it.
- Canvases are drawn at the screen's pixel ratio, capped at 16 MP per page so a big zoom can't exhaust memory on a phone.
- Not yet: selecting text, search inside the PDF, page thumbnails.

## Shared folders
- A folder shared on the network gets a blue network badge on its icon; anything with an active public link gets an indigo link badge (both can show). In the list view the badges follow the name.
- The sidebar's **Shared** section lists every network share by its share name (opening it goes to the folder) and the **Shared Links** view. A share's menu has **Stop Sharing on Network**.
- Get Info has a Sharing row: "Network (name)", the number of public links, or "Not shared".
- A shared folder's menu also has **Stop Sharing on Network**; the folder and its files stay.
- Shares and links are loaded once per tab and again whenever a sharing sheet closes. When Samba is missing or a list fails, nothing is marked.

## Settings > Files
Browser preferences are scoped to the signed-in username. The previous device defaults in `lar.files` still apply until the first change. Unreadable settings fall back to defaults. When storage is blocked, choices still work for this visit.
- Open folders as icons, list or columns (default icons). A view chosen in a window wins for that window.
- Choose a default field (name, date, size or kind) and direction (initially name ascending). An explicit sort in Files overrides both for that location across visits and windows. Each folder path, each tag colour, Recents and subfolder search results under each path have separate choices. Search text is never stored. Parent columns follow their own folder's order.
- The sort menu can restore the default at just this location, or newest opened first for Recents. Only the 100 most recently changed overrides are kept. Renamed or moved folders use the preference for their new path.
- Keep folders on top (default on).
- Show hidden files: names starting with a dot (default off; the count in the toolbar follows).
- Show thumbnails in the icon view (default on; off saves the server's CPU).
- Ask before moving to Trash (default off: the Trash can restore), with "Move “name” to the Trash?".
- Video player: what ← and → do (change video, the default, or skip; Shift + arrow does the other), how far a skip goes (5, 10, 15 or 30 s, default 10), the speed videos start at (0.5× to 2×, default 1×), remember the volume and mute between videos and visits (default on, stored in `lar.files.volume`) and play the next video automatically (default on).
- Video conversion (read-only): what the server decodes and encodes converted videos on, from `GET /api/v1/media/acceleration`.

## Video player shortcuts
The player handles these itself, also while the `<video>` has focus, so they work the same in every browser. Keys typed in the seek bar of a converted video, and Space or Enter on a button, keep their own meaning; shortcuts with Ctrl, Alt or ⌘ are left alone.
- ← → change video or skip (see Settings), Shift + ← → the other one.
- J and L skip back and forward; N and P go to the next and previous video.
- Space or K play and pause; ↑ ↓ change the volume by 10%; M mutes; F toggles full screen.
- < and > (Shift + , and .) step the speed through 0.5×, 0.75×, 1×, 1.25×, 1.5×, 1.75× and 2× for the rest of that player session.
- Each shortcut flashes a short note over the video ("+10 s", "Volume 60%", "Speed 1.5×").
- On a converted video a skip asks the server for a new stream at that second.

## Motion
Built on the design system's motion tokens, so Settings > Appearance > Animations and the system's reduce-motion setting calm all of it.
- Folders settle in when opened; icons and list rows appear one after another (capped, so big folders don't wait).
- Tiles and rows fade their hover and selection colours; a press sinks a tile slightly; a selected icon lifts a little.
- Thumbnails fade in once they arrive instead of popping in half drawn.
- Items moved to the Trash shrink away (icons) or slide out (list) while the server moves them; a failure brings them back.
- The drop zone springs in and its arrow bobs while files hover; upload and import panels rise into the corner; upload rows settle in.
- Shared badges pop in; the playlist rows press like buttons.

## Column view
- A third view, **Columns**, next to Icons and List (toolbar, the "more" menu and Settings > Files). It shows the folders above the open one (up to six), each with the way down highlighted, then the open folder, then a preview of the selected file (large icon or thumbnail, kind, size, date).
- One click on a folder opens it in the next column; Cmd/Ctrl/Shift-click selects it instead. Clicking an item in a parent column opens that folder (or the folder itself for a file). The strip scrolls to the newest column.
- Phone-sized windows (under 640 px), Recents and tag views show the list instead; the choice is kept for wider windows.
- Parent columns keep their last answer per folder so they draw at once while the fresh list loads.

## Tags
- **Tags…** in the item menu opens a row of seven colours; clicking one switches it on or off for every selected item at once (a dash shows a colour only some of them have). Changes save immediately and roll back with a notice if the server refuses.
- Tagged items show small overlapping colour dots after their name, in the grid and in the list.
- The sidebar **Tags** section lists the colours; picking one shows every item with that colour below the root, with the folder each one is in.

## Drag and drop inside Files
- Any item can be dragged; dragging a selected item drags the whole selection.
- Folders in the grid or list, sidebar favourites and network shares accept the drop: it moves the items there, or copies them when Option/Alt (or Ctrl) is held, as in Finder. The target highlights while hovered and the cursor shows copy or move.
- Dropping on **Trash** in the sidebar moves the items to the Trash.
- A folder never accepts itself, its own items (nothing would change) or a folder dropped into its own subfolder.
- Steps run one by one; the first failure shows as a notice and the open folder refreshes.
- Files dragged in from the computer still upload; drags from Files carry their own type, so the upload zone ignores them.

## Share links
The backend is described in `share-links.md`; this is the screen side.

- **Share Link…** in the menu of a single file or folder opens a dialog: expiry (1 day, 7 days, 30 days or never; 7 days by default), an optional password (at least 8 characters) and an optional download limit (1 to 1,000,000). The Create button stays disabled while an option is invalid, and the problem shows under its field.
- After creating, the dialog shows the full address with **Copy**. It says the address appears only now, because the server keeps only a hash of the token. When the clipboard is not available (plain HTTP on some browsers) it asks to copy from the field by hand.
- **Shared Links** in the sidebar lists every link: name, path, expiry, downloads used ("3 of 10"), a lock when it has a password, an Active/Inactive badge (expired or used up) and **Revoke**, which asks first.

### Public page `/s/<token>`
- The page opens without signing in and without the desktop: a single card over the wallpaper. `main.tsx` picks it when the path is `/s/` plus a base64url token; anything else loads the normal app.
- A link with a password shows a password field first. A wrong password says so; after five wrong tries the server refuses for 15 minutes and the page says to wait. The right password gives the browser a cookie for that link only, and the page reloads the item.
- A file shows its icon, kind, size and date and one **Download** button. A folder shows breadcrumbs and its items; folders open in place and each file has its own download button.
- An unknown, revoked, expired or used-up link shows the same "not available" message, so a visitor cannot tell which.
- The expiry date ("Available until ...") is shown when the link has one.
## Import photos
The backend is described in `imports.md`; this is the screen side.

- In a mounted volume or any folder inside one (`Volumes/<name>/...`), the toolbar shows an **Import Photos…** button, also in the folder's context menu and in the "more" menu on narrow windows. Other folders don't offer it.
- The dialog asks where to import (one of the sidebar favourites, Media by default), which files (photos and videos, or everything), copy or move (with a note that a source file goes away only after its copy is complete), whether to sort into year/month folders and whether to skip files already imported. Both switches start on.
- Server refusals become sentences: destination inside the source, destination missing, too many imports waiting.
- Started and still-running imports appear in a card in the bottom-right corner, above the uploads card: "Camera → Media", a progress bar by bytes, bytes done and the file being copied, "40 of 120 files · 3 skipped · 1 failed", a collapsible list of problems and a Cancel button. Finished ones show the outcome until **Clear**.
- Progress comes from the job's SSE stream. When the stream breaks before the end, the app reads the job again after two seconds and follows it again if it is still open. When an import ends, the folder on screen reloads if it is the destination.
- Imports still running when the app opens are picked up from `GET /api/v1/imports`.

## Cloud (Google Drive)
The backend and the reasons behind the sign-in are in `cloud-drives.md`; this is the screen side.

- **Cloud** in the sidebar lists the Google Drive accounts: name, a state badge (not connected, connected, mounting, mounted, error, missing software) and a line saying what to do (access removed at Google → sign in again; mount failed; which packages are missing). rclone's own error text is never shown. A mounted drive opens its folder under `Volumes/` when tapped; it also appears under Locations like any volume. While a drive is mounting the list refreshes every 3 seconds.
- Each drive has a menu: Open, Mount, Unmount, Sign In Again…, Remove (with confirmation). A busy unmount or removal says the drive is in use.
- When the server lacks `rclone` or `fuse3`, a banner names them with the install command.
- **Connect Google Drive** is a dialog in two steps:
  1. Folder name (default "Google Drive") and the client ID and secret of the person's own "Desktop app" OAuth client, checked like the server does (letters, digits, `.`, `_`, `-`). A collapsible "How to create the client" lists the console steps in our own words, with links to the console and rclone's guide.
  2. Sign in: a link opens Google's page in a new tab; the steps explain that the tab ends on a page that does not load and that its whole address must be copied back. The pasted text gets a light local check (loopback host and a `code`) before sending; the server does the real check. A second tab of the step switches to pasting a token from `rclone authorize`, showing the command. **Start Sign-in Again** asks the server for a fresh link (expired or replaced sign-in).
  On success the dialog says the drive is under Locations, or that it is connected but not opened yet.
- **Sign In Again…** on an existing drive asks the server for a new sign-in first and opens the dialog at step 2.

## iPhone and iPad
- Below 640 px of app width the sidebar floats over the content; it opens from the toolbar button and closes when a place is picked or when tapping outside.
- Below 720 px of content width the toolbar folds New Folder, view and sort into a "more" menu, hides Forward and moves search to its own row.
- Below 640 px of content width the list keeps only the name, with date and size on a second line, and the grid uses smaller cells.
- Touch targets are at least 44 px; nothing depends on hovering.

## Errors
- Failed listing: a message with **Try again**.
- Failed action: a short notice over the top of the content that goes away by itself. Server error text is never shown; known codes become sentences.

## Out of scope (next steps)
- Renaming a cloud drive or switching it to read-only from the screen (the API has `PATCH`); forced unmount.
- Copying a link's address again later (the server does not keep it); showing a QR code.
- Picking any folder as an import destination (only the favourites for now) and a full import history view.
- Drag to reorder the sidebar, touch drag on iPhone/iPad, column view.
- See [files-roadmap.md](files-roadmap.md) for the full gap list and order of work.
