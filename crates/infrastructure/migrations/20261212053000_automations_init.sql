-- Automations: a trigger and an action, both stored as short text (see src/automations/codec.rs).
CREATE TABLE automations_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    trigger TEXT NOT NULL,
    action TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    last_at INTEGER,
    last_error TEXT
);
