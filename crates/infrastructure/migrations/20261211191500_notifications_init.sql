-- Notifications for the in-app center, the channels they go out through and
-- how they are delivered. See docs/features/notifications.md.
CREATE TABLE notifications_entries (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    category   TEXT    NOT NULL,
    level      TEXT    NOT NULL CHECK (level IN ('info', 'warning', 'critical')),
    code       TEXT    NOT NULL,
    params     TEXT    NOT NULL DEFAULT '[]', -- JSON array of [name, value] pairs
    message    TEXT    NOT NULL,              -- English, for logs and unknown codes
    created_at INTEGER NOT NULL,              -- Unix seconds, UTC
    read       INTEGER NOT NULL DEFAULT 0 CHECK (read IN (0, 1))
);

CREATE INDEX notifications_entries_unread ON notifications_entries (read);

-- Where notifications go. `secret` holds the webhook URL or the Telegram bot
-- token and never leaves the server; `address` is what may be shown.
CREATE TABLE notifications_channels (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT    NOT NULL,
    kind       TEXT    NOT NULL CHECK (kind IN ('email', 'webhook', 'telegram')),
    address    TEXT    NOT NULL,              -- email address, webhook format or Telegram chat id
    secret     TEXT    NOT NULL DEFAULT '',
    min_level  TEXT    NOT NULL CHECK (min_level IN ('info', 'warning', 'critical')),
    enabled    INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

-- One row: the mail server and quiet hours.
CREATE TABLE notifications_delivery (
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    smtp_host     TEXT,
    smtp_port     INTEGER,
    smtp_security TEXT,
    smtp_username TEXT,
    smtp_password TEXT,
    smtp_from     TEXT,
    quiet_start   INTEGER,                    -- minutes after local midnight
    quiet_end     INTEGER
);
