-- One row a minute of averaged usage, kept for a week (see docs/features/system-monitor.md).
CREATE TABLE system_history (
    at INTEGER PRIMARY KEY,
    cpu_percent REAL NOT NULL,
    memory_percent REAL NOT NULL,
    temperature_celsius REAL,
    rx_bytes_per_sec INTEGER NOT NULL,
    tx_bytes_per_sec INTEGER NOT NULL,
    lar_cpu_percent REAL NOT NULL,
    lar_memory_bytes INTEGER NOT NULL
);
