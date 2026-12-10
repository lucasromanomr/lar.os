# Remote access and HTTPS (overview)

## Goal
Reach LarOS and the installed apps safely, from home or from outside, without a paid third-party service and without touching the router when it is not needed. This page ties the pieces together; each has its own document:

| Piece | Document | What for |
|---|---|---|
| Gateway | [`gateway.md`](gateway.md) | Ports 80 and 443, one address per app, sign-in gate, security headers |
| Certificates | [`certificates.md`](certificates.md) | Local authority for the LAN, Let's Encrypt with the owner's domain (HTTP-01 and DNS-01), renewal |
| Tailscale | [`tailscale.md`](tailscale.md) | Private network with no open port, HTTPS on the tailnet, publishing an app on the tailnet or the internet (Funnel) |
| Cloudflare Tunnel | [`cloudflare-tunnel.md`](cloudflare-tunnel.md) | Public HTTPS address with no open port, apps published through the Cloudflare API |

Home io's paid `name.homeio.me` service is out of scope.

## Access modes
| Mode | Works from | Certificate | Needs |
|---|---|---|---|
| Plain LAN | Home | None (HTTP) | Nothing; stays available |
| LAN with HTTPS | Home | LarOS's local authority | Installing the authority once on each device (profile for iPhone and iPad) |
| Own domain on the LAN | Home | Let's Encrypt via DNS-01 | A domain with DNS on Cloudflare (more providers later); no open port |
| Own domain on the internet | Anywhere | Let's Encrypt via HTTP-01 | Ports 80 and 443 forwarded on the router |
| Tailscale | Devices on the tailnet | Tailscale's (`*.ts.net`) | A Tailscale account |
| Tailscale Funnel | Anywhere | Tailscale's | A Tailscale account with Funnel allowed |
| Cloudflare Tunnel | Anywhere | Cloudflare's | A Cloudflare account and a domain on it |

## Common rules
- Everything starts off. Someone who updates and changes nothing gets yesterday's LarOS.
- Publishing anything to the internet (Funnel, tunnel, open port) always asks for explicit confirmation, shows the address that becomes public, and requires two-step sign-in on the account once that exists (stage 5d).
- An app published to the internet sits behind LarOS's sign-in gate by default. Removing the gate is a per-app choice, with a warning.
- The "Exposure" panel lists in one place everything reachable from outside: what, through which path, at which address, and whether it has a gate. Turning an exposure off keeps its settings.
- When an app is removed, its routes and publications go with it.
- Secrets (Cloudflare token, Tailscale auth key, ACME account key, private keys) stay in the database or in `0600` files under `LAR_DATA_DIR`, never come back to the UI once saved (only "configured: yes") and never reach the log.

## What LarOS does beyond the others
- HTTPS and the proxy inside the binary, with no nginx or Caddy.
- A local certificate with a ready-made profile for iPhone and iPad: HTTPS at home without a domain.
- An exposure panel with everything open to the outside and from where.
- LarOS's sign-in gate in front of any published app, with per-address attempt limits.
- Nobody edits Cloudflare ingress or `tailscale serve` by hand.
