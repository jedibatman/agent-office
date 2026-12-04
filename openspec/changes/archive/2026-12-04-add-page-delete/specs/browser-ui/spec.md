# Spec Delta: Browser UI

## ADDED Requirements

### Requirement: Delete Control and Confirm Step
Every page view SHALL have a Delete control in its header. Choosing it SHALL open a focused confirm step that says the delete can't be undone and gives the number of answers, messages and comments not yet delivered (Held), which will be discarded. On a work page it SHALL also say that other sessions write rows there. While any answer of the page is Claimed, it SHALL say one is being delivered and keep Delete disabled.

#### Scenario: Work page warning (`delete_work_page_confirm_names_shared_rows`)
- **WHEN** you choose Delete on a work page
- **THEN** the confirm step says other sessions write rows on this page

#### Scenario: Delivery in progress (`delete_disabled_while_answer_claimed`)
- **WHEN** you choose Delete on a page with a Claimed answer, and the answer is then acked
- **THEN** Delete is disabled with the "being delivered" line, and becomes enabled once the page shows the answer taken

### Requirement: Sending a Delete
Confirming SHALL send `DELETE /api/pages/{id}` with the Held count the confirm step shows. On success the UI SHALL clear the page's staged work and go to the page list. On `answers_pending` it SHALL read the page again and show the confirm step with the new counts.

#### Scenario: Delete from the page (`delete_page_from_header_with_confirm`)
- **WHEN** you open a page with one Held message, choose Delete and confirm
- **THEN** the confirm step said it can't be undone and named one undelivered item, the UI goes to the page list, and the page is not listed in this or any other open tab

#### Scenario: Count changed while confirming (`delete_confirm_refreshes_when_new_answer_arrives`)
- **WHEN** the confirm step shows no Held answers and a message is then submitted over the socket, and, in a second round on a fresh page, the store is held with `/test-hooks/hold-store` for a few seconds, a message is submitted over the socket (not awaited), and then you confirm
- **THEN** in the first round the confirm step updates to one undelivered item; in the second, when the hold ends, the message is stored first, the delete is refused, the page is read again, and the confirm step shows one

### Requirement: Deleted Page in an Open Tab
A tab showing a page SHALL treat `page_deleted` for that page as a change: it SHALL read the page again and, on `not_found`, show "This page was deleted, or never existed." with a link to the page list, show no page data, clear the page's staged work from local storage and from memory, and stop retrying unsent submits for it. If the same id is published again while the tab is open, the tab SHALL show the new page with nothing staged. The page list and Waiting on You SHALL drop the page live.

#### Scenario: Agent deletes while you look (`open_tab_shows_deleted_notice`)
- **WHEN** a page is open with staged picks in one tab and listed in another, and its session deletes it
- **THEN** the first tab shows the deleted notice with a link to the list, `ao:staged:<id>` is gone from local storage, and the second tab's list no longer shows the page, all without a reload

#### Scenario: Re-created while the tab is open (`open_tab_does_not_carry_staged_work_onto_recreated_page`)
- **WHEN** a page is open with staged picks, its session deletes it, and the same id is published again with the same content
- **THEN** the tab shows the new version with nothing picked, and `ao:staged:<id>` holds no picks

#### Scenario: Unsent submit stops (`unsent_submit_for_deleted_page_is_dropped`)
- **WHEN** an answer waits in the outbox because its submit request is being aborted by the test, the page is deleted over the socket, and the requests are let through again
- **THEN** the retry gets `not_found` and settles without another retry, and the tab shows the deleted notice

## MODIFIED Requirements

### Requirement: Staged Choices Kept Until Sent
Staged picks, notes and edited draft text SHALL be kept in the browser's local storage under `ao:staged:<page id>` with the version they were made on and the page's creation time, restored on load with the carry-over rule only when the creation time matches the page shown, and removed once the answer is accepted or the page is closed or gone. A stored record with no creation time (written before this change) SHALL be treated as matching.

#### Scenario: Reload keeps staged work (`reload_keeps_staged_choices_and_draft_edits`)
- **WHEN** you stage picks and edit a draft's text, then reload the tab
- **THEN** the picks and the edited text are back, and after a successful Submit they are gone from local storage

#### Scenario: Staged work from a deleted page is not restored (`staged_work_from_deleted_page_is_dropped_on_recreated_page`)
- **WHEN** staged work for a page is in local storage from a tab that was closed, the page is deleted and the same id is published again with the same content, and you open it
- **THEN** nothing is restored, and the stored record is replaced
