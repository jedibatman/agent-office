## ADDED Requirements

### Requirement: Rendered View of a Markdown Diff
In a diff view, a file whose path ends in `.md` or `.markdown`, in any case, and that has hunks SHALL have a Rendered toggle beside Split, disabled in a preview. Pressed, it SHALL draw the file's hunks as formatted Markdown in place of its rows; pressed again, the rows SHALL return. Each file SHALL start as its rows and toggle on its own. Gaps between hunks SHALL keep their "N unchanged lines" markers.

#### Scenario: Only Markdown files (`rendered_button_only_on_markdown_files`)
- **WHEN** a diff changes `docs/a.md`, `B.MARKDOWN` and `web/app.ts`, and renames `c.md` without changes
- **THEN** the first two files have a Rendered button and the other two don't

#### Scenario: On and off (`rendered_toggle_shows_the_marked_document`)
- **WHEN** Rendered is pressed on a file that changes a sentence, a list and a table, and pressed again
- **THEN** the button reads `aria-pressed="true"` and a heading, a list and a table show with their changes marked, while other files stay as they were; then the rows show again

#### Scenario: Accessible (`a11y_rendered_diff_light_and_dark`)
- **WHEN** a file shown Rendered, unified and in Split, is checked with axe in light and in dark
- **THEN** axe reports no serious or critical violations

### Requirement: Rendered Leaves the Patch Alone
While a file is shown Rendered, its rows SHALL stay in the page, hidden, so that the patch's text and its comment offsets don't change, and Copy SHALL still write the file's patch. Rendered SHALL draw elements only from Markdown tokens, never from markup in the patch.

#### Scenario: The patch is untouched (`rendered_keeps_the_patch_text`)
- **WHEN** a file is switched to Rendered, with and without Split
- **THEN** the text the anchor walker reads equals the patch exactly each time

#### Scenario: No agent markup (`rendered_draws_no_agent_markup`)
- **WHEN** a file adds `<img src=x onerror=alert(1)>`, a `javascript:` link and an image
- **THEN** the tag shows as text, the link as its text, the image as a link, and no `img` or `script` is drawn

### Requirement: Changes Marked in Rendered
Rendered SHALL show one document, with removed text in `del` and added text in `ins`, told apart without colour. A changed code fence SHALL be marked line by line. A word whose formatting or link address changed SHALL count as changed, whether or not we open that address.

#### Scenario: Words (`rendered_words_are_marked`)
- **WHEN** `Lasts **30 days**, then ends.` becomes `Lasts **14 days**, then ends.`
- **THEN** one paragraph is drawn, with only `30` removed and `14` added, both in bold

#### Scenario: Formatting and links (`rendered_formatting_changes_are_marked`)
- **WHEN** a word becomes bold, and a link keeps its text but changes its address
- **THEN** both are marked as removed and added

#### Scenario: The author's strikethrough (`rendered_strikethrough_is_not_a_removal`)
- **WHEN** an unchanged line holds `~~old~~`
- **THEN** it is drawn in `s`, not `del`

#### Scenario: Code (`rendered_code_merges_by_line`)
- **WHEN** one line of a five-line fence changes
- **THEN** one code block is drawn, with that line removed and added and the other four unmarked

### Requirement: Blocks Paired in Rendered
A paragraph, heading, list item or table row that keeps at least half its old words SHALL be drawn once, with only its changed words marked, unless the heading's level, the list's kind or the table's columns changed; any other changed block SHALL be drawn as the removed one, then the added one.

#### Scenario: Lists and tables (`rendered_lists_and_tables_pair_their_parts`)
- **WHEN** a list gains an item and changes another, and a table changes a cell and gains a row
- **THEN** one list and one table are drawn, with only those parts marked

### Requirement: Whole Files in Rendered
A new or deleted file SHALL be drawn without marks, under a note saying which it is. A file whose changes don't show when rendered SHALL say "No visible changes when rendered", and one that only numbers a list or aligns a table anew SHALL say "Only list numbers or table alignment changed". Front matter at the start of a file SHALL be drawn as a code block.

#### Scenario: A new file (`rendered_new_file_draws_clean`)
- **WHEN** an added Markdown file is shown Rendered
- **THEN** it is drawn with no `ins`, under the note "New file"

#### Scenario: Nothing visible (`rendered_says_when_nothing_shows`)
- **WHEN** a paragraph is only wrapped at different places
- **THEN** it is drawn unmarked, and the file says "No visible changes when rendered"

#### Scenario: Front matter (`rendered_front_matter_is_code`)
- **WHEN** a file starts with `---`, two fields and `---`, and one field changes
- **THEN** those lines are one code block with that line marked, and no rule or heading is drawn for them

### Requirement: Rendered in Split
With Split pressed, Rendered SHALL draw the old document on the left and the new one on the right, with matching blocks level. The old side's copy of an unchanged block SHALL NOT be read out, selected or reached by Tab.

#### Scenario: Split (`rendered_split_shows_both_documents`)
- **WHEN** Split is pressed on a file shown Rendered
- **THEN** the old document shows on the left and the new one on the right, each changed pair starts at the same height, and Tab reaches a link in an unchanged paragraph once

### Requirement: Comments in Rendered
Words selected in Rendered SHALL take a comment as words in the diff do, anchored to the patch's text they came from, with its file, side and line, and quoting that text as written. A selection holding any text of the new version SHALL quote the new version; one holding only removed text SHALL quote the old.

#### Scenario: Lands on the patch (`comment_in_rendered_lands_on_the_patch`)
- **WHEN** `14 days` is selected in a changed sentence of a diff block shown Rendered, and a comment is sent
- **THEN** its quote is `14 days`, and its `code` names the file, side `new` and the sentence's line

#### Scenario: Quotes across formatting (`rendered_selection_quotes_the_new_version`)
- **WHEN** a selection runs from the word before a removed and an added word to the word after them, across bold text
- **THEN** the quote is the new line's own text between those words, asterisks included

#### Scenario: Removed words (`rendered_removed_words_quote_the_old_line`)
- **WHEN** only the struck-through `30` is selected
- **THEN** the quote is `30`, on side `old` and the removed line's number

#### Scenario: In a report (`rendered_works_in_a_report`)
- **WHEN** words are selected in a report's ` ```diff ` fence shown Rendered, and a comment is sent
- **THEN** its offsets over the report's text hold its quote, and it is highlighted in Rendered and in the diff

### Requirement: Comments Show in Both Views
A comment on a diff file SHALL be highlighted in whichever view the file shows, on its own words only. One whose words aren't drawn in Rendered SHALL have no highlight there and stay in the Comments index, and opening it SHALL return its file to the diff. No other comment, late colouring or new version that leaves the diff in place SHALL turn Rendered off.

#### Scenario: Both views (`comment_shows_in_both_views`)
- **WHEN** a comment made in the diff is on the page and its file is switched to Rendered and back
- **THEN** the same words are highlighted each time, and the thread opens from either highlight

#### Scenario: Words that aren't drawn (`opening_a_comment_without_words_returns_to_the_diff`)
- **WHEN** a comment sits on a table's `|---|---|` line, its file is switched to Rendered, and the comment is opened from the Comments index
- **THEN** the file stays Rendered until then, and opening it shows the diff with the line highlighted

#### Scenario: Its own words (`rendered_ranges_skip_the_other_version`)
- **WHEN** a comment on a whole added line is shown in Rendered, where a removed word stands between two of its words
- **THEN** its highlight covers the line's words and not the removed one

#### Scenario: An old line's unchanged words (`rendered_ranges_find_unchanged_words_of_the_old_line`)
- **WHEN** a comment sits on a word of a removed line that the new line keeps
- **THEN** that word is highlighted in Rendered

#### Scenario: A new version (`new_version_keeps_rendered_on`)
- **WHEN** a file with a comment on its `|---|---|` line is shown Rendered on a block page and the page gets a new version with the same diff
- **THEN** the file stays Rendered

#### Scenario: Cancel keeps the selection (`cancel_in_rendered_keeps_the_selection`)
- **WHEN** words are selected in Rendered, Comment is pressed from the keyboard, and the box is cancelled
- **THEN** the same words are selected in Rendered

### Requirement: Comments When a File Changes View
Showing the file another way (Rendered on or off, or Split in Rendered) SHALL open the fold of a comment that was highlighted before the switch; a fold closed by hand SHALL stay closed until then. Words selected but not commented on SHALL lose their Comment control when the switch replaces them.

#### Scenario: Code past the fold (`switching_views_opens_the_fold_of_a_comment_on_code`)
- **WHEN** a comment made in Rendered is on line 31 of a new code fence, and Split or Rendered is pressed
- **THEN** the line shows with its highlight and marker after each switch, and stays folded after Show First is pressed

#### Scenario: A selection in a view that goes (`switching_views_closes_the_comment_control`)
- **WHEN** words are selected in Rendered, and Split or Rendered is pressed
- **THEN** the Comment control goes

#### Scenario: Back past the fold (`leaving_rendered_opens_the_fold_of_a_comment`)
- **WHEN** a comment made in Rendered is on line 60 of a file whose diff folds after line 20, and Rendered is pressed again
- **THEN** the diff shows that line, highlighted
