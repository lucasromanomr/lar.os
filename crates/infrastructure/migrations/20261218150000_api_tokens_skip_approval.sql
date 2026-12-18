-- A token whose owner lets it make sensitive changes without asking each time.
ALTER TABLE api_tokens ADD COLUMN skip_approval INTEGER NOT NULL DEFAULT 0;
