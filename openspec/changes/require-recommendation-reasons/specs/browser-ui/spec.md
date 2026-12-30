## ADDED Requirements

### Requirement: Option Cards Show the Reason
A recommended option's card SHALL show its `why` as Markdown under the label "Why I Recommend This", after the summary and before pros, cons and cost, wherever the card is drawn: options, plan and draft pages, `choice` and `multi` inputs, and previews. A card with no `why` SHALL show no label. The `why` SHALL be a part of the option that comments can anchor to.

#### Scenario: Reason on the card (`recommended_option_shows_its_why`)
- **WHEN** an options page, a plan page and a blocks page each recommend an option with a `why` holding bold text
- **THEN** each recommended card shows the label and the text with its bold drawn, between the summary and the pros, and the other cards show no label

#### Scenario: Comment on the reason (`items_match_the_shared_cases`, `comment_items_match_the_shared_cases`)
- **WHEN** the shared fixture's option with a `why` is read by the store and by the UI
- **THEN** both give it a `why` part with the same text

## MODIFIED Requirements

### Requirement: Markdown Fields Drawn as Elements
The Markdown fields (`summary`, `questions[].why`, `options[].summary`, `options[].why`, `sections[].body`, `asks[].change`, `asks[].reason`, `asks[].risk`, `drafts[].why`, `drafts[].text` when drawn as Markdown, `steps.*.detail`, `items.*.next`, `result.text` and an agent reply's `text`) SHALL be parsed with `marked`'s lexer and built into elements by the UI. A raw HTML token SHALL be shown as literal text, and a Markdown image SHALL be shown as a link.

#### Scenario: Raw HTML in Markdown (`raw_html_token_renders_as_text`)
- **WHEN** a summary holds `<b>bold</b>` and `![x](https://example.com/x.png)`
- **THEN** the tags show as literal text and the image shows as a link, with no `b` or `img` element

### Requirement: Block Pages Drawn From Their Blocks
The UI SHALL draw a blocks page's `blocks` in order with its own components: `text` and `callout` bodies, every `help` and every option `summary` and `why` through the existing Markdown renderer; `table` and `rows` cells as plain text, numbers right-aligned; `group` as a titled box, closed at first when `folded`. Element ids SHALL be built from a page-scoped prefix and the block's position, never from an agent id alone. No block SHALL carry a `style` attribute.

#### Scenario: Every block draws (`block_page_draws_every_block_type`)
- **WHEN** the skill's block example and a page with one of each block type are opened
- **THEN** each block is on screen in order, with labels, help, the slider's value, unit and ends, the recommended mark, a folded group closed, and no `style` attribute anywhere in the page body

#### Scenario: Agent text stays text (`block_text_is_never_markup`)
- **WHEN** a label, a table cell, a row cell and a callout body hold `<img src=x onerror=alert(1)>`
- **THEN** the label and cells show it as text, the callout's Markdown shows it as text, and nothing runs
