-- Name and icon the user chose for an app, and what they add to its
-- services. overrides: JSON object {ports, env, volumes, labels}, each a list
-- (see crates/infrastructure/src/apps/settings_overrides_json.rs).
ALTER TABLE apps_settings ADD COLUMN display_name TEXT;
ALTER TABLE apps_settings ADD COLUMN icon_url TEXT;
ALTER TABLE apps_settings ADD COLUMN overrides TEXT NOT NULL DEFAULT '{}';
