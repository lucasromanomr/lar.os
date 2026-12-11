# App access for members

## Goal
An administrator chooses which installed apps each member (see `users.md`) may use. A
member sees and opens only those; everything else stays hidden from them.

## Behaviour
- Settings › Users › a member's menu › **Apps…** lists the installed apps with a switch each.
  Saving replaces that member's list.
- A new member has no apps. A newly installed app is off for every member until an
  administrator turns it on (Lucas's choice, 2026-12-11).
- Administrators always use every app; the list only exists for members.
- `GET /api/v1/apps` and `GET /api/v1/apps/usage` answer a member with only their apps, and
  without the containers LarOS does not manage.
- The gateway's sign-in gate (`gateway.md`) lets a member through to an app's hostname only
  when the route belongs to an app granted to them; other gated routes, including routes an
  administrator made by hand, answer `403` with a short page. Administrators pass as before.
- An app reached straight on its LAN port bypasses LarOS entirely, so the gate cannot stop
  it there; publish apps through the gateway with the gate on to enforce access.

## Rules and edge cases
- Ids must have the shape of an app id; at most 500 per member.
- Ids of apps that are not installed are kept, so a reinstalled app keeps its grants.
- Removing a member removes their grants (foreign key, `ON DELETE CASCADE`).
- If the grants cannot be read, the gate refuses (fails closed).

## API
- `GET /api/v1/app-access/users/{id}` → `{ "apps": ["immich"] }` (administrators only).
- `PUT /api/v1/app-access/users/{id}` with the same body replaces the list and answers with it;
  `404` for an unknown user, `400` for a malformed id.

## Storage
`app_access_grants (user_id, app_id)`, one row per granted app.
