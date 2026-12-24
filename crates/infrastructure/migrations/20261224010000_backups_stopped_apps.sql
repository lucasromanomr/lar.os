-- Apps stopped for their own copy, until they run again: started at the next boot when LarOS
-- stops in the middle of the copy.
CREATE TABLE backups_stopped_apps (
    app_id TEXT PRIMARY KEY NOT NULL
) STRICT;
