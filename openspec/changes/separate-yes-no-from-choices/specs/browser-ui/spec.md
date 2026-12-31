## ADDED Requirements

### Requirement: Decision Cards Say What Each Button Does
A yes-or-no ask (one with `ifRejected`) SHALL show, in order, `change` under "Change", `reason` under "Why I Recommend Approving", `ifRejected` under "If You Reject", `risk` under "Risk", and the buttons Approve and Reject, with a Recommended tag inside Approve. A recommendation SHALL NOT pick anything: a card starts unpicked unless your unsent work or last answer fills it. A page MAY hold both cards.

#### Scenario: Both cards (`decision_cards_say_what_each_button_does`)
- **WHEN** a decisions page with a yes-or-no ask and an ask with three named choices, one recommended, is opened
- **THEN** the first shows its three labels and two buttons, the tag in Approve and no Defer; the second shows each name with its effect, and the tag and reason on the recommended one only; and nothing is picked

### Requirement: Cards With Named Choices
An ask with named choices SHALL show `change` under "The Choice", then `risk`, then each choice as an option card: its name, its `effect`, and on the recommended one the Recommended tag and its `why` under "Why I Recommend This".

#### Scenario: Answering both (`both_kinds_of_decision_submit_the_button_picked`)
- **WHEN** you reject the first, pick a named choice on the second by clicking its card, and submit
- **THEN** the answer holds `Reject` and that choice's `name`, and both picks carry a Submitted tag

### Requirement: Recommended Tag on Every Option Card
On every option card, of an ask, a question or a `choice` or `multi` input, the Recommended tag SHALL describe the card's control, before Submitted. In a window narrower than 40rem, tags that don't fit beside the name SHALL go under it.

#### Scenario: Described (`block_answer_stays_on_the_form`)
- **WHEN** a submitted, recommended option of a block page is read by its accessible description
- **THEN** it is `Recommended Submitted`

#### Scenario: Narrow (`both_tags_leave_a_narrow_cards_name_whole`)
- **WHEN** a choice card and an options page whose picked option has both tags are opened at 375 and 320 px
- **THEN** the option's name stays on whole words

### Requirement: Decision Cards Without a Named Pick
An ask with string `choices`, or with neither `choices` nor `ifRejected`, SHALL show `reason` under "Reason" and plain buttons with no Recommended tag: its strings, or Approve, Reject and Defer.

#### Scenario: Older page (`decisions_from_before_draw_as_they_did`)
- **WHEN** a stored page with such asks, answered with Defer, is opened
- **THEN** it shows the old label and buttons, no Recommended tag, and Defer with its Submitted tag

#### Scenario: Unsent pick on an older page (`an_older_asks_unsent_pick_survives_the_update`)
- **WHEN** work staged on such an ask before the update is opened after it, on a new version whose ask is the same
- **THEN** the pick carries over and the ask isn't marked Changed

### Requirement: Drafts Mark the Recommended Verdict
A draft with `recommend` SHALL show a Recommended tag inside its Approve or Skip button and its `why` under "Why I Recommend Approving" or "Why I Recommend Skipping". One without SHALL show neither tag nor label.

#### Scenario: A draft to skip (`draft_marks_the_recommended_verdict`)
- **WHEN** a page with a draft to approve, a draft to skip and, in a stored version, one without `recommend` is opened
- **THEN** the tag is in Approve on the first, in Skip on the second and nowhere on the third, with the matching labels, and no verdict is picked

### Requirement: Comments on Decision Buttons' Text
An ask's `ifRejected`, and its named choices as one part `choices` (each one's name, effect and `why`, choice by choice), SHALL be parts that comments can anchor to, the same in the store and the UI.

#### Scenario: Shared cases (`items_match_the_shared_cases`, `comment_items_match_the_shared_cases`)
- **WHEN** the shared fixture's yes-or-no ask and ask with named choices are read by the store and by the UI
- **THEN** both give the first an `ifRejected` part and the second a `choices` part, and the UI's text is the fixture's

## MODIFIED Requirements

### Requirement: Page Types Drawn From Their Shapes
The UI SHALL draw options, decisions, plan, draft, checks, work and blocks pages from their data and state shapes, laid out as the owner's it-pages kit lays them out, applying the defaults the store keeps unapplied: `other` true, `allowNote` true, an ask's buttons (Decision Cards Say What Each Button Does), `doneDays` 14, `staleHours` 48 and the block defaults. Every page SHALL show its title, `item` link, `summary`, `expires` as "Answer by m/d/yyyy", `status` and `result`.

#### Scenario: Each type draws (`each_page_type_renders_from_fixture`)
- **WHEN** each of the adapted fixtures, `blocks.json` included, is published and opened
- **THEN** its questions, asks, sections, drafts, steps, rows or blocks are on screen, with the defaults applied

### Requirement: Markdown Fields Drawn as Elements
The Markdown fields (`summary`, `questions[].why`, `options[].summary`, `options[].why`, `sections[].body`, an ask's `change`, `reason`, `ifRejected`, `risk` and choices' `effect` and `why`, `drafts[].why`, `drafts[].text` when drawn as Markdown, `steps.*.detail`, `items.*.next`, `result.text` and an agent reply's `text`) SHALL be parsed with `marked`'s lexer and built into elements by the UI. A raw HTML token SHALL be shown as literal text, and a Markdown image SHALL be shown as a link.

#### Scenario: Raw HTML in Markdown (`raw_html_token_renders_as_text`)
- **WHEN** a summary holds `<b>bold</b>` and `![x](https://example.com/x.png)`
- **THEN** the tags show as literal text and the image shows as a link, with no `b` or `img` element
