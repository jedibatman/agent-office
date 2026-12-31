## MODIFIED Requirements

### Requirement: Answers Stay With the Page's Session
A new session id SHALL NOT receive answers held for pages another session owns, even in the same folder (owner decision 12/3/2026, for `/clear`). Republishing the page from the new session takes it over and moves its held answers, as M1's take-over does. Receiving means delivery, by a hook or `take`. Any session MAY read a page's answers with `agent-office show`, which delivers nothing.

#### Scenario: New session in the same folder (`new_session_in_same_folder_gets_no_old_answers`)
- **WHEN** session A owns a page with an answer held, and session B registers in the same folder and claims
- **THEN** B gets nothing, and the answer is still held for A
