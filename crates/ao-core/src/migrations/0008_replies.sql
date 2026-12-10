-- Schema version 8: the agent's replies to a person's messages and report
-- comments. `to_id` is the answer replied to and `thread_id` the thread's
-- first entry; they differ only when the reply answers a reply-back message.
-- Both point at answers, so a prune or delete that would leave a reply
-- pointing nowhere fails instead. `session_id` is the session that wrote it.
-- Client ids are unique per page among replies, apart from answers' ones.

CREATE TABLE replies (
    seq        INTEGER PRIMARY KEY AUTOINCREMENT,
    id         TEXT    NOT NULL UNIQUE,
    page_id    TEXT    NOT NULL REFERENCES pages (id),
    to_id      TEXT    NOT NULL REFERENCES answers (id),
    thread_id  TEXT    NOT NULL REFERENCES answers (id),
    session_id TEXT    NOT NULL,
    client_id  TEXT    NOT NULL,
    text       TEXT    NOT NULL,
    made_ms    INTEGER NOT NULL,
    UNIQUE (page_id, client_id)
) STRICT;

CREATE INDEX replies_by_thread ON replies (thread_id);
CREATE INDEX replies_by_page ON replies (page_id, seq);
