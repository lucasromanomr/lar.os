-- Where the store reads apps from. The built-in row stands for LAR_STORE_URL:
-- its address comes from the configuration, so it is stored empty.
CREATE TABLE store_sources (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    url TEXT NOT NULL,
    kind TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    builtin INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX store_sources_url ON store_sources (url) WHERE builtin = 0;

INSERT INTO store_sources (id, name, url, kind, enabled, builtin, added_at)
VALUES ('casaos', 'CasaOS', '', 'casaos', 1, 1, 0);
