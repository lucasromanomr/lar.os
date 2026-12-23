CREATE TABLE cloudflare_app_address_names (
    app_id TEXT PRIMARY KEY NOT NULL REFERENCES apps_installed (id) ON DELETE CASCADE,
    label TEXT COLLATE NOCASE UNIQUE,
    enabled INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    CHECK (label IS NOT NULL OR enabled = 0)
);

-- Routing views and pending gate exchanges both depend on this revision.
CREATE TABLE cloudflare_app_address_revision (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    revision INTEGER NOT NULL
);
INSERT INTO cloudflare_app_address_revision (id, revision) VALUES (1, 0);

-- Existing gate rows do not record the associated app. Issue new ones on demand.
DELETE FROM gateway_gate_sessions;
ALTER TABLE gateway_gate_sessions ADD COLUMN app_id TEXT REFERENCES apps_installed (id) ON DELETE CASCADE;
CREATE INDEX gateway_gate_sessions_app ON gateway_gate_sessions (app_id);
CREATE INDEX gateway_gate_sessions_host ON gateway_gate_sessions (hostname);

CREATE TRIGGER cloudflare_app_address_preference_insert AFTER INSERT ON cloudflare_app_address_names
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_preference_update AFTER UPDATE ON cloudflare_app_address_names
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_preference_delete AFTER DELETE ON cloudflare_app_address_names
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_scope_insert AFTER INSERT ON cloudflare_app_addresses
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
    DELETE FROM gateway_gate_sessions WHERE app_id IS NOT NULL;
END;

CREATE TRIGGER cloudflare_app_address_scope_update AFTER UPDATE ON cloudflare_app_addresses
    WHEN OLD.laros_name IS NOT NEW.laros_name OR OLD.zone IS NOT NEW.zone OR OLD.tunnel_id IS NOT NEW.tunnel_id OR OLD.zone_id IS NOT NEW.zone_id
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
    DELETE FROM gateway_gate_sessions WHERE app_id IS NOT NULL;
END;

CREATE TRIGGER cloudflare_app_address_scope_delete AFTER DELETE ON cloudflare_app_addresses
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
    DELETE FROM gateway_gate_sessions WHERE app_id IS NOT NULL;
END;

CREATE TRIGGER cloudflare_app_address_install_insert AFTER INSERT ON apps_installed
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_install_update AFTER UPDATE ON apps_installed
    WHEN OLD.id IS NOT NEW.id OR OLD.web_port IS NOT NEW.web_port OR OLD.web_scheme IS NOT NEW.web_scheme
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
    DELETE FROM gateway_gate_sessions WHERE app_id = OLD.id;
END;

CREATE TRIGGER cloudflare_app_address_install_delete AFTER DELETE ON apps_installed
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_route_insert AFTER INSERT ON gateway_routes
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_route_update AFTER UPDATE ON gateway_routes
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_route_delete AFTER DELETE ON gateway_routes
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_publication_insert AFTER INSERT ON cloudflare_publications
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_publication_update AFTER UPDATE ON cloudflare_publications
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;

CREATE TRIGGER cloudflare_app_address_publication_delete AFTER DELETE ON cloudflare_publications
BEGIN
    UPDATE cloudflare_app_address_revision SET revision = revision + 1 WHERE id = 1;
END;
