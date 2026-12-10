-- Public links to a file or folder of the files root (docs/features/share-links.md).
CREATE TABLE share_links_links (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    token_hash BLOB NOT NULL UNIQUE,      -- SHA-256 of the URL token; the token itself is never stored
    path TEXT NOT NULL,                   -- relative to the files root
    is_folder INTEGER NOT NULL CHECK (is_folder IN (0, 1)),
    password_hash TEXT,                   -- Argon2 PHC string, NULL when open
    created_at INTEGER NOT NULL,          -- Unix seconds, UTC
    expires_at INTEGER,                   -- Unix seconds, NULL = never
    max_downloads INTEGER CHECK (max_downloads IS NULL OR max_downloads > 0),
    downloads INTEGER NOT NULL DEFAULT 0
);

-- Unlock grants handed out after the right password, one hour each.
CREATE TABLE share_links_grants (
    token_hash BLOB PRIMARY KEY,          -- SHA-256 of the cookie value
    link_id INTEGER NOT NULL REFERENCES share_links_links (id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
);
CREATE INDEX share_links_grants_link ON share_links_grants (link_id);
