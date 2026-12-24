# Login (auth)

## Goal
Only someone with the server's password can use LarOS. On first access the owner creates the administrator account; after that, the whole API (except login itself) requires a valid session.

## Account
- For now there is a single account, the administrator. The users table already accepts several rows for when more accounts arrive.
- Username: 3 to 32 characters, only lowercase letters, digits, `_`, `.` and `-`. Anything arriving in uppercase is converted to lowercase before validation and stored that way.
- Password: at least 8 characters. We store only the `argon2` hash (the library's default parameters), never the password.

## Session
- On sign-in, the server draws a random 32-byte token and hands it to the browser in the `lar_session` cookie, encoded as unpadded base64url.
- The cookie is `HttpOnly`, `SameSite=Strict`, `Path=/api`, lasts 30 days (`Max-Age`) and gets `Secure` when the request came over HTTPS (`X-Forwarded-Proto: https` header from a proxy).
- `SameSite=Strict` does not stop a page on another port of the same host (an app opened on its own port) or on an app's gateway subdomain: those are the same site. So every API request that changes something (any method but `GET`, `HEAD`, `OPTIONS`) must carry an `Origin` that is LarOS's own host and port (`Host`, or `X-Forwarded-Host` from a proxy in front), or it answers 403 (`api/src/cross_site.rs`). Requests without `Origin` (scripts, `curl`, API tokens) pass: they cannot ride on someone's cookie.
- Why `Path=/api`: browsers do not isolate cookies by port, so with `Path=/` an app opened on the same host name at another port (`http://lar.local:8080/`) received the session on every request. Only the API reads the session (REST calls, the terminal WebSocket, SSE streams, downloads, uploads), and all of it lives under `/api`; the UI's pages and files need no cookie, and public share pages use their own `lar_share_unlock` cookie under `/api/public/share/<token>`.
- Limit: an app on another port of the same host still gets the cookie on requests to its own `/api/...` paths. Opening apps on their own host name through the gateway (`docs/features/gateway.md`), which strips LarOS's cookies, is what isolates them fully.
- A session works only where it was opened: on the home network (and private networks such as Tailscale), or on the public address through the Cloudflare tunnel. The same token hashes to unrelated values on each side, so a cookie seen on the home network is unknown to the public address. Each address has its own cookie in the browser anyway, so people notice nothing. Sessions from before this rule count as home sessions: the public address asks to sign in once more.
- Versions before this one set the cookie on `Path=/`, which is a separate cookie. Sign-in, setup and sign-out also send `lar_session=; Path=/; Max-Age=0` to remove it, and `GET /api/v1/auth/status` sets the session cookie again under `/api` (with the removal) whenever the browser holds a valid session, so a browser that is already signed in moves over the next time the UI loads.
- Sign-out clears the cookie with the same path it was set with (`Path=/api`), otherwise the browser would keep it.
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
- `setup` is refused with 403 `setup_needs_local_network` when the request came through Cloudflare (it carries `CF-Connecting-IP` or `CF-Ray`, which Cloudflare always adds). The first account is created on the server's own network.
- A failed login gives the same response for a nonexistent user and a wrong password, and spends the same hashing time in both cases, so it does not reveal which names exist.
- Attempt limit: 5 failures from the same network within 15 minutes block new logins from it (429) until the oldest failure leaves the window. A network is one IPv4 address or one IPv6 /64, because a single connection can use any address of its /64. A successful login clears the failures on that account only.
- Shared limit for the internet: 30 failures within 15 minutes from all unknown internet networks together pause password sign-ins from every one of them, and the administrators get one `sign_in_blocked_internet` notification. Private, loopback and VPN (`100.64.0.0/10`) addresses are never part of it, nor is a network a right password came from in the last 30 days, so nobody outside can keep the owner out of the house. From a new network during a pause, use a passkey or wait.
- Counters and known networks live in memory and are lost when the server restarts.
- The IP is that of the TCP connection. Behind a reverse proxy all clients show up with the proxy's IP; this will be revisited together with HTTPS (stage 5a).
- Logout without a cookie, or with an already invalid cookie, also answers 204 and clears the cookie.
- A malformed cookie counts as no session.
