## MODIFIED Requirements

### Requirement: Staged Choices Kept Until Sent
Staged picks, notes and edited draft text SHALL be kept in local storage under `ao:staged:<page id>` with their version and the page's creation time, restored on load with the carry-over rule only when the creation time matches, and removed once the answer is accepted while storage holds that send, the page is closed or gone, or the work equals your standing answer. A stored record with no creation time SHALL be treated as matching.

#### Scenario: Reload keeps staged work (`reload_keeps_staged_choices_and_draft_edits`)
- **WHEN** you stage picks and edit a draft's text, then reload the tab
- **THEN** the picks and the edited text are back, after a successful Submit they are gone from local storage, and after Change Answer and a change back to what you sent, storage holds nothing

#### Scenario: Staged work from a deleted page is not restored (`staged_work_from_deleted_page_is_dropped_on_recreated_page`)
- **WHEN** staged work for a page is in local storage from a tab that was closed, the page is deleted and the same id is published again with the same content, and you open it
- **THEN** nothing is restored, and the stored record is replaced

#### Scenario: Another tab's newer send survives this tab's reply (`other_tabs_newer_send_survives_this_tabs_reply`)
- **WHEN** you submit in one tab while that answer is held, a second tab changes the work and submits it while its answers can't get through, and then the first tab's answer is saved
- **THEN** local storage still holds the second tab's work with its client id, a reload of the second tab shows it, and its Submit sends that client id and stores a second answer
