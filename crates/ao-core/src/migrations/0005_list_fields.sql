-- Schema version 5: when a page was pinned, and when it last changed (its
-- last publish or state patch). Existing pages take the publish time of
-- their current version, or their creation time if that row is missing, so
-- no page is left at 0.

ALTER TABLE pages ADD COLUMN pinned_ms INTEGER;
ALTER TABLE pages ADD COLUMN updated_ms INTEGER NOT NULL DEFAULT 0;
UPDATE pages SET updated_ms = coalesce(
    (SELECT v.created_ms FROM page_versions v
      WHERE v.page_id = pages.id AND v.version = pages.current_version),
    pages.created_ms);
