-- Server-wide preferences, one row per setting. A missing row means "use the default".
CREATE TABLE settings_values (
    key        TEXT    PRIMARY KEY,            -- camelCase setting name, e.g. 'updateChannel'
    value      TEXT    NOT NULL,               -- JSON
    updated_at INTEGER NOT NULL DEFAULT (unixepoch())
);
