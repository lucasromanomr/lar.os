-- Where a deleted item waits when it stayed on its own disk, relative to the files root
-- (`<disk>/.lar-trash/<random>`). Empty: <LAR_DATA_DIR>/trash/<id>, as before.
ALTER TABLE files_trash ADD COLUMN slot TEXT NOT NULL DEFAULT '';
