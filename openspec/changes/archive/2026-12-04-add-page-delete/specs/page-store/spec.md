# Spec Delta: Page Store

## ADDED Requirements

### Requirement: Page Deletion
Deleting a page SHALL remove, in one transaction, its page row, every stored version, its state and every answer of the page whatever its status, and SHALL record the id with its last version number in a deleted-page record. A failed delete SHALL change nothing. Unattended runs in `runs` SHALL be kept. A delete of an id with no page SHALL fail with `NotFound`.

#### Scenario: Everything goes together (`delete_removes_page_versions_state_and_answers`)
- **WHEN** a page with three versions, patched state and Taken and SetAside answers, whose session has a closed run recorded, is deleted by its owning session
- **THEN** the page, its versions, its state and its answers are gone, the run row is unchanged, the page no longer appears in the page list or in Waiting on You, and a read of the page fails with `NotFound`

#### Scenario: Unknown page (`delete_unknown_page_is_not_found`)
- **WHEN** a session deletes an id that has no page
- **THEN** it fails with `NotFound` and nothing is written

#### Scenario: Refusal writes nothing (`refused_delete_changes_nothing`)
- **WHEN** a delete is refused for any reason
- **THEN** the page, its versions, its state, its answers and the deleted-page records are unchanged and no event is sent

### Requirement: Who May Delete
A session SHALL delete only a page it owns; a delete from any other session SHALL fail with `NotOwner`. A person deleting from the browser MAY delete any page. A session deleting a work page SHALL pass force, or the delete SHALL fail with `Protected`; a person deleting from the browser needs no force (owner decisions, 12/4/2026).

#### Scenario: Another session's page (`delete_by_other_session_is_not_owner`)
- **WHEN** session B deletes a page that session A owns
- **THEN** it fails with `NotOwner` and the page is unchanged

#### Scenario: Work page without force (`delete_work_page_needs_force`)
- **WHEN** the owning session deletes a work page without force, and then with force
- **THEN** the first fails with `Protected` and changes nothing, and the second deletes the page

#### Scenario: Person deletes any page (`person_delete_ignores_owner_and_work_protection`)
- **WHEN** a person deletes a work page owned by session A, without force
- **THEN** the page is deleted

### Requirement: Deleted Ids Keep Counting Versions
Publishing an id that has a deleted-page record SHALL create the page at the recorded last version plus one, not version 1, and SHALL remove the record in the same transaction (owner decision, 12/4/2026). Create-only publishing of such an id SHALL succeed, since no page exists.

#### Scenario: Republish after delete (`republish_after_delete_continues_numbering`)
- **WHEN** a page at version 4 is deleted and the same id is published again
- **THEN** the new page is at version 5 with only that version stored, its state is the newly seeded state at revision 1, it has no answers, and the deleted-page record is gone

#### Scenario: Create-only after delete (`create_only_after_delete_succeeds`)
- **WHEN** a deleted id is published with create-only
- **THEN** the publish succeeds at the next version number

#### Scenario: Old answers are refused on the new page (`answer_for_deleted_page_version_is_stale_after_republish`)
- **WHEN** a page at version 2 is deleted, the id is published again (version 3), and an `Answer` for version 2 is submitted
- **THEN** it fails with `StaleVersion{current: 3}`, and a `Message` for version 2 fails with `VersionGone`

## MODIFIED Requirements

### Requirement: Publishing Creates Numbered Versions
Publishing a new page id SHALL create version 1, or, for an id with a deleted-page record, the version after the recorded one. Publishing again under the same id SHALL create the next version. The store SHALL keep the last 10 versions of each page and prune older ones.

#### Scenario: New page (`publish_new_page_is_version_1_with_seeded_state`)
- **WHEN** an agent publishes a page id that does not exist and was never deleted, with optional initial state
- **THEN** the page is at version 1, its state equals the seeded state, and the state revision is 1

#### Scenario: Only the last 10 versions are kept (`keeps_last_10_versions`)
- **WHEN** a page is published more than 10 times
- **THEN** only the 10 most recent versions remain
