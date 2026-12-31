## ADDED Requirements

### Requirement: Menu Switches Keep Questions on Pages
Choosing Keep Questions on Pages SHALL post only `{on}` with the other state to `POST /api/settings/ask-on-pages`, with the standard limit and no dialog, and the item SHALL show the reply's state. While the service's settings don't name the setting, the item SHALL be left out.

#### Scenario: Choose it (`testKeepQuestionsPostsTheOtherState`)
- **WHEN** the item is chosen while off, then while on
- **THEN** exactly `{"on":true}` and then `{"on":false}` are posted, and the item is checked, then unchecked

#### Scenario: An older service (`testMenuLeavesOutQuestionsWithoutTheSetting`)
- **WHEN** the settings read holds only `unattended`
- **THEN** Unattended Reopen shows and Keep Questions on Pages doesn't

## MODIFIED Requirements

### Requirement: Menu Sections
While Running, the menu SHALL hold, in order: a header naming the version and state; the Waiting on You section; the Updates section; Keep Questions on Pages and Unattended Reopen, each checked when on; and Quit Agent Office.

#### Scenario: Order (`testMenuModelSectionsInOrder`)
- **WHEN** the model is built for Running with one waiting page, no update and both settings off
- **THEN** the entries are the header, the Waiting on You heading, the page, Open Waiting on You…, Open All Pages…, the Updates section, Keep Questions on Pages unchecked, Unattended Reopen unchecked and Quit Agent Office, in that order
