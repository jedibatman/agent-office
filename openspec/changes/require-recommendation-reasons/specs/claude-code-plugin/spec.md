## ADDED Requirements

### Requirement: Skill Asks Why You Recommend
The skill SHALL say: a recommended option needs a `why`, or `publish` refuses it with `missing_why`; it says in full sentences why the option beats the others here, what it costs or gives up, and what would change the pick, so the owner can weigh it without reading code; a "Because" fragment or the pros said again is no reason; leave `recommended` off only when there is no clear pick, never to get past the refusal; and give a reason wherever else the agent recommends, an ask's `reason` included.

#### Scenario: Skill states the rule (`skill_asks_why_you_recommend`)
- **WHEN** a test reads `plugin/skills/agent-office/SKILL.md`
- **THEN** it contains `missing_why`, `stray_why`, `Why I Recommend This`, `beats the other options`, `what it costs`, `would change your pick`, `is not a why`, `never to get past the refusal` and `an ask's `reason``

#### Scenario: Examples give reasons (`skill_examples_explain_their_picks`)
- **WHEN** a test reads every recommended option in the example files and in the pages inside `SKILL.md`, and every ask in the decisions example
- **THEN** each option has a `why` of at least two sentences, and each ask a `reason`

#### Scenario: First example publishes (`plugin_skill_first_example_publishes`)
- **WHEN** the skill's first publish command runs as written
- **THEN** it exits 0 at version 1
