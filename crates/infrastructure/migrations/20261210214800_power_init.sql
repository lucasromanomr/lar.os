-- The single scheduled restart or shutdown (row id 1), in the server's local time.
CREATE TABLE power_schedule (
    id            INTEGER PRIMARY KEY CHECK (id = 1),
    enabled       INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    action        TEXT    NOT NULL CHECK (action IN ('restart', 'shutdown')),
    weekday       TEXT    CHECK (weekday IN ('monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday')),
    minute_of_day INTEGER NOT NULL CHECK (minute_of_day BETWEEN 0 AND 1439),  -- NULL weekday = daily
    updated_at    INTEGER NOT NULL                                           -- Unix seconds, UTC
);

-- Machines that can be woken with a magic packet.
CREATE TABLE power_wol_devices (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT    NOT NULL,
    mac        TEXT    NOT NULL UNIQUE,      -- AA:BB:CC:DD:EE:FF
    created_at INTEGER NOT NULL              -- Unix seconds, UTC
);

-- Tariff and estimate settings (row id 1).
CREATE TABLE power_energy_settings (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    tariff_per_kwh      REAL    NOT NULL,
    currency            TEXT    NOT NULL,
    estimate_idle_watts REAL    NOT NULL,
    estimate_max_watts  REAL    NOT NULL
);

-- Energy used per clock hour. Kept 400 days.
CREATE TABLE power_energy_hourly (
    hour_start INTEGER PRIMARY KEY,          -- Unix seconds, UTC, multiple of 3600
    wh         REAL    NOT NULL
);
