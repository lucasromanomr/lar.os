-- The Cloudflare tunnel token (one tunnel per server). See docs/features/cloudflare-tunnel.md.
CREATE TABLE cloudflare_tunnel (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    token      TEXT    NOT NULL,
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);
