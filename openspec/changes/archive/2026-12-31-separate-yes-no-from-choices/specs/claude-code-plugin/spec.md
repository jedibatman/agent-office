## ADDED Requirements

### Requirement: Skill Explains Decision Cards
The skill SHALL say: an ask without `choices` is a yes or no, only for a change the agent recommends, named after the change, with `reason` and `ifRejected`; anything else, advice against something included, is an ask with named choices, each with an `effect`, and the pick marked with a `why`; `confirmOnly` is only for confirming facts; and a reason argues only for the button it marks.

#### Scenario: Skill states the rule (`skill_explains_decision_cards`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `ifRejected`, `effect`, `confirmOnly`, `unclear_choice`, `only for a change you recommend`, and `advise against`, and nowhere tells agents to offer Defer

### Requirement: Skill Explains Draft Picks and the Refusal
The skill SHALL say that a draft's `recommend` is `approve` or `skip`, required with its `why` when a page has several, and that a publish that leaves out these or an ask's fields is refused with `unclear_choice`. Its comment table SHALL list an ask's `ifRejected` and `choices` parts.

#### Scenario: Examples show each kind (`skill_decision_and_draft_examples_show_each_kind`, `plugin_skill_examples_publish`)
- **WHEN** the decisions and draft example files are published as written
- **THEN** both succeed, the first holds both kinds of ask, and the second a draft to approve and one to skip

## MODIFIED Requirements

### Requirement: Skill Asks Why You Recommend
The skill SHALL say: a recommended option needs a `why`, or `publish` refuses it with `missing_why`; it says in full sentences why the option beats the others here, what it costs or gives up, and what would change the pick, so the owner can weigh it without reading code; a "Because" fragment or the pros said again is no reason; leave `recommended` off only when there is no clear pick, never to get past the refusal; and give a reason wherever else the agent recommends, an ask's `reason` included.

#### Scenario: Skill states the rule (`skill_asks_why_you_recommend`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `missing_why`, `stray_why`, `Why I Recommend This`, `beats the other options`, `what it costs`, `would change your pick`, `is not a why`, `never to get past the refusal` and `an ask's `reason``

#### Scenario: Examples give reasons (`skill_examples_explain_their_picks`)
- **WHEN** a test reads every recommended option in the example files and in the pages inside `SKILL.md`, and every ask in the decisions example
- **THEN** each option has a `why` of at least two sentences, and each ask a `reason` or a recommended choice with a `why`

#### Scenario: First example publishes (`plugin_skill_first_example_publishes`)
- **WHEN** the skill's first publish command runs as written
- **THEN** it exits 0 at version 1
