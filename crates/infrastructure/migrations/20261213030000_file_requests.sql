-- Revoking a request removes the only credential lookup, not its files.
CREATE TABLE file_requests (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    token_hash BLOB NOT NULL UNIQUE,
    folder TEXT NOT NULL UNIQUE,
    identity TEXT NOT NULL,
    expires_at INTEGER NOT NULL,
    total INTEGER NOT NULL,
    per_file INTEGER NOT NULL,
    used INTEGER NOT NULL DEFAULT 0 CHECK (used BETWEEN 0 AND total),
    received INTEGER NOT NULL DEFAULT 0
);
