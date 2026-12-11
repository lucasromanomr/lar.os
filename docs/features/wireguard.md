# WireGuard VPN (wireguard)

## Goal
Let the owner reach the home network from a phone or laptop through a WireGuard VPN that LarOS runs
itself, without installing an app: create a device, scan a QR code with the WireGuard app, done.
Benchmark item L25; no competitor ships one built in (Home io, umbrelOS and ZimaOS offer wg-easy as an
app). It sits in Settings > Remote access next to Tailscale and Cloudflare Tunnel.

## What the owner sees
A **WireGuard** group in Settings > Remote access:
- When `wg`/`wg-quick` are missing, the group says so and offers **Install** (`apt-get install
  wireguard-tools`).
- Before the first start, a short form: **address people use to reach the server** (a domain or the
  public IP), **port** (UDP), **what goes through the VPN** (only the home network, or all traffic)
  and **DNS servers** for the devices. Port and network come pre-filled with values that clash with
  nothing on this machine.
- A switch that turns the VPN on and off, and a reminder to open the UDP port on the router.
- **Devices**: each with its name, VPN address, whether it is connected now (handshake in the last
  3 minutes), when it was last seen and the data it sent and received. Per device: show the QR code,
  download the `.conf` file, turn it off and on, remove it. The QR code is drawn in the browser
  from the `.conf` text (the design system's `QrCode`), always dark on white.
- **Notices** about other WireGuard servers on this machine, for example the wg-easy app that
  LarOS took over from Home io: its name and its port. LarOS never stops or changes it; the two run
  side by side on different ports and networks.

## Behaviour
- The interface is `larwg0`, driven by `wg-quick@larwg0` (systemd), so it comes back after a reboot.
  LarOS writes `/etc/wireguard/larwg0.conf` (mode 0600) from its database every time something
  changes; the database is the truth and the file is rebuilt, never edited.
- Keys: X25519 pairs made by LarOS (`x25519-dalek` with `getrandom`), one for the server and one per
  device, plus a preshared key per device. They live in the SQLite database (root only, like every
  other LarOS secret) because the QR code and the `.conf` must be shown again later. Keys never go to
  logs, and only the `.conf`/QR answers carry a device's private key.
- The server takes `.1` of a `/24` network; devices get the next free address. A device's
  `AllowedIPs` on the server side is its single `/32`.
- **Applying changes without dropping anyone**: adding, removing, turning off or on a device rewrites
  the file and runs `wg syncconf larwg0 <file>` with a copy that holds only the WireGuard fields, so
  connected devices stay connected. A change of port or network restarts the unit.
- **Routing**: `PostUp`/`PostDown` turn on IPv4 forwarding and add a `MASQUERADE` rule for the VPN
  network plus `FORWARD` accepts for the interface (inserted first, ahead of Docker's rules), so
  devices reach the home network and, in "all traffic" mode, the internet through the server.
- "Only the home network" puts the VPN network and the networks of the machine's LAN interfaces
  (read from the routing table, skipping Docker, Tailscale and WireGuard interfaces) in the device's
  `AllowedIPs`. "All traffic" puts `0.0.0.0/0, ::/0`.
- Traffic, endpoint and last handshake come from `wg show larwg0 dump`; counters start again from
  zero when the interface restarts.

## Never break an existing VPN
- The port is refused (409 `wireguard_port_in_use`, with a free `suggestion`) when a socket or a
  container already uses it, unless it is LarOS's own running interface.
- The network is refused (409 `wireguard_subnet_overlap`) when it overlaps a network the machine
  already routes (LAN, Docker bridges, other WireGuard interfaces).
- Other WireGuard servers are listed, never touched: containers whose image looks like WireGuard
  (wg-easy, linuxserver/wireguard) or that publish a UDP port in 51820–51830, and host interfaces of
  type WireGuard other than `larwg0`.
- Turning the VPN off stops and disables only `wg-quick@larwg0`.
- The network cannot change while devices exist (409 `wireguard_subnet_has_devices`): their
  addresses and files would all be wrong. The endpoint, DNS and routing mode can change any time;
  devices pick them up the next time their file or QR code is shown.

## Endpoints
All need a session. Trial mode (`LAR_TRIAL`) refuses every write with 403 `trial_mode`.

| Method and path | Body | Response |
|---|---|---|
| `GET /api/v1/wireguard` | — | 200 status: tools, settings, running, devices with traffic, notices, suggestions |
| `POST /api/v1/wireguard/install` | — | 204 |
| `PUT /api/v1/wireguard` | `{ enabled, endpoint, port, subnet, routeAll, dns }` | 200 status |
| `POST /api/v1/wireguard/clients` | `{ name }` | 201 device |
| `PATCH /api/v1/wireguard/clients/{id}` | `{ enabled }` | 200 device |
| `DELETE /api/v1/wireguard/clients/{id}` | — | 204 |
| `GET /api/v1/wireguard/clients/{id}/config` | — | 200 `{ fileName, text }`, `Cache-Control: no-store` |

Rule codes: `wireguard_not_installed` (503), `wireguard_not_configured` (409),
`wireguard_port_in_use` (409, `port`, `suggestion`), `wireguard_subnet_overlap` (409, `subnet`,
`interface`), `wireguard_subnet_has_devices` (409), `wireguard_bad_endpoint` (400), `wireguard_bad_port` (400),
`wireguard_bad_subnet` (400), `wireguard_bad_dns` (400),
`wireguard_client_name` (400), `wireguard_client_name_taken` (409), `wireguard_network_full` (409).

## Out of scope for now
Importing the devices of an existing wg-easy (next slice), IPv6 inside the tunnel, per-device
expiry, and checking from outside that the router forwards the port.
