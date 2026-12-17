## ADDED Requirements

### Requirement: Page Column Widens on Large Windows
The main column SHALL be at most 64 rem wide inside its side padding in a window narrower than 1,440 px, 80 rem from 1,440 px, and 100 rem from 1,920 px, on the page list, Waiting on You and the page view. Settings, the finder, page previews, dialogs and toasts SHALL keep their own widths.

#### Scenario: Two steps (`column_widens_at_large_windows`)
- **WHEN** a page view and then the page list are shown in windows 1,280, 1,440, 1,600 and 1,920 px wide
- **THEN** the main column is 64, 80, 80 and 100 rem wide inside its padding

#### Scenario: Laptop layout unchanged (`laptop_layout_unchanged`)
- **WHEN** options, plan, report, block, decisions, draft and Work Status pages and the page list are shown at 1,280 px
- **THEN** the column, the summary, cards, message box, plan text and code, report text, table and chart, block text, table and note, decision cards and note boxes, draft cards, text, code and editor, the Work Status board and the list table are as wide as on `main` before this change

### Requirement: Text Keeps Its Width in a Wide Column
Text SHALL be at most 64 rem wide at every column width, and never narrower than in a 1,280 px window: summaries, Markdown paragraphs, lists, blockquotes and headings (in reports too), plan sections, question and option cards, the text and controls of draft cards and decision asks, notes, replies and messages, status lines, text and callout blocks, block inputs, and the boxes you type in.

#### Scenario: Text keeps its width (`text_keeps_its_width_in_a_wide_column`)
- **WHEN** options (with a message sent), plan, report, block, decisions and draft pages are shown at 1,280 px and then at 1,440, 1,600 and 1,920 px
- **THEN** each summary, question and option card, note, message box, Answers and Messages section, plan paragraph and heading, report paragraph, list, blockquote and heading, text block, callout, block input and block note, decision text, heading, choices and note box, and draft heading, paragraph, editor and tools is at most 64 rem wide and no narrower than at 1,280 px

#### Scenario: Status lines keep their width (`status_lines_keep_their_width`)
- **WHEN** an answer waits for the agent in windows 1,440, 1,600 and 1,920 px wide, and then Clear Closed Pages runs on the page list at 1,920 px
- **THEN** the read-only line sits below Submit with its text at most 64 rem wide, and the Clear Closed result line is at most 64 rem wide

### Requirement: Tables and Code Use the Whole Column
Tables, code, result rows and the Work Status board SHALL take the whole width of the box they sit in, however wide the column; a Markdown table SHALL be as wide as its cells need, up to that width.

#### Scenario: Tables and code use the column (`tables_and_code_use_the_whole_column`)
- **WHEN** report, plan, block and draft pages with tables and code, a report with a log folded in `details`, a closed page with result rows and a Work Status page are shown at 1,920 px
- **THEN** report tables, code and the folded log, plan and draft code, block tables, rows tables, result rows and the Work Status board are wider than 64 rem and fill their box, and wide Markdown tables in a plan and a draft are wider than 64 rem

### Requirement: Charts Stop at 64 rem
A chart in a report SHALL be at most 64 rem wide, and its plot SHALL be drawn at the width the chart is given.

#### Scenario: Chart width (`charts_stop_at_64rem`)
- **WHEN** a report with a chart is shown at 1,440, 1,600 and 1,920 px
- **THEN** the chart is at most 64 rem wide and its plot is drawn at the chart's width

### Requirement: Card Grid Widens With the Column
The page list's table SHALL be as wide as the column, and the card grid SHALL hold as many cards across as fit at 19 rem or wider: three in the 64 rem column, four in the 80 rem column and five in the 100 rem column.

#### Scenario: Wider columns (`page_list_uses_the_whole_column`)
- **WHEN** six pages are listed in windows 1,280, 1,440, 1,600 and 1,920 px wide, as the table and then as cards
- **THEN** the table is as wide as the column, and the cards sit three, four, four and five to a row, each at least 19 rem wide

## MODIFIED Requirements

### Requirement: Card Grid
In the Cards layout each section SHALL be a list of cards, three across in the 64 rem column. Each card SHALL show the page's live preview, its title as a link, a line with its owner label and age, and a line with its type and agent as named icons, Waiting or Closed, and always-visible Pin and Delete buttons named with the page's title, each field in a fixed position. A card SHALL say how many answers are undelivered when there are any.

#### Scenario: Card content (`card_shows_row_fields_and_undelivered_line`)
- **WHEN** a waiting options page from a session in folder `/u/repos/alpha` with two Held answers, changed 5 minutes ago, is shown as a card
- **THEN** the card shows its preview, its title, the "Options page" icon, `alpha`, Waiting, the agent icon, "5 min ago", Pin and Delete named with its title, and "2 answers not yet delivered"

#### Scenario: Three across (`card_grid_is_three_across_with_aligned_fields`)
- **WHEN** six pages are shown as cards in a 1280 px wide window
- **THEN** the cards sit three to a row, the owner label shows whole on each, and each card's state, agent, Pin and Delete start at the same offset from the card's left edge

#### Scenario: Loading (`card_grid_shows_skeleton_until_first_listing`)
- **WHEN** the Cards layout is chosen and the first listing is slow
- **THEN** skeleton cards and the "Loading pages" status show, then the cards
