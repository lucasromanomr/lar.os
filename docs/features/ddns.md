# Dynamic DNS

## Goal

Home internet connections usually get a public IPv4 address that the provider changes from time to time. Dynamic DNS keeps one name (`casa.duckdns.org`, `home.example.com`) pointing at whatever the address is right now, so someone who forwards ports on the router can always reach LarOS (or a WireGuard VPN) by name.

It complements the other ways in (Tailscale, Cloudflare Tunnel), which need no port forwarding and no public address.

## Behaviour

- **Settings › Remote access › Dynamic DNS** shows the name, where it points, when it was last updated and whether the last attempt failed. Buttons: set up/edit, *Update now*, turn off.
- One setting per server. Providers:
  - **DuckDNS**: subdomain + account token. Calls `https://www.duckdns.org/update?domains=<sub>&token=<token>&ip=<ip>`; the answer `OK` means success, `KO` means the token or subdomain is wrong.
  - **Cloudflare**: the full name + an API token with *Zone › DNS › Edit*. LarOS finds the zone by trying the name and each parent, then looks up the `A` record of that name. It creates the record (not proxied, TTL auto) when it is missing; afterwards it changes **only** the address, so a proxy switch someone set in the dashboard is kept.
  - **Other**: any provider with an HTTPS update link. The user pastes the link with `{ip}` where the address goes; LarOS calls it with `GET`. 2xx is success unless the body starts with a dyndns refusal word (`badauth`, `nohost`, `notfqdn`, `abuse`, `KO`, `!donator`).
- The public address is read over IPv4 from `https://api.ipify.org`, falling back to `https://ipv4.icanhazip.com`. Private or loopback answers are rejected.
- A background loop looks at the address one minute after start and every 5 minutes. The provider only hears from LarOS when the address changed, the last attempt failed, or a day passed since the last update (some providers drop names that are never refreshed). Saving the form and *Update now* always send the address.
- Failures are stored as a stable code and shown in the user's language: `ddns_refused`, `ddns_zone_missing`, `ddns_no_address`, `ddns_unreachable`. The first failure in a row sends a `ddns_failed` notification (category System, warning); the next success clears it silently.
- Turning off removes the setting and the secret. The name at the provider is left alone.

## Rules and edge cases

- The secret (token or update link) is stored only on the server, never returned by the API and never logged: request errors are logged without their URL, because DuckDNS tokens and custom links travel in it. Saving with an empty secret keeps the saved one, but only while the provider stays the same.
- Validation codes: `ddns_provider_invalid`, `ddns_hostname_invalid` (DuckDNS: one label, `.duckdns.org` is stripped; Cloudflare: a full name with at least two labels), `ddns_secret_invalid` (missing or longer than 2000 characters), `ddns_link_invalid` (not `https://` or no `{ip}`).
- Changing the provider or the name starts with an empty status, so an old address is never shown for a new name.
- IPv6 (`AAAA`) is not handled: shortcut, home IPv6 prefixes are usually stable and reachable without DDNS.

## API

| Route | Does |
|---|---|
| `GET /api/v1/ddns` | The setting `{ provider, hostname, fullName, enabled, status: { ip, updatedAt, checkedAt, error } }`, or `null` |
| `PUT /api/v1/ddns` | `{ provider, hostname, secret, enabled }`: validates, saves and updates at once; answers like `GET` |
| `POST /api/v1/ddns/update` | Sends the address now; 404 when nothing is set up |
| `DELETE /api/v1/ddns` | Forgets the setting (204) |

## Code

- Domain: `crates/domain/src/ddns/` (`DdnsConfig`, `DdnsStatus::needs_update`, ports `PublicIp`, `DdnsUpdater`, `DdnsStore`).
- Application: `crates/application/src/ddns/` (`GetDdns`, `SaveDdns`, `RemoveDdns`, `SyncDdns`).
- Infrastructure: `crates/infrastructure/src/ddns/` (`HttpPublicIp`, `HttpDdnsUpdater`, `SqliteDdnsStore`, table `ddns_settings`).
- Server: `crates/server/src/ddns_wiring.rs` (state and loop).
- Web: `web/src/apps/settings/remote/ddns/`.
