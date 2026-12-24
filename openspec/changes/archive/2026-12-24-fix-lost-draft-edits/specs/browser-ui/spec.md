## ADDED Requirements

### Requirement: Earlier Edits Are Kept
An edit of yours that a new version sets aside, because the agent's text changed, SHALL become an earlier edit of that draft, with the version it was last on. A later edit, a new version, a pre-fill or a reload SHALL NOT replace or drop it, nor a version without its draft, should the draft come back. The same text SHALL be kept once per draft, and an emptied box SHALL NOT count as an edit.

#### Scenario: Two rewrites (`second_rewrite_keeps_the_first_earlier_edit`)
- **WHEN** the agent rewrites a draft you edited, you type one more key, and the agent rewrites it again
- **THEN** both edits are listed, the newer first, each with its version

#### Scenario: Reload (`reload_keeps_earlier_edits`)
- **WHEN** you reload the page while an earlier edit is on offer
- **THEN** it is still listed, with its text exactly as typed

#### Scenario: Pre-fill (`prefill_keeps_earlier_edits`)
- **WHEN** you edit a draft after Change Answer, and the agent rewrites it, so the form is picked from your last answer
- **THEN** the edit is listed

#### Scenario: Draft removed and back (`earlier_edit_waits_for_a_draft_that_comes_back`)
- **WHEN** a draft with an earlier edit is missing from one version and back in the next
- **THEN** the edit is listed again

### Requirement: How Long Earlier Edits Last
Earlier edits SHALL be kept in local storage under `ao:earlier:<page id>` with the page's creation time, and loaded only when it matches. A saved Submit SHALL remove those that were on offer when it was pressed; one set aside while that answer was on its way, or only on offer in another tab, SHALL stay. A reply for a deleted page SHALL leave the edits of a page published under its id since. All SHALL be removed when the page is closed or gone. Change Answer SHALL remove none.

#### Scenario: Submit (`submit_clears_the_earlier_edits_it_showed`)
- **WHEN** you submit with an earlier edit on offer
- **THEN** once the answer is saved the tabs are gone, local storage holds no earlier edit, and neither a reload nor Change Answer brings it back

#### Scenario: Rewritten before the reply (`sent_edit_rewritten_before_the_reply_is_listed`)
- **WHEN** you submit an edit with an earlier one on offer, the service saves it, and the agent rewrites the draft before the reply arrives
- **THEN** once the reply is in, the edit you sent is listed and the earlier one is not

#### Scenario: Reload while sending (`reload_mid_send_clears_earlier_edits`, `reload_after_the_rewrite_clears_earlier_edits`)
- **WHEN** you submit with an earlier edit on offer, and reload after the service saved the answer but before its reply came
- **THEN** no earlier edit is listed or stored, and the same when the agent rewrote the draft before the reload, drawn or not

#### Scenario: Submit in another tab (`submit_in_another_tab_keeps_this_tabs_earlier_edits`)
- **WHEN** one tab lists an earlier edit, and you submit the page in another tab that doesn't list it
- **THEN** the first tab still lists it, and does after a reload

#### Scenario: Closed or deleted page (`closed_page_drops_earlier_edits`, `deleted_page_drops_earlier_edits`)
- **WHEN** the agent closes or deletes the page, or you delete it, while an earlier edit is on offer
- **THEN** the tabs are gone and local storage holds no earlier edit

### Requirement: Earlier Edits Tab
A draft with earlier edits SHALL show two tabs, Draft and Earlier Edits with their number, and open on Draft; a draft with none SHALL show none. While there are earlier edits, only you and Restore SHALL change which tab is open. Earlier Edits SHALL list them newest version first, each by "Your edit to version N" and its first line, with its text and, on an editable draft, Restore once opened. On a read-only form Restore SHALL be disabled (`reload_mid_send_clears_earlier_edits`).

#### Scenario: The tab (`earlier_edits_open_in_a_tab`, `earlier_edits_tab_from_the_keyboard`)
- **WHEN** you open Earlier Edits, by pointer or with the arrow keys, open an edit, and a new version arrives
- **THEN** the tab and the edit you opened stay open

### Requirement: No Verdict Behind the List
The draft's text, its verdict and its note SHALL be on the Draft tab only, so a text the list hides can't be approved.

#### Scenario: Rewritten behind the list (`earlier_edits_open_in_a_tab`)
- **WHEN** the agent rewrites a draft while its Earlier Edits tab is open
- **THEN** no verdict can be picked until you go back to Draft, which shows the new text

### Requirement: Focus Stays With the Draft
When the tabs go, or Restore is pressed, focus that was among them SHALL go to the draft's text box, or to Edit Text when the box isn't open, without scrolling.

#### Scenario: Closed while reading the list (`closed_page_drops_earlier_edits`)
- **WHEN** focus is on an earlier edit and the agent closes the page
- **THEN** focus is on that draft's Edit Text

### Requirement: Restore Swaps the Texts
Restore SHALL put the earlier edit in the draft as an edit of the current agent text, take it off the list and go to the Draft tab. Text of yours that it replaces SHALL become an earlier edit.

#### Scenario: Restore over new typing (`restore_keeps_what_you_typed_since`)
- **WHEN** you type a second edit and restore the first
- **THEN** the draft holds the first, and the second is listed

## MODIFIED Requirements

### Requirement: Changed Draft Text Is Never Approved Unseen
When a new version changes a draft's agent text, that draft's verdict SHALL be cleared, whether or not you had edited it. An edited text SHALL carry over only if the agent text is unchanged; otherwise your edit is kept and offered back (Earlier Edits Are Kept).

#### Scenario: Agent changed the draft (`changed_draft_edit_goes_to_earlier_edits`)
- **WHEN** you edit and approve a draft, and the agent publishes a version that changes that draft's text
- **THEN** the draft shows the new agent text with no verdict, and your edit is offered to restore

### Requirement: Sending a Delete
Confirming SHALL send `DELETE /api/pages/{id}` with the Held count the confirm step shows. On success the UI SHALL clear the page's staged work and earlier edits and go to the page list. The list it goes to SHALL NOT show the deleted page at any moment, whether or not the listing has been read again since the delete; a page published again under the same id SHALL be listed. On `answers_pending` it SHALL read the page again and show the confirm step with the new counts.

#### Scenario: Delete from the page (`delete_page_from_header_with_confirm`)
- **WHEN** you open a page with one Held message, choose Delete and confirm
- **THEN** the confirm step said it can't be undone and named one undelivered item, the UI goes to the page list, and the page is not listed in this or any other open tab

#### Scenario: Count changed while confirming (`delete_confirm_refreshes_when_new_answer_arrives`)
- **WHEN** the confirm step shows no Held answers and a message is then submitted over the socket, and, in a second round on a fresh page, the store is held with `/test-hooks/hold-store` for a few seconds, a message is submitted over the socket (not awaited), and then you confirm
- **THEN** in the first round the confirm step updates to one undelivered item; in the second, when the hold ends, the message is stored first, the delete is refused, the page is read again, and the confirm step shows one

#### Scenario: Listing read late after a delete (`deleted_page_is_gone_from_the_list_you_land_on`)
- **WHEN** you delete a page from its header, the next listing read is held back, and the pointer, left where the confirm button was, rests on a row of the list you land on
- **THEN** the page is not listed before the read arrives, and after it no change is counted as waiting; and a page then published under the same id is counted as waiting, and listed once the pointer leaves
