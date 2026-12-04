-- Schema version 3: one row per deleted page id, holding the last version it
-- reached, so publishing the id again keeps counting from there. Publishing
-- the id removes its row.

CREATE TABLE deleted_pages (
    id           TEXT    PRIMARY KEY NOT NULL
                         CHECK (length(id) BETWEEN 1 AND 64 AND id NOT GLOB '*[^a-z0-9-]*'),
    last_version INTEGER NOT NULL CHECK (last_version >= 1),
    deleted_ms   INTEGER NOT NULL
) STRICT;
