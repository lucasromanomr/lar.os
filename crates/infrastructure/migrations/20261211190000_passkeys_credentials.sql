-- WebAuthn passkeys. `credential_id` is the authenticator's id (unique across users);
-- `public_key` the COSE key; `rp_id` the host name it was made for.
CREATE TABLE passkeys_credentials (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id       INTEGER NOT NULL REFERENCES auth_users (id) ON DELETE CASCADE,
    credential_id BLOB    NOT NULL UNIQUE,
    public_key    BLOB    NOT NULL,
    sign_count    INTEGER NOT NULL DEFAULT 0,
    rp_id         TEXT    NOT NULL,
    name          TEXT    NOT NULL,
    backed_up     INTEGER NOT NULL DEFAULT 0,
    created_at    INTEGER NOT NULL,
    last_used_at  INTEGER
);

CREATE INDEX passkeys_credentials_user ON passkeys_credentials (user_id);
