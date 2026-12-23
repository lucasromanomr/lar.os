CREATE TABLE cloudflare_app_addresses (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    laros_name TEXT NOT NULL,
    zone TEXT NOT NULL,
    zone_id TEXT NOT NULL,
    tunnel_id TEXT NOT NULL,
    origin TEXT NOT NULL,
    dns_record_id TEXT,
    created_ingress INTEGER NOT NULL CHECK (created_ingress IN (0, 1))
);
