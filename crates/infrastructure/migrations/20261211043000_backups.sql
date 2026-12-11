-- Backup plans: where copies go (a folder of Files holding a restic repository),
-- what they hold and how many are kept. `password` is the repository key, needed
-- for scheduled runs; it is never returned by the API. `apps` and `folders` are
-- JSON arrays; `apps_all` = 1 copies every installed app and ignores `apps`.
CREATE TABLE backups_plans (
    id           INTEGER PRIMARY KEY,
    name         TEXT    NOT NULL,
    folder       TEXT    NOT NULL UNIQUE,
    password     TEXT    NOT NULL,
    system       INTEGER NOT NULL,
    apps_all     INTEGER NOT NULL,
    apps         TEXT    NOT NULL,
    folders      TEXT    NOT NULL,
    keep_last    INTEGER NOT NULL,
    keep_daily   INTEGER NOT NULL,
    keep_weekly  INTEGER NOT NULL,
    keep_monthly INTEGER NOT NULL,
    stop_apps    INTEGER NOT NULL,
    created_at   INTEGER NOT NULL
);

-- Runs of each plan; `items` is a JSON array of per-item results.
CREATE TABLE backups_runs (
    id          INTEGER PRIMARY KEY,
    plan_id     INTEGER NOT NULL REFERENCES backups_plans (id) ON DELETE CASCADE,
    started_at  INTEGER NOT NULL,
    finished_at INTEGER,
    state       TEXT    NOT NULL,
    items       TEXT    NOT NULL
);

CREATE INDEX backups_runs_plan ON backups_runs (plan_id, id);
