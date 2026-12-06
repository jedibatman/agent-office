PRAGMA foreign_keys = OFF; BEGIN;
INSERT OR REPLACE INTO deleted_pages (id, last_version, deleted_ms) SELECT id, current_version, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) FROM pages WHERE type = 'blocks';
DELETE FROM answers WHERE page_id IN (SELECT id FROM pages WHERE type = 'blocks');
DELETE FROM page_state WHERE page_id IN (SELECT id FROM pages WHERE type = 'blocks');
DELETE FROM page_versions WHERE page_id IN (SELECT id FROM pages WHERE type = 'blocks');
DELETE FROM pages WHERE type = 'blocks';
CREATE TABLE pages_v5 (
    id                           TEXT    PRIMARY KEY NOT NULL
                                         CHECK (length(id) BETWEEN 1 AND 64 AND id NOT GLOB '*[^a-z0-9-]*'),
    type                         TEXT    NOT NULL
                                         CHECK (type IN ('options', 'decisions', 'plan', 'draft', 'checks', 'work', 'report')),
    title                        TEXT    NOT NULL,
    session_id                   TEXT    NOT NULL,
    current_version              INTEGER NOT NULL CHECK (current_version >= 1),
    created_ms                   INTEGER NOT NULL,
    unattended_requested_version INTEGER,
    last_stop_ms                 INTEGER,
    pinned_ms                    INTEGER,
    updated_ms                   INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO pages_v5 (id, type, title, session_id, current_version, created_ms, unattended_requested_version, last_stop_ms, pinned_ms, updated_ms)
SELECT id, type, title, session_id, current_version, created_ms, unattended_requested_version, last_stop_ms, pinned_ms, updated_ms FROM pages;
DROP TABLE pages;
ALTER TABLE pages_v5 RENAME TO pages;
CREATE INDEX pages_by_session ON pages (session_id);
PRAGMA user_version = 5; COMMIT;
