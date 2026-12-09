## REMOVED Requirements

### Requirement: Going Back Before Block Pages
**Reason**: Fail forward (restructure-docs D4): the README no longer gives a downgrade procedure, and `docs/operations.md` says there is no supported downgrade.
**Migration**: Back up before an upgrade that may move the schema; a migration that rebuilds a table keeps a `.pre-vN` copy. The rollback SQL stays as a tested fixture: see "Schema-5 Rollback Fixture".

## ADDED Requirements

### Requirement: Schema-5 Rollback Fixture
The repo SHALL keep `crates/ao-core/tests/fixtures/rollback_v6.sql`, a tested record of going back to schema 5: it deletes block pages with every row that refers to them, rebuilds `pages` with the schema-5 type check and sets `user_version` to 5. It is not a supported downgrade.

#### Scenario: Rollback fixture restores schema 5 (`rollback_v6_fixture_restores_v5_schema`)
- **WHEN** a version-6 database holding an options page and a blocks page with versions, state and answers has the fixture run on it
- **THEN** its schema version is 5, its `pages` table matches a fresh version-5 one, the options page and its rows are unchanged, nothing of the blocks page is left, and `PRAGMA foreign_key_check` is empty
