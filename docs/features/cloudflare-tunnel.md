# Cloudflare Tunnel

## Goal
Give LarOS and the apps public HTTPS addresses, without opening a router port and without a fixed IP, through a Cloudflare tunnel. LarOS runs the connector and can publish hostnames and create DNS records through the API.

## Connector
- The owner can [connect with a Cloudflare API token](cloudflare-connect.md) or paste the tunnel token manually. LarOS accepts the bare token or the whole command Cloudflare shows (`cloudflared service install <token>`, `cloudflared tunnel run --token <token>`, `--token=<token>`, quoted or not, `docker run … --token <token>`) and extracts the token.
- Token check: base64 of a JSON object with `a` (account), `t` (tunnel id, a UUID) and `s` (secret). Base64 without its `=` padding is accepted and stored padded, since `cloudflared` reads only padded base64. Anything else is refused with 400, without echoing what was pasted.
- The connector runs as a `cloudflare/cloudflared` container named `lar-cloudflared` (version pinned by LarOS, `2026.12.0` now; command `tunnel --no-autoupdate run`), with `--network host`, restart `unless-stopped`, label `lar.component=cloudflare-tunnel` and the token in an environment variable (`TUNNEL_TOKEN`), never on the command line. The container belongs to LarOS: the Docker listing leaves out every container with a `lar.component` label, so it does not show up as an app. The image is pulled only when Docker does not have it yet, so a registry outage does not block a token change.
- Turning it on, off, or changing the token recreates the container (the token is saved only once the connector started; if saving fails, the connector goes back to the previously saved token, or away when there was none). Turning on, turning off and the startup restore take turns, so a restore still downloading the image never brings back a tunnel that was just turned off. State comes from Docker (`absent`, `running`, `restarting`, `stopped`, `dockerUnavailable` for any way of not reaching the daemon); `connections` is how many edge connections the Cloudflare API reports (needs the API token).
- At startup, with a token saved, the gateway trusts the connector again and a missing container is recreated in the background.
- Turning the tunnel off keeps the saved publications.

## Publishing through the API
Uses the same Cloudflare API credential as the DNS-01 challenge (see [`certificates.md`](certificates.md)). For publishing it needs "Cloudflare Tunnel: Edit" on the account and "DNS: Edit" on the zone. The tunnel must be managed from the Cloudflare dashboard (remote configuration); Cloudflare refuses to configure a tunnel that reads a local `config.yml`, and LarOS passes that error on. The connector forwards the original hostname to the gateway on loopback.

Publishing `<public name>`, optionally for a gateway route (an app):
1. Refuse (400) without a saved tunnel or API token, and (409) when the name is already published.
2. Find the zone: the longest zone the token can see that `<name>` ends with, on a label boundary. None: 400.
3. If a route was chosen and it answers on another name, create a route on `<name>` to the same upstream, with the same sign-in gate and app. Choose LarOS itself to serve its sign-in and interface. An enabled gateway route for the hostname takes precedence.
4. DNS: a proxied `CNAME` from `<name>` to `<tunnel id>.cfargotunnel.com`. An existing `CNAME` that already points there is reused (and not deleted later); any other existing record stops with 409 instead of being overwritten.
5. Tunnel rules: replace any rules for `<name>` with a rule at the top that sends requests to the local LarOS HTTP listener. Keep unrelated rules and settings. Add a catch-all that returns 404 if there is none.
6. Store the publication (`cloudflare_publications`) with what LarOS created: the DNS record id and whether the route is LarOS's.

If a step fails, the earlier ones are undone (best effort, newest first) and the first error is returned.

## Removing a public name

**Public names** asks for confirmation before removing a name. LarOS cleans up Cloudflare first, then deletes the local route if it created that route when publishing, and finally removes the entry from the list. Turn off automatic app addresses before removing the LarOS name selected for that feature.

- LarOS removes the single, unedited tunnel rule for the exact hostname and current LarOS HTTP origin. It leaves duplicate rules, edited rules, rules with a path, and rules that point to a different LarOS port alone.
- LarOS deletes a DNS record only if it created the record and it is still a CNAME for the same name pointing to the saved tunnel. With no saved tunnel, it can still delete its record if the CNAME points to a Cloudflare Tunnel address. A reused record, a changed name or record type, or a record repointed to another tunnel when the saved tunnel is known stays in place. An already missing record counts as removed.
- With no saved credential, **Remove** clears only the LarOS side. The DNS record and tunnel rule stay on Cloudflare. If Cloudflare asks you to sign in again, sign in before removing the name. A failed Cloudflare request leaves the local entry and route in place.

## Uninstalling an app

The uninstall dialog shows the app's publications and any hand-made Cloudflare names LarOS was able to find. Uninstalling removes all the app's gateway routes after stopping its containers, then tries to clean up its publications. Hand-made names and reused DNS records stay on Cloudflare. If cleanup cannot finish, uninstalling still completes and the job log names the publications that remain in **Public names**. Reconnect Cloudflare if needed and remove those entries again. With no credential and no saved tunnel, LarOS may clear an entry whose DNS record it did not create.

At startup, LarOS removes local routes tied to apps that are no longer installed and keeps their publication entries. A published app name without an enabled route on that hostname answers 404. Creating an enabled route for that hostname makes it work again. A publication of the LarOS interface still works without a route.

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

Saving the tunnel and API token in either order offers **Set up addresses** after the second save. Choose a zone, review or edit the LarOS name, and check the address preview. Setup can use a publication, adopt a dashboard rule or publish a new name. Choosing **Not now** leaves automatic addresses off. Reopen setup in **App addresses**, above **Public names**.

The chosen LarOS name stays published when automatic addresses are turned off. Automatic addresses use one zone, one LarOS name and one connector. See [App addresses](app-addresses.md) for setup, Cloudflare Access and app limits.
