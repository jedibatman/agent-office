## ADDED Requirements

### Requirement: Yes-or-No Asks
On a page without `confirmOnly`, an ask without `choices` SHALL be a yes-or-no card with the buttons Approve and Reject. A publish SHALL fail with `UnclearChoice`, naming the path of the first fault, when such an ask's `reason` or `ifRejected` (both light Markdown) is missing or only white space. Nothing SHALL be written then.

#### Scenario: Yes-or-no card (`publishes_a_yes_or_no_ask`)
- **WHEN** an ask with `reason` and `ifRejected` and no `choices` is published
- **THEN** the publish succeeds and the data reads back exactly as published

#### Scenario: Missing text (`rejects_a_yes_or_no_ask_without_its_reasons`)
- **WHEN** an ask without `choices` has no `reason`, a blank one, no `ifRejected`, or a blank one
- **THEN** each publish fails with `UnclearChoice` at `asks[0].reason` or `asks[0].ifRejected`, and no page or version is written

### Requirement: Asks With Named Choices
An ask's `choices` MAY be 2 to 4 objects `{name, effect, recommended?, why?}`: `name` 1 to 80 characters, `effect` light Markdown, neither blank. A recommended choice SHALL need a `why`, and no other SHALL take one, as Recommended Options Say Why says for options. A page MAY hold these beside yes-or-no asks.

#### Scenario: Choice card (`publishes_an_ask_with_named_choices`)
- **WHEN** an ask with three named choices, one recommended with a `why`, and an ask with two and none recommended are published
- **THEN** the publish succeeds and the data reads back exactly as published

#### Scenario: Reasons on choices (`rejects_a_named_choice_whose_why_is_missing_or_stray`)
- **WHEN** a recommended choice has no `why`, and another ask's choice that isn't recommended has one
- **THEN** the publishes fail with `MissingWhy` at `asks[0].choices[0].why` and `StrayWhy` at its path

### Requirement: Unclear Named Choices Refused
A publish SHALL fail with `UnclearChoice` at its path when an ask has fewer than 2 or more than 4 named choices; when a `name` is over 80 characters; when `name` or `effect` is blank, or repeats another's in the ask, whatever the case and white space; when a `name` is Approve, Reject, Defer, Yes or No in any case, or ends in "(Recommended)"; when a second one is recommended; or when the ask also has `reason` or `ifRejected`.

#### Scenario: Unclear choices (`rejects_unclear_named_choices`)
- **WHEN** an ask has one choice, five, a blank `effect`, two equal names, two equal effects, a choice named `approve` or `Later (Recommended)`, two recommended choices, or a `reason` or `ifRejected` beside its choices
- **THEN** each publish fails with `UnclearChoice` at that path, such as `asks[0].choices[1].effect`, and nothing is written

#### Scenario: Not a mark (`takes_a_choice_named_after_recommended_settings`)
- **WHEN** a choice is named `Use the Recommended Settings`
- **THEN** the publish succeeds

### Requirement: Malformed Choices Explained
An ask's `choices` that aren't all strings or all objects of the named fields, or lack a required one, a draft's `recommend` that is any other value, `recommended` on an ask or a draft, and `confirmOnly` on an ask SHALL fail a publish with `UnclearChoice` at the path, not `InvalidData`.

#### Scenario: Malformed (`malformed_choices_and_picks_are_unclear`)
- **WHEN** an ask's `choices` mix a string and an object, or an object has no `effect` or an unknown `id`; a draft's `recommend` is `change` or `true`; `recommended` is on an ask or a draft; and `confirmOnly` is on an ask
- **THEN** each publish fails with `UnclearChoice` at its path, such as `asks[0].choices` for the mix and `asks[0].choices[1].id`, and nothing is written

### Requirement: Plain Choices Only to Confirm Facts
A decisions page MAY set `confirmOnly` to true. Each of its asks SHALL then have `choices` as 2 or more strings that differ in more than case and white space and aren't blank, none of them Approve, Reject or Defer in any case or ending in "(Recommended)", and no `ifRejected`. A publish SHALL fail with `UnclearChoice` at its path otherwise, and when an ask on any other page has `choices` as strings.

#### Scenario: Confirming facts (`publishes_plain_choices_on_a_confirm_only_page`)
- **WHEN** a page with `confirmOnly` has asks with the choices Looks Right, Question and Change Needed
- **THEN** the publish succeeds

#### Scenario: Plain choices elsewhere (`rejects_plain_choices_without_confirm_only`)
- **WHEN** a page without `confirmOnly` has an ask with string choices, and a page with it has an ask with no `choices`, with objects, or with the string Approve or `Ship (Recommended)`
- **THEN** each publish fails with `UnclearChoice` at that ask's `choices`, or at the string

### Requirement: Drafts Name the Recommended Verdict
A draft MAY have `recommend`, `approve` or `skip`. A publish SHALL fail with `UnclearChoice` at `drafts[i].recommend` when a page holds two or more drafts and one has none, and at `drafts[i].why` when a draft with `recommend` has no `why` or a blank one.

#### Scenario: Several drafts (`drafts_on_a_page_of_several_name_their_pick`)
- **WHEN** a page with two drafts recommends approving one and skipping the other, each with a `why`; then one leaves out `recommend`; then one leaves out its `why`
- **THEN** the first publishes, and the others fail with `UnclearChoice` at that field

#### Scenario: One draft (`a_single_draft_may_leave_out_its_pick`)
- **WHEN** a page with one draft has no `recommend`
- **THEN** the publish succeeds

### Requirement: Decisions Stored Before Named Choices
The checks on asks and drafts that fail with `UnclearChoice` SHALL run at publish only. A stored ask with neither `choices` nor `ifRejected` SHALL have the choices Approve, Reject and Defer, and one with string `choices` SHALL have those, on any page. Such versions SHALL still be read, answered and commented on.

#### Scenario: Page from before the change (`decisions_stored_before_named_choices_still_work`)
- **WHEN** a stored decisions page has an ask with no `choices` or `ifRejected` and one with string choices, and gets a Submit picking Defer and one of the strings, and a comment on an ask; and a stored page of two drafts with no `recommend` gets a Submit
- **THEN** all are held for their session

## MODIFIED Requirements

### Requirement: Common and Default Data Fields
Every type SHALL accept the optional common fields `summary` (light Markdown), `item {name, url}`, `expires` (YYYY-MM-DD) and `submitLabel`. Data SHALL be stored as published; defaults (`other` true, `allowNote` true, an ask's choices, Approve and Reject, or Approve, Reject and Defer on an ask with no `ifRejected`, `doneDays` 14, `staleHours` 48) SHALL be applied in validation, not written into the stored data.

#### Scenario: Defaults apply in validation, not storage (`defaults_are_applied_in_validation_not_stored`)
- **WHEN** an options page omits `allowNote` and a question omits `other`, and a work page omits `doneDays` and `staleHours`
- **THEN** the publish succeeds, validation treats those fields as their defaults, and the stored data reads back exactly as published
