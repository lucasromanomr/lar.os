-- Preserve the original selection semantics for existing plans.
ALTER TABLE backups_plans ADD COLUMN profile TEXT NOT NULL DEFAULT 'legacy';
