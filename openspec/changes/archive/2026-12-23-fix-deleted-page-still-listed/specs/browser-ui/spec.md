## MODIFIED Requirements

### Requirement: Sending a Delete
Confirming SHALL send `DELETE /api/pages/{id}` with the Held count the confirm step shows. On success the UI SHALL clear the page's staged work and go to the page list. The list it goes to SHALL NOT show the deleted page at any moment, whether or not the listing has been read again since the delete; a page published again under the same id SHALL be listed. On `answers_pending` it SHALL read the page again and show the confirm step with the new counts.

#### Scenario: Delete from the page (`delete_page_from_header_with_confirm`)
- **WHEN** you open a page with one Held message, choose Delete and confirm
- **THEN** the confirm step said it can't be undone and named one undelivered item, the UI goes to the page list, and the page is not listed in this or any other open tab

#### Scenario: Count changed while confirming (`delete_confirm_refreshes_when_new_answer_arrives`)
- **WHEN** the confirm step shows no Held answers and a message is then submitted over the socket, and, in a second round on a fresh page, the store is held with `/test-hooks/hold-store` for a few seconds, a message is submitted over the socket (not awaited), and then you confirm
- **THEN** in the first round the confirm step updates to one undelivered item; in the second, when the hold ends, the message is stored first, the delete is refused, the page is read again, and the confirm step shows one

#### Scenario: Listing read late after a delete (`deleted_page_is_gone_from_the_list_you_land_on`)
- **WHEN** you delete a page from its header, the next listing read is held back, and the pointer, left where the confirm button was, rests on a row of the list you land on
- **THEN** the page is not listed before the read arrives, and after it no change is counted as waiting; and a page then published under the same id is counted as waiting, and listed once the pointer leaves
