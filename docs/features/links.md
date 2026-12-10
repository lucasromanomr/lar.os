# Link shortcuts

## Goal
Put the web pages someone opens often next to the apps: the router, a printer, a service on another machine, a dashboard. One click opens the page in a new tab. The list lives on the server, so every browser and device sees the same links.

## Behaviour
- **Desktop**: a column of tiles under the server pill, like icons on a Mac desktop. It fills downwards and wraps into a new column when it reaches the Dock; when the columns reach the other side of the screen they scroll sideways. Each tile shows a globe on a colour picked from the host, so two links to one site share a colour. The name is under the tile and the host appears on hover.
- **iPhone and iPad**: the links follow the apps on the home screen in the same grid.
- **Open**: a click (or tap) opens the address in a new tab, without giving the page access back to LarOS (`noopener noreferrer`).
- **Add**: the last tile on the desktop ("Add link"), or "Add link" in the account menu of the home screen. Each link has a name and an address. An address typed without a scheme, such as `router.local`, `localhost:3000` or `192.168.1.1:8080`, gets `https://` in front.
- **Edit and remove**: right-click on the desktop or a long press on the home screen opens Open, Edit and Remove.
- Signing out forgets the list in the page. The next account loads its own.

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
