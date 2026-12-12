CREATE TABLE app_access_groups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    revision INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE app_group_members (
    group_id INTEGER NOT NULL REFERENCES app_access_groups(id) ON DELETE CASCADE,
    user_id INTEGER NOT NULL REFERENCES auth_users(id) ON DELETE CASCADE,
    PRIMARY KEY (group_id, user_id)
);
CREATE INDEX app_group_user ON app_group_members(user_id);
CREATE TABLE app_group_grants (
    group_id INTEGER NOT NULL REFERENCES app_access_groups(id) ON DELETE CASCADE,
    app_id TEXT NOT NULL,
    PRIMARY KEY (group_id, app_id)
);
