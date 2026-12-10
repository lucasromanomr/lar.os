-- Import jobs (docs/features/imports.md): the last 100 finished ones plus any still queued or running.
CREATE TABLE imports_jobs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL,                 -- relative to the files root
    destination TEXT NOT NULL,            -- relative to the files root
    mode TEXT NOT NULL CHECK (mode IN ('copy', 'move')),
    filter TEXT NOT NULL CHECK (filter IN ('all', 'media')),
    organize TEXT NOT NULL CHECK (organize IN ('none', 'by-date')),
    skip_duplicates INTEGER NOT NULL CHECK (skip_duplicates IN (0, 1)),
    status TEXT NOT NULL CHECK (status IN ('queued', 'running', 'done', 'failed', 'cancelled')),
    files_total INTEGER NOT NULL DEFAULT 0,
    files_done INTEGER NOT NULL DEFAULT 0,
    files_skipped INTEGER NOT NULL DEFAULT 0,
    files_failed INTEGER NOT NULL DEFAULT 0,
    bytes_total INTEGER NOT NULL DEFAULT 0,
    bytes_done INTEGER NOT NULL DEFAULT 0,
    errors TEXT NOT NULL DEFAULT '[]',    -- JSON array of strings, at most 50
    created_at INTEGER NOT NULL,          -- Unix seconds, UTC
    started_at INTEGER,
    finished_at INTEGER
);
