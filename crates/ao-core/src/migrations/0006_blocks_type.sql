-- Schema version 6: block pages. SQLite can't change a CHECK in place, so
-- `pages` is rebuilt with `blocks` added to its type list. The runner turns
-- foreign keys off around this script (otherwise dropping `pages` fails),
-- runs `PRAGMA foreign_key_check` before committing, and writes a backup,
-- `<database>.pre-v6`, before it starts. Columns are listed by name, in the
-- order version 5 has them.

CREATE TABLE pages_new (
    id                           TEXT    PRIMARY KEY NOT NULL
                                         CHECK (length(id) BETWEEN 1 AND 64 AND id NOT GLOB '*[^a-z0-9-]*'),
    type                         TEXT    NOT NULL
                                         CHECK (type IN ('options', 'decisions', 'plan', 'draft', 'checks', 'work', 'report', 'blocks')),
    title                        TEXT    NOT NULL,
    session_id                   TEXT    NOT NULL,
    current_version              INTEGER NOT NULL CHECK (current_version >= 1),
    created_ms                   INTEGER NOT NULL,
    unattended_requested_version INTEGER,
    last_stop_ms                 INTEGER,
    pinned_ms                    INTEGER,
    updated_ms                   INTEGER NOT NULL DEFAULT 0
) STRICT;

INSERT INTO pages_new (id, type, title, session_id, current_version, created_ms,
                       unattended_requested_version, last_stop_ms, pinned_ms, updated_ms)
SELECT id, type, title, session_id, current_version, created_ms,
       unattended_requested_version, last_stop_ms, pinned_ms, updated_ms
  FROM pages;

DROP TABLE pages;

ALTER TABLE pages_new RENAME TO pages;

CREATE INDEX pages_by_session ON pages (session_id);
