-- Host names published through the Cloudflare tunnel. See docs/features/cloudflare-tunnel.md.
-- dns_record_id and created_route say what Lar created, so unpublishing removes only that.
CREATE TABLE cloudflare_publications (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    hostname      TEXT    NOT NULL UNIQUE,
    zone_id       TEXT    NOT NULL,
    dns_record_id TEXT,
    route_id      INTEGER,
    created_route INTEGER NOT NULL DEFAULT 0,
    created_at    INTEGER NOT NULL DEFAULT (unixepoch())
);
