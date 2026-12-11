-- What a link tile shows: the site's icon (default), a plain tile, or a picture at icon_url.
ALTER TABLE links_entries ADD COLUMN icon_kind TEXT NOT NULL DEFAULT 'favicon'; -- favicon | glyph | image
ALTER TABLE links_entries ADD COLUMN icon_url  TEXT;                             -- only for image
