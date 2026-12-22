-- Schema version 10: the reference the agent host gives a session, opaque to
-- the store. NULL until a signal carries one.

ALTER TABLE sessions ADD COLUMN host_ref TEXT;
