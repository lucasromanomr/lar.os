-- Apps published on the tailnet or through Funnel. See docs/features/tailscale.md.
-- No foreign key to gateway_routes: an exposure whose route is gone is cleaned
-- up at startup, together with its Tailscale serve entry.
CREATE TABLE tailscale_exposures (
    id            INTEGER PRIMARY KEY,
    route_id      INTEGER NOT NULL,
    mode          TEXT    NOT NULL CHECK (mode IN ('tailnet', 'funnel')),
    port          INTEGER NOT NULL UNIQUE,
    internal_port INTEGER NOT NULL,
    created_at    INTEGER NOT NULL DEFAULT (unixepoch())
);
