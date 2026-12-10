-- Apps installed from the store; their containers run as compose project lar-<id>.
CREATE TABLE apps_installed (
    id TEXT PRIMARY KEY NOT NULL,        -- AppId: [a-z0-9][a-z0-9_-]*
    name TEXT NOT NULL,
    icon TEXT NOT NULL,
    web_port INTEGER,                    -- host port of the web page, if any
    web_path TEXT NOT NULL,
    version TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pulling', 'starting', 'ready', 'failed')),
    message TEXT                         -- reason, when status = 'failed'
);
