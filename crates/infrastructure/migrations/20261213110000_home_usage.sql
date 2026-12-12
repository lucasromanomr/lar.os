CREATE TABLE home_usage (
    user_id INTEGER PRIMARY KEY REFERENCES auth_users(id) ON DELETE CASCADE,
    limit_mib INTEGER CHECK(limit_mib BETWEEN 1 AND 1073741824),
    bytes INTEGER,
    partial INTEGER NOT NULL DEFAULT 0,
    sampled_at INTEGER,
    warned INTEGER NOT NULL DEFAULT 0
);
