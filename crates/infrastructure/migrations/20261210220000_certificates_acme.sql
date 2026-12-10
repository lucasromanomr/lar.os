-- The owner's domain for Let's Encrypt (one row) and DNS provider tokens.
CREATE TABLE certificates_acme (
    id       INTEGER PRIMARY KEY CHECK (id = 1),
    domain   TEXT    NOT NULL,
    email    TEXT,
    staging  INTEGER NOT NULL DEFAULT 0,
    method   TEXT    NOT NULL CHECK (method IN ('http01', 'dns01'))
);

CREATE TABLE certificates_dns_tokens (
    provider TEXT PRIMARY KEY CHECK (provider IN ('cloudflare')),
    token    TEXT NOT NULL
);
