-- Folders of the files root shared with a member (docs/features/shared-folders.md).
CREATE TABLE shared_folders_grants (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id  INTEGER NOT NULL REFERENCES auth_users (id) ON DELETE CASCADE,
    path     TEXT    NOT NULL,             -- relative to the files root, never empty
    writable INTEGER NOT NULL DEFAULT 0,
    UNIQUE (user_id, path)
);
