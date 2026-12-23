CREATE TABLE cloudflare_oauth_grant (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    access_token TEXT NOT NULL,
    refresh_token TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    obtained_at INTEGER NOT NULL,
    reconnect_needed INTEGER NOT NULL DEFAULT 0 CHECK (reconnect_needed IN (0, 1))
);
