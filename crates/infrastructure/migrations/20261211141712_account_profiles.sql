-- Profile of each account: display name and avatar (a small PNG, JPEG or WebP).
CREATE TABLE account_profiles (
    user_id           INTEGER PRIMARY KEY REFERENCES auth_users (id) ON DELETE CASCADE,
    display_name      TEXT,
    avatar            BLOB,
    avatar_kind       TEXT,
    avatar_updated_at INTEGER
);

-- What was seen of each session's browser, for the sessions list. `id` is the public
-- handle to end a session; it never repeats (AUTOINCREMENT), so an old id cannot hit a new
-- session. Rows go with their session.
CREATE TABLE account_sessions (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    token_hash   BLOB    NOT NULL UNIQUE REFERENCES auth_sessions (token_hash) ON DELETE CASCADE,
    user_agent   TEXT,
    ip           TEXT,
    last_seen_at INTEGER NOT NULL
);
