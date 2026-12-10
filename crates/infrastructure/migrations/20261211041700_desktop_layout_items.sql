-- Where each icon sits on the computer desktop (docs/features/desktop-icons.md).
CREATE TABLE desktop_layout_items (
    id       TEXT    PRIMARY KEY,            -- e.g. app:jellyfin, link:3
    x        INTEGER NOT NULL,               -- CSS pixels from the desktop's left
    y        INTEGER NOT NULL,               -- CSS pixels from the desktop's top
    position INTEGER NOT NULL                -- order the interface sent them in
);
