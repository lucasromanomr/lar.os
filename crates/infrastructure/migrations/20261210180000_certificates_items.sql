-- Certificates Lar serves over HTTPS. Keys and chains live in files under
-- <LAR_DATA_DIR>/certificates/<id>/; this table keeps what the UI lists.
CREATE TABLE certificates_items (
    id         TEXT    PRIMARY KEY,
    source     TEXT    NOT NULL CHECK (source IN ('local', 'acme', 'tailscale')),
    names      TEXT    NOT NULL, -- JSON array of DNS names and IPs
    not_after  INTEGER NOT NULL, -- Unix seconds
    status     TEXT    NOT NULL CHECK (status IN ('active', 'pending', 'failed')),
    last_error TEXT
);
