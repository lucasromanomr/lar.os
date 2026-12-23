-- The parent browser session owns the gate tokens and their expiry.
CREATE TABLE gateway_gate_sessions (
    token_hash BLOB PRIMARY KEY NOT NULL,
    hostname TEXT NOT NULL,
    parent_session_hash BLOB NOT NULL REFERENCES auth_sessions (token_hash) ON DELETE CASCADE
);

CREATE INDEX gateway_gate_sessions_parent_host
    ON gateway_gate_sessions (parent_session_hash, hostname);
