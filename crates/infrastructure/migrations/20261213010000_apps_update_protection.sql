-- Removing a destination must leave updates blocked until an administrator decides.
CREATE TABLE apps_update_protection (
    app_id TEXT PRIMARY KEY NOT NULL,
    plan_id INTEGER REFERENCES backups_plans(id) ON DELETE SET NULL
);

-- Only non-secret metadata. The actual configuration is in the encrypted snapshot.
CREATE TABLE apps_update_points (
    id INTEGER PRIMARY KEY,
    app_id TEXT NOT NULL,
    plan_id INTEGER NOT NULL REFERENCES backups_plans(id) ON DELETE CASCADE,
    snapshot TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    version TEXT,
    base_hash TEXT NOT NULL,
    rendered_hash TEXT NOT NULL,
    images TEXT NOT NULL,
    tags TEXT NOT NULL,
    skipped TEXT NOT NULL
);
CREATE INDEX apps_points_recent ON apps_update_points(app_id, id DESC);

-- Only a copy may restart automatically, never an interrupted in-place restore.
CREATE TABLE apps_update_stops (
    app_id TEXT PRIMARY KEY NOT NULL,
    containers TEXT NOT NULL
);
