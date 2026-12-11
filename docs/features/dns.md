# DNS servers (network › dns)

## Goal
Let the owner choose, from Settings > Advanced, which DNS servers the server itself asks for
names: the ones each connection gets from the router, Cloudflare, Google, or their own list (for
example a Pi-hole on the home network). umbrelOS has a similar "Cloudflare DNS" switch; ZimaOS and
CasaOS leave it to the operating system.

This only changes the server's own lookups (apps, updates, the Store, certificates). Devices on the
home network keep whatever their router tells them.

## What the owner sees
A **DNS** group with one menu (From the router, Cloudflare, Google, Custom) and the servers in use
now. Picking a preset or the router applies at once. Custom shows a field for 1 to 3 addresses,
separated by commas or spaces, applied with Save.

## Behaviour
- The servers are set through NetworkManager's **global DNS configuration** (the
  `GlobalDnsConfiguration` property, `{ "domains": { "*": { "servers": [...] } } }`). It overrides
  every connection's own servers, touches no profile (netplan's live in `/run` and would be lost on
  boot), and NetworkManager keeps it across restarts in its own state file. "From the router"
  clears it (`{}`), so each connection's DHCP servers are used again.
- What the machine uses now comes from NetworkManager's live DNS configuration (every
  connection's `nameservers`, without repeats).
- Presets: Cloudflare `1.1.1.1`, `1.0.0.1`, `2606:4700:4700::1111`; Google `8.8.8.8`, `8.8.4.4`,
  `2001:4860:4860::8888`. Three servers each, since the C library reads only the first three.
- The state shown is read back from the machine: a global list equal to a preset's servers (in any
  order) shows as that preset, any other list as custom.

## Never break the server's lookups
A wrong server would leave the server unable to find any name, so nothing is written before the
servers prove they answer:
- Each server is asked for the root zone's name servers (`. NS`) over UDP port 53, with 3 seconds
  to give a "no error" reply.
- Custom: every address must answer. Preset: at least one must (its IPv6 server cannot answer on a
  network without IPv6). Otherwise 409 `dns_server_not_answering` with `{ server }`, and nothing
  changes.
- "From the router" is never refused.
- The browser's own access never depends on these servers (it reaches LarOS by address or by
  `.local`), so unlike the other network changes there is no confirm-or-undo countdown: the test
  happens before the change instead of after it.
- One change at a time; another meanwhile gets 409 `conflict`.

## Validation
- Custom: 1 to 3 addresses (400 `dns_server_count` with `{ max }`), repeats dropped, order kept.
- Each must be an IPv4 or IPv6 address that is not unspecified, multicast or broadcast (400
  `dns_server_invalid` with `{ server }`). Loopback is allowed: a DNS app on this server answers there.

## Endpoints
Both need a session; trial mode refuses the `PUT` (every network write) with 403 `trial_mode`.

| Method and path | Body | Response |
|---|---|---|
| `GET /api/v1/network/dns` | — | 200 `{ provider, servers, inUse }` |
| `PUT /api/v1/network/dns` | `{ provider, servers? }` (`servers` only for `custom`) | 200, the new state |

`provider` is `router`, `cloudflare`, `google` or `custom`.

## Limits
- Machines without NetworkManager answer 503 `unavailable`.
- If `NetworkManager.conf` already sets `[global-dns]`, NetworkManager refuses the change; the error
  is logged and shown as a generic failure.
- Encrypted DNS (DoT/DoH) and search domains are out of scope.
