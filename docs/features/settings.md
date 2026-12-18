# Settings

## Goal
Store on the server the preferences that apply to every device.

## Items
- Server name (1 to 63 characters after trimming surrounding whitespace, no control characters; shown in the menu bar and the page title). Default: `LarOS`.
- Language (`pt-BR` or `en`). Default: `pt-BR`.
- Appearance: theme `light`, `dark` or `auto` (default `auto`); accent color (`blue`, `purple`, `pink`, `red`, `orange`, `yellow`, `green`, `graphite`; default `blue`); reduce transparency (default off); Dock magnification (default on).
- Wallpaper: one of the built-in ones, by id (default `default`), or the one uploaded by the user (JPEG, PNG or WebP, up to 20 MB), served by `GET /api/v1/settings/wallpaper`.
- Wallpaper picker (Settings > Appearance): the built-in list lives in `web/src/shell/common/wallpapers.ts`. Wallpapers come in five categories, each shown as a row that scrolls sideways and snaps to each picture (previous/next buttons for a mouse, a swipe on touch screens and trackpads). **LarOS**: `default`, the day/night dunes, which follow the theme. **Landscapes**: 20 CC0 photos (mountains, lakes, coast, desert, forest, aurora; source and photographer of each in `docs/wallpapers.md`). **Abstract**: LarOS's own art made of gradients and curves (`scripts/wallpapers/generate.py`), each a light and a dark SVG of a few KB that switch with the theme (Appearance choice or the system's). **Earth from orbit** and **Space**: public-domain NASA photos (ISS, Webb, Hubble, Cassini, credited in `CREDITS.md`). Photos ship as 2560 px WebP plus a 480 px thumbnail. Then comes the uploaded image, with a tile to upload or replace it. A tap picks a wallpaper at once; a second tap on the same one within 350 ms (or its expand button, shown on hover, keyboard focus and always on touch screens) opens a full-screen preview: the picture edge to edge as the desktop shows it (the theme's version of a pair), the thumbnail blurred underneath while the full image loads, close, previous/next (arrow keys, buttons, sideways swipe; the order is the picker's) and **Use this**, or **In use** for the current one. The client refuses files over 20 MB before sending; the server checks the type and decodes the whole image. An upload shows at once from the picked file. The last built-in choice is cached on the device (`lar.wallpaper`), so the sign-in screen shows it; an uploaded image needs a session, so the sign-in screen falls back to the default. An unknown id falls back to the default.
- Icon style (Settings > Appearance): the icon pack that draws every icon of the system, on this device only. Hugeicons (default), Lucide, Phosphor, Tabler, Fluent, Material and MingCute, each card showing four icons in its own style. Details in `docs/features/design-system.md`.
- Time zone (IANA name). Default: `UTC`.
- Update channel (`updateChannel`): `stable` or `beta`, default `stable`. The updater follows it (`docs/features/updates.md`).
- Install updates automatically (`autoInstallUpdates`): default off. When on, the updater installs a newer version of the channel between 03:00 and 05:00 local time.

## API
- `GET /api/v1/settings` returns everything; `PATCH /api/v1/settings` changes only the fields sent and returns the full result.
- The wallpaper travels as `{ "kind": "builtin", "id": "dunes" }` or `{ "kind": "custom" }`.
- `PUT /api/v1/settings/wallpaper` takes the raw image in the body, streamed, and selects it right away. It responds with all the settings.
- `GET /api/v1/settings/wallpaper` returns the uploaded image with the correct `Content-Type` and `Cache-Control: no-cache` (the URL never changes). It responds 404 while a built-in wallpaper is selected or if none was uploaded.
- Every route requires a session.

## Rules
- The `PATCH` validates every field before writing. If any of them is wrong, it responds `Invalid` (400) and nothing is written.
- Built-in wallpaper ids are only lowercase letters, digits and inner hyphens, up to 32 characters. The server checks only the format; the list of images belongs to the interface.
- `{ "kind": "custom" }` can only be chosen after some upload; before that it is `Invalid`.
- Everything lives in a key/value (JSON) table `settings_values`, with the default when the key does not exist. A row that cannot be read (edited by hand or from a newer version) counts as the default, with a warning in the log, instead of breaking the read.
- Each `PATCH` writes in a single transaction and only the keys that were sent. Two concurrent `PATCH` requests on different fields do not overwrite each other.

## Time zone
- The name must look like an IANA name: parts made of letters, digits, `_`, `+` or `-`, separated by `/`, no `..`, not starting with `.`, up to 64 characters. This guarantees it never escapes the time zone folder.
- Beyond the format, the time zone must exist on the machine: a TZif file at `/usr/share/zoneinfo/<name>`. `UTC` is always valid, even without that folder. Without the folder, other time zones respond `Unavailable` (503).
- After writing, the server tries to apply the time zone to the system with `timedatectl set-timezone <name>` (10 s limit). If that fails (program missing, no systemd, no permission), the setting stays stored and the failure only goes to the log; the `PATCH` does not fail because of it.
- Time zone changes happen one at a time (write and apply together), so the machine is never in a time zone different from the stored one when two requests arrive together.
- The `PATCH` finishes even if the client disconnects midway, so it never writes without applying.

## Wallpaper upload
- The type is decided by the first bytes (JPEG `FF D8 FF`, PNG `89 50 4E 47 0D 0A 1A 0A`, WebP `RIFF....WEBP`), never by the client's file name or `Content-Type`. Anything else (SVG, GIF, empty) is `Invalid`.
- The body goes straight to disk; only the first chunk stays in memory to check the type.
- Before it replaces the current image, the uploaded file is decoded completely, every pixel, so a truncated or damaged file with a valid signature never becomes the wallpaper. JPEG is decoded in strict mode (zune-jpeg), PNG and WebP with the `image` crate; decoding runs on a blocking thread. A file that does not decode answers 400 `wallpaper_unreadable`; the previous image and selection stay.
- At most 8192 pixels per side (room for 8K screens and 48-megapixel photos). The size is read from the header before any pixel is decoded, and the decoder may allocate at most 8192 × 8192 × 4 bytes (256 MiB); past that the upload answers 400 `wallpaper_too_many_pixels` with `params.max`.
- Above 20 MB: with a declared `Content-Length` larger than the limit, the response is 413 before reading any byte; with no declared size, the upload is cut at the limit and responds `Invalid` (400).
- The file lives at `<LAR_DATA_DIR>/wallpaper/custom`. Each upload writes to a uniquely named temporary file in the same folder and then renames it over the old one in one step. So a failed upload never leaves a half-written file, readers see either the old image or the whole new one, and two concurrent uploads never mix bytes (the last one wins).

## Finding a setting

Search sits above the sidebar and the phone page list. Match the current language’s category,
page and section names, ignoring case and accents. Terms may span the page and section name.
Index only settings the current role can open. Never index filenames, user data, credentials
or API responses. Filtering runs locally without mounting every page. Enter opens the first
result and Escape clears the field. A section result opens its page and focuses the section
once loaded. Conditional sections can be unavailable on this server. In that case the page
stays available. Going back on a phone returns to the results.

Appearance starts with theme and accent. Wallpaper, text and density, icons and desktop
behavior each have a separate view. Keep a compact picker for narrow panes. Search selects
the matching view directly. Switching views changes no preference by itself.
