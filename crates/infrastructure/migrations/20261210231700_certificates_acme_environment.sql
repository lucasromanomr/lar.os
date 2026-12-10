-- The Let's Encrypt environment ('production' or 'staging') that issued an
-- ACME certificate, so renewal can replace a staging test certificate once
-- the owner switches to production. NULL for other sources and for rows
-- written before this column existed.
ALTER TABLE certificates_items
    ADD COLUMN acme_environment TEXT CHECK (acme_environment IN ('production', 'staging'));
