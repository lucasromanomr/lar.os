-- The confirmed primary-link choice. One row at most; NULL interface = automatic.
CREATE TABLE network_settings (
    id                INTEGER PRIMARY KEY CHECK (id = 1),
    primary_interface TEXT
);
