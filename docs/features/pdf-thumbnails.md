# Thumbnails (PDF, photos and videos)

Files shows a picture of the first page for PDF documents in the icon grid, instead of the generic document icon, so a folder of invoices or manuals can be scanned by eye.

## API

`GET /api/v1/files/thumbnail?path=<file>` (signed in) answers `200` with a PNG of the first page, at most 256 pixels on its longer side, and `Cache-Control: private, max-age=86400`.

| Case | Answer |
|---|---|
| Not a `.pdf` name (any letter case) | `400 invalid` |
| Missing file, folder, or a path outside the root | `404` / `400` / `403`, like downloads |
| PDF larger than 64 MB | `400 invalid` (the client keeps the icon) |
| Damaged PDF, or the page cannot be drawn | `400 invalid` |
| `pdftoppm` (Poppler) not installed | `503 unavailable` |

## Rendering

- The first page is drawn by the external program `pdftoppm` from Poppler, run as a separate process with separate arguments (never through a shell). Poppler is GPL, which is fine because it is never linked: LarOS only starts the program.
- The PDF is opened by LarOS and fed to `pdftoppm` through its standard input. When LarOS runs as root, the program runs as the unprivileged user `nobody` (uid and gid 65534): a malicious PDF that exploits the parser gets no access to the disk.
- At most two drawings run at the same time, so a folder with hundreds of PDFs does not take over a Raspberry Pi. Each drawing has 20 seconds; after that the process is killed and the request fails.
- The output read from the program is capped at 4 MB.

## Cache

- Each thumbnail is stored as `<LAR_DATA_DIR>/thumbnails/<key>.png`, where the key is a SHA-256 of the file's real path, size and modification time. Editing, replacing or renaming the file gives a new key, so a stale picture is never shown.
- The cache is written atomically (temporary file, then rename).
- Shortcut: old entries are not deleted yet. Each one is a few kilobytes; a clean-up of entries not read for a while can come later.

## Web

- The grid view of Files asks for thumbnails only for PDFs and only once the item is visible (`loading="lazy"`). On any error the kind icon stays.
- The list view keeps the small icons.

## Install

Raspberry Pi OS and Debian: `apt install poppler-utils`. Without it the endpoint answers `503` and the grid keeps the document icon.

## Photos and videos

The same endpoint draws photos and videos too (`ThumbnailSource` picks by extension), answering a JPEG (`Content-Type: image/jpeg`) at most 256 pixels on its longer side.

- Photos: avif, bmp, gif, heic, heif, jpeg, jpg, png, tif, tiff, webp (HEIC from iPhones included, which browsers cannot show by themselves). Pictures over 200 MB keep their icon.
- Videos: 3gp, avi, flv, m2ts, m4v, mkv, mov, mp4, mpeg, mpg, mts, webm, wmv (not `.ts`, which is usually TypeScript). The frame is taken one second in (skips black intros); a video shorter than that uses its first frame.
- Drawn by the external program `ffmpeg` (LGPL/GPL builds are fine: it is only started, never linked), run as `nobody` like `pdftoppm`. LarOS opens the file and hands it to `ffmpeg` as standard input through FFmpeg's seekable `fd:` input (FFmpeg 6 or newer; older versions fail and the icon stays). Two drawings at a time, 30 seconds each, output capped at 2 MB.
- Cached next to the PDF pictures as `<key>.jpg`. Decoding one frame is cheap on the CPU, so thumbnails do not use the GPU; hardware acceleration is for video playback.
- The web grid asks for these thumbnails instead of loading the original photo, and shows a small play badge on video frames. SVGs under 1 MB still load as they are, since the browser draws them.
- `ffmpeg` missing: `503 unavailable`, the icon stays.
