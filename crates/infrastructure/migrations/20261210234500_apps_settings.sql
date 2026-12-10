-- What the user changed about an installed app (see docs/features/apps.md).
-- No foreign key to apps_installed: that record is saved with INSERT OR
-- REPLACE, which would cascade; removing an app deletes its row instead.
CREATE TABLE apps_settings (
    app_id      TEXT    PRIMARY KEY,
    auto_update INTEGER NOT NULL DEFAULT 0 CHECK (auto_update IN (0, 1)),
    restart     TEXT    CHECK (restart IN ('no', 'always', 'unless-stopped', 'on-failure')),
    memory_mib  INTEGER CHECK (memory_mib > 0),
    read_only   TEXT    NOT NULL DEFAULT '[]',  -- JSON array of host paths
    network     TEXT    NOT NULL DEFAULT 'default' CHECK (network IN ('default', 'host', 'shared'))
);
