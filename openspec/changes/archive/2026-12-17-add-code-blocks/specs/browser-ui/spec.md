## MODIFIED Requirements

### Requirement: Reports Are Sanitised Into a Shadow Root
The UI SHALL sanitise `report_html` with DOMPurify, using the allow-list below, returning a DOM fragment (never re-serialised HTML), and insert it into a shadow root with its own report stylesheet. From agent markup, scripts, event handlers, forms, frames, SVG, MathML, `style`, `link`, `meta`, `base`, style attributes and id, name and class attributes SHALL be removed. Chart hosts, code hosts, and the charts, code views and diff views the UI draws into them after sanitising are not agent markup.

#### Scenario: Hostile report runs nothing (`report_with_script_onerror_and_javascript_link_runs_nothing`)
- **WHEN** a report holds `<script>`, `<img src=x onerror=…>`, `<a href="javascript:…">`, `<svg onload=…>`, `<form>`, `<iframe>`, `<style>` and a relative link
- **THEN** no script runs, no dialog opens, no CSP violation is reported, and none of those elements or the relative link is in the shadow root

## ADDED Requirements

### Requirement: Code and Diff Blocks Drawn
On a blocks page, a `code` block SHALL draw as a code view in its `language`, with line numbers and its `title` above it, and a `diff` block as a diff view with its `title` above it. Both SHALL take `showIf`, change marks and carry-over as other content blocks do.

#### Scenario: Code and diff blocks draw (`block_page_draws_code_and_diff_blocks`)
- **WHEN** a blocks page holds a `code` block in Rust with a title and a `diff` block of two files, inside a group, with an input after them
- **THEN** the code shows its title, numbered lines and colours; the diff shows both files; and the input after them answers as usual

#### Scenario: A changed code block clears what follows (`changed_code_block_clears_following_inputs`)
- **WHEN** you stage a value on an input after a code block, and the agent publishes a version that changes the code block's `source`
- **THEN** that value is cleared and back at its default, and the code block is marked Changed

### Requirement: Syntax Colouring
Code in a language the UI knows SHALL be coloured with GitHub's light theme in light mode and its dark theme in dark mode, following the app's mode. Code SHALL first draw plain and take its colours once the highlighter is ready, with no change to its text or layout. An unknown language, or none, SHALL draw uncoloured and never as an error.

#### Scenario: Coloured in both modes (`code_is_coloured_in_light_and_dark`)
- **WHEN** a page whose summary holds a ` ```rust ` fence is opened in light mode, then in dark mode
- **THEN** its keyword `fn` and its string literal take different colours from each other and from plain text, and both colours change with the mode

#### Scenario: Unknown or no language (`unknown_or_missing_language_stays_uncoloured`)
- **WHEN** code is highlighted as `cobol-85`, and as no language
- **THEN** each comes back uncoloured, with no error

### Requirement: Colouring Limits
Code over 64 KiB (65,536 bytes as UTF-8) or over 2,000 lines SHALL draw uncoloured. A line over 1,000 characters SHALL draw uncoloured while the lines around it are coloured. A diff's limits SHALL apply to its whole patch.

#### Scenario: Large code stays plain (`large_code_stays_uncoloured`)
- **WHEN** TypeScript of 65,537 bytes, and TypeScript of 2,001 short lines, are highlighted
- **THEN** each comes back uncoloured

#### Scenario: One long line (`long_lines_stay_uncoloured`)
- **WHEN** three lines of TypeScript, the middle one 1,001 characters, are highlighted
- **THEN** the first and last lines are coloured and the middle one is not

### Requirement: Starting Languages
The UI SHALL know TypeScript, JavaScript, Rust, Python, Go, Java, C#, JSON, YAML, TOML, Bash, SQL, CSS, HTML, Markdown and diff, by name and common alias, matched without regard to case, and by file extension for diffs.

#### Scenario: Names and aliases (`every_starting_language_resolves`)
- **WHEN** each of `typescript`, `ts`, `javascript`, `js`, `rust`, `rs`, `python`, `py`, `go`, `golang`, `java`, `csharp`, `cs`, `c#`, `json`, `yaml`, `yml`, `toml`, `bash`, `sh`, `shell`, `zsh`, `sql`, `css`, `html`, `markdown`, `md`, `diff` and `patch` is resolved, and `TS`
- **THEN** each resolves to its language

#### Scenario: Extensions (`file_paths_resolve_by_extension`)
- **WHEN** `src/a.ts`, `web/b.tsx`, `c.mjs`, `lib.rs`, `x.py`, `main.go`, `A.java`, `B.cs`, `d.json`, `e.yml`, `Cargo.toml`, `run.sh`, `q.sql`, `s.css`, `i.html`, `README.md`, `Makefile` and `noext` are resolved
- **THEN** each known extension resolves to its language, and `Makefile` and `noext` resolve to none

### Requirement: Colours Never Written as Markup
Token colours SHALL reach the page only through classes whose rules live in one constructed stylesheet built by the UI, adopted by the document and by each report's shadow root. No code view, diff view or token SHALL carry a `style` attribute, and no colour SHALL be written into markup.

#### Scenario: Classes, not styles (`code_view_has_no_style_attribute`)
- **WHEN** a coloured code view of every starting language is drawn
- **THEN** no element in it has a `style` attribute, and each coloured token's class has a rule in the shared stylesheet

#### Scenario: One shared sheet (`colour_classes_are_shared_through_one_sheet`)
- **WHEN** two code views use the same colours
- **THEN** they use the same classes, and the stylesheet holds one rule per distinct colour pair and font style

### Requirement: Code View Rows
A code view SHALL draw each line as its own row, the rows' text and line breaks joining to exactly the code's text. A `code` block's view SHALL number its lines; a fence's view SHALL NOT. Line numbers SHALL be drawn by CSS, so they are not page text: they can't be selected, copied or counted.

#### Scenario: Text kept exactly (`code_rows_keep_the_source_text_exactly`)
- **WHEN** code with a tab, a trailing space, a blank line, a final line break, and code without one, are drawn
- **THEN** each row is one line, and the text of the view's rows joined is exactly the code

#### Scenario: Numbers are not text (`line_numbers_are_not_text`)
- **WHEN** a three-line `code` block is drawn
- **THEN** its rows show 1, 2 and 3, and the view's text content holds no digit that isn't in the code

### Requirement: Show All
A code view of more than 20 lines SHALL show its first 20, then a "Show all N lines" toggle that reveals the rest and becomes "Show first 20 lines". Folded lines SHALL stay in the DOM, hidden until found where the browser supports it, so find in page can reveal them, and plainly hidden where it doesn't.

#### Scenario: Fold and reveal (`long_code_folds_behind_show_all`)
- **WHEN** a page whose summary holds a 45-line fence is opened, and its code view's Show All is pressed, then pressed again
- **THEN** 20 lines show with "Show all 45 lines", then all 45 with the toggle reading "Show first 20 lines" and `aria-expanded="true"`, then 20 again, and all 45 rows are in the DOM throughout

#### Scenario: Find reveals (`find_in_page_reveals_a_folded_line`)
- **WHEN** a page is opened at a URL whose `#:~:text=` fragment names a word found only on line 30 of a folded 45-line fence in its summary
- **THEN** the code view unfolds, line 30 is shown, and the toggle reads "Show first 20 lines"

### Requirement: Copy
Each code view and each diff file SHALL have a Copy button. A code view's Copy SHALL write its code; a diff file's Copy SHALL write that file's part of the patch exactly as given, headers included. After a copy the button SHALL read "Copied" for 2 seconds, announced politely.

#### Scenario: Copy code (`copy_puts_the_source_on_the_clipboard`)
- **WHEN** Copy is pressed on a folded 45-line code block
- **THEN** the clipboard holds all 45 lines exactly as published, and the button reads "Copied"

#### Scenario: Copy a diff file (`copy_puts_the_file_patch_on_the_clipboard`)
- **WHEN** Copy is pressed on the second file of a three-file diff
- **THEN** the clipboard holds that file's part of the patch, from its `diff --git` line to the line before the third file's, exactly as published

### Requirement: Code in Markdown Fields
In every Markdown field the UI draws, a fenced code block SHALL be drawn as a code view in the language its info string's first word names, coloured, with Copy and Show All and no line numbers. A fence whose first word is `diff` or `patch` SHALL draw the diff view.

#### Scenario: A fence is coloured (`markdown_fence_draws_a_coloured_code_view`)
- **WHEN** a plan's summary holds a ` ```ts ` fence and a fence with no language
- **THEN** the first draws as a coloured code view with Copy and no line numbers, and the second as an uncoloured one

#### Scenario: A diff fence (`markdown_diff_fence_draws_the_diff_view`)
- **WHEN** an agent reply holds a ` ```diff ` fence of a two-file `git diff`
- **THEN** it draws as the diff view, file by file

### Requirement: Code Fences in Markdown Reports
In a Markdown report, each fenced code block other than a chart SHALL be drawn in place as a code view, or for `diff` and `patch` as a diff view, by the UI after sanitising. Code in HTML reports SHALL stay as sanitised, uncoloured.

#### Scenario: Report fences (`report_fence_is_coloured_without_csp_violation`)
- **WHEN** a Markdown report holding a ` ```python ` fence, a ` ```diff ` fence and a chart is opened
- **THEN** the Python is a coloured code view, the diff a diff view, the chart a chart, and no CSP violation is reported

#### Scenario: HTML reports (`html_report_code_stays_uncoloured`)
- **WHEN** an HTML report holding `<pre><code class="language-rust">fn main() {}</code></pre>` is opened
- **THEN** it shows the text as plain code, uncoloured, with no Copy button

### Requirement: Code Fences Marked While Sanitising
For a Markdown report only, while sanitising, a `pre` whose child `code` has exactly one class `language-<word>`, other than `language-chart`, SHALL be marked with its language and text, and after sanitising each marked `pre` SHALL be replaced by an empty code host. A `pre` with no class SHALL be marked with no language. Nothing else from agent markup SHALL reach a code host, and no marker attribute SHALL remain.

#### Scenario: Only fences are marked (`sanitiser_marks_markdown_code_fences_with_their_language`)
- **WHEN** `<pre><code class="language-rust">…</code></pre>`, `<pre><code>…</code></pre>`, a `language-chart` block, a `language-rust x` block and a `language-rust` code outside a `pre` are sanitised with Markdown on, and the first again with Markdown off
- **THEN** with Markdown on the first becomes a code host with language `rust` and its text, the second one with no language, the chart a chart host, and the other two stay as sanitised; with Markdown off nothing is marked; no `class` and no marker attribute remain, and a forged `data-ao-code` makes no host

### Requirement: Comment Anchors Over Code
Comment anchor offsets and quotes SHALL count only the code's own text, which SHALL be exactly the fence's text as drawn before this change. Line numbers, file headers, Copy, Show All, Split, collapse toggles, "unchanged lines" markers and Split's second copy of context lines SHALL be left out. A selection that starts or ends in them SHALL offer no Comment button. A comment highlight that touches folded lines or a collapsed file SHALL open that view or file, so the highlight shows.

#### Scenario: Offsets skip the view's parts (`anchor_offsets_skip_code_view_parts`)
- **WHEN** a report has a paragraph, a 45-line fence drawn as a folded code view, then another paragraph, and the second paragraph's first word is anchored
- **THEN** its `start` equals the length of the first paragraph's text plus the fence's text, and `rangeOf` of that anchor selects the same word

#### Scenario: An old anchor still lands (`comment_anchor_on_report_code_keeps_its_offsets`)
- **WHEN** a comment made with offsets and a quote computed over a report's plain fence text, as it was drawn before this change, is shown on that report
- **THEN** the text at its offsets equals its quote, and the highlight covers exactly that text

#### Scenario: A diff keeps offsets (`diff_in_report_keeps_comment_offsets`)
- **WHEN** a comment anchored on an added line of a report's ` ```diff ` fence, by its offsets over the plain fence text, is shown, and the file is switched to Split and back
- **THEN** the highlight covers exactly that text each time

#### Scenario: No comment on controls (`selection_in_code_controls_offers_no_comment`)
- **WHEN** a selection in a report ends on a code view's Copy button, or starts on a diff's "unchanged lines" marker
- **THEN** no Comment button is offered

#### Scenario: Highlights skip the view's parts (`comment_highlight_skips_code_view_parts`)
- **WHEN** `report.css` is read
- **THEN** `[data-ao-ui]` and its descendants set `::highlight(ao-comment)` `background-color: transparent`, as chart hosts do

#### Scenario: A comment opens folded code (`comment_on_folded_code_unfolds_its_view`)
- **WHEN** a report whose comments sit on line 30 of a folded 45-line fence and on a line of the sixth file of a seven-file ` ```diff ` fence is opened
- **THEN** the code view shows all its lines with its toggle reading "Show first 20 lines", the sixth file is open, and each highlight covers its quoted text

### Requirement: Report Waits for Colour
A report holding code SHALL draw it plain at once and emit `filled`, which paints comment highlights, only after its code is coloured, or after 3 seconds, or once the highlighter has failed, whichever is first. A report with no code SHALL emit `filled` as before. A newer fill SHALL cancel an older one's wait. If any of its code is coloured after `filled`, the report SHALL repaint its highlights over the new text, keeping any selection in progress.

#### Scenario: Highlights after colour (`comment_highlight_lands_after_code_is_coloured`)
- **WHEN** a report with a comment on its fence is opened while the highlighter is held back, and the highlighter is then let through
- **THEN** no highlight shows while the code is plain, and once it is coloured the highlight covers the quoted text

#### Scenario: Late colour repaints (`late_colour_repaints_comment_highlights`)
- **WHEN** a report with a comment on its fence is opened while the highlighter is held back for more than 3 seconds, and the highlighter is then let through
- **THEN** after 3 seconds the highlight covers the quoted text in plain code, and once the code is coloured the highlight still covers exactly that text

#### Scenario: Late colour keeps a selection (`late_colour_keeps_a_selection_in_progress`)
- **WHEN** a paragraph of a report is selected and the Comment bar shows while its code is plain, and the code is then coloured
- **THEN** the Comment bar still shows with the same quote

### Requirement: Diff View
A diff view SHALL draw a parsed patch file by file: a header with the file's path (old and new for a rename), its added and removed counts, Copy, Split and a collapse toggle; then each hunk's header line and rows. Each row SHALL begin with its mark, the patch line's own first character (`+`, `-` or a space), kept as page text; its old and new line numbers SHALL be drawn by CSS. Gaps between hunks SHALL show as "N unchanged lines" markers, which can't be opened.

#### Scenario: File by file (`diff_draws_file_by_file`)
- **WHEN** a diff of two files, the first with two hunks 18 lines apart and the second a rename with one hunk, is opened
- **THEN** two file headers show their paths and counts, the rename shows both names, added and removed rows begin with their `+` and `-` marks as text and carry their tints, and a marker between the first file's hunks reads "18 unchanged lines"

### Requirement: Patch Parsing
The UI SHALL parse patch text as `git diff` prints it, or as `diff -u` does: file headers, extended headers (modes, renames, copies, index, binary), hunks whose line counts match their headers, and "No newline at end of file" markers. Text before the first file SHALL show as plain text above it. A patch that doesn't parse SHALL draw as a code view in the `diff` language.

#### Scenario: Git output parses (`parses_git_diff_file_by_file`)
- **WHEN** a three-file `git diff` with an added file, a deleted file and a modified file is parsed
- **THEN** it gives three files with their paths, statuses, hunks and lines in order

#### Scenario: Counts must match (`hunk_counts_must_match_or_the_patch_does_not_parse`)
- **WHEN** a hunk header says `@@ -1,3 +1,4 @@` and three lines follow
- **THEN** the patch does not parse

#### Scenario: A non-patch draws as code (`unparseable_patch_shows_as_code`)
- **WHEN** a diff block's `patch` is a fragment of `+` and `-` lines with no headers
- **THEN** it draws as a code view coloured as `diff`, with Copy, and no error

### Requirement: Diff Colouring
Each diff file SHALL be coloured in the language its path's extension names. Within each hunk the old side (context and removed lines) and the new side (context and added lines) SHALL each be coloured as one run, so strings and comments that span lines colour correctly. A file whose language is unknown SHALL draw uncoloured, still marked.

#### Scenario: Whole runs (`diff_sides_are_coloured_as_whole_runs`)
- **WHEN** a TypeScript hunk adds a line inside a block comment opened on an earlier context line, and removes a line inside a template string opened on an earlier removed line
- **THEN** the added line is coloured as a comment and the removed line as a string

### Requirement: Diff Split
Each diff file SHALL show unified at first, with a Split toggle that draws it side by side: old on the left, new on the right, removed and added lines paired in order within each run of changes, and context on both sides. Split SHALL NOT change the order of the patch's text in the DOM.

#### Scenario: Side by side (`split_toggle_shows_old_and_new_side_by_side`)
- **WHEN** Split is pressed on a file whose hunk removes two lines and adds three
- **THEN** the button is pressed (`aria-pressed="true"`), the two removed lines sit left of the first two added lines, the third added line has an empty left side, context shows on both sides, and the other files stay unified

#### Scenario: Order kept (`diff_view_dom_order_is_the_patch_order`)
- **WHEN** a diff view is drawn unified, then Split, with the anchor walker's text read each time
- **THEN** both readings equal the patch text exactly

### Requirement: Diff File Folding
In a diff of more than five files, the files after the fifth SHALL start collapsed to their headers. Every file's collapse toggle SHALL open and close it. A file SHALL fold after its 20th line of code, counting context, removed and added lines, then show "Show all N lines". A fold inside a run of changes that holds both removed and added lines SHALL fall at the same pair on both sides.

#### Scenario: Many files (`files_after_the_fifth_start_collapsed`)
- **WHEN** a seven-file diff is opened, and the sixth file's toggle is pressed
- **THEN** files one to five are open and six and seven show only their headers, with toggles `aria-expanded="false"`; then the sixth opens

#### Scenario: A new file folds (`new_file_of_300_lines_folds_at_line_20`)
- **WHEN** a diff that adds a 300-line file is opened
- **THEN** its first 20 added lines show, then "Show all 300 lines", and all 300 rows are in the DOM

#### Scenario: A mixed run folds evenly (`mixed_run_folds_at_the_same_pair_on_both_sides`)
- **WHEN** a file's first hunk has 10 context lines, then a run that removes 30 lines and adds 30, and is shown unified and then in Split
- **THEN** the first 5 removed and first 5 added lines show and the rest of both sides fold, a "25 more removed lines" marker stands after the fifth removed line, and in Split the 5 pairs stay level

#### Scenario: A short side shows whole (`mixed_run_fold_shows_a_short_side_whole`)
- **WHEN** a file's first hunk has 10 context lines, then a run that removes 2 lines and adds 30
- **THEN** both removed lines and the first 5 added lines show, the rest folds, and no "more removed" marker shows

### Requirement: Code and Diff Accessibility
Code and diff views SHALL pass axe with no serious or critical finding in light and dark, coloured and folded. Added and removed lines SHALL be told apart by their marks, not by colour alone. Every control SHALL work from the keyboard with a visible focus mark. Axe checks SHALL run after the highlighter has settled.

#### Scenario: Axe on code (`a11y_code_view_light_and_dark`)
- **WHEN** a page with coloured code views, one folded and one open, is checked with axe in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Axe on diffs (`a11y_diff_view_light_and_dark`)
- **WHEN** a seven-file diff with one file in Split and one collapsed is checked with axe in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Code from the keyboard (`code_controls_work_from_keyboard`)
- **WHEN** you Tab to a folded code view's Show All and press Enter, then to its Copy and press Space
- **THEN** the view unfolds, the clipboard holds the code, focus stays on each button, and each shows a focus mark

#### Scenario: Diffs from the keyboard (`diff_controls_work_from_keyboard`)
- **WHEN** you Tab through a diff file's collapse toggle, Split and Copy, pressing each
- **THEN** each acts, keeps focus and shows a focus mark

### Requirement: Code and Diffs Use the Whole Column
Code views and diff views, Split included, SHALL take the whole width of the box they sit in, however wide the page column, while the text around them keeps its width.

#### Scenario: Split at a wide window (`split_uses_the_whole_column`)
- **WHEN** a plan page whose section holds a ` ```diff ` fence, switched to Split, is shown in a 1,920 px window
- **THEN** the diff view is wider than 64 rem and fills its box, and the old and new sides are each half its width, within 1 px

### Requirement: Code in Previews
Card and finder previews SHALL draw code and diff views still: coloured when the highlighter is ready, folded, with no control in the tab order and no listeners.

#### Scenario: Report preview (`report_preview_draws_code_still`)
- **WHEN** the finder previews a Markdown report with a fence
- **THEN** the preview shows the code coloured and folded, and nothing in it is in the tab order

#### Scenario: Block preview (`block_preview_draws_code_still`)
- **WHEN** a blocks page with a code and a diff block is previewed in its card
- **THEN** both draw, nothing in them is in the tab order, and no element id appears twice
