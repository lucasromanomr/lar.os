# Security policy

LarOS runs as root on home servers and is often reachable from the internet, so security reports are taken seriously.

## Supported versions

| Version | Security fixes |
|---|---|
| Latest stable release | ✅ |
| Latest beta | ✅ |
| Anything older | ❌ update first |

## Reporting a vulnerability

**Do not open a public issue, discussion or pull request for a vulnerability.**

Report it privately through GitHub: open the repository's **Security** tab and choose **Report a vulnerability** (GitHub private vulnerability reporting). Include:

- the version (Settings › General, or `/opt/lar/VERSION`) and the machine (Raspberry Pi model or x86_64);
- what an attacker can do, and from where (local network, internet, signed-in user);
- steps to reproduce, or a proof of concept;
- any suggested fix.

## What to expect

- An answer within 7 days that the report was received.
- An assessment within 14 days, and a fix plan for confirmed issues.
- A fix released as a new stable version (and beta, if one is current), with a GitHub security advisory that credits you unless you prefer otherwise.
- Please keep the details private until the fixed release is out, or 90 days after your report, whichever comes first.

## Scope

In scope: the `lar` server, its web interface, the installer and updater scripts in this repository, and the release archives published on GitHub Releases.

Out of scope: third-party apps installed from the Store (report those to their authors), Docker, Samba, Tailscale, Cloudflare and other external programs, and attacks that need root access to the machine already.
