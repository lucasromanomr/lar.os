# File requests

An administrator chooses **Request files** in Files. Each request creates a separate private
inbox at the root of Files. The owner picks a deadline, a total byte budget and a per-file
limit. The link and QR code appear once. They use the address of the current browser, which
may only be reachable on the local network. LarOS does not publish a port or open a tunnel.

The same sheet lists requests with their expiry, received count, usage, and a shortcut to
open the inbox. Revoking or deleting a request keeps the files. Only trusted administrators
should have access to the server's Files root. Do not share an inbox for reading.

## Boundaries

- Admin routes under `/api/v1/file-requests` list, create and revoke. A member cannot manage
  requests. The secret is 32 random bytes. Only SHA-256 is persisted. The URL fragment on
  `/request#…` stays out of HTTP logs and referrers. The guest page skips sign-in entirely.
- Public `GET /api/public/file-requests` accepts the secret in a request header. The only
  public details are expiry and per-file size. A raw POST with the same header and an
  encoded file name delivers one file. No listing, owner path, file name, history, download,
  replacement, deletion or arbitrary directory selection. Unknown, expired, exhausted and
  revoked links all return 404. Public replies and new secrets are never cached.
- Up to 30 days, 1 GiB per file, 10 GiB and 500 files per request. Require a nonzero known
  length and match it against the stream. At most three transfers per request and eight
  total run at once. A transfer times out after 15 minutes. Check the link and budget before
  receiving bytes and again at the atomic quota update immediately before publication.
- Use a private local Linux filesystem supporting unnamed temporary files. Pin the inbox by
  device and inode, reject links and refuse deliveries if the folder has moved. Interrupted
  transfers leave no visible or partial files. Prefix each file with a random identifier
  so two guests can send the same name without revealing a collision. Publish without
  replacement. Count bytes before publishing so an interruption during that final step can
  consume quota but cannot bypass it. A successful delivery notifies the owner without
  transmitting the guest's file name or the secret.
