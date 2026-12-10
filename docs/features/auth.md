# Login (auth)

## Goal
Only someone with the server's password can use LarOS. On first access the owner creates the administrator account; after that, the whole API (except login itself) requires a valid session.

## Account
- For now there is a single account, the administrator. The users table already accepts several rows for when more accounts arrive.
- Username: 3 to 32 characters, only lowercase letters, digits, `_`, `.` and `-`. Anything arriving in uppercase is converted to lowercase before validation and stored that way.
- Password: at least 8 characters. We store only the `argon2` hash (the library's default parameters), never the password.

## Session
- On sign-in, the server draws a random 32-byte token and hands it to the browser in the `lar_session` cookie, encoded as unpadded base64url.
- The cookie is `HttpOnly`, `SameSite=Strict`, `Path=/`, lasts 30 days (`Max-Age`) and gets `Secure` when the request came over HTTPS (`X-Forwarded-Proto: https` header from a proxy).
- The database holds only the token's SHA-256, with the user, creation time and expiry. Someone who reads the database cannot impersonate anyone.
- An expired session is not valid. Every new session that is created deletes the expired ones.

## Endpoints
| Method and path | Body | Response |
|---|---|---|
| `GET /api/v1/auth/status` | — | 200 `{ "setupRequired": bool, "user": { "username" } \| null }`; `user` comes from the cookie, if valid |
| `POST /api/v1/auth/setup` | `{ "username", "password" }` | 201 `{ "username" }` and cookie; 409 `conflict` if an account already exists; 400 `invalid` if the rules are broken |
| `POST /api/v1/auth/login` | `{ "username", "password" }` | 200 `{ "username" }` and cookie; 401 `unauthorized` if wrong; 429 `rate_limited` if the limit is exceeded |
| `POST /api/v1/auth/logout` | — | 204, deletes the session and clears the cookie |

Errors follow the common format `{ "error": "...", "code": "..." }`.

## Protection
- Every route under `/api/v1` requires a session, except `/api/v1/auth/*`. Without a valid cookie the response is 401 with `code: "unauthorized"`.
- `GET /api/health` stays open.
- Requests that pass the guard get the current user in the request extensions, for features that need to know who is acting.

## Rules and edge cases
- First access works only once: if any account already exists, `setup` answers 409, even with two requests arriving at the same time.
- A failed login gives the same response for a nonexistent user and a wrong password, and spends the same hashing time in both cases, so it does not reveal which names exist.
- Attempt limit: 5 failures from the same IP within 15 minutes block new logins from that IP (429) until the oldest failure leaves the window. A successful login resets the counter. The counter lives in memory and is lost when the server restarts.
- The IP is that of the TCP connection. Behind a reverse proxy all clients show up with the proxy's IP; this will be revisited together with HTTPS (stage 5a).
- Logout without a cookie, or with an already invalid cookie, also answers 204 and clears the cookie.
- A malformed cookie counts as no session.
