# Cloudflare Tunnel

## Goal
Give Lar and the apps public HTTPS addresses, without opening a router port and without a fixed IP, through a Cloudflare tunnel. Lar runs the connector, creates public hostnames and DNS records through the API, and nobody edits the ingress in the Cloudflare dashboard.

## Connector
- The owner pastes the tunnel token. Lar accepts the bare token or the whole command Cloudflare shows (`cloudflared service install <token>`, `cloudflared tunnel run --token <token>`, `docker run … --token <token>`) and extracts the token.
- Token check: base64 of a JSON object with `a` (account), `t` (tunnel id, a UUID) and `s` (secret). Anything else is refused with 400, without echoing what was pasted.
- The connector runs as a `cloudflare/cloudflared` container (version pinned by Lar), with `--network host`, restart `unless-stopped`, label `lar.component=cloudflare-tunnel` and the token in an environment variable (`TUNNEL_TOKEN`), never on the command line. The container belongs to Lar: it does not show up as an app.
- Turning it on, off, or changing the token recreates the container. State comes from Docker (running, restarting, stopped) and from the connections the Cloudflare API reports.
- Turning the tunnel off keeps the saved publications.

## Publishing through the API
Needs a Cloudflare API token with "Cloudflare Tunnel: Edit" on the account and "DNS: Edit" on the zone. The same token can serve the DNS-01 challenge ([`certificates.md`](certificates.md)). Lar checks the permissions when saving.

Publishing `<public name>` for a gateway route (`routeId`), or for Lar's own UI (no `routeId`):
1. Read the tunnel configuration (`ingress`).
2. Check that no existing rule already catches the name: `cloudflared` uses the first rule that matches, so a rule added after another one for the same name, a wildcard covering it (`*.example.com`) or a rule with a `path` on that name would never be reached. Any such rule that Lar did not create answers 409 naming it, and nothing is changed.
3. Add `{ hostname: <name>, service: "http://127.0.0.1:<tunnel listener port>" }` before the last rule, keeping the catch-all rule (`http_status:404`) last. The tunnel listener is the gateway's internal listener reserved for the tunnel (see [`gateway.md`](gateway.md)), not `LAR_ADDR`.
4. Create a proxied CNAME from `<name>` to `<tunnel id>.cfargotunnel.com`. If a record with that name already exists and does not point at the tunnel, stop and answer 409 instead of overwriting.
5. With a `routeId`, make sure that gateway route has the same `hostname`, so the gateway hands it to the right app; the sign-in gate starts on. Without a `routeId` the name stays Lar's own: no gateway route is created, since a route pointing at Lar itself would make the proxy call itself.
6. Store the id of the DNS record created (`cloudflare_publications`). Unpublishing deletes only what Lar created.

- Publishing Lar's own UI is allowed, with a warning; Lar's sign-in already protects it.
- Since the origin is the gateway on `localhost`, the tunnel works with several connectors and does not depend on the LAN IP.
- Removing the app unpublishes it.

## Client IP
Through the tunnel every connection arrives from `localhost`, on the tunnel's own listener. The gateway reads `CF-Connecting-IP` (and Cloudflare's `X-Forwarded-Proto`) only on that listener (see [`gateway.md`](gateway.md)), so the attempt limit applies per visitor and not to everyone at once, and traffic from Tailscale or anything else on the machine cannot fake a visitor's address.

## API
`/api/v1/cloudflare`, with a session.

| Route | What it does |
|---|---|
| `GET /tunnel` | `{ configured, running, tunnelId, connections, apiTokenConfigured }` |
| `PUT /tunnel` | `{ token }` (or the whole command); starts the connector |
| `DELETE /tunnel` | Stops and removes the connector |
| `PUT /api-token` | `{ apiToken }`; checked before saving |
| `GET /publications`, `POST /publications`, `DELETE /publications/{id}` | `{ hostname, routeId? }`; without `routeId` the name publishes Lar's own UI |

## Edge cases
- A public name outside the zones the token can see: 400 listing the available zones.
- Two publications at once: a lock serialises writes to the ingress, so one does not erase the other.
- API token revoked: publications stay as they are on Cloudflare; the UI shows the error when trying to change them.
