# Certificates (local authority and Let's Encrypt)

## Goal
Real HTTPS on every access path: at home without a domain (local authority), with the owner's domain (Let's Encrypt) and on the tailnet (Tailscale's certificate, see [`tailscale.md`](tailscale.md)). Lar creates, stores, picks and renews certificates on its own.

## Local authority (HTTPS at home without a domain)
- Turned on with one button. The first time, Lar creates its own authority: ECDSA P-256 key, valid for 10 years, named "Lar <server name> (local)".
- The authority carries name constraints: it may only sign `<name>`, `*.local`, `*.home.arpa`, `localhost` and private IP ranges (10/8, 172.16/12, 192.168/16, 100.64/10, fc00::/7). Even if its key leaks, it cannot impersonate other sites.
- With it Lar issues the server certificate: valid for 90 days, names `<name>`, `<name>.local`, `localhost` and every current private IP of the network interfaces. Renewed with 30 days left or when the IP list changes (checked hourly).
- Downloads (with a session):
  - `GET /api/v1/certificates/local-ca.crt`: the authority certificate as DER, for Android, Windows and macOS;
  - `GET /api/v1/certificates/local-ca.mobileconfig`: a profile for iPhone and iPad with the same certificate. The UI explains the extra iOS step: after installing, turn on full trust in Settings › General › About › Certificate Trust Settings.
- Re-creating the authority invalidates what was installed on devices; the UI warns first.
- The authority's private key never leaves the server.

## Own domain (Let's Encrypt)
The owner enters a main domain (for example `home.example.com`). Lar answers at `home.example.com` and each app can get `<app>.home.example.com`.

### ACME account
- Created on the first issuance, with the owner's optional email. The account key lives in `LAR_DATA_DIR/certificates/acme-account.json` (`0600`).
- Environment: Let's Encrypt production. A "Test with the staging environment" setting uses staging, so the issuance limit is not spent while the owner gets the setup right.

### HTTP-01 challenge
- For owners who forwarded ports 80 and 443 on the router. One certificate per name (no wildcard).
- Lar keeps the pending token in memory and answers at `/.well-known/acme-challenge/` (see [`gateway.md`](gateway.md)).
- Before ordering, Lar checks that the name resolves to some IP; if not, it warns without spending an attempt.

### DNS-01 challenge
- Needs no open port and allows a wildcard: one certificate for `home.example.com` and `*.home.example.com`.
- First provider: Cloudflare, with an API token allowed to edit the zone's DNS (the same token can serve the tunnel). Other providers come later behind the same port.
- Lar creates the `_acme-challenge` TXT record, waits for it to show up on the zone's authoritative name servers (direct query, up to 2 minutes), asks for validation and deletes the TXT at the end, on success or failure.
- Optional: "Use this domain at home" also creates an A record pointing at the server's LAN IP. Some routers block DNS answers with private IPs (rebinding protection); the UI warns if the name does not resolve after creation.

### Renewal
- A daily task renews anything with less than 30 days left, or earlier if Let's Encrypt asks through its renewal window (ARI).
- Failure: retry after 1 h, 6 h and then every 24 h, with a notification once the notification center exists. The old certificate stays in use until it expires.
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
- Each certificate lives in `LAR_DATA_DIR/certificates/<id>/` as `cert.pem` (chain) and `key.pem` (`0600`). The database (`certificates_*`) keeps names, source, validity, state and last error.
- Private keys never go through the API.

## API
`/api/v1/certificates`, with a session.

| Route | What it does |
|---|---|
| `GET /` | List: names, source (`local`, `acme`, `tailscale`), validity, state (`active`, `pending`, `failed`) and last error |
| `POST /local` | Turn on the local authority and issue the server certificate |
| `DELETE /local` | Turn it off (deletes authority and certificate) |
| `GET /local-ca.crt`, `GET /local-ca.mobileconfig` | The downloads above |
| `PUT /acme` | `{ email?, staging, domain, challenge: "http01" \| "dns01", dnsProvider?: "cloudflare", lanRecord }` |
| `POST /acme/issue` | Issue now (202; progress shows in `GET /`) |
| `DELETE /{id}` | Remove an ACME certificate |
| `PUT /dns/cloudflare` | `{ apiToken }`; Lar checks the token against the API before saving and only returns `{ configured: true }` |

## Edge cases
- A domain with capitals or a trailing dot: normalised. An IP instead of a domain: refused.
- Two issuances for the same domain at once: the second waits for the first.
- The Pi clock lagging (no RTC before NTP): if the system date is earlier than Lar's build date, issuance and renewal pause with a warning.
