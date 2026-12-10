-- Host names the gateway hands to apps. See docs/features/gateway.md.
CREATE TABLE gateway_routes (
    id         INTEGER PRIMARY KEY,
    hostname   TEXT    NOT NULL UNIQUE,
    target     TEXT    NOT NULL,
    gate       INTEGER NOT NULL DEFAULT 1,
    app_id     TEXT,
    enabled    INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
