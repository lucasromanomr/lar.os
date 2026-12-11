-- Token options: `simulate` makes changes dry runs; `confirm_all` holds every change for
-- approval, not only the sensitive ones.
ALTER TABLE api_tokens ADD COLUMN simulate INTEGER NOT NULL DEFAULT 0;
ALTER TABLE api_tokens ADD COLUMN confirm_all INTEGER NOT NULL DEFAULT 0;

-- Sensitive changes asked for by API tokens, waiting for (or past) the owner's answer.
-- `digest` fingerprints method, path and body, so an approval fits that request only.
CREATE TABLE approvals_requests (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id     INTEGER NOT NULL REFERENCES auth_users (id) ON DELETE CASCADE,
    token_id    INTEGER NOT NULL REFERENCES api_tokens (id) ON DELETE CASCADE,
    token_name  TEXT    NOT NULL,
    method      TEXT    NOT NULL,
    path        TEXT    NOT NULL,
    body        TEXT,
    digest      BLOB    NOT NULL,
    status      TEXT    NOT NULL DEFAULT 'pending',
    created_at  INTEGER NOT NULL,
    decided_at  INTEGER
);

CREATE INDEX approvals_requests_user ON approvals_requests (user_id, id);
