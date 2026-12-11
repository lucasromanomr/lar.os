-- Whether an app's page opens in a LarOS window instead of a browser tab.
ALTER TABLE apps_settings ADD COLUMN open_in_window INTEGER NOT NULL DEFAULT 0;
