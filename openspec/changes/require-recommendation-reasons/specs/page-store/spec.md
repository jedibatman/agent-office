## ADDED Requirements

### Requirement: Recommended Options Say Why
An option (in options, plan and draft questions and in block `choice` and `multi` inputs, groups included) SHALL accept a `why` in light Markdown. A publish SHALL fail with `MissingWhy`, naming the path of the first one, when an option with `recommended` true has no `why` or one of only white space, and with `InvalidData` at the `why` of an option that isn't recommended. Nothing SHALL be written then.

#### Scenario: Reasons publish on every option kind (`publishes_recommended_options_with_a_why`)
- **WHEN** an options, a plan and a draft page's question and a blocks page's `choice`, and `multi` inside a group, each recommend an option with a `why`
- **THEN** every publish succeeds and the data reads back exactly as published

#### Scenario: No reason (`rejects_a_recommendation_without_a_why`)
- **WHEN** each of those options has no `why`, or a blank one
- **THEN** each publish fails with `MissingWhy` at its path, such as `questions[0].options[1].why` or `blocks[0].blocks[1].options[0].why`, and no page or version is written

#### Scenario: Reason without a recommendation (`rejects_a_why_on_an_option_not_recommended`)
- **WHEN** an option with `recommended` false or left out has a `why`
- **THEN** the publish fails with `InvalidData` at that `why`

### Requirement: Stored Pages Need No Reasons
The check for a `why` SHALL run at publish only. A version stored without one SHALL still be read, answered and commented on.

#### Scenario: Page from before the check (`page_without_whys_still_takes_answers_and_comments`)
- **WHEN** a stored options page recommends an option with no `why`, and gets a Submit and a comment on that option
- **THEN** both are held for its session
