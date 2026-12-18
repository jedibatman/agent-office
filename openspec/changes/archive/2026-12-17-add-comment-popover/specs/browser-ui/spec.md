## MODIFIED Requirements

### Requirement: Comments on Reports
Finishing a selection in a report SHALL offer a Comment control, which opens a compose box. The UI SHALL read the selection with `Selection.getComposedRanges` and send a `Comment` with `{text}` and the anchor `{start, end, quote}`: the selected text, at most 500 characters as M1 counts them, and its offsets in UTF-16 code units into the report's text as drawn. Comments on the version shown SHALL be marked with the CSS Custom Highlight API, leaving the report's DOM unchanged.

#### Scenario: Comment on a selection (`comment_on_selected_report_text`)
- **WHEN** you select a sentence in a report with the mouse, press Comment, write a comment and press Send
- **THEN** `take` prints a person-made `comment` whose anchor quote is that sentence and whose offsets select it in the report's text, and the sentence is highlighted

### Requirement: Comment Offsets Skip Charts
Comment anchor offsets SHALL not count text inside a chart host, a chart's open table SHALL be selectable for copying, a selection that starts or ends inside a chart SHALL offer no Comment control, and a comment highlight SHALL not paint anything inside a chart host.

#### Scenario: Offsets skip charts (`anchor_offsets_skip_chart_text`)
- **WHEN** a report has a paragraph, a chart with tick labels and an open table, then another paragraph, and the second paragraph's first word is anchored
- **THEN** its `start` equals the length of the first paragraph's text alone, and `rangeOf` of that anchor selects the same word after the chart redraws

#### Scenario: No comment on a chart (`selection_in_chart_offers_no_comment`)
- **WHEN** a chart's table is open and a selection ends inside it
- **THEN** the table can be selected, and no Comment control is offered

#### Scenario: Highlight skips charts (`comment_across_chart_leaves_chart_unhighlighted`)
- **WHEN** a comment quotes text before and after a chart with its table open
- **THEN** the chart looks the same with the comment highlight as without it

### Requirement: Comment Anchors Over Code
Comment anchor offsets and quotes SHALL count only the code's own text, which SHALL be exactly the fence's text as drawn before code views existed. Line numbers, file headers, Copy, Show All, Split, collapse toggles, "unchanged lines" markers and Split's second copy of context lines SHALL be left out. A selection that starts or ends in them SHALL offer no Comment control. A comment highlight that touches folded lines or a collapsed file SHALL open that view or file.

#### Scenario: Offsets skip the view's parts (`anchor_offsets_skip_code_view_parts`)
- **WHEN** a report has a paragraph, a 45-line fence drawn as a folded code view, then another paragraph, and the second paragraph's first word is anchored
- **THEN** its `start` equals the length of the first paragraph's text plus the fence's text, and `rangeOf` of that anchor selects the same word

#### Scenario: An old anchor still lands (`comment_anchor_on_report_code_keeps_its_offsets`)
- **WHEN** a comment made with offsets and a quote computed over a report's plain fence text, as it was drawn before code views existed, is shown on that report
- **THEN** the text at its offsets equals its quote, and the highlight covers exactly that text

#### Scenario: A diff keeps offsets (`diff_in_report_keeps_comment_offsets`)
- **WHEN** a comment anchored on an added line of a report's ` ```diff ` fence, by its offsets over the plain fence text, is shown, and the file is switched to Split and back
- **THEN** the highlight covers exactly that text each time

#### Scenario: No comment on controls (`selection_in_code_controls_offers_no_comment`)
- **WHEN** a selection in a report ends on a code view's Copy button, or starts on a diff's "unchanged lines" marker
- **THEN** no Comment control is offered

#### Scenario: Highlights skip the view's parts (`comment_highlight_skips_code_view_parts`)
- **WHEN** `report.css` is read
- **THEN** `[data-ao-ui]` and its descendants set `::highlight(ao-comment)` and `::highlight(ao-comment-pinned)` `background-color: transparent`, as chart hosts do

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
- **WHEN** a paragraph of a report is selected and the Comment control shows while its code is plain, and the code is then coloured
- **THEN** the Comment control still shows, at the same place, for the same quote

### Requirement: Threads in Answers and Messages
Answers and Messages SHALL draw each message thread as one group: the first message, then the agent's replies and your reply-backs in the order made (yours first at the same millisecond). An agent reply SHALL be marked as the agent's, show when it was made, show no status, and draw its text as Markdown by "Markdown Fields Drawn as Elements". A reply-back shows as a message, with its status, inside its thread only. Report comments and their threads SHALL NOT be rows here.

#### Scenario: Reply under its message (`reply_shows_under_its_message`)
- **WHEN** you send two messages and the agent replies to the first
- **THEN** without a reload the reply shows under the first message, marked as the agent's with no status, and the second message stays a row of its own

#### Scenario: Reply under a report comment (`reply_on_report_comment_shows_under_it`)
- **WHEN** you comment on a report and the agent replies to the comment
- **THEN** the reply shows under the comment in its thread card, below the quote line, and neither the comment nor the reply is a row in the message list

#### Scenario: Reply Markdown is safe (`reply_markdown_raw_html_renders_as_text`)
- **WHEN** the agent replies with a code span, a list, `<b>bold</b>`, `![x](https://example.com/x.png)` and `[x](javascript:alert(1))`
- **THEN** the code span and list are drawn as elements, the tags show as literal text, the image shows as a link, and the `javascript:` link shows as plain text `x` with no link, with no `b` or `img` element and no `javascript:` href

#### Scenario: Grouping rules (`threads_group_replies_under_their_message`)
- **WHEN** answers and replies are grouped, with a reply-back, a reply aimed at that reply-back, an agent-made message, and a reply-back whose thread is missing from the list
- **THEN** each thread lists its entries in time order with yours first on a tie, the agent-made message and the orphan reply-back stand as rows of their own, and Submits are never threads

#### Scenario: Comment threads are kept apart (`comment_threads_leave_the_message_rows`)
- **WHEN** answers and replies are split for the list, with a comment, a comment with a reply and a reply-back, and a message with a reply
- **THEN** the comment and the comment's thread, reply-back included, go to the comments, and the message thread and nothing else stays in the message rows

### Requirement: Reply Control and Chip
Each message thread SHALL offer a Reply button. Pressing it SHALL set a Replying To chip above the message box, quoting the first 80 characters of the thread's first message, scroll the box into view and focus it. The chip's Clear button SHALL remove it and return focus to the box. While the chip is set, the send button reads Send Reply and sends the message tied to that thread; once handed to the outbox the chip clears.

#### Scenario: Reply-back reaches the agent (`reply_back_through_chip_reaches_agent_with_thread`)
- **WHEN** the agent has replied to your message, you press Reply on that thread, type and press Send Reply
- **THEN** the box shows the chip quoting your message while you type, the chip is gone after sending, the reply-back shows inside the thread, and `take` prints a person-made message whose `data.thread` is your first message's id

#### Scenario: Cleared chip (`cleared_chip_sends_an_unthreaded_message`)
- **WHEN** you press Reply on a thread, press Clear, and send a message
- **THEN** focus is back in the box after Clear, the button reads Send Message, and the message is sent without `thread` and shows as a row of its own

### Requirement: Boxes Span the Column
On every page view, every box SHALL be as wide as the box it sits in, however wide the column: question and option cards, notes, the plan's verdict, Answers and Messages, the message box, callouts, block inputs, banners, draft cards and decision asks, with their headings, controls and the boxes you type in. A Markdown rule SHALL span its box from its left edge. A draft's Edit Text button SHALL sit on the draft's title row, at the card's right edge.

#### Scenario: Boxes span the column (`boxes_span_the_column`)
- **WHEN** options (with a message sent), plan, report, block, decisions and draft pages are shown at 1,440, 1,600 and 1,920 px
- **THEN** each question card, option card, note box, verdict, Answers and Messages section, message box, callout, block input, draft card with its tools and editor, and decision ask with its note box fills its parent box within 1 px

#### Scenario: Edit Text on the title row (`edit_text_sits_on_the_title_row`)
- **WHEN** an editable Markdown draft is shown at 1,280 and 1,920 px
- **THEN** its Edit Text button sits within the draft's title row, with its right edge at the card's content edge within 1 px

#### Scenario: A rule spans its box (`markdown_rule_spans_its_box`)
- **WHEN** a draft whose text holds a `---` rule is shown at 1,920 px
- **THEN** the rule is as wide as its Markdown box within 1 px and starts at its left edge

### Requirement: Answer Status on the Page
Each page SHALL list its answers and messages with when they were made, whether a person made them, and their status: Held, Delivering (Claimed), Taken, or Set Aside with its reason, updated live. Report comments SHALL show the states of "Comment States" in the Comments index instead. Each answer of kind `answer` SHALL also list what it sent, one plain-text line per item named from the version on screen (an item that version lacks is named by its id), each line at most 200 characters.

#### Scenario: Status follows delivery (`answer_status_goes_held_then_taken`)
- **WHEN** you submit an answer and an agent then runs `agent-office take`
- **THEN** the answer shows Held, then Taken, without a reload

#### Scenario: Answer rows say what was sent (`answer_row_lists_what_was_sent`)
- **WHEN** you submit an options page with a pick, an Other text and a note
- **THEN** its row lists the question and option names, the Other text and the note

### Requirement: Unsent Submissions Are Retried
A submit, message or comment that fails with a network error or a 5xx SHALL stay in an in-memory outbox and be retried with the same client id, after 1 s doubling to 30 s and at once when the event stream reconnects, until the service answers with a success or a 4xx. The UI SHALL show "Not sent yet" on a submit or message meanwhile, and Not Delivered on a comment. A 4xx SHALL end the retries and show the error code.

#### Scenario: Retry after an outage (`outbox_retries_with_same_client_id`)
- **WHEN** you submit while the service is stopped, and the service is started again
- **THEN** Submit stays disabled while the answer waits, and the answer is stored once, with the client id it was first sent with

### Requirement: Thread Controls Are Accessible
The end-to-end suite SHALL check a page with a thread, the Replying To chip and the reply pill with axe, in light and in dark, and fail on any serious or critical finding. Reply, Clear and Show SHALL be reachable and usable from the keyboard with a visible focus mark, each message thread's Reply SHALL be named for its thread ("Reply: " and its quote), and the chip SHALL describe the message box. A comment thread's Reply is named "Reply" inside its labelled card.

#### Scenario: Axe (`a11y_threads_light_and_dark`)
- **WHEN** a page with a thread, a set chip and a showing pill is checked in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Keyboard (`thread_controls_work_from_keyboard`)
- **WHEN** you Tab to a thread's Reply and press Enter, Shift+Tab to Clear and press Enter, then, with the pill showing, Tab to Show and press Enter
- **THEN** focus went to the message box with the chip naming it, back to the box after Clear, then to the thread, and every focused control showed a focus mark

### Requirement: What Clears the Pill
Show SHALL scroll the oldest waiting reply into view (at least half, or its end if taller than the window), even in a thread taller than the window, and focus its thread (for a comment, see "Comment Threads and the Reply Pill"). A thread stops waiting once a new reply in it comes into view or its Show is pressed; the pill SHALL go once none is waiting. If it goes while focus is on Show, focus SHALL move to that thread, without scrolling. Only your own input SHALL scroll or move focus.

#### Scenario: Show (`show_scrolls_to_thread_and_focuses_it`)
- **WHEN** the pill shows for a reply out of view and you press Show
- **THEN** the thread is in view, focus is on the thread, and the pill is gone

#### Scenario: A tall thread (`show_brings_the_waiting_reply_into_view_in_a_tall_thread`)
- **WHEN** a reply waits at the end of a thread taller than the window and you press Show
- **THEN** at least half the waiting reply is in view and focus is on its thread

#### Scenario: Scrolling there yourself (`pill_goes_when_thread_scrolled_into_view`)
- **WHEN** the pill shows and you scroll until the reply is in view
- **THEN** the pill goes away without being pressed, and focus is where you left it

## ADDED Requirements

### Requirement: Comment Control at the Selection's End
A Comment control SHALL appear only once a selection in the report is finished (pointer up, a key up with Shift up leaving a selection, or a quiet touch selection), never while the pointer is held down. It SHALL sit just after the end of the selection's last line box, whichever way it was made, on Elevation 3, or left of that point and below the line where it would leave the window. It SHALL be a group holding one button, Comment, and pressing it SHALL keep the selection.

#### Scenario: Nothing mid-drag (`comment_control_waits_for_the_selection_to_finish`)
- **WHEN** you press the mouse at a sentence's start in a report, drag to its end in steps, checking at each step, and then release
- **THEN** no Comment control is in the page at any step while the button is held, and after the release one shows

#### Scenario: Placed at the end (`comment_control_sits_at_the_selection_end`)
- **WHEN** you select a phrase that wraps onto a second line, once dragging forwards and once backwards
- **THEN** both times the control's left edge is within 8 px right of the end of the selection's last line box, its top within that line box's height, and it covers no selected text

#### Scenario: Keyboard selections (`comment_control_follows_a_keyboard_selection`)
- **WHEN** a selection in the report is extended with Shift and the arrow keys, in caret browsing
- **THEN** the control shows once Shift is released, at the selection's end

### Requirement: Comment Control and Compose Box Follow a Resize
When the window is resized, the Comment control SHALL move to the selection's new end, and an open compose box under its quote's new end while its version is the one shown.

#### Scenario: Follows a resize (`comment_control_and_box_follow_a_resize`)
- **WHEN** the control shows for a phrase mid-paragraph and the window is narrowed so the phrase moves; then Comment is pressed and the window widened again
- **THEN** the control sits at the phrase's new end, and then the compose box under it

### Requirement: Touch Selections Finish When Quiet
A selection made or changed by touch, for which the browser sends no pointer up (a long press ends in pointer cancel, and dragging a selection handle sends no pointer events), SHALL count as finished once the selection has not changed for 400 ms while no mouse or pen button is down. Until then no Comment control SHALL show.

#### Scenario: Quiet finishes a touch selection (`touch_selection_finishes_when_quiet`)
- **WHEN** in a 375 px wide touch window, after a tap, a selection in the report is grown by script in four steps 100 ms apart
- **THEN** no Comment control shows between the steps, and one shows 400 ms after the last step, below the selection's last line

### Requirement: When the Comment Control Is Offered
A selection that is collapsed, only white space, outside the report, or starting or ending in a chart host or a code view's part SHALL offer no Comment control. A selection over 500 characters SHALL show "Comments can quote at most 500 characters." in its place. The control SHALL go when the selection is cleared or changed, and on Escape.

#### Scenario: Too long (`long_selection_says_the_quote_limit`)
- **WHEN** you select 520 characters of a report
- **THEN** "Comments can quote at most 500 characters." shows at the selection's end, the polite status says it too, and no Comment button is offered

#### Scenario: Gone with the selection (`comment_control_goes_with_the_selection`)
- **WHEN** the control shows and you click elsewhere in the page, and when it shows again and you press Escape
- **THEN** each time the control is gone

#### Scenario: Outside the report (`selection_outside_the_report_offers_no_comment`)
- **WHEN** you select the page title, and a stretch of white space between two paragraphs of the report
- **THEN** no control is offered either time

### Requirement: Compose Box in Place
Pressing Comment SHALL open a compact compose box in place of the control, anchored under the selection's end on Elevation 3 and kept inside the window, with focus in its text box. It SHALL hold the quote on one line, cut with "…" to fit, a text box named "Comment", a counter of the 4,000-character limit, Cancel and Send, and the hint "Enter to send, Shift with Enter for a new line", which describes the text box.

#### Scenario: Write and send in place (`compose_box_opens_in_place_and_enter_sends`)
- **WHEN** you select a sentence, press Comment, type "One", press Shift+Enter, type "two" and press Enter
- **THEN** the box sat under the selection's end showing the quote and the hint, focus was in its text box, one comment was sent whose text is "One" and "two" on two lines, and the box is gone

### Requirement: Compose Box Keys and Sending
In the compose box, Enter SHALL send, Enter with any modifier SHALL add a line break, and an input method's Enter SHALL be left to it, as in the message box. Send SHALL be disabled for blank text or over 4,000 characters. Sending SHALL hand the comment to the outbox and close the box. Cancel and Escape SHALL close it, send nothing, and return focus to where it was before Comment was pressed, or to the text when that was the control's own button (Keyboard Comment Returns to the Text).

#### Scenario: Cancel (`compose_box_cancel_and_escape_send_nothing`)
- **WHEN** you open the box, type, and press Cancel; then open it again, type, and press Escape; then select again, Tab to Comment, press Enter, type, and press Escape twice
- **THEN** nothing is sent any time and the box is gone; from the keyboard the first Escape brings back the selection and the control with focus on Comment, and the second closes the control

### Requirement: Keyboard Comment Returns to the Text
After Comment is pressed from the control's own button (from the keyboard), closing the box with focus still in it and nothing newer selected in the report SHALL return to the text: Cancel and Escape SHALL restore the selection and the control, with focus on Comment, if the quote is where it was selected on the version shown; Sending, or a moved quote, SHALL leave a collapsed selection at the quote's end. Otherwise the selection, the control and focus SHALL be left alone.

#### Scenario: Caret after a keyboard send (`keyboard_comment_leaves_the_caret_at_the_quote_end`)
- **WHEN** you select a sentence, Tab to Comment, press Enter, type, and press Enter
- **THEN** the comment is sent, no control shows, and the selection is collapsed at the quote's end

#### Scenario: A newer selection stays (`keyboard_comment_leaves_a_newer_selection`)
- **WHEN** you Tab to Comment, press Enter and type; then select other text in the report with the mouse, and press Escape
- **THEN** the box is gone, and the new selection, its control and focus are as they were

#### Scenario: Limits (`compose_box_refuses_blank_and_overlong_text`)
- **WHEN** the box holds only spaces, then 4,001 characters
- **THEN** Send is disabled both times, Enter sends nothing, and the counter is marked over the limit the second time

### Requirement: Escape Closes One Surface at a Time
Each Escape not already handled (`defaultPrevented`) SHALL close one comment surface: the one focus is in, else, unless focus is in another text box, dialog or popover, the first open of the hover card, the compose box, a card's reply box, the pinned card, then the Comment control. Focus SHALL then return as Focus When a Comment Surface Closes says.

#### Scenario: One per press (`escape_closes_one_surface_at_a_time`)
- **WHEN** a card is pinned with its reply box open, a new selection shows the Comment control, and focus is on the page body, and you press Escape three times
- **THEN** the first press closes the reply box, the second the pinned card, the third the Comment control, and nothing is sent

#### Scenario: Other dialogs keep their Escape (`escape_leaves_other_dialogs_alone`)
- **WHEN** a card is pinned and you open the page's delete dialog and press Escape
- **THEN** the delete dialog closes and the pinned card stays

### Requirement: Focus When a Comment Surface Closes
Closing the compose box SHALL return focus to where it was before Comment was pressed, or to the text, as Keyboard Comment Returns to the Text says. Closing a reply box SHALL return it to its card's Reply, and closing a pinned card to its marker when focus was in the card.

#### Scenario: Focus back from the compose box (`compose_box_cancel_and_escape_send_nothing`)
- **WHEN** Escape closes a compose box opened while focus was on Message, and then one opened from Comment's own button
- **THEN** focus is back on Message the first time, and on Comment, with the selection back, the second

### Requirement: Compose Box Keeps Its Place
An open compose box SHALL keep its place in the page and its text across new versions, recolouring and live changes, and SHALL send against the version, offsets and quote it was started with. Comment pressed on a newer selection while it is open SHALL start it again there, keeping its text.

#### Scenario: A new version meanwhile (`compose_box_survives_a_new_version`)
- **WHEN** you are typing in the box and the agent publishes a new version that no longer holds the quote, and you then press Enter
- **THEN** the box kept its place and text, and the comment is sent with the version and anchor it was started on

#### Scenario: Selecting again keeps the text (`comment_on_a_newer_selection_keeps_the_draft_text`)
- **WHEN** you type in the box, select other text in the report and press its Comment, then press Enter
- **THEN** the box shows the new quote with your text, focused, and the comment is sent with that text on the new quote

### Requirement: Agents Open No Comment Surface
No event, agent reply or new version SHALL open a thread card, bottom sheet, Comment control or compose box, move one that is open, close a pinned card or a compose box, or move focus or scroll, by the rule in "Nothing an Agent Does Moves the Screen".

#### Scenario: A reply opens no thread (`agent_reply_opens_no_thread_card`)
- **WHEN** you are typing in a report's compose box, a thread card is pinned for another comment, and the agent replies to a third comment and then publishes a new version of the report
- **THEN** no other card or sheet opens, the compose box and the pinned card keep their place and text, and focus, caret and scroll position are unchanged

### Requirement: Comment Highlight States
A comment on the version shown whose quote is found SHALL be highlighted in `highlight` with `ink` text. The pointer over it SHALL draw a 2 px `waiting` ring around its line boxes; while its card is pinned it SHALL also be underlined in `ink`, so hover and pinned read apart. A comment awaiting the agent SHALL carry a clock marker at its end in `waiting`, and one with an unseen reply an accent dot in `primary`. A comment the outbox gave up on SHALL not be highlighted.

#### Scenario: States drawn (`comment_highlights_show_their_states`)
- **WHEN** a report holds a comment Not Delivered, one Taken, one Replied, and one whose reply arrives while the page is open and out of view
- **THEN** the first two carry a clock marker, the third none, the fourth an accent dot, and all four are in the `ao-comment` highlight

#### Scenario: Hover and pinned differ (`hover_rings_and_pinned_underlines`)
- **WHEN** the pointer rests on one highlight while another's card is pinned
- **THEN** the first shows the ring and is not in `ao-comment-pinned`, the second shows the ring and is in `ao-comment-pinned`, and `report.css` underlines `::highlight(ao-comment-pinned)` in `ink`

### Requirement: Comment Layer Beside the Report
Markers, rings, the Comment control, the compose box and thread cards SHALL be drawn outside the report's shadow root, so they change neither its DOM nor its text. Markers and rings SHALL follow the text when the report's layout changes (resize, folds, Split, a new fill, recolouring, a chart redrawn from live state, a font that loads late), without moving the page.

#### Scenario: Report DOM untouched (`comment_layer_leaves_the_report_dom_alone`)
- **WHEN** a Markdown report with no code and three comments is drawn, each card is opened and pinned in turn, and one is replied to
- **THEN** a mutation observer on the report's shadow root records no change, and the anchor walker's text is unchanged

#### Scenario: Markers follow the text (`markers_follow_the_text_on_resize`)
- **WHEN** the window is narrowed so a highlighted phrase rewraps, a folded code view holding another highlight is opened, and a live state patch redraws a chart above a third highlight with more rows in its open table, changing its height
- **THEN** each marker stays within 4 px of the end of its highlight's last line box, and the page's scroll position is unchanged

#### Scenario: Rings follow a late font (`rings_follow_a_late_font`)
- **WHEN** a pinned comment's text grows, as a late web font would make it, with the report's height held so nothing is resized, and the document's fonts report `loadingdone`
- **THEN** the ring lies on the text's new line box within 1 px

### Requirement: Rings and Markers Stay on the Comment's Text
Rings SHALL cover only text the anchor counts, never a chart host or a code view's parts. Rings and markers over a code view that scrolls sideways SHALL be clipped to that view, and a marker whose highlight's end is scrolled out of the view SHALL be hidden until it is back. The layer SHALL draw nothing outside the report. A marker that draws nothing SHALL let the pointer through, and no marker SHALL cover the middle of the next character, except one kept down at the layer's top edge.

#### Scenario: Clipped to a scrolled code view (`markers_clip_to_a_scrolled_code_view`)
- **WHEN** a comment sits on the end of a long line in a code view that scrolls sideways, and the view is scrolled to its start and then to its end
- **THEN** at the start no ring box lies outside the view's box and the marker is hidden; at the end the marker shows within 4 px of the highlight's end

#### Scenario: A press beside a highlight selects (`selection_from_just_after_a_highlight_finishes`)
- **WHEN** you drag from the middle of the first letter after a highlight, once with its marker idle and once with its card pinned
- **THEN** both times the text is selected and the Comment control shows

#### Scenario: No ring over a chart (`ring_skips_a_chart_host`)
- **WHEN** the pointer rests on a comment that quotes text before and after a chart
- **THEN** no ring box intersects the chart host's box

### Requirement: Overlapping Comments
Where highlights overlap, a hover card SHALL list every thread under the pointer, each with its own pin button, and a click SHALL pin the one whose quote is shortest. Markers whose places fall within 12 px of each other SHALL be set side by side, so none covers another.

#### Scenario: Two threads on the same words (`overlapping_highlights_list_every_thread`)
- **WHEN** two comments quote the same sentence and the pointer rests on it
- **THEN** the hover card lists both threads, each with "Pin thread", and the two markers don't overlap

### Requirement: Thread Card on Hover
Resting the pointer on a highlight, or keyboard focus on its marker, SHALL show its thread in a floating preview card on Elevation 3: "On" and the quote on one line, your comment, the agent's replies (marked Agent, drawn as Markdown) and your reply-backs in the order made, Reply once the agent has replied, and a pin button named "Pin thread". It SHALL sit below the highlight's last line, or above its first when there is more room there, never over the highlight.

#### Scenario: Hover shows the thread (`hovering_a_highlight_shows_its_thread`)
- **WHEN** the pointer rests on a replied comment's highlight, moves onto the card, then leaves both
- **THEN** after the rest the card shows the quote line, the comment, the agent's reply and Reply, without covering the highlight; it stays while the pointer is on it, and is gone 250 ms after the pointer leaves

### Requirement: Comment Surfaces for Screen Readers
A marker SHALL carry `aria-expanded`, true while its card is pinned, and `aria-controls` naming its card while one is open. A hover card SHALL be a preview with no dialog role; a pinned card and the sheet SHALL be labelled non-modal dialogs. One polite status SHALL say "Comment available" when the Comment control appears and "Comment sent" when a comment or a card reply is handed to the outbox.

#### Scenario: What is announced (`comment_surfaces_tell_screen_readers`)
- **WHEN** a selection is finished, a comment is sent, a marker is focused, and its card is pinned
- **THEN** the status said "Comment available" then "Comment sent", the hover card had no `dialog` role, and once pinned the card is a `dialog` and the marker has `aria-expanded="true"` and `aria-controls` naming the card

### Requirement: Hover Card Timing
A hover card SHALL open after 300 ms of rest that began with a real pointer move over the highlight, or at once on keyboard focus of the marker. It SHALL stay while the pointer is on the highlight or the card, and close 250 ms after the pointer has left both, on Escape, or when focus leaves the marker and the card. One hover card SHALL show at a time.

#### Scenario: No card from a passing pointer (`passing_pointer_opens_no_card`)
- **WHEN** the pointer crosses a highlight without stopping, and a highlight slides under a still pointer as the page rewraps
- **THEN** no card opens either time

### Requirement: Pinned Thread Card
A single click on a highlight without dragging, not on a link or button, a card's pin button, or Enter or Space on its marker SHALL pin its thread: at 56 rem and wider in a card docked at the column's right edge, level with the highlight's first line or below the highlight if it would cover it, else in the sheet. A card SHALL be placed on open and resize, and scroll with the page. Pinning from the keyboard, or into the sheet, SHALL move focus into it; a click leaves focus where it was.

#### Scenario: Click pins (`clicking_a_highlight_pins_its_card`)
- **WHEN** you click a highlight, scroll the page, press Escape, then click the highlight twice, a second apart
- **THEN** the card is docked at the column's right edge level with the highlight, focus stayed where it was, and the card moves with the highlight as the page scrolls; Escape closes it; the first click pins it again and the second closes it

#### Scenario: Double clicks and links pin nothing (`double_click_or_link_in_a_highlight_pins_nothing`)
- **WHEN** you double-click a word in a highlight, and click a link inside another highlight
- **THEN** the word is selected and no card is pinned, and the link's click is not prevented and no card is pinned

#### Scenario: Placed in page coordinates (`comment_popovers_scroll_with_the_page`)
- **WHEN** the page is scrolled 600 px down before you open a compose box and, separately, pin a card, and is then scrolled 200 px further
- **THEN** each sits at its anchor within 2 px both times

### Requirement: Closing a Pinned Card
A pinned card SHALL stay until its close button is pressed, its highlight is clicked again, its marker's Enter is pressed again, Escape closes it as "Escape Closes One Surface at a Time" says, or another thread is pinned. Closing it from the keyboard SHALL return focus to the marker, or to the comment's index row when a new version has left its quote unfound and the marker is gone. It SHALL NOT close or move when the agent replies or publishes.

#### Scenario: Pin from the keyboard (`marker_enter_pins_and_returns_focus`)
- **WHEN** you Tab to a highlight's marker, press Enter, then press Escape
- **THEN** the card is pinned with focus inside it, then closed with focus back on the marker

#### Scenario: A pinned card stays put (`pinned_card_stays_through_a_reply`)
- **WHEN** a thread card is pinned and the agent replies in it
- **THEN** the reply shows in the card, the card's top is where it was, and focus and scroll are unchanged

#### Scenario: Its quote gone (`closing_a_card_whose_quote_went_returns_to_its_row`)
- **WHEN** a card is pinned from its marker, the agent publishes a version without its quote, and you press Escape in the card
- **THEN** the card stayed open through the new version, and on Escape it closes with focus on the comment's index row

### Requirement: Replying in the Thread Card
Once the agent has replied to a comment, its card SHALL offer Reply, which opens in the card a text box named "Reply" with the counter, the hint, Cancel and Send, focused, its keys as in the compose box. Sending SHALL hand a person-made message whose `data.thread` is the comment's id to the outbox, for the version shown. Cancel and Escape SHALL close the reply box, keep the card and return focus to Reply. Before the agent replies, the card SHALL show the state and no Reply.

#### Scenario: Reply from the card (`reply_from_the_thread_card_reaches_the_agent`)
- **WHEN** the agent has replied to your comment, you pin its card, press Reply, type and press Enter
- **THEN** the reply-back shows in the card with its state, not in the message list, and `take` prints a person-made message whose `data.thread` is the comment's id

#### Scenario: No Reply before the agent's (`thread_card_offers_no_reply_before_the_agent_replies`)
- **WHEN** you open the card of a comment the agent has taken but not replied to
- **THEN** it shows the comment and "Taken", and no Reply

### Requirement: Comment States
A comment thread's state SHALL follow its newest entry. An agent reply makes it Replied. Otherwise it takes your newest entry's state: Not Delivered while sending, waiting to retry, held or claimed; Taken; Set Aside with its reason; or Not Sent with the refusal's code and Dismiss once the outbox gives up. A thread awaits the agent while Not Delivered or Taken. A refused reply-back SHALL leave its comment's highlight, marker and index row as they were.

#### Scenario: A refused reply-back (`refused_card_reply_can_be_dismissed`)
- **WHEN** the agent has replied to your comment, and your reply in its card is refused with `version_gone`
- **THEN** the reply says "Not Sent (version_gone)" with Dismiss, the comment keeps its highlight, underline and marker, and Dismiss removes the reply

#### Scenario: States from entries (`comment_states_follow_the_newest_entry`)
- **WHEN** comment threads are built from a comment in the outbox, one held, one claimed, one taken, one set aside with a reason, one refused with `version_gone`, one with an agent reply, and one with an agent reply and then your held reply-back
- **THEN** their states are Not Delivered, Not Delivered, Not Delivered, Taken, Set Aside with the reason, Not Sent (version_gone), Replied, and Not Delivered, and those awaiting the agent are the first, second, third, fourth and last

### Requirement: Comments Index
When a page has comments, Answers and Messages SHALL begin with a list headed "Comments" and the count, then the message rows under "Messages". Each comment SHALL be one row: its quote and its text, one line each, its state in words with its icon (the accent dot when a reply is unseen), and Show, which scrolls the highlight into view and pins its card with focus inside. Comments still in the outbox SHALL be listed too. Without comments the section SHALL be drawn as before.

#### Scenario: Index rows (`comments_index_lists_every_comment`)
- **WHEN** a report has two comments on the version shown, one replied and one taken, one comment on version 1, and a message
- **THEN** the section shows "Comments (3)" with each row's quote, text and state, and under "Messages" the message alone

#### Scenario: Show (`index_show_pins_the_thread_at_its_highlight`)
- **WHEN** you scroll to the index and press Show on a comment whose highlight is out of view
- **THEN** the highlight is in view, its card is pinned, and focus is in the card

#### Scenario: A refused comment (`refused_comment_shows_in_the_index_until_dismissed`)
- **WHEN** a comment is refused with `version_gone`
- **THEN** no highlight is painted for it, its index row says "Not Sent (version_gone)" with Dismiss, and pressing Dismiss removes the row

### Requirement: Comments Index Order
Comments on the version shown SHALL be listed in the order of their quotes in the report, then the others, newest version first and oldest first within a version.

#### Scenario: Order (`comments_index_follows_the_report_then_older_versions`)
- **WHEN** a report shown at version 3 has comments made in the order: on its last paragraph, on version 1, on its first paragraph, on version 2
- **THEN** the index lists the first paragraph's, the last paragraph's, version 2's, then version 1's

### Requirement: Comments on Older Versions
A comment made on a version other than the one shown, or whose quote isn't found in the version shown, SHALL have no highlight. Its index row SHALL say "On version N", or "Text not found" for the version shown, beside its state, and its Show SHALL pin its thread beside the row at 56 rem and wider, else in the sheet. No row SHALL say "Text not found" before the report is drawn.

#### Scenario: Listed, not highlighted (`older_version_comment_is_listed_not_highlighted`)
- **WHEN** you comment on version 1 of a report and the agent publishes version 2 without the quoted text, and you press Show on its row
- **THEN** no highlight is painted for it, its row says "On version 1", and its card opens pinned beside the row with its thread

#### Scenario: Not before the report is drawn (`index_says_text_not_found_only_once_the_report_is_drawn`)
- **WHEN** a report with code and a comment on its text is opened while its colours are held back, and then let through
- **THEN** no row says "Text not found" at any time, and once drawn the comment's row has no note

### Requirement: Comment Threads and the Reply Pill
For a reply in a comment thread, "in view" in "Reply Pill" SHALL mean the comment's index row is in view, by its last sighting even if already watched, or its card or sheet is open. Show SHALL scroll the highlight into view and pin its card with focus inside, or, with no highlight, open the card at its index row; focus left on Show when the pill goes SHALL move to that row. A reply SHALL count as unseen until then, and stop waiting once its index row comes into view.

#### Scenario: A comment reply out of view (`comment_reply_out_of_view_raises_the_pill`)
- **WHEN** the report is scrolled so neither the Comments index nor any thread card is on screen, and the agent replies to a comment; then, on another comment, the agent replies while that comment's card is pinned open; then you scroll the first comment's index row into view; then the agent replies to a third comment while the index is in view
- **THEN** the first reply raises the pill, the second doesn't, the pill goes when the first row comes into view with focus where it was, and the third raises no pill

#### Scenario: Show on a comment thread (`show_pins_the_comment_thread_at_its_highlight`)
- **WHEN** the pill shows for a reply to a report comment out of view and you press Show
- **THEN** the comment's highlight is in view, its card is pinned with the reply in it and focus inside it, and the pill is gone

### Requirement: Narrow Windows Use a Bottom Sheet
Under 56 rem wide, pinning SHALL open the thread in a bottom sheet across the window, on Elevation 3, at most 70% of its height, scrolling inside, with focus in it, a close button, closing on Escape. Under 40 rem, hovering SHALL open no card, a tap on a highlight SHALL open the sheet unless the compose box holds it, Comment SHALL open the compose box in the sheet, and the Comment control SHALL sit below the selection's last line. The page SHALL NOT stop the system's selection menu.

#### Scenario: Tap opens the sheet (`narrow_tap_opens_the_thread_sheet`)
- **WHEN** in a 375 px wide window you tap a replied comment's highlight, then close the sheet, select a sentence and press Comment
- **THEN** the thread showed in a sheet at the bottom edge with Reply, the sheet closed, and the compose box opened in the sheet

#### Scenario: The compose box keeps the sheet (`narrow_tap_leaves_the_compose_box_in_the_sheet`)
- **WHEN** in a 375 px wide window the compose box is open in the sheet, and you tap a highlight, then press Cancel
- **THEN** no thread was pinned, the box kept its text, and the sheet closed with the box

#### Scenario: Pinning in a medium window (`medium_window_pins_into_the_sheet`)
- **WHEN** in an 800 px (50 rem) wide window you rest the pointer on a highlight, then click it
- **THEN** a hover card showed beside the highlight, and the click opened the thread in the bottom sheet, not docked

#### Scenario: System menu left alone (`narrow_selection_leaves_the_system_menu_alone`)
- **WHEN** in a 375 px wide touch window a selection is made as in `touch_selection_finishes_when_quiet`
- **THEN** no `contextmenu` or `selectstart` default is prevented by the page, and the Comment control sits below the selection's last line

### Requirement: Comment Controls Pass Axe
The end-to-end suite SHALL check a report with the Comment control showing, the compose box open, a hover card, a pinned card with its reply box open and the Comments index, and at 375 px the bottom sheet, with axe in light and in dark, and fail on any serious or critical finding.

#### Scenario: Axe (`a11y_comments_light_and_dark`)
- **WHEN** each of those states is checked in light and in dark
- **THEN** axe reports no serious or critical violations

### Requirement: Comment Controls From the Keyboard
A comment SHALL be started only from a selection, which keyboard users make with the browser's caret browsing; Tab from it SHALL reach Comment before any marker. Every marker SHALL be a button named "Comment: " with its quote and state. The Comment control, compose box, cards, index and sheet SHALL be usable from the keyboard with a visible focus mark; the compose box, cards and sheet SHALL be labelled; and states SHALL be told by words and icons, not colour alone.

#### Scenario: Comment first (`keyboard_comment_reaches_comment_past_markers`)
- **WHEN** a report has three comments, and you select text after them and press Tab
- **THEN** focus is on Comment

#### Scenario: Keyboard (`comment_threads_work_from_keyboard`)
- **WHEN** you Tab from the report to its first marker, see its hover card, press Enter, Tab to Reply and press Enter, press Escape twice, then Tab on to the index and press Show on its second row
- **THEN** the card pinned with focus inside, the reply box opened, the first Escape closed the reply box and the second the card with focus back on the marker, Show pinned the second thread with focus in its card, and every focused control showed a focus mark

### Requirement: Comment Surfaces Across Widths
When the window crosses 56 or 40 rem, an open compose box or pinned card SHALL move between its place and the sheet with its text and caret, and focus that was in it SHALL follow it; focus that was elsewhere SHALL stay there.

#### Scenario: Text and focus kept (`comment_surfaces_keep_text_and_focus_across_widths`)
- **WHEN** a half-written reply in a pinned card, and later a half-written comment, cross 56 and 40 rem and back, and the box crosses 40 rem again with focus on the page
- **THEN** each keeps its text, and its focus and caret each time, and the last time focus stays on the page

### Requirement: The Sheet Keeps the Page Clear
While the bottom sheet shows, the reply pill and the toasts SHALL sit above it, and the page SHALL keep room at its foot and as scroll padding, so a control you focus or scroll to stops above it.

#### Scenario: Clear of the sheet (`sheet_keeps_the_pill_toasts_and_focus_clear`)
- **WHEN** in a 375 px wide window a thread is pinned in the sheet, a reply raises the pill, a toast shows, you Tab round the page, and you scroll to its end
- **THEN** the pill, the toast, every control focused outside the sheet, and Send Message sit above the sheet

### Requirement: A Half-Written Reply Is Kept
A card's reply box with text in it SHALL keep that text when its card closes (a click on its highlight, a double-click there, or the compose box taking the sheet) and show it again, without taking focus, when the thread is next pinned.

#### Scenario: Through clicks on the highlight (`pinned_reply_survives_clicks_on_its_highlight`)
- **WHEN** you type in a pinned card's reply box, double-click a word in its highlight, then click the highlight to close the card and again to pin it
- **THEN** the card stays pinned through the double-click with the reply, and pinned again it holds the reply with focus where it was

#### Scenario: Through the compose box in the sheet (`comment_on_a_newer_selection_keeps_the_draft_text`)
- **WHEN** in a 375 px wide window you type a reply in a thread's sheet, select text, press Comment, press Cancel, and pin the thread again
- **THEN** its reply box holds the reply
