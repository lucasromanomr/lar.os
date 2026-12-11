-- UPS: what LarOS does when the power fails (row id 1; defaults until saved).
CREATE TABLE ups_settings (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    shutdown    INTEGER NOT NULL,
    shutdown_at INTEGER NOT NULL
);
