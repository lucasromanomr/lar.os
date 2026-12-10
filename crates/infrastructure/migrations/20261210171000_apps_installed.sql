-- Apps the Lar installed. Containers live in Docker; this is the record that
-- says which Compose projects are ours and how to show and update them.
CREATE TABLE apps_installed (
    id           TEXT    PRIMARY KEY,           -- AppId; project is lar-<id>
    name         TEXT    NOT NULL,
    icon         TEXT,
    web_port     INTEGER CHECK (web_port BETWEEN 1 AND 65535),
    web_path     TEXT    NOT NULL DEFAULT '/',
    source_kind  TEXT    NOT NULL CHECK (source_kind IN ('store', 'custom', 'imported')),
    source_ref   TEXT,                          -- store app id, or the system it was imported from
    version      TEXT,
    installed_at INTEGER NOT NULL               -- Unix seconds
);
