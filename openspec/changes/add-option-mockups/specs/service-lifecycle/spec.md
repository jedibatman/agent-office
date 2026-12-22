## ADDED Requirements

### Requirement: Asset Tables Migration
Migration 11 SHALL add the `assets` table (one row per stored image) and the `page_version_assets` table (which kept version uses which image, with foreign keys to `page_versions` and `assets`) with an index by image, as a plain migration run with any other pending plain one, with no rebuild and no backup file. Every existing row SHALL read back unchanged. The number is the migration's place in the list, fixed when the change merges (AGENTS.md, Migration Numbers).

#### Scenario: Asset tables added (`migration_0011_adds_asset_tables`)
- **WHEN** a database at version 10, holding a page with two versions, a reply and the update rows, is opened
- **THEN** the schema version is 11, every earlier row reads back unchanged, `assets` and `page_version_assets` exist empty with their checks, keys and index, `PRAGMA foreign_key_check` is empty, and no `.pre-v11` file exists
