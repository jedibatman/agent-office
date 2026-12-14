-- Schema version 9: self-update's setting and state, one row each.
--
-- `update_setting.channel` stays NULL until the owner picks one; until then
-- it reads as the running build's kind. `update_state` holds what the last
-- check found (or the error it met, keeping what was found before), the
-- versions set aside after a failed preflight, the last install's outcome,
-- and the install under way (`installing_json`, cleared at every start).

CREATE TABLE update_setting (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    mode       TEXT    NOT NULL DEFAULT 'notify' CHECK (mode IN ('off', 'notify', 'auto')),
    channel    TEXT    CHECK (channel IN ('stable', 'prerelease')),
    changed_ms INTEGER NOT NULL
) STRICT;

INSERT INTO update_setting (id, changed_ms) VALUES (1, 0);

CREATE TABLE update_state (
    id                INTEGER PRIMARY KEY CHECK (id = 1),
    last_check_ms     INTEGER,
    last_error_code   TEXT,
    last_error_detail TEXT,
    latest_version    TEXT,
    latest_tag        TEXT,
    latest_url        TEXT,
    notified_version  TEXT,
    skipped_json      TEXT    NOT NULL DEFAULT '[]',
    last_install_json TEXT,
    installing_json   TEXT,
    CHECK ((last_error_code IS NULL) = (last_error_detail IS NULL)),
    CHECK ((latest_version IS NULL) = (latest_tag IS NULL)
           AND (latest_version IS NULL) = (latest_url IS NULL))
) STRICT;

INSERT INTO update_state (id) VALUES (1);
