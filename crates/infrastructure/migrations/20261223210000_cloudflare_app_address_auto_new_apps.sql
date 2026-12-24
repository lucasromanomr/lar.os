ALTER TABLE cloudflare_app_addresses
    ADD COLUMN auto_new_apps INTEGER NOT NULL DEFAULT 1 CHECK (auto_new_apps IN (0, 1));

-- The app repository upserts for updates, conversions and rollbacks.
-- Only a new row gets the current install default.
CREATE TRIGGER cloudflare_app_address_install_default AFTER INSERT ON apps_installed
    WHEN (SELECT auto_new_apps FROM cloudflare_app_addresses WHERE id = 1) = 0
BEGIN
    INSERT INTO cloudflare_app_address_names (app_id, label, enabled) VALUES (NEW.id, NULL, 0);
END;
