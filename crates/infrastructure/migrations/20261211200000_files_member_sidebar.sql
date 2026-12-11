-- Each member's own Files sidebar (paths relative to their home folder). The
-- administrators share the single row of files_sidebar. See docs/features/member-home.md.
CREATE TABLE files_member_sidebar (
    user_id    INTEGER PRIMARY KEY REFERENCES auth_users (id) ON DELETE CASCADE,
    places     TEXT    NOT NULL,             -- JSON array of paths relative to the home folder
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);
