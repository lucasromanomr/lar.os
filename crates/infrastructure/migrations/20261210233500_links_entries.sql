-- Link shortcuts pinned to the desktop and the home screen, shown oldest first.
CREATE TABLE links_entries (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    title      TEXT    NOT NULL,             -- 1 to 40 characters
    url        TEXT    NOT NULL,             -- http:// or https:// only
    created_at INTEGER NOT NULL              -- Unix seconds, UTC
);
