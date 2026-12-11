-- Several users: each account is an administrator or a member. Accounts made before this
-- (the first account) run the server, so they become administrators.
ALTER TABLE auth_users ADD COLUMN role TEXT NOT NULL DEFAULT 'admin' CHECK (role IN ('admin', 'member'));
