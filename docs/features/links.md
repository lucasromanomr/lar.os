# Link shortcuts

## Goal
Put the web pages someone opens often next to the apps: the router, a printer, a service on another machine, a dashboard. One click opens the page in the selected mode (a new tab by default). The list lives on the server, so every browser and device sees the same links.

## Behaviour
- **Desktop**: a column of tiles under the server pill, like icons on a Mac desktop. It fills downwards and wraps into a new column when it reaches the Dock; when the columns reach the other side of the screen they scroll sideways. Each tile shows a globe on a colour picked from the host, so two links to one site share a colour. The name is under the tile and the host appears on hover.
- **iPhone and iPad**: the links follow the apps on the home screen in the same grid.
- **Open**: a click (or tap) uses the selected mode in [Windows for shortcuts](shortcut-windows.md), without giving the page access back to LarOS (`noopener noreferrer`).
- **Add**: the last tile on the desktop ("Add link"), or "Add link" in the account menu of the home screen. Each link has a name and an address. An address typed without a scheme, such as `router.local`, `localhost:3000` or `192.168.1.1:8080`, gets `https://` in front.
- **Copy address** appears in the shortcut menu on right-click or long press. Copy the address the shortcut opens on this device, including the path, query and fragment. Show a confirmation without the URL. If the clipboard is unavailable, show a read-only field for manual copying.
- **Edit and remove** share the same menu. Confirm removal by name. A failed request leaves the shortcut in place and offers another attempt. Only remove the shortcut from the account, leaving any installed app and its files intact.
- Signing out forgets the list in the page. The next account loads its own.

## Opening from any address
LarOS is reached through many addresses: the LAN IP (`192.168.8.181`), `<hostname>.local`, the Tailscale IP (`100.x`), the Tailscale MagicDNS name (`<machine>.<tailnet>.ts.net`) or any other name. A link saved with one of them (typed by hand, or imported from the previous installation with the LAN IP) only works where that address does.

**Decision**: never open a stored address of this server as is; open it through the address the browser is using right now.
- The web UI reads this server's own names and addresses once per session from `GET /api/v1/system/addresses` (host name, `<hostname>.local`, the MagicDNS name while Tailscale is connected, and every interface IP except loopback).
- When a link's host is one of them (case-insensitive, IPv6 in brackets, a trailing dot ignored), or `localhost` / a loopback IP saved by mistake, only the host is replaced by `location.hostname`; scheme, port, path, query and fragment stay as saved. Anything else (the router `192.168.8.1`, an outside site) opens exactly as saved.
- The rewrite happens when the tile is drawn and opened (`resolveServerUrl` in `web/src/lib/serverUrl/`); the stored link never changes. So the server stores links as typed, and the migration from the previous installation will keep them as they are too: nothing on the server rewrites addresses.
- Before the list arrives (the first moments after sign-in), only `localhost` and loopback hosts are rewritten.

**IP or host name?** Both work, because LarOS reuses whatever the browser used: someone on the LAN keeps the LAN IP or `.local`, someone on the tailnet gets the Tailscale IP or the MagicDNS name. Over Tailscale the MagicDNS name is the nicer choice to bookmark: it reads well, works with the Tailscale HTTPS certificate and stays the same if the machine's Tailscale IP ever changes.

## Rules (server)
- Name: 1 to 40 characters, trimmed, no control characters.
- Address: `http://` or `https://` only, so a link can never run script (`javascript:`) or reach local files (`file:`). The scheme is stored in lower case. No spaces or control characters, at most 2048 bytes, a valid host is required (a name, an IPv4 address or an IPv6 address in brackets), an optional port must be a number from 1 to 65535, and a user name or password in the address (`user:pass@host`) is refused, because it would be stored in clear text and is a common way to disguise a destination.
- At most 60 links. Adding the 61st answers `409 conflict`.
- Links keep the order they were added in. Editing keeps a link in its place.

## API
| Method | Path | Answer |
|---|---|---|
| `GET` | `/api/v1/links` | Every link, oldest first |
| `POST` | `/api/v1/links` | `201` with the new link; `400 invalid`; `409 conflict` when full |
| `PUT` | `/api/v1/links/{id}` | The changed link; `400`; `404` |
| `DELETE` | `/api/v1/links/{id}` | `204`; `404` |

The body of `POST` and `PUT` is `{ "title", "url" }`. A link is `{ id, title, url, createdAt }`. Everything needs a session.

## Edge cases
- Two adds racing when 59 links are saved can end at 61. The cap is for tidiness, so this is accepted.
- The interface shows its own text for `invalid` and `conflict` and never the server's English message.
- Icons are not fetched from the linked site: no request leaves the browser until the user opens a link.
- The list belongs to the signed-in session: signing out, or a session that expires, empties it, and answers to requests made before that are dropped. Changes wait for the first load, so a load that finishes late cannot hide a link just added.

## Link pictures

- Each link chooses what its tile shows: the **site icon** (default), an **image** at another address, or a plain **colour** tile with a globe (the colour comes from the host).
- The server fetches the picture, because the browser often can't: the site may be on the home network behind a self-signed certificate, or only plain HTTP while LarOS is on HTTPS.
  - Site icon: the page's HTML is read (first 512 KB) for `<link rel="apple-touch-icon">` or the largest `<link rel="icon">`; without one, `/favicon.ico`.
  - Limits: 6 s per request, 4 redirects, http/https only, at most 256 KB per picture. Certificates are not checked; a spoofed answer could only show a wrong picture.
  - The format is told from the bytes (PNG, JPEG, GIF, WebP, ICO, SVG); anything else is refused.
- `GET /api/v1/links/{id}/icon` serves it with `Cache-Control: private, max-age=86400`, `nosniff` and a sandbox CSP (an SVG opened on its own runs nothing). `404` for a colour tile or a site with no icon, `503` when it can't be reached; the tile then shows the colour tile. The interface adds a version (`?v=`) built from the address and choice, so a change shows at once.
- `GET /api/v1/links/icon-preview?url=&icon=&iconUrl=` serves the picture a link would get, for the live preview in the edit dialog (asked once typing pauses for half a second).
- Saved as `icon_kind` (`favicon`, `glyph`, `image`) and `icon_url` in `links_entries`. Old links default to the site icon. Nothing is cached on the server.
