-- Whether an app follows its image tags or runs pinned builds.
-- image_pins: JSON object, service name -> `repository[:tag]@sha256:...`.
ALTER TABLE apps_settings ADD COLUMN image_policy TEXT NOT NULL DEFAULT 'follow'
    CHECK (image_policy IN ('follow', 'pinned'));
ALTER TABLE apps_settings ADD COLUMN image_pins TEXT NOT NULL DEFAULT '{}';
