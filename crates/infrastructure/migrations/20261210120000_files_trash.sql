-- Items deleted from the files root, kept under <LAR_DATA_DIR>/trash/<id> until purged.
CREATE TABLE files_trash (
    id INTEGER PRIMARY KEY AUTOINCREMENT, -- never reused, so trash/<id> never clashes
    original_path TEXT NOT NULL,          -- relative to the files root
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('file', 'dir', 'symlink')),
    size_bytes INTEGER NOT NULL,
    trashed_at INTEGER NOT NULL           -- Unix seconds, UTC
);
