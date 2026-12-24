# Share links

Public links to one file or one folder of the files root, so someone without a
LarOS account can download it from a browser.

When the new address is visible, browsers with Web Share can open the
device share sheet. The owner chooses the destination. LarOS passes only
the public URL after a click and never includes the password or local path.
Cancelling keeps the address visible. Copy and manual selection remain
available when sharing is absent or fails.

## Goal

The owner picks an item in Files, chooses how long the link lives, whether it
needs a password and how many downloads it allows, and gets a URL to send. The
person who receives it opens a small public page, types the password if there
is one, and downloads. The owner sees every link, its download count, and can
revoke it at any time.

## Concepts

- **Link**: points at a path relative to the files root (never the root
  itself). It remembers whether the target was a file or a folder when created.
- **Token**: 32 random bytes from the OS, written in the URL as base64url
  without padding (43 characters). Only the SHA-256 of the token is stored, so
  the database alone cannot rebuild a URL. The URL is therefore shown **once**,
  in the answer of the create call; the list never contains it.
- **Expiry**: optional, from 1 second up to 365 days after creation.
- **Password**: optional, same rules as account passwords (at least 8
  characters), stored as an Argon2 hash and never returned.
- **Download limit**: optional, 1 to 1,000,000. Every download that sends
  the first byte counts one (decided on the resolved range, so `bytes=-<n>`
  covering the whole file counts too); requests that resume a file (a range
  starting after byte 0) don't count, so video players and resumed downloads are not
  charged several times. For a folder link every file downloaded from it counts.
- **Unlock grant**: after the right password, the browser receives a cookie that
  opens that link (and only that link) for one hour. Grants are random tokens
  stored hashed in the database and deleted with their link.

A link is **active** while it is not expired, not revoked (deleted) and, when it
has a limit, has fewer downloads than the limit.

## Public URLs

- Web page (built by the Files UI, served by the SPA fallback): `/s/{token}`.
- API (this feature): everything under **`/api/public/share/{token}`**. The
  prefix sits outside `/api/v1`, so `/api/v1` stays fully protected by the
  session guard; the public routes are registered next to `/api/v1/auth`. The
  app gateway passes requests for LarOS's own host name through, so these paths
  are reachable on the main host (and only there).

Every public answer carries `Cache-Control: no-store`, `Referrer-Policy:
no-referrer` (the token is in the URL and must not leak through `Referer`),
`X-Content-Type-Options: nosniff` and `X-Robots-Tag: noindex, nofollow`.

### No oracle

An unknown, malformed, expired, revoked or used-up token always gets the same
answer: `404 {"error":"share link not found","code":"not_found"}`.

## API for the owner (session required)

### `GET /api/v1/share-links`

Newest first.

```json
[{
  "id": 3,
  "path": "Photos/2024/beach.jpg",
  "name": "beach.jpg",
  "isFolder": false,
  "createdAt": "2026-12-10T21:00:00Z",
  "expiresAt": "2026-12-17T21:00:00Z",   // or null: never
  "maxDownloads": 10,                    // or null: unlimited
  "downloads": 2,
  "hasPassword": true,
  "active": true
}]
```

### `POST /api/v1/share-links`

```json
{ "path": "Photos/2024", "expiresInSeconds": 604800, "password": "optional", "maxDownloads": 10 }
```

`expiresInSeconds`, `password` and `maxDownloads` may be left out or `null`.
Answers `201` with the link and its secret:

```json
{ "link": { ...as in the list... }, "token": "<43 chars>", "urlPath": "/s/<token>" }
```

Errors: `400 invalid` (root path, bad expiry, bad limit, short password, `..`),
`404 not_found` (no such item), `403 forbidden` (a symlink out of the root).

### `DELETE /api/v1/share-links/{id}`

Revokes the link at once: `204`, or `404` for an unknown id. Unlock grants go
with it.

## Public API (no session)

### `GET /api/public/share/{token}`

```json
{
  "locked": false,
  "expiresAt": "2026-12-17T21:00:00Z",
  "item": { "name": "2024", "isFolder": true, "sizeBytes": 4096, "modified": "..." }
}
```

While the link has a password and the browser has no grant for it, `locked` is
`true` and `item` is `null`: nothing about the target is revealed before the
password.

### `POST /api/public/share/{token}/unlock`

Body `{ "password": "..." }`. On success `204` with
`Set-Cookie: lar_share_unlock=<grant>; HttpOnly; SameSite=Strict; Path=/api/public/share/<token>; Max-Age=3600`
(plus `Secure` over HTTPS). Wrong password: `401 unauthorized`. A link without
a password: `409 conflict`. At most 5 wrong attempts per link and client network (one IPv4 address or IPv6 /64)
in 15 minutes, then `429 rate_limited` (even for the right password) until the
window passes; other addresses and other links are not affected.

### `GET /api/public/share/{token}/list?path=<sub>`

Only for folder links. `path` is relative to the shared folder (empty = the
folder itself). Answers `{ "path": "sub", "entries": [EntryDto...] }`, folders
first, entry paths relative to the shared folder. A locked link gives `401`.
A file link gives `400`.

### `GET /api/public/share/{token}/download[?path=<sub/file>]`

File link: no `path`. Folder link: `path` names a file inside the folder.
Streams the file with single-range support (`Range: bytes=...`, `206`, `416`),
`Content-Disposition: attachment`, `nosniff`, `no-store`, `no-referrer` and a
sandbox CSP. A locked link gives `401`; a used-up link `404`. `HEAD` is
refused with `405`: answering it would run the download and use one up.

## Rules and edge cases

- The path given at creation is checked like every files path: relative, no
  `.`/`..`, no NUL, and its real location (after symlinks) must be inside the
  files root. A folder whose real location is the files root itself (a symlink
  to it) is refused with `403`, both at creation and when serving.
- Paths inside a shared folder are resolved against the **shared folder**, not
  the files root: a symlink inside the folder that points elsewhere in the files
  root is refused with `403`, so a folder link never exposes more than the folder.
- The download counter is raised by one SQL statement
  (`UPDATE ... WHERE downloads < max_downloads ... RETURNING`), so many
  downloads at the same moment can never go past the limit. The file is opened
  before counting, so a missing file never uses up a download.
- If the item is moved or deleted after the link was made, the link answers
  the same `404` as an unknown token (the item's path is never in the answer); the owner sees it still listed and can revoke it.
- Unlock grants expire after one hour; expired grants are removed whenever a new
  one is created.
- Rate limiting is in memory, per process: a restart forgets failed attempts
  (the same shortcut as the sign-in limiter).
- Zip download of a whole folder is not offered: it would need a zip writer
  crate and streaming compression on the Pi. People download file by file from
  the folder listing. Revisit if the Files UI needs it.
