-- Schema version 2: what the Claude Code hooks report about each session.
-- Rows written before this (at publish) read as idle with no hook time.

ALTER TABLE sessions ADD COLUMN turn TEXT NOT NULL DEFAULT 'idle'
    CHECK (turn IN ('busy', 'idle'));

ALTER TABLE sessions ADD COLUMN last_hook_ms INTEGER;
