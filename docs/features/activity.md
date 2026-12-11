# Activity timeline (activity)

## Goal
Show the owner every change made in LarOS: who did it, when, from which address and what it
touched. Useful after giving accounts to family members, and to answer "what did I change last
week before this broke?". First half of benchmark item D2 (timeline with Undo); Undo comes later.

## What the owner sees
**Settings > Activity** (admins only): newest first, 50 at a time with **Show Older**. Each row
says the kind of change (Action, Change, Removal), the area in words (Apps, Files, Network...),
what it touched ("immich / restart", "Fotos 2023 / rascunho.jpg") and, on a second line, the user,
how long ago, and the address the request came from.

## Behaviour
- A middleware inside the session check sees every request to `/api/v1`. It records a request
  when it is a write (POST, PUT, PATCH, DELETE), it succeeded (2xx) and its path is not on the
  quiet list. Reads, refused requests (401, 403 for members, 4xx rule errors) and failures are
  not recorded.
- Quiet list (changes of one screen's look or reading state that would bury real changes):
  `/api/v1/desktop` (icon and widget layout), `/api/v1/notifications` (read, dismiss),
  `/api/v1/terminal`, `/api/v1/search`.
- Only the method, the path (without the query string, which may carry secrets; cut at 300
  characters), the status, the user name and the TCP peer address are kept. Request and response
  bodies are never stored.
- The write happens on its own task after the answer, so it never slows a request down and a
  client hanging up cannot lose it. A failed write is logged and the request is unaffected.
- The table keeps the newest 5,000 changes; older ones are deleted in the same transaction as
  each insert.
- Sign-ins are not changes and live in Account > Sessions; blocked sign-ins are notifications.
- The area name comes from the first path segment after `/api/v1/`; the UI translates known
  areas and shows unknown ones as they are, so a new feature appears without extra work.

## API
`GET /api/v1/activity?limit=50&before=<id>` (admins only) answers
`{ "items": [{ "id", "at", "user", "method", "path", "status", "address" }], "next": <id or null> }`.
`limit` is 1–500 (default 100); `before` pages to older entries. Non-numbers answer 400 `invalid`.

## Not yet
- Undo (needs each feature to describe how to reverse its own changes).
- Filters by user or area, and export.
