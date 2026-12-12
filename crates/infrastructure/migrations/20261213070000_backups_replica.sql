-- Only an explicitly selected plan receives a separate Drive repository.
CREATE TABLE backups_replicas (
    plan_id INTEGER PRIMARY KEY REFERENCES backups_plans(id) ON DELETE CASCADE,
    drive_id INTEGER NOT NULL REFERENCES cloud_drives_entries(id) ON DELETE CASCADE,
    repo TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    keep_last INTEGER NOT NULL CHECK (keep_last BETWEEN 1 AND 100),
    sent INTEGER NOT NULL DEFAULT 0,
    missed INTEGER NOT NULL DEFAULT 0,
    last_sent INTEGER,
    retry_at INTEGER
);

CREATE TABLE backups_replica_queue (
    id INTEGER PRIMARY KEY,
    plan_id INTEGER NOT NULL REFERENCES backups_replicas(plan_id) ON DELETE CASCADE,
    snapshot TEXT NOT NULL,
    UNIQUE (plan_id, snapshot)
);

-- Enqueue exactly once as part of the commit that publishes a successful local run.
CREATE TRIGGER backups_enqueue_replica AFTER UPDATE OF state ON backups_runs
WHEN NEW.state = 'done' AND OLD.state = 'running'
 AND EXISTS (SELECT 1 FROM backups_replicas WHERE plan_id = NEW.plan_id)
BEGIN
    INSERT INTO backups_replica_queue (plan_id, snapshot)
      SELECT NEW.plan_id, json_extract(item.value, '$.snapshot')
      FROM json_each(NEW.items) AS item
      WHERE json_extract(item.value, '$.snapshot') IS NOT NULL
      ON CONFLICT(plan_id, snapshot) DO NOTHING;
END;
