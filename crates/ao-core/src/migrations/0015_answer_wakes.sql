-- Schema version 15: when the service set out to wake the owning session for
-- this answer, or NULL when no wake has covered it. For the change that wakes
-- sessions: until it lands, nothing writes or reads this column.

ALTER TABLE answers ADD COLUMN woken_ms INTEGER;
