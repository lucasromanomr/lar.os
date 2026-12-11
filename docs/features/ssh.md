# SSH access (ssh)

## Goal
Let the owner decide, from Settings > Advanced, whether the server takes SSH sign-ins at all and
whether it takes them only from devices on their tailnet. Benchmark item L5 ("SSH only over the
tailnet"); ZimaOS has the on/off switch under Developer mode, umbrelOS leaves SSH always on.

## What the owner sees
An **SSH** group with two switches:
- **Remote login (SSH)**: on means the OpenSSH server runs now and starts at boot; off means it is
  stopped and stays off after a restart. Turning it off asks first.
- **Only over Tailscale**: sign-ins from any address outside the tailnet are refused. It can only be
  turned on while this server is connected to Tailscale; otherwise the row says to connect
  Tailscale in Remote access first. While it is on (and SSH runs), Remote access refuses to turn
  Tailscale off or sign it out (`tailscale_needed_by_ssh`), so nobody is locked out of SSH.

A machine without `sshd` shows "not installed" and both switches stay disabled.

## Behaviour
- The server is OpenSSH, driven with `systemctl`. The unit is `ssh.service` (Debian, Raspberry Pi
  OS) when the machine knows it, else `sshd.service`. A Debian `ssh.socket` (socket activation)
  counts as running when active, and is disabled together with the service when SSH is turned off.
- "On" is `systemctl enable --now`; "off" is `systemctl disable --now`. A half state (running but
  not enabled at boot, or the reverse) shows as off; turning it on completes it.
- The tailnet restriction is one file LarOS owns, `/etc/ssh/sshd_config.d/10-lar-tailnet.conf`:
  a `Match Address` block that gives `DenyUsers *` to every address except the Tailscale ranges
  (`100.64.0.0/10`, `fd7a:115c:a1e0::/48`) and loopback. The file existing is the setting: LarOS
  keeps nothing about SSH in its database.
- After writing the file (atomically, mode 0644) LarOS checks it with `sshd -t`, then asks `sshd -T`
  for the effective settings of a documentation address (`192.0.2.1`, must be denied) and of a
  tailnet address (must not be). If `sshd` rejects or ignores the file (its main configuration does
  not include `sshd_config.d`), the file is removed and the answer is 503
  `ssh_config_not_included`: nothing changed.
- A running service is reloaded after the file changes. Neither a reload nor a stop ends sessions
  that are already open (Debian's unit stops only the listener).
- Steps run in a fixed order: stop first, then the restriction, then start. Turning SSH on limited
  to the tailnet therefore never takes a connection from outside the tailnet in between.

## Never lock the owner out
- The restriction is refused (409 `ssh_tailnet_not_connected`) while this server has no tailnet
  address. A Tailscale client that cannot be read counts as "not connected".
- Once restricted, turning SSH off and on again stays allowed even if Tailscale is down, and
  removing the restriction always works.
- SSH is not the only way in: the web interface and its Terminal app keep working whatever these
  switches say, and the confirmation for "off" says so.
- One change at a time: a second request while one runs gets 409 `conflict`.

## Endpoints
Both need a session. Trial mode (`LAR_TRIAL`) refuses the `PUT` with 403 `trial_mode`.

| Method and path | Body | Response |
|---|---|---|
| `GET /api/v1/ssh` | — | 200 `{ installed, enabled, running, enabledAtBoot, tailnetOnly, tailnetConnected }` |
| `PUT /api/v1/ssh` | `{ enabled, tailnetOnly }` | 200, the new state |

Rule codes: `ssh_not_installed` (503), `ssh_tailnet_not_connected` (409), `ssh_config_not_included` (503).

## Out of scope for now
Changing the port, password sign-in on/off and managing `authorized_keys`.
