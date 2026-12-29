## MODIFIED Requirements

### Requirement: A Notification When a Page Starts Waiting
The service SHALL post one notification for each page that enters Waiting on You, titled `Waiting on you` with the page title cut to 120 characters as its body. Pages already waiting when the service starts SHALL NOT be notified. A page SHALL be notified again only after it has left Waiting on You and entered it again. Changes SHALL be coalesced over 500 ms.

#### Scenario: New question page (`notifies_once_when_page_enters_waiting`)
- **WHEN** an agent publishes an options page and then patches its state twice
- **THEN** exactly one notification is posted for it, with its title

#### Scenario: Waiting at start (`no_notification_for_pages_waiting_at_start`)
- **WHEN** the service starts with a page already waiting
- **THEN** no notification is posted for it

#### Scenario: Answered then republished (`notifies_again_after_page_leaves_and_reenters`)
- **WHEN** a person answers a waiting page and its agent then publishes a new version
- **THEN** a second notification is posted for it

#### Scenario: Long title (`notification_title_is_cut_to_120_chars`)
- **WHEN** a page with a 200-character title (the longest a page title can be) enters Waiting on You
- **THEN** the posted body is its first 120 characters

#### Scenario: Rewritten (`notifies_when_the_rewritten_page_is_published`)
- **WHEN** the agent sets `rewriting: true` on a waiting page nobody has answered and, more than 500 ms later, publishes its next version
- **THEN** a second notification is posted for it
