CREATE TABLE settings (
    name       TEXT PRIMARY KEY,
    is_on      INTEGER NOT NULL CHECK (is_on IN (0, 1)),
    changed_ms INTEGER NOT NULL
) STRICT;

INSERT INTO settings (name, is_on, changed_ms) VALUES ('ask_on_pages', 0, 0);
