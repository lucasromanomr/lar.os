# Cloudflare Tunnel

## Goal
Give LarOS and the apps public HTTPS addresses, without opening a router port and without a fixed IP, through a Cloudflare tunnel. LarOS runs the connector, creates public hostnames and DNS records through the API, and nobody edits the ingress in the Cloudflare dashboard.

## Connector
- The owner can [connect with a Cloudflare API token](cloudflare-connect.md) or paste the tunnel token manually. LarOS accepts the bare token or the whole command Cloudflare shows (`cloudflared service install <token>`, `cloudflared tunnel run --token <token>`, `--token=<token>`, quoted or not, `docker run … --token <token>`) and extracts the token.
- Token check: base64 of a JSON object with `a` (account), `t` (tunnel id, a UUID) and `s` (secret). Base64 without its `=` padding is accepted and stored padded, since `cloudflared` reads only padded base64. Anything else is refused with 400, without echoing what was pasted.
- The connector runs as a `cloudflare/cloudflared` container named `lar-cloudflared` (version pinned by LarOS, `2026.12.0` now; command `tunnel --no-autoupdate run`), with `--network host`, restart `unless-stopped`, label `lar.component=cloudflare-tunnel` and the token in an environment variable (`TUNNEL_TOKEN`), never on the command line. The container belongs to LarOS: the Docker listing leaves out every container with a `lar.component` label, so it does not show up as an app. The image is pulled only when Docker does not have it yet, so a registry outage does not block a token change.
- Turning it on, off, or changing the token recreates the container (the token is saved only once the connector started; if saving fails, the connector goes back to the previously saved token, or away when there was none). Turning on, turning off and the startup restore take turns, so a restore still downloading the image never brings back a tunnel that was just turned off. State comes from Docker (`absent`, `running`, `restarting`, `stopped`, `dockerUnavailable` for any way of not reaching the daemon); `connections` is how many edge connections the Cloudflare API reports (needs the API token).
- At startup, with a token saved, the gateway trusts the connector again and a missing container is recreated in the background.
- Turning the tunnel off keeps the saved publications.

## Publishing through the API
Uses the same Cloudflare API credential as the DNS-01 challenge (see [`certificates.md`](certificates.md)). For publishing it needs "Cloudflare Tunnel: Edit" on the account and "DNS: Edit" on the zone. The tunnel must be managed from the Cloudflare dashboard (remote configuration); Cloudflare refuses to configure a tunnel that reads a local `config.yml`, and LarOS passes that error on.

Publishing `<public name>`, optionally for a gateway route (an app):
1. Refuse (400) without a saved tunnel or API token, and (409) when the name is already published.
2. Find the zone: the longest zone the token can see that `<name>` ends with, on a label boundary. None: 400.
3. If a route was chosen and it answers on another name, create a route on `<name>` to the same upstream, with the same sign-in gate and app. Without a route, the name reaches whatever the gateway serves for it: LarOS's own interface (behind LarOS's sign-in) unless a route claims the name.
4. DNS: a proxied `CNAME` from `<name>` to `<tunnel id>.cfargotunnel.com`. An existing `CNAME` that already points there is reused (and not deleted later); any other existing record stops with 409 instead of being overwritten.
5. Ingress: read the tunnel configuration, replace any rule for `<name>`, insert `{ hostname: <name>, service: "http://127.0.0.1:<LarOS HTTP port>" }` as the first rule (`cloudflared` takes the first match, so a hand-written wildcard or path rule cannot send the name around the gate), add `http_status:404` as catch-all when there is none, keep every other field, and write it back. Edits are serialised by a lock, so two publications cannot erase each other.
6. Store the publication (`cloudflare_publications`) with what LarOS created: the DNS record id and whether the route is LarOS's.

If a step fails, the earlier ones are undone (best effort, newest first) and the first error is returned.

Unpublishing removes the ingress rule, the DNS record only if LarOS created it, the route only if LarOS created it, and the stored entry. With the tunnel or token already removed, only the LarOS side (route, entry) goes; the leftovers on Cloudflare are harmless without a connector.

- Explicit publications use the gateway on loopback, so each connector needs a LarOS listener on its own host and no LAN IP is needed; the gateway picks the app by the `Host` header, which `cloudflared` keeps.
- Leftover: removing an app does not unpublish its name yet; after that, the name reaches LarOS's interface (sign-in required) until it is unpublished.

## Client IP
Through the tunnel every connection arrives from `localhost`. The gateway uses `CF-Connecting-IP` only in that case and only while a tunnel token is saved (see [`gateway.md`](gateway.md)), so the attempt limit applies per visitor and not to everyone at once. Turning the tunnel off stops trusting the header at once.

## API
`/api/v1/cloudflare`, with a session.

| Route | What it does |
|---|---|
| `GET /tunnel` | `{ configured, tunnelId, connector, apiTokenConfigured, connections, createdByLaros }` |
| `PUT /tunnel` | `{ token }` (or the whole command); starts the connector, waiting for the image download, and answers like `GET` |
| `POST /connect` | [Connects or offers account and tunnel choices](cloudflare-connect.md) |
| `DELETE /tunnel` | Stops and removes the connector and the token (204). Optional `deleteOnCloudflare=true` deletes a tunnel created by LarOS |
| `GET /publications` | `[{ id, hostname, url, routeId, createdRoute, createdDnsRecord }]` |
| `POST /publications` | `{ hostname, routeId? }`; publishes (201) |
| `DELETE /publications/{id}` | Unpublishes (204) |

## Edge cases
- A public name outside the zones the token can see: 400.
- Ingress rules LarOS did not write (another hostname, SSH, a custom catch-all) are kept as they are.
- API token revoked: publications stay as they are on Cloudflare; the UI shows the error when trying to change them.

## Automatic app addresses

Saving the tunnel and API token in either order offers **Set up addresses** after the second save. Choose a zone, review or edit the LarOS name, and check the address preview. Setup can use a publication, adopt a dashboard rule or publish a new name. Choosing **Not now** leaves automatic addresses off. Reopen setup in **App addresses** under **Public names**.

The chosen LarOS name stays published when automatic addresses are turned off. Automatic addresses use one zone, one LarOS name and one connector. See [App addresses](app-addresses.md) for setup, Cloudflare Access and app limits.
