-- Authenticator key of each user. `enabled_at` stays NULL while setup waits for the first
-- code; `last_step` is the last accepted time step, so a code works only once.
CREATE TABLE two_factor_totp (
    user_id    INTEGER PRIMARY KEY REFERENCES auth_users (id) ON DELETE CASCADE,
    secret     TEXT    NOT NULL,
    enabled_at INTEGER,
    last_step  INTEGER
);

-- Single-use recovery codes, stored as SHA-256 of their normalised text.
CREATE TABLE two_factor_recovery_codes (
    id        INTEGER PRIMARY KEY,
    user_id   INTEGER NOT NULL REFERENCES auth_users (id) ON DELETE CASCADE,
    code_hash TEXT    NOT NULL,
    used_at   INTEGER
);

CREATE INDEX two_factor_recovery_codes_user ON two_factor_recovery_codes (user_id);
