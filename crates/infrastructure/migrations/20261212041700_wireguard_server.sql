-- LarOS's own WireGuard server: one row, made on the first setup.
-- Keys are base64; the private key never leaves the server except inside
-- `/etc/wireguard/larwg0.conf` (mode 0600).
CREATE TABLE wireguard_server (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    private_key TEXT    NOT NULL,
    public_key  TEXT    NOT NULL,
    endpoint    TEXT    NOT NULL,
    port        INTEGER NOT NULL,
    subnet      TEXT    NOT NULL,
    route_all   INTEGER NOT NULL,
    dns         TEXT    NOT NULL,
    enabled     INTEGER NOT NULL
);

-- Devices (peers). The private key is kept so the `.conf` and QR code can be
-- shown again later.
CREATE TABLE wireguard_clients (
    id            INTEGER PRIMARY KEY,
    name          TEXT    NOT NULL UNIQUE,
    address       TEXT    NOT NULL UNIQUE,
    private_key   TEXT    NOT NULL,
    public_key    TEXT    NOT NULL,
    preshared_key TEXT    NOT NULL,
    enabled       INTEGER NOT NULL,
    created_at    INTEGER NOT NULL
);
