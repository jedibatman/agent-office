-- Schema version 15: when the service set out to wake the owning session for
-- this answer, or NULL when no wake has covered it. An answer held with NULL
-- here is due one.

ALTER TABLE answers ADD COLUMN woken_ms INTEGER;
