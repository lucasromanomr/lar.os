# Tailscale

## Goal
Reach LarOS from anywhere through the devices on the owner's tailnet, without opening a port on the router, with valid HTTPS, and publish apps on the tailnet or, by explicit choice, on the internet (Funnel). Everything from the UI; LarOS never asks for the Tailscale account password.

## Pieces
- LarOS uses the official client (`tailscale` and `tailscaled`) as an external program. Nothing is embedded.
- Commands always take separate arguments. LarOS reads state with `tailscale status --json` and `tailscale serve status --json`.

## States
| State | When | What the UI shows |
|---|---|---|
| `notInstalled` | No `tailscale` on the PATH | Install button |
| `missingTun` | Installed, but `/dev/net/tun` does not exist | Explanation (container without TUN); no button |
| `serviceDown` | Installed, `tailscaled` not answering | Start service button |
| `needsLogin` | Service up, not signed in | Sign-in link and QR code |
| `starting` | Signed in, connecting | Spinner |
| `running` | Connected | Tailnet name, `100.x` IPs, `*.ts.net` name, devices on the tailnet |
| `stopped` | Signed in but down (`tailscale down`) | Turn on button |

State is read on demand (`tailscale status --json` answers in milliseconds, so there is no cache); no background task exists only for this. A sign-in link is only passed on when it is an `https://` link.

## Install
- Downloads the official installer from `https://tailscale.com/install.sh` over HTTPS (at most 1 MB, must start with `#!`) into a temporary file and runs it with `sh <file>` (10 minute limit), then `systemctl enable --now tailscaled`.
- One install at a time (in-memory lock); a second call gets 409.
- Installer output goes to the log, not to the response.

## Sign-in
Two ways:
1. **Link** (default): LarOS runs `tailscale up` without a key, in the background for up to 15 minutes, and reads the sign-in URL from the state (`AuthURL`). The UI shows the link and a QR code to open on the phone. When the state becomes `running`, the screen moves on by itself.
2. **Auth key**: the owner pastes a `tskey-auth-…` key. LarOS writes it to a temporary `0600` file and passes `--auth-key=file:<file>`, so the key never shows in the process list; the file is deleted right after, on success or failure. The key is not kept.

Every `up` runs with `--reset`, so the options sent are the whole configuration and one left out is really off, and with `--accept-dns=false`, so the server keeps its own DNS setup. Options (all off by default): `--hostname` (default: server name), `--ssh` (Tailscale SSH), `--advertise-exit-node` (LarOS becomes an exit to the home internet) and `--advertise-routes=<home network>` (reach other home devices through the tailnet; the private IPv4 networks of the physical interfaces, never Docker bridges or VPNs). The last two still need approval in the Tailscale admin console; the UI says so.

Sign out: `tailscale logout`, with confirmation.

## HTTPS on the tailnet
- With HTTPS enabled on the tailnet (Tailscale admin console, MagicDNS + HTTPS), LarOS requests the certificate for the machine's `*.ts.net` name with `tailscale cert --cert-file … --key-file …` into `LAR_DATA_DIR/certificates/tailscale/` and hands it to the gateway. The address becomes `https://<machine>.<tailnet>.ts.net`.
- Checked every hour and right after start (Tailscale only renews when close to expiry, and LarOS serves it again only when it changed), so a fresh sign-in gets HTTPS within the hour.
- HTTPS disabled on the tailnet: the status says `httpsEnabled: false`; the UI links to the admin console.

## Publishing an app
Each exposure links a gateway route (see [`gateway.md`](gateway.md)) to an HTTPS port on the `*.ts.net` name.

| Mode | Who can reach it | Ports |
|---|---|---|
| `tailnet` | Only tailnet devices | any free port from 1024 up (suggested from 8443) |
| `funnel` | The internet | only 8443 and 10000 (Funnel allows 443 too, but 443 stays LarOS's own address) |

Port 443 is never used for an exposure: on the tailnet it keeps reaching LarOS itself.

- Creating one needs Tailscale `running`, an existing route and a free port: free in LarOS's list and in Tailscale's own serve config (anything served there by hand, web or TCP, makes it a 409, because serving a port replaces what was there). For each exposure the gateway opens a listener on `127.0.0.1` (a port the system picks) bound to that route, whatever `Host` arrives. The sign-in gate is always on there, even for a route whose own `gate` is off: through Funnel that listener is on the internet. LarOS runs `tailscale serve --bg --https=<port> http://127.0.0.1:<internal port>`, or `tailscale funnel --bg …` in Funnel mode. So traffic always goes through LarOS's gate. If a step fails, the earlier ones are undone. Creating, removing and restoring take turns, so a removal never slips in while a creation is still talking to Tailscale.
- Tailscale ends TLS, so the listener treats the traffic as HTTPS (`Secure` gate cookie, `X-Forwarded-Proto: https`). Every client shows as `127.0.0.1` to LarOS: apps see that address and the gate's sign-in limit is shared by everyone coming through Tailscale. Headers such as `CF-Connecting-IP` arriving here are never trusted.
- Funnel needs `confirmFunnel: true` in the request; the UI asks with a red confirmation naming the public address and the app. Funnel is never inherited from another exposure.
- Exposures are stored (`tailscale_exposures`). At startup LarOS reopens each listener (on its old port when free, otherwise a new one that it records), reads `serve status --json` and serves again only what is missing, so nothing is duplicated. One exposure failing does not stop the others; the failures are logged together.
- Removing an exposure runs `tailscale funnel --https=<port> off` and `tailscale serve --https=<port> off`, then checks the config. With Tailscale not installed only LarOS's side is removed. With it installed but its service down (or no `/dev/net/tun`) the removal is refused with 503: Tailscale keeps the entry and would serve it again on its next start, aimed at a loopback port that may belong to something else by then.
- A deleted route: its listener answers 404 right away, and the next start removes the exposure once Tailscale confirms its entry is gone (with Tailscale down it waits for a later start). Route ids are never reused, so a new route can never inherit an old exposure.
- An exposure is `active` only while Tailscale is `running` and its serve config has the entry (the config outlives `tailscale down`). With Tailscale down, exposures show `active: false` and are not deleted.

## API
`/api/v1/tailscale`, with a session.

| Route | What it does |
|---|---|
| `GET /status` | State, name, IPs, `ts.net` name, tailnet HTTPS, devices, sign-in URL when there is one |
| `POST /install` | Install (202; 409 when installed or installing) |
| `POST /service` | Enable and start `tailscaled` (204) |
| `POST /up` | `{ authKey?, hostname?, ssh, exitNode, advertiseLan }` (204; the key is used once, never stored) |
| `POST /down`, `POST /logout` | Turn off / sign out (204; 503 when the service is down) |
| `GET /exposures` | `[{ id, routeId, mode, port, active }]`; the app is at `https://<dnsName>:<port>` |
| `POST /exposures` | `{ routeId, mode: "tailnet" \| "funnel", port, confirmFunnel? }` (201; 409 when the port is taken) |
| `DELETE /exposures/{id}` | Stop publishing (204; 503 while `tailscaled` is down) |

## Later
- "SSH only over the tailnet": bind `sshd` to the `100.x` IP, with automatic rollback if the connection drops. Belongs to the network stage (4c), which already has the rollback mechanism.
