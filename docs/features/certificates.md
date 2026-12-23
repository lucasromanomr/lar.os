# Certificates (local authority and Let's Encrypt)

## Goal
Real HTTPS on every access path: at home without a domain (local authority), with the owner's domain (Let's Encrypt) and on the tailnet (Tailscale's certificate, see [`tailscale.md`](tailscale.md)). LarOS creates, stores, picks and renews certificates on its own.

## Local authority (HTTPS at home without a domain)
- Turned on with one button. The first time, LarOS creates its own authority: ECDSA P-256 key, valid for 10 years, named "LarOS <server name> (local)".
- The authority carries name constraints: it may only sign names under `local`, `home.arpa` and `localhost`, and private IP ranges (10/8, 172.16/12, 192.168/16, 100.64/10, fc00::/7). Even if its key leaks, it cannot impersonate other sites. The bare server name is deliberately not among them: a DNS constraint also allows every name below it (RFC 5280 §4.2.1.10), so a server called `app` would let the authority sign any `*.app` site.
- With it LarOS issues the server certificate: valid for 90 days, names `<name>.local`, `localhost` and every current private IP of the network interfaces, all inside the constraints, so clients that enforce them accept the chain (by name and by IP). The bare `<name>` is not included: use `<name>.local` or the IP. Renewed with 30 days left or when the names or IP list change (checked hourly); a new server name still fits the same authority.
- Turning local HTTPS on, renewing it and turning it off take turns, from reading the authority to installing or removing the certificate: two clicks never create two authorities, and a renewal under way never serves HTTPS again after it was turned off.
- An authority created by an older version may still list the bare server name; it keeps working, and re-creating it (turn off, turn on, reinstall on devices) drops that name.
- Downloads (with a session):
  - `GET /api/v1/certificates/local-ca.crt`: the authority certificate as DER, for Android, Windows and macOS;
  - `GET /api/v1/certificates/local-ca.mobileconfig`: a profile for iPhone and iPad with the same certificate. The UI explains the extra iOS step: after installing, turn on full trust in Settings › General › About › Certificate Trust Settings.
- Re-creating the authority invalidates what was installed on devices; the UI warns first.
- The authority's private key never leaves the server.

## Own domain (Let's Encrypt)
The owner enters a main domain (for example `home.example.com`). LarOS answers at `home.example.com` and each app can get `<app>.home.example.com`.

### ACME account
- Created on the first issuance, with the owner's optional email. Credentials live in `LAR_DATA_DIR/certificates/acme-account-production.json` or `acme-account-staging.json` (`0600`), one account per environment.
- Environment: Let's Encrypt production. A "Test with the staging environment" setting uses staging, so the issuance limit is not spent while the owner gets the setup right.

### HTTP-01 challenge
- For owners who forwarded ports 80 and 443 on the router, with `LAR_ADDR` on port 80. No wildcard; for now the certificate covers the main domain only (app names need DNS-01).
- LarOS keeps the pending token in memory and answers at `/.well-known/acme-challenge/` (see [`gateway.md`](gateway.md)).
- Planned: before ordering, check that the name resolves to some IP and warn without spending an attempt.

### DNS-01 challenge
- Needs no open port and allows a wildcard: one certificate for `home.example.com` and `*.home.example.com`.
- First provider: Cloudflare, with an API token allowed to edit the zone's DNS (the same token can [connect the tunnel](cloudflare-connect.md)). Other providers come later behind the same port.
- LarOS reads the current Cloudflare credential when it creates and when it cleans up a challenge record.
- LarOS creates the `_acme-challenge` TXT record, waits until Cloudflare's public resolver (`cloudflare-dns.com`, DNS over HTTPS) answers it, polling every 5 s for up to 2 minutes, asks for validation and deletes the TXT at the end, on success or failure.
- Planned: "Use this domain at home" also creates an A record pointing at the server's LAN IP. Some routers block DNS answers with private IPs (rebinding protection); the UI warns if the name does not resolve after creation.

### Renewal
- A daily task (also right after start) issues again when the certificate is missing, failed, has less than 30 days left, no longer covers the configured names or came from another environment than the configured one. Each Let's Encrypt certificate is stored with the environment that issued it (production or staging), so turning the staging test off replaces the untrusted test certificate with a production one on the next run instead of at the end of the renewal window; a certificate recorded before the environment was kept counts as another environment and is issued again once. Planned: Let's Encrypt's renewal window (ARI).
- Failure: the reason is recorded on the certificate (`failed`, `lastError`) and the next daily run tries again. Any step that fails after the attempt started (reading the Cloudflare token, the order, saving, serving) ends in `failed` with its reason.
- While an issuance runs, the row keeps the names and end date of the certificate stored on disk (none for the first one); the new names are written together with the new files. So a failed change (say HTTP-01 to a DNS-01 wildcard) never labels the old certificate with names it does not cover.
- An issuance cut short by a restart stays `pending`; the next run (at start and daily) treats it like a failure and tries again. Planned: retries after 1 h and 6 h, and a notification once the notification center exists. The old certificate stays in use until it expires.
- The new certificate goes live at once, without dropping connections.

## Choosing a certificate
For each HTTPS connection, by requested name:
1. a certificate with that exact name;
2. a wildcard covering the name (one level only);
3. the Tailscale certificate, if the name is the tailnet one;
4. the local certificate, if it exists;
5. with none, the handshake is refused.

No name (access by IP) uses the local certificate.

## Storage
- Each certificate lives in `LAR_DATA_DIR/certificates/<id>/material.json` (`0600`), key and chain in one file replaced by a single rename, so a crash never leaves a new key next to an old certificate. The older two-file layout (`cert.pem`, `key.pem`) is still read and is replaced on the next save. The database (`certificates_*`) keeps names, source, validity, state and last error.
- Private keys never go through the API.

## API
`/api/v1/certificates`, with a session.

| Route | What it does |
|---|---|
| `GET /` | List: names, source (`local`, `acme`, `tailscale`), validity, state (`active`, `pending`, `failed`) and last error |
| `POST /local` | Turn on the local authority and issue the server certificate |
| `DELETE /local` | Turn it off (deletes authority and certificate) |
| `GET /local-ca.crt`, `GET /local-ca.mobileconfig` | The downloads above |
| `GET /acme` | `{ domain, email, staging, method, cloudflareTokenSaved }` (`domain` is `null` until set) |
| `PUT /acme` | `{ domain, email?, staging?, method: "http01" \| "dns01" }`; `dns01` needs a saved Cloudflare token |
| `POST /acme/issue` | Issue now (202; progress shows in `GET /`; 409 while one is running) |
| `DELETE /{id}` | Planned: remove an ACME certificate |
| `PUT /dns/cloudflare` | `{ token }`; LarOS checks the token against the Cloudflare API before saving; 204, the token is never returned |

`GET /.well-known/acme-challenge/{token}` is public (no session) and answers only tokens of a running order.

## Edge cases
- A domain with capitals or a trailing dot: normalised. An IP instead of a domain: refused.
- Two issuances at once: the second gets 409 Conflict. The first reserves the issuance before answering 202, so the second request always gets the 409 itself.
- `LAR_HTTPS_ADDR` already in use: LarOS does not start (the port is bound before the listeners start), instead of running on HTTP alone.
- Shutdown: open HTTPS connections get up to 10 s to finish the request in flight before LarOS exits. A failing `accept` (out of descriptors) is retried after a short pause, not in a tight loop.
- Planned: the Pi clock lagging (no RTC before NTP): if the system date is earlier than LarOS's build date, issuance and renewal pause with a warning.
