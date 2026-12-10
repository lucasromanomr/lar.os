-- Folders shared on the LAN over SMB. Names are unique without case, as SMB clients see them.
CREATE TABLE shares_items (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    path         TEXT    NOT NULL,
    read_only    INTEGER NOT NULL DEFAULT 0,
    guest_access INTEGER NOT NULL DEFAULT 0,
    -- JSON array of Lar usernames allowed to sign in.
    users        TEXT    NOT NULL DEFAULT '[]'
);

-- The Time Machine destination. One row at most; missing means the defaults (off).
CREATE TABLE shares_time_machine (
    id       INTEGER PRIMARY KEY CHECK (id = 1),
    enabled  INTEGER NOT NULL,
    name     TEXT    NOT NULL,
    path     TEXT    NOT NULL,
    quota_gb INTEGER,
    users    TEXT    NOT NULL DEFAULT '[]'
);
