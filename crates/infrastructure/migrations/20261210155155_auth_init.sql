-- Accounts. One administrator for now; more rows when multi-user arrives.
CREATE TABLE auth_users (
    id            INTEGER PRIMARY KEY,
    username      TEXT    NOT NULL UNIQUE,
    password_hash TEXT    NOT NULL,
    created_at    INTEGER NOT NULL DEFAULT (unixepoch())
);

-- Browser sessions. Only the SHA-256 of the token is kept; times are Unix seconds.
CREATE TABLE auth_sessions (
    token_hash BLOB    PRIMARY KEY,
    user_id    INTEGER NOT NULL REFERENCES auth_users (id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE INDEX auth_sessions_expires_at ON auth_sessions (expires_at);
