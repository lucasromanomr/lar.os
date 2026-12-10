# Tailscale

## Goal
Reach Lar from anywhere through the devices on the owner's tailnet, without opening a port on the router, with valid HTTPS, and publish apps on the tailnet or, by explicit choice, on the internet (Funnel). Everything from the UI; Lar never asks for the Tailscale account password.

## Pieces
- Lar uses the official client (`tailscale` and `tailscaled`) as an external program. Nothing is embedded.
- Commands always take separate arguments. Lar reads state with `tailscale status --json` and `tailscale serve status --json`.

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
1. **Link** (default): Lar runs `tailscale up` without a key, in the background for up to 15 minutes, and reads the sign-in URL from the state (`AuthURL`). The UI shows the link and a QR code to open on the phone. When the state becomes `running`, the screen moves on by itself.
2. **Auth key**: the owner pastes a `tskey-auth-…` key. Lar writes it to a temporary `0600` file and passes `--auth-key=file:<file>`, so the key never shows in the process list; the file is deleted right after, on success or failure. The key is not kept.

Every `up` runs with `--reset`, so the options sent are the whole configuration and one left out is really off, and with `--accept-dns=false`, so the server keeps its own DNS setup. Options (all off by default): `--hostname` (default: server name), `--ssh` (Tailscale SSH), `--advertise-exit-node` (Lar becomes an exit to the home internet) and `--advertise-routes=<home network>` (reach other home devices through the tailnet; the private IPv4 networks of the physical interfaces, never Docker bridges or VPNs). The last two still need approval in the Tailscale admin console; the UI says so.

Sign out: `tailscale logout`, with confirmation.

## HTTPS on the tailnet
- With HTTPS enabled on the tailnet (Tailscale admin console, MagicDNS + HTTPS), Lar requests the certificate for the machine's `*.ts.net` name with `tailscale cert --cert-file … --key-file …` into `LAR_DATA_DIR/certificates/tailscale/` and hands it to the gateway. The address becomes `https://<machine>.<tailnet>.ts.net`.
- Checked every hour and right after start (Tailscale only renews when close to expiry, and Lar serves it again only when it changed), so a fresh sign-in gets HTTPS within the hour.
- HTTPS disabled on the tailnet: the status says `httpsEnabled: false`; the UI links to the admin console.

## Publishing an app
Each exposure links a gateway route (see [`gateway.md`](gateway.md)) to an HTTPS port on the `*.ts.net` name.

| Mode | Who can reach it | Ports |
|---|---|---|
| `tailnet` | Only tailnet devices | any free port (suggested from 8443) |
| `funnel` | The internet | only 443, 8443 and 10000 (Funnel limit) |

- For each exposure the gateway opens a listener on `127.0.0.1` bound to that route (sign-in gate included). Lar runs `tailscale serve --bg --https=<port> http://127.0.0.1:<internal port>`, or `tailscale funnel --bg …` in Funnel mode. So traffic always goes through Lar's gate.
- Funnel asks for a red confirmation naming the public address and the app. Funnel is never inherited from another exposure.
- Exposures are stored (`tailscale_exposures`). At startup Lar checks `serve status` and redoes only what is missing, without duplicates.
- Removing the app removes the exposure.
- With Tailscale down, exposures are marked inactive and are not deleted.

## API
`/api/v1/tailscale`, with a session.

| Route | What it does |
|---|---|
| `GET /status` | State, name, IPs, `ts.net` name, tailnet HTTPS, devices, sign-in URL when there is one |
| `POST /install` | Install (202; 409 when installed or installing) |
| `POST /service` | Enable and start `tailscaled` (204) |
| `POST /up` | `{ authKey?, hostname?, ssh, exitNode, advertiseLan }` (204; the key is used once, never stored) |
| `POST /down`, `POST /logout` | Turn off / sign out (204; 503 when the service is down) |
| `GET /exposures`, `POST /exposures`, `DELETE /exposures/{id}` | Planned (next slice): `{ routeId, mode, port }` |

## Later
- "SSH only over the tailnet": bind `sshd` to the `100.x` IP, with automatic rollback if the connection drops. Belongs to the network stage (4c), which already has the rollback mechanism.
