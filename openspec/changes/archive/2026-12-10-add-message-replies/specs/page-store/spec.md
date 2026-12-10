## MODIFIED Requirements

### Requirement: Page Deletion
Deleting a page SHALL remove, in one transaction, its page row, every stored version, its state, every reply on the page and every answer of the page whatever its status, and SHALL record the id with its last version number in a deleted-page record. A failed delete SHALL change nothing. Unattended runs in `runs` SHALL be kept. A delete of an id with no page SHALL fail with `NotFound`.

#### Scenario: Everything goes together (`delete_removes_page_versions_state_and_answers`)
- **WHEN** a page with three versions, patched state and Taken and SetAside answers, whose session has a closed run recorded, is deleted by its owning session
- **THEN** the page, its versions, its state and its answers are gone, the run row is unchanged, the page no longer appears in the page list or in Waiting on You, and a read of the page fails with `NotFound`

#### Scenario: Unknown page (`delete_unknown_page_is_not_found`)
- **WHEN** a session deletes an id that has no page
- **THEN** it fails with `NotFound` and nothing is written

#### Scenario: Refusal writes nothing (`refused_delete_changes_nothing`)
- **WHEN** a delete is refused for any reason
- **THEN** the page, its versions, its state, its answers and the deleted-page records are unchanged and no event is sent

#### Scenario: Replies go with the page (`delete_removes_replies`)
- **WHEN** a page with a thread (a message, two replies and a reply-back) is deleted, and a page is then published again under the same id
- **THEN** the replies and the thread's answers are gone, the new page lists no replies, and a reply that reuses an old reply's client id on the new page is stored as new
