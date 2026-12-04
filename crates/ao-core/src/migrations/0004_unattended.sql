-- Schema version 4: the unattended setting, the session's PATH from its
-- hooks, and the run's process id. The confirmation columns were never set
-- (M4 replaced per-version confirmation with one setting), so dropping them
-- loses nothing.

CREATE TABLE unattended_setting (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    is_on      INTEGER NOT NULL CHECK (is_on IN (0, 1)),
    on_ms      INTEGER,
    changed_ms INTEGER NOT NULL
) STRICT;

INSERT INTO unattended_setting (id, is_on, on_ms, changed_ms) VALUES (1, 0, NULL, 0);

ALTER TABLE pages DROP COLUMN confirmed_version;
ALTER TABLE pages DROP COLUMN confirmed_ms;

ALTER TABLE sessions ADD COLUMN path_env TEXT;

ALTER TABLE runs ADD COLUMN pid INTEGER;
-- When the first Stop landed on the run. A stopped run stays open through
-- the kill grace; this marks it on the run itself, not on pages, which can
-- move to another session.
ALTER TABLE runs ADD COLUMN stopped_ms INTEGER;

CREATE INDEX runs_by_session_started ON runs (session_id, started_ms);

-- Whether the answer was made on its page's current version while that
-- version asked for unattended reopen: eligibility is decided when an
-- answer is made. Answers made before this version stay 0.
ALTER TABLE answers ADD COLUMN on_requested INTEGER NOT NULL DEFAULT 0
    CHECK (on_requested IN (0, 1));

-- Requests made under M3's rules don't count: they were made before the
-- page showed the person an "Unattended reopen requested" mark, and before
-- a request applied only to the version that made it. An agent that still
-- wants one asks again on its next publish.
UPDATE pages SET unattended_requested_version = NULL;
