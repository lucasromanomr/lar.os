-- GPU access per app: 'none' keeps the app's file, 'auto' adds what the server has.
ALTER TABLE apps_settings ADD COLUMN gpu TEXT NOT NULL DEFAULT 'none' CHECK (gpu IN ('none', 'auto'));
