-- A disk got worse (healthy -> warning -> failing). Read by the UI and, later, notifications.
CREATE TABLE disks_alerts (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    disk       TEXT    NOT NULL,             -- kernel name: sda, nvme0n1
    model      TEXT,
    serial     TEXT,
    previous   TEXT    NOT NULL CHECK (previous IN ('healthy', 'unknown', 'warning', 'failing')),
    current    TEXT    NOT NULL CHECK (current IN ('healthy', 'unknown', 'warning', 'failing')),
    issues     TEXT    NOT NULL,             -- comma-separated issue codes
    created_at INTEGER NOT NULL,             -- Unix seconds, UTC
    dismissed  INTEGER NOT NULL DEFAULT 0 CHECK (dismissed IN (0, 1))
);

CREATE INDEX disks_alerts_disk ON disks_alerts (disk, id);
