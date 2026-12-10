-- Whether an app's web page answers HTTP or HTTPS (the catalog's `scheme`).
ALTER TABLE apps_installed ADD COLUMN web_scheme TEXT NOT NULL DEFAULT 'http';
