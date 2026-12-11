-- The installed apps each member may use (docs/features/app-access.md). Administrators
-- use every app and have no rows here.
CREATE TABLE app_access_grants (
    user_id INTEGER NOT NULL REFERENCES auth_users (id) ON DELETE CASCADE,
    app_id  TEXT    NOT NULL,
    PRIMARY KEY (user_id, app_id)
);
