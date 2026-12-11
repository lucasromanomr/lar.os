-- Dynamic DNS: one setting (row id 1) and how its last attempts went.
CREATE TABLE ddns_settings (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    provider   TEXT    NOT NULL,
    hostname   TEXT    NOT NULL,
    secret     TEXT    NOT NULL,
    enabled    INTEGER NOT NULL,
    ip         TEXT,
    updated_at INTEGER,
    checked_at INTEGER,
    error      TEXT
);
