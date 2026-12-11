# Account (account)

## Goal
Give the signed-in person a place in Settings that is about *them*, not the server: their name
and photo, their password, and the browsers signed in as them. It is the first part of plan item
5d (account security); several users, two-step verification and passkeys build on it.

## What the person sees
- At the top of the Settings sidebar (and of the iPhone list), a **card** with their photo, name
  and "Profile, password and sessions". It opens the **Account** page. ⌘K finds the page too.
- **Account** page:
  - A header with the photo, the shown name and "Signed in as `lucas` · since <date>". A camera
    button on the photo opens a menu: *Choose a photo…* and, when there is one, *Remove photo*.
    Without a photo the circle shows the initials on the accent colour.
  - **Profile**: the display name, saved when the field loses focus or on Enter. Blank goes back
    to showing the user name.
  - **Sign-in and security**: *Change password* opens a dialog with the current password and the
    new one twice.
  - **Where you're signed in**: one row per open session, this browser first ("This browser ·
    192.168.8.20"), the others with "Last used 5 minutes ago · <address>" and a *Sign out* button.
    With two or more other sessions, *Sign out all other browsers* asks first.

## Rules
- Display name: 1 to 64 characters after trimming, no control characters (line breaks). Any
  script and emoji are fine. Codes `account_display_name_too_long` (`max`) and
  `account_display_name_invalid`.
- Photo: PNG, JPEG or WebP, at most 512 KB, recognised by its first bytes, never by the type the
  browser claims. SVG is refused (it can carry scripts). The web UI crops the centre square of the
  picked photo and re-encodes it at 256 × 256 (WebP, JPEG where the browser cannot encode WebP), so
  phone photos always fit. Codes `account_avatar_format`, `account_avatar_too_large` (`maxKb`).
- The photo is served from `GET /api/v1/account/avatar` with its real type, `nosniff` and a year
  of private caching; the URL carries the change time (`?v=`), so a new photo shows at once.
- Change password: the current password must match (`account_wrong_password`); the new one has
  the same minimum as at setup, 8 characters (`account_password_too_short`, `min`). On success
  every *other* session of the user ends; this one stays.
- Sessions: each one has a public number that never repeats, so an old number can never end a new
  session. Ending a number that is not one of the user's own sessions answers 404, like a number
  that does not exist. Ending this browser's own session is what *Sign out* in Control Center does.
- Last use, browser and address of a session are recorded by a layer over every signed-in request,
  written at most once a minute per session (or when the browser or address changes). A failed
  write is logged and never fails the request. The address is the TCP peer: behind the Cloudflare
  connector it is the local address (a known limit until the gateway hands over the client's).

## API
| Method and path | Body | Answer |
|---|---|---|
| `GET /api/v1/account/profile` | | `ProfileDto` |
| `PATCH /api/v1/account/profile` | `{ displayName }` | `ProfileDto` |
| `GET /api/v1/account/avatar` | | the image, 404 without one |
| `PUT /api/v1/account/avatar` | image bytes | `ProfileDto` |
| `DELETE /api/v1/account/avatar` | | `ProfileDto` |
| `POST /api/v1/account/password` | `{ currentPassword, newPassword }` | 204 |
| `GET /api/v1/account/sessions` | | `SessionDto[]` |
| `DELETE /api/v1/account/sessions/{id}` | | 204 |
| `POST /api/v1/account/sessions/revoke-others` | | `{ revoked }` |

All of them need a session.

## Storage
- `account_profiles`: display name and photo per user (`ON DELETE CASCADE` from `auth_users`).
- `account_sessions`: public id, user agent, address and last use per session, keyed by the
  session's token hash and removed with it. Sessions opened before this table existed get their
  row the first time the list is read.
- The password hash stays in `auth_users`; the account store updates it there.

## Next (same plan item, separate pull requests)
1. **Several users**: an administrator adds people with the *user* or *administrator* role;
   users get their own Files home and only the apps and shares an administrator gives them.
2. **Two-step verification (TOTP)** with one-time recovery codes, set up from this page.
3. **Passkeys (WebAuthn)**. A passkey is bound to the name in the address bar (the *relying party
   ID*). The same LarOS is reached as `192.168.x.y`, `lar.local`, a `*.ts.net` name or the
   owner's own domain, and a passkey made on one of them does not work on another; browsers also
   refuse passkeys on a bare IP address and on plain HTTP other than `localhost`. So a passkey is
   registered per name, the page says which name it belongs to, and the password (plus TOTP)
   always remains as a way in.
