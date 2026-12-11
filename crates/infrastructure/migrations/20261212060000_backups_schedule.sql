-- A plan's own timetable and its monthly restore test.
-- `schedule_weekday` is a lowercase English weekday, NULL for every day;
-- `schedule_minute` is minutes after local midnight.
ALTER TABLE backups_plans ADD COLUMN schedule_enabled INTEGER NOT NULL DEFAULT 0;
ALTER TABLE backups_plans ADD COLUMN schedule_weekday TEXT;
ALTER TABLE backups_plans ADD COLUMN schedule_minute INTEGER NOT NULL DEFAULT 180;
ALTER TABLE backups_plans ADD COLUMN restore_test INTEGER NOT NULL DEFAULT 1;
-- When the timetable last changed: moments before it are never caught up.
ALTER TABLE backups_plans ADD COLUMN schedule_since INTEGER NOT NULL DEFAULT 0;

-- The newest restore test: when it ran, the failure code (NULL = passed), the
-- item restored (a restic tag) and the stale items (JSON array of tags).
ALTER TABLE backups_plans ADD COLUMN test_at INTEGER;
ALTER TABLE backups_plans ADD COLUMN test_code TEXT;
ALTER TABLE backups_plans ADD COLUMN test_restored TEXT;
ALTER TABLE backups_plans ADD COLUMN test_stale TEXT;
