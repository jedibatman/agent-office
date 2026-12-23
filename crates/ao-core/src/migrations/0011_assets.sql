-- Schema version 11: images, stored once each by the SHA-256 of their bytes,
-- and which kept version of a page uses which image. Nothing cascades: rows
-- are deleted in order, and the foreign keys make a forgotten step fail.
-- `bytes` comes last, so reading the other columns never walks an image.

CREATE TABLE assets (
    sha256      TEXT    PRIMARY KEY NOT NULL
                        CHECK (length(sha256) = 64 AND sha256 NOT GLOB '*[^0-9a-f]*'),
    media_type  TEXT    NOT NULL CHECK (media_type IN ('image/png', 'image/jpeg', 'image/webp')),
    size        INTEGER NOT NULL CHECK (size BETWEEN 1 AND 2097152),
    width       INTEGER NOT NULL CHECK (width BETWEEN 1 AND 4096),
    height      INTEGER NOT NULL CHECK (height BETWEEN 1 AND 4096),
    uploaded_ms INTEGER NOT NULL,
    bytes       BLOB    NOT NULL CHECK (length(bytes) = size)
) STRICT;

CREATE TABLE page_version_assets (
    page_id TEXT    NOT NULL,
    version INTEGER NOT NULL,
    sha256  TEXT    NOT NULL REFERENCES assets (sha256),
    PRIMARY KEY (page_id, version, sha256),
    FOREIGN KEY (page_id, version) REFERENCES page_versions (page_id, version)
) STRICT, WITHOUT ROWID;

CREATE INDEX page_version_assets_by_asset ON page_version_assets (sha256);
