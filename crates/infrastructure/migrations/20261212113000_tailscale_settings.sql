-- Tailscale: the options of the last successful sign-in and, when the owner
-- chose to keep it, the auth key, so Tailscale can be turned back on with one
-- tap (row id 1). The key never leaves the server.
CREATE TABLE tailscale_settings (
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    auth_key      TEXT,
    hostname      TEXT,
    ssh           INTEGER NOT NULL,
    exit_node     INTEGER NOT NULL,
    advertise_lan INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL DEFAULT (unixepoch())
);
