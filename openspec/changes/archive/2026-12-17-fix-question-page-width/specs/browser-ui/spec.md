## MODIFIED Requirements

### Requirement: Text Keeps Its Width in a Wide Column
Text SHALL be at most 64 rem wide at every column width, and never narrower than in a 1,280 px window: summaries, Markdown paragraphs, lists, blockquotes and headings (in reports too), plan sections, the titles and text of question and option cards, the text of draft cards and decision asks, notes, replies and messages, status lines, text and callout blocks, block inputs, and the text in the boxes you type in. The text limit applies to text, not to the boxes it sits in (Boxes Span the Column).

#### Scenario: Text keeps its width (`text_keeps_its_width_in_a_wide_column`)
- **WHEN** options (with a message sent), plan, report, block, decisions and draft pages are shown at 1,280 px and then at 1,440, 1,600 and 1,920 px
- **THEN** each summary, question title, option name and summary, the text area of the note and message boxes, answer text, plan paragraph and heading, report paragraph, list, blockquote and heading, text block, callout text, block input text, decision text and the text area of its note box, and draft heading, paragraph and the text area of its editor is at most 64 rem wide and no narrower than at 1,280 px

#### Scenario: Status lines keep their width (`status_lines_keep_their_width`)
- **WHEN** an answer waits for the agent in windows 1,440, 1,600 and 1,920 px wide, and then Clear Closed Pages runs on the page list at 1,920 px
- **THEN** the read-only line sits below Submit with its text at most 64 rem wide, and the Clear Closed result line is at most 64 rem wide

## ADDED Requirements

### Requirement: Boxes Span the Column
On every page view, every box SHALL be as wide as the box it sits in, however wide the column: question and option cards, notes, the plan's verdict, Answers and Messages, the message box, the report's comment bar, form and outbox, callouts, block inputs, banners, draft cards and decision asks, with their headings, controls and the boxes you type in. A Markdown rule SHALL span its box from its left edge. A draft's Edit Text button SHALL sit on the draft's title row, at the card's right edge.

#### Scenario: Boxes span the column (`boxes_span_the_column`)
- **WHEN** options (with a message sent), plan, report, block, decisions and draft pages are shown at 1,440, 1,600 and 1,920 px
- **THEN** each question card, option card, note box, verdict, Answers and Messages section, message box, comment bar, callout, block input, draft card with its tools and editor, and decision ask with its note box fills its parent box within 1 px

#### Scenario: Edit Text on the title row (`edit_text_sits_on_the_title_row`)
- **WHEN** an editable Markdown draft is shown at 1,280 and 1,920 px
- **THEN** its Edit Text button sits within the draft's title row, with its right edge at the card's content edge within 1 px

#### Scenario: A rule spans its box (`markdown_rule_spans_its_box`)
- **WHEN** a draft whose text holds a `---` rule is shown at 1,920 px
- **THEN** the rule is as wide as its Markdown box within 1 px and starts at its left edge
