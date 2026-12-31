-- Schema version 12: which agent host each session runs in. Every session
-- recorded before this was Claude Code's; the next signal from a session of
-- another host corrects its row. The other three columns are for the change
-- after this one (serve-several-agent-hosts D9): when the service last set
-- out to wake the session, whether its last turn was cut off, and the id of
-- another host's session that this one runs inside.

ALTER TABLE sessions ADD COLUMN host TEXT NOT NULL DEFAULT 'claude-code';
ALTER TABLE sessions ADD COLUMN woken_ms INTEGER;
ALTER TABLE sessions ADD COLUMN interrupted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN outer_session TEXT;
