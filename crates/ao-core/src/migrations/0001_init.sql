-- Schema version 1: the full M1 schema, including the tables and columns that
-- M2 (browser sessions, pair codes) and M4 (runs, confirmation columns) use.
-- Times are integer milliseconds, UTC. JSON is stored as text.

CREATE TABLE sessions (
    id            TEXT    PRIMARY KEY NOT NULL,
    folder        TEXT    NOT NULL,
    config_dir    TEXT    NOT NULL,
    first_seen_ms INTEGER NOT NULL,
    last_seen_ms  INTEGER NOT NULL
) STRICT;

CREATE TABLE pages (
    id                           TEXT    PRIMARY KEY NOT NULL
                                         CHECK (length(id) BETWEEN 1 AND 64 AND id NOT GLOB '*[^a-z0-9-]*'),
    type                         TEXT    NOT NULL
                                         CHECK (type IN ('options', 'decisions', 'plan', 'draft', 'checks', 'work', 'report')),
    title                        TEXT    NOT NULL,
    session_id                   TEXT    NOT NULL,
    current_version              INTEGER NOT NULL CHECK (current_version >= 1),
    created_ms                   INTEGER NOT NULL,
    unattended_requested_version INTEGER,
    confirmed_version            INTEGER,
    confirmed_ms                 INTEGER,
    last_stop_ms                 INTEGER
) STRICT;

CREATE INDEX pages_by_session ON pages (session_id);

CREATE TABLE page_versions (
    page_id    TEXT    NOT NULL REFERENCES pages (id),
    version    INTEGER NOT NULL CHECK (version >= 1),
    data_json  TEXT    NOT NULL,
    created_ms INTEGER NOT NULL,
    PRIMARY KEY (page_id, version)
) STRICT, WITHOUT ROWID;

CREATE TABLE page_state (
    page_id    TEXT    PRIMARY KEY NOT NULL REFERENCES pages (id),
    state_json TEXT    NOT NULL,
    revision   INTEGER NOT NULL CHECK (revision >= 1)
) STRICT;

-- Answers point at a page and a version number, with no foreign key to
-- page_versions, so pruning old versions never deletes answers.
CREATE TABLE answers (
    seq              INTEGER PRIMARY KEY AUTOINCREMENT,
    id               TEXT    NOT NULL UNIQUE,
    page_id          TEXT    NOT NULL REFERENCES pages (id),
    version          INTEGER NOT NULL CHECK (version >= 1),
    kind             TEXT    NOT NULL CHECK (kind IN ('answer', 'message', 'comment')),
    client_id        TEXT    NOT NULL,
    data_json        TEXT    NOT NULL,
    anchor_json      TEXT,
    made_ms          INTEGER NOT NULL,
    made_by_person   INTEGER NOT NULL CHECK (made_by_person IN (0, 1)),
    status           TEXT    NOT NULL CHECK (status IN ('held', 'claimed', 'taken', 'set_aside')),
    claim_token      TEXT,
    lease_until_ms   INTEGER,
    taken_ms         INTEGER,
    set_aside_ms     INTEGER,
    set_aside_reason TEXT,
    UNIQUE (page_id, client_id)
) STRICT;

CREATE INDEX answers_by_status ON answers (status, seq);

CREATE TABLE runs (
    id              TEXT    PRIMARY KEY NOT NULL,
    session_id      TEXT    NOT NULL,
    started_ms      INTEGER NOT NULL,
    ended_ms        INTEGER,
    exit_code       INTEGER,
    outcome         TEXT,
    answer_ids_json TEXT    NOT NULL DEFAULT '[]'
) STRICT;

-- At most one open run per session.
CREATE UNIQUE INDEX runs_open_by_session ON runs (session_id) WHERE ended_ms IS NULL;

CREATE TABLE browser_sessions (
    token_hash   TEXT    PRIMARY KEY NOT NULL,
    created_ms   INTEGER NOT NULL,
    last_seen_ms INTEGER NOT NULL
) STRICT;

CREATE TABLE pair_codes (
    code_hash  TEXT    PRIMARY KEY NOT NULL,
    expires_ms INTEGER NOT NULL,
    used_ms    INTEGER
) STRICT;
