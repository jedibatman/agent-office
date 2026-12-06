## ADDED Requirements

### Requirement: Sent Copies Matched by Client Id
Staged work for the version shown, kept in local storage with an answer's client id, SHALL count as sent, and be cleared, once the page lists an answer with that client id, whatever its status. A set-aside answer with the same payload under another client id SHALL NOT clear it; work equal to your standing answer is still removed, as "Staged Choices Kept Until Sent" says. Work restored from an earlier version still follows the carry-over rules.

#### Scenario: A resend survives a reload (`set_aside_resend_survives_a_reload`)
- **WHEN** your answer is set aside, you submit the same picks again, and you reload before that send reaches the service
- **THEN** the form shows the picks unlocked with Submit on, local storage still holds them with the resend's client id, and pressing Submit sends that client id and stores one new answer

#### Scenario: A resend survives another tab (`set_aside_resend_survives_another_tab`)
- **WHEN** your answer is set aside, the page is open in a second tab, you submit the same picks again in the first while that send is held, the second tab reads the page again, and then the first tab closes
- **THEN** the second tab still shows the picks as submitted in another tab with the record kept in storage, and its Submit sends the resend's client id and stores one new answer
