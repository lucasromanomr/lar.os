-- The folders pinned in the Files sidebar, shared by every device. See docs/features/files.md.
-- No row means the person never changed the sidebar and the UI shows its defaults.
CREATE TABLE files_sidebar (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    places     TEXT    NOT NULL,             -- JSON array of paths relative to the files root
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);
