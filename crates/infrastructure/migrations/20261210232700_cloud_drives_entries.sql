-- Cloud drives (Google Drive through rclone). AUTOINCREMENT so an id is never
-- reused: the rclone config file and the cache folder are named after it.
-- No token here: it lives only in the root-only rclone config file.
-- `client_secret` is the secret of the user's own Google OAuth client
-- ("Desktop app" type), which Google itself says is not confidential; it is
-- kept so a sign-in can be started again without typing it, and is never
-- returned by the API. The database lives in the root-only data directory.
CREATE TABLE cloud_drives_entries (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL UNIQUE,
    provider    TEXT NOT NULL CHECK (provider IN ('googleDrive')),
    client_id     TEXT,
    client_secret TEXT,
    read_only   INTEGER NOT NULL DEFAULT 0,
    auto_mount  INTEGER NOT NULL DEFAULT 1,
    mount_point TEXT,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
