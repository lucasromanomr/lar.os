-- The catalog's install notes (default sign-in, first steps), kept with the
-- app so they stay readable after the catalog changes. NULL when none.
ALTER TABLE apps_installed ADD COLUMN notes_en TEXT;
ALTER TABLE apps_installed ADD COLUMN notes_pt_br TEXT;
