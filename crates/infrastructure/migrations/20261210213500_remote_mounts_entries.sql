-- Remote SMB / NFS mounts. AUTOINCREMENT so an id is never reused: the
-- credentials file name and the in-memory error memory are keyed by it.
-- `password` is clear text on purpose: mount.cifs needs the real password at
-- every mount, exactly like an fstab credentials file. The database lives in
-- the root-only data directory and the API never returns this column.
CREATE TABLE remote_mounts_entries (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL UNIQUE,
    kind        TEXT NOT NULL CHECK (kind IN ('smb', 'nfs')),
    host        TEXT NOT NULL,
    share       TEXT NOT NULL,
    username    TEXT,
    password    TEXT,
    version     TEXT,
    read_only   INTEGER NOT NULL DEFAULT 0,
    auto_mount  INTEGER NOT NULL DEFAULT 1,
    mount_point TEXT,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
