-- An item being moved into the trash, restored or purged is "pending": hidden
-- from the list and claimed by one operation, so no other request can act on
-- it until its files are where the row says.
ALTER TABLE files_trash ADD COLUMN pending INTEGER NOT NULL DEFAULT 0;
