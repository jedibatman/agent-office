-- Schema version 12: the page type each version was published as, and each
-- answer was made on. No page has changed type before this version, so every
-- existing row takes its page's type. `pages.type` stays, as the type of the
-- page's current version. Answers keep their own copy, since they outlive
-- the version they were made on. The default is only for the rows already
-- here: the store always writes a type, and refuses to read an empty one.

ALTER TABLE page_versions ADD COLUMN type TEXT NOT NULL DEFAULT '';
ALTER TABLE answers ADD COLUMN page_type TEXT NOT NULL DEFAULT '';

UPDATE page_versions SET type =
    (SELECT p.type FROM pages p WHERE p.id = page_versions.page_id);
UPDATE answers SET page_type =
    (SELECT p.type FROM pages p WHERE p.id = answers.page_id);
