# Gateway (ports 80 and 443, reverse proxy and sign-in gate)

## Goal
Be the server's only HTTP entry point: serve LarOS's UI, give each app its own address, terminate HTTPS and stop anyone who has not signed in before they reach a published app. Why this lives in the binary: [ADR 0004](../adr/0004-built-in-gateway.md).

## Listening
| Variable | Development default | Production | Use |
|---|---|---|---|
| `LAR_ADDR` | `0.0.0.0:3000` | `0.0.0.0:80` | HTTP (already exists) |
| `LAR_HTTPS_ADDR` | empty (no HTTPS) | `0.0.0.0:443` | HTTPS; a handshake for a name with no certificate is refused |

- Both listeners serve the same app. HTTPS picks the certificate by the requested name (SNI), as described in [`certificates.md`](certificates.md).
- Over HTTP, `/.well-known/acme-challenge/<token>` answers the pending ACME challenge and nothing else; an unknown token is a 404.
- "Force HTTPS" (a setting, off by default): HTTP requests for a name with a valid certificate get a 308 to `https://`. Requests by IP, or for a name without a certificate, stay on HTTP so nobody gets locked out.
- Traffic from a connector that already ended TLS counts as HTTPS when deciding on that 308: the Cloudflare tunnel's (recognised as described under "Client IP") and the Tailscale exposure listeners'. So a visitor already on HTTPS never gets redirected again and the redirect cannot loop, even though the connector reaches LarOS over plain HTTP.

## Routes by name
A route links a host name to a target.

| Field | Rule |
|---|---|
| `hostname` | Full name in lowercase, labels of 1 to 63 characters (`a-z`, `0-9`, `-`, not starting or ending with `-`), at most 253 in total, at least two labels. No wildcard, no port, no IP. Unique among routes. |
| `target` | `http://` + host + port. The host may only be `127.0.0.1`, `::1`, `localhost` or a private IP on the home network; never an outside name (so LarOS never becomes an open proxy). |
| `gate` | LarOS's sign-in gate in front of the app. Default: on. |
| `appId` | The app that owns the route, when the store created it. Removing the app removes the route. |
| `enabled` | Turning it off keeps the route but stops serving it. |

How a request is resolved:
1. The request host (`Host` header, or `:authority` in HTTP/2) is normalised: lowercase, no port, no trailing dot.
2. If it matches an enabled route, the request goes to the app.
3. Otherwise it is LarOS's UI and API, as before.

Forwarding to the app:
- Method, path, query, body and headers go through as they came, streamed, never buffering a body in memory.
- Hop-by-hop headers (`Connection`, `Keep-Alive`, `Transfer-Encoding`, `Upgrade` outside WebSocket, `Proxy-*`, `TE`, `Trailer`, and anything listed in `Connection`) are dropped.
- LarOS writes `X-Forwarded-For` (the client IP, per the rule below), `X-Forwarded-Proto`, `X-Forwarded-Host` and `X-Real-IP`, discarding whatever the client sent, and drops `Forwarded`.
- LarOS's cookies (`lar_session`, `lar_gate`) are removed before the request reaches the app. (`lar_session` is scoped to `Path=/api`, see `auth.md`, so it only shows up when the app's own path starts with `/api`.)
- WebSocket goes through (an `Upgrade: websocket` request becomes a two-way tunnel).
- App down: 502 with a simple LarOS page. No response headers within 60 s after the request body has been sent in full: 504 (the wait never starts during a long upload). Bodies and streams have no time limit.
- Answers from routes with the gate on never go to a shared cache: `public` and `s-maxage` are removed from the app's `Cache-Control` and `private` is added (unless `private` or `no-store` is already there). Open routes keep the app's directives.

## Sign-in gate
This is the gate of routes reached on the local network, or published while app addresses are off. Through a tunnel with app addresses on, the password is typed on the LarOS name instead; see [app addresses](app-addresses.md#access-and-limits).

For routes with `gate` on:
- The gateway lets the request through when it carries that host's `lar_gate` cookie and the token matches a valid session.
- Otherwise a browser `GET` gets a 302 to `/.lar/login?next=<path>` on the app's own host; other requests get a 401.
- `/.lar/login` is a small page served by LarOS (not the app). The form posts user and password to `/.lar/login`, uses the account's normal sign-in with the same per-IP attempt limit and, on success, sets `lar_gate` for that host only (`Path=/` so every page of the app gets it, not just `/.lar`; `HttpOnly`, `SameSite=Lax` so the redirect works, `Secure` over HTTPS, 30 days) and redirects to `next`.
- `next` only accepts a local path starting with a single `/`; anything else becomes `/`. Checked after decoding: it may not start with `//` or `/\`, and it may not contain any control character (tab, newline, DEL...), since browsers drop those from URLs and `/<tab>/evil.example` would turn into `//evil.example`.
- `/.lar/logout` ends the gate session.
- Signing out of LarOS's main UI does not end gate sessions; the session list (stage 5d) will show each one.

## Client IP
- By default it is the TCP peer address.
- Only when the connection comes from the machine itself (loopback) and a Cloudflare tunnel token is saved does LarOS use `CF-Connecting-IP`; that traffic counts as HTTPS only when the connector's `X-Forwarded-Proto` says the visitor used HTTPS (a visitor on plain HTTP gets no `Secure` cookies). On the loopback listeners of Tailscale exposures (which only Tailscale serve forwards to), LarOS uses the right-most `X-Forwarded-For`. A local address in `CF-Connecting-IP` is ignored: Cloudflare only sees internet addresses. No other IP header is trusted.
- This IP is what the sign-in attempt limit counts, for LarOS's own sign-in too: the gateway hands it to every handler behind it.

## Security headers
On every response from LarOS's own UI and API (never on an app's):
- `X-Frame-Options: DENY` and `Content-Security-Policy: frame-ancestors 'none'`;
- `X-Content-Type-Options: nosniff`;
- `Referrer-Policy: same-origin`;
- `Strict-Transport-Security: max-age=2592000` when the visitor used HTTPS through the Cloudflare tunnel, for that exact name only. With app addresses on, a page opened over plain HTTP on the LarOS name is redirected to HTTPS first. Never on LarOS's own HTTPS listener, which may be using the local certificate: a device must not be locked out if the authority is replaced;
- `Cache-Control: no-store` on everything under `/api/`.

## Frame listeners
Apps shown in a LarOS window are served by per-app listeners built on the same proxy (same
cookie stripping, forwarded headers and WebSocket support), described in
[app-page-windows.md](app-page-windows.md#frame-listener).

## Limits
- Headers up to 64 KiB; beyond that, 431.
- A connection that sends no headers for 30 s is closed.
- HTTP/1.1 for now (ALPN offers only `http/1.1`); HTTP/2 later.
- A TLS handshake that does not finish in 10 s is dropped.

## API
All under `/api/v1/gateway`, with a session.

| Route | What it does |
|---|---|
| `GET /routes` | List routes |
| `POST /routes` | Create `{ hostname, target, gate?, appId? }`; 409 if the name is taken |
| `PATCH /routes/{id}` | Change `target`, `gate` or `enabled` |
| `DELETE /routes/{id}` | Remove |
| `GET /status`, `PUT /settings` | Listeners and `{ forceHttps }` (with the certificates slice) |

## Edge cases
- Two requests creating the same name at once: one wins, the other gets 409 (unique constraint in the database).
- A route name equal to the name LarOS's UI is being used through (the `Host` of the request creating the route): refused (400), or the UI and this API would disappear behind the app.
- Changing a route applies to the next request, without a restart.
- A request with no `Host`: goes to LarOS.

## Automatic app addresses through Cloudflare

For requests identified as Cloudflare tunnel traffic, enabled explicit routes win. A published LarOS name opens LarOS, and an automatic or custom address opens its app behind the LarOS sign-in gate. Unknown names in the selected zone get a 404. LAN and Tailscale routing keep their usual behavior.

A signed-in browser can open eligible apps without signing in again. The app session is bound to that host and remains valid only while the parent LarOS session is valid. Signing out revokes future app requests, while WebSockets already open survive until they disconnect. See [App addresses](app-addresses.md).
