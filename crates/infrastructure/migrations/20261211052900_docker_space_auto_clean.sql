-- The weekly cleanup of unused Docker images (docs/features/docker-space.md).
-- One row at most: the switch and when it last ran.
CREATE TABLE docker_space_auto_clean (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    enabled     INTEGER NOT NULL DEFAULT 0,  -- 1 when the owner turned it on
    last_run_at INTEGER                      -- Unix seconds of the last cleanup, NULL before the first
);
