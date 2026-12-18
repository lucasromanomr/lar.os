-- A missing dependency remains visible, even after an uninstall. Explicit delete
-- handles cleanup because refreshing an app row uses INSERT OR REPLACE.
CREATE TABLE app_dependencies (
    owner       TEXT NOT NULL,
    target      TEXT NOT NULL,
    required    INTEGER NOT NULL CHECK (required IN (0, 1)),
    approved    INTEGER NOT NULL CHECK (approved IN (0, 1) AND approved <= required),
    CHECK (owner <> target),
    PRIMARY KEY (owner, target)
);
CREATE INDEX app_dependencies_target ON app_dependencies(target);
