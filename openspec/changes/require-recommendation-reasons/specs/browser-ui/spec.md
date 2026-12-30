## ADDED Requirements

### Requirement: Option Cards Show the Reason
A recommended option's card SHALL show its `why` as Markdown under the label "Why I Recommend This", after the summary and before pros, cons and cost, wherever the card is drawn: options, plan and draft pages, `choice` and `multi` inputs, and previews. A card with no `why` SHALL show no label. The `why` SHALL be a part of the option that comments can anchor to.

#### Scenario: Reason on the card (`recommended_option_shows_its_why`)
- **WHEN** an options page and a blocks page each recommend an option with a `why` holding bold text
- **THEN** each recommended card shows the label and the text with its bold drawn, between the summary and the pros, and the other cards show no label

#### Scenario: Comment on the reason (`items_match_the_shared_cases`, `comment_items_match_the_shared_cases`)
- **WHEN** the shared fixture's option with a `why` is read by the store and by the UI
- **THEN** both give it a `why` part with the same text
