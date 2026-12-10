-- Route ids are never handed out twice. Tailscale exposures and Cloudflare
-- publications keep the id of their route; with plain INTEGER PRIMARY KEY,
-- deleting the newest route let the next one take its id and inherit its
-- publication (Funnel included) without anyone confirming it.
CREATE TABLE gateway_routes_new (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    hostname   TEXT    NOT NULL UNIQUE,
    target     TEXT    NOT NULL,
    gate       INTEGER NOT NULL DEFAULT 1,
    app_id     TEXT,
    enabled    INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
INSERT INTO gateway_routes_new (id, hostname, target, gate, app_id, enabled, created_at)
    SELECT id, hostname, target, gate, app_id, enabled, created_at FROM gateway_routes;
DROP TABLE gateway_routes;
ALTER TABLE gateway_routes_new RENAME TO gateway_routes;

-- Ids already deleted but still named by a publication stay used up as well.
DELETE FROM sqlite_sequence WHERE name = 'gateway_routes';
INSERT INTO sqlite_sequence (name, seq) SELECT 'gateway_routes', max(
    (SELECT coalesce(max(id), 0) FROM gateway_routes),
    (SELECT coalesce(max(route_id), 0) FROM tailscale_exposures),
    (SELECT coalesce(max(route_id), 0) FROM cloudflare_publications)
);
