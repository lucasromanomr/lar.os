# Cloudflare Tunnel

## Goal
Give LarOS and the apps public HTTPS addresses, without opening a router port and without a fixed IP, through a Cloudflare tunnel. LarOS runs the connector, creates public hostnames and DNS records through the API, and nobody edits the ingress in the Cloudflare dashboard.

## Connector
- The owner pastes the tunnel token. LarOS accepts the bare token or the whole command Cloudflare shows (`cloudflared service install <token>`, `cloudflared tunnel run --token <token>`, `docker run … --token <token>`) and extracts the token.
- Token check: base64 of a JSON object with `a` (account), `t` (tunnel id, a UUID) and `s` (secret). Anything else is refused with 400, without echoing what was pasted.
- The connector runs as a `cloudflare/cloudflared` container named `lar-cloudflared` (version pinned by LarOS, `2026.12.0` now; command `tunnel --no-autoupdate run`), with `--network host`, restart `unless-stopped`, label `lar.component=cloudflare-tunnel` and the token in an environment variable (`TUNNEL_TOKEN`), never on the command line. The container belongs to LarOS: it does not show up as an app.
- Turning it on, off, or changing the token recreates the container (the token is saved only once the connector started). State comes from Docker (`absent`, `running`, `restarting`, `stopped`, `dockerUnavailable`); the connections the Cloudflare API reports come with publishing (next slice).
- At startup, with a token saved, the gateway trusts the connector again and a missing container is recreated in the background.
- Turning the tunnel off keeps the saved publications.

## Publishing through the API
Needs a Cloudflare API token with "Cloudflare Tunnel: Edit" on the account and "DNS: Edit" on the zone. The same token can serve the DNS-01 challenge ([`certificates.md`](certificates.md)). LarOS checks the permissions when saving.

Publishing `<public name>` for a gateway route:
1. Read the tunnel configuration (`ingress`).
2. Add `{ hostname: <name>, service: "http://localhost:<LarOS HTTP port>" }` before the last rule, keeping the catch-all rule (`http_status:404`) last.
3. Create a proxied CNAME from `<name>` to `<tunnel id>.cfargotunnel.com`. If a record with that name already exists and does not point at the tunnel, stop and answer 409 instead of overwriting.
4. Make sure the gateway has a route with the same `hostname`, so the gateway hands it to the right app. The sign-in gate starts on.
5. Store the id of the DNS record created (`cloudflare_publications`). Unpublishing deletes only what LarOS created.

- Publishing LarOS's own UI is allowed, with a warning; LarOS's sign-in already protects it.
- Since the origin is the gateway on `localhost`, the tunnel works with several connectors and does not depend on the LAN IP.
- Removing the app unpublishes it.

## Client IP
Through the tunnel every connection arrives from `localhost`. The gateway uses `CF-Connecting-IP` only in that case and only while a tunnel token is saved (see [`gateway.md`](gateway.md)), so the attempt limit applies per visitor and not to everyone at once. Turning the tunnel off stops trusting the header at once.

## API
`/api/v1/cloudflare`, with a session.

| Route | What it does |
|---|---|
| `GET /tunnel` | `{ configured, tunnelId, connector }` (`connections` and `apiTokenConfigured` come with publishing) |
| `PUT /tunnel` | `{ token }` (or the whole command); starts the connector, waiting for the image download, and answers like `GET` |
| `DELETE /tunnel` | Stops and removes the connector and the token (204) |
| `PUT /api-token` | Next slice: `{ apiToken }`; checked before saving |
| `GET /publications`, `POST /publications`, `DELETE /publications/{id}` | Next slice: `{ hostname, routeId }` |

## Edge cases
- A public name outside the zones the token can see: 400 listing the available zones.
- Two publications at once: a lock serialises writes to the ingress, so one does not erase the other.
- API token revoked: publications stay as they are on Cloudflare; the UI shows the error when trying to change them.
