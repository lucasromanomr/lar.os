-- The file index: names below the files root, searchable at once (docs/features/file-index.md).
-- Kept up to date by a background pass, folder by folder, from each folder's modification time.

-- One row per file or folder below the root (the root itself has no row).
CREATE TABLE files_index_items (
    id          INTEGER PRIMARY KEY,
    path        TEXT    NOT NULL UNIQUE,   -- relative to the files root, '/'-separated
    parent      TEXT    NOT NULL,          -- the folder holding it ('' = the root)
    name        TEXT    NOT NULL,
    folded      TEXT    NOT NULL,          -- name in lower case without accents (domain `fold`)
    depth       INTEGER NOT NULL,          -- 0 for an item in the root: nearest first
    kind        TEXT    NOT NULL,          -- 'file', 'dir' or 'symlink'
    size_bytes  INTEGER NOT NULL,
    modified    INTEGER NOT NULL           -- seconds since the epoch
);
CREATE INDEX files_index_items_parent ON files_index_items (parent);

-- Trigram full-text index over the folded names: substring search, like the disk walk.
CREATE VIRTUAL TABLE files_index_names USING fts5 (
    folded,
    content = 'files_index_items',
    content_rowid = 'id',
    tokenize = 'trigram'
);
CREATE TRIGGER files_index_items_ai AFTER INSERT ON files_index_items BEGIN
    INSERT INTO files_index_names (rowid, folded) VALUES (new.id, new.folded);
END;
CREATE TRIGGER files_index_items_ad AFTER DELETE ON files_index_items BEGIN
    INSERT INTO files_index_names (files_index_names, rowid, folded) VALUES ('delete', old.id, old.folded);
END;
CREATE TRIGGER files_index_items_au AFTER UPDATE ON files_index_items BEGIN
    INSERT INTO files_index_names (files_index_names, rowid, folded) VALUES ('delete', old.id, old.folded);
    INSERT INTO files_index_names (rowid, folded) VALUES (new.id, new.folded);
END;

-- Every folder read so far with the stamp it had ('' = the root).
CREATE TABLE files_index_folders (
    path  TEXT    PRIMARY KEY,
    stamp INTEGER NOT NULL                 -- modification time in nanoseconds
);

-- Whether the index is on, and how far the passes got. On by default.
CREATE TABLE files_index_settings (
    id             INTEGER PRIMARY KEY CHECK (id = 1),
    enabled        INTEGER NOT NULL DEFAULT 1,
    ready          INTEGER NOT NULL DEFAULT 0,
    last_pass      INTEGER,                -- seconds since the epoch
    last_full_pass INTEGER
);
INSERT INTO files_index_settings (id) VALUES (1);
