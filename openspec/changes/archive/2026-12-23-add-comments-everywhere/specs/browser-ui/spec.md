## ADDED Requirements

### Requirement: Comment on Any Page
On every page type a finished selection in the agent's text of an item SHALL offer the comment control, and send a comment whose anchor names the item, the part, the offsets in the part's text and the quote. The items and parts are the service's (answers, "Comment Items and Parts"). A selection across parts SHALL be cut to its first part. Labels, tags, counters, controls, the page's title, the status line, Work Status rows, agent replies, pictures and your own text SHALL offer nothing.

#### Scenario: Every type (`comment_on_selected_words_on_every_page_type`)
- **WHEN** you select words in an option's con, a decision's risk, a plan section's body, a draft's text, a block's table cell, a checks step's detail and a report's summary, one of them by a triple-click, and comment on each
- **THEN** `take` prints each comment with its item, part and quote, and the words are highlighted

#### Scenario: The same items as the service (`items_match_the_shared_cases`)
- **WHEN** the Vitest test lists the items of every page in `comment_items.json`
- **THEN** each has the fixture's items, names and parts, and no others

#### Scenario: Across two parts (`selection_across_parts_is_cut_to_the_first`)
- **WHEN** you drag from an option's summary into its cons
- **THEN** the control shows at the end of the summary's text, and the comment quotes the summary alone

#### Scenario: Text that isn't the agent's (`unmarked_text_offers_no_comment`)
- **WHEN** you select the "Pros" label, a Submitted tag, a draft's counter, a row's Pick labels, a note you typed and the status line
- **THEN** no control is offered for any

### Requirement: Item Icons
Every item SHALL carry two icon buttons inside its top right corner, named "Comment on" and "Ask about" with the item's name, each with a tooltip. They SHALL show while the pointer is over the item, and no item inside it, or focus is in them, and always where the main pointer can't hover. Showing them SHALL move nothing. No words, link or highlight SHALL ever lie under them. Pressing one SHALL open the compose box under it with the item's name as the quote, and send an anchor with no part.

#### Scenario: Hover shows the innermost (`item_icons_show_for_the_innermost_item`)
- **WHEN** the pointer rests on a question's title, then on one of its options, then leaves
- **THEN** the question's icons show, then only that option's, then none, and no element of the form moves

#### Scenario: Whole item (`comment_on_a_whole_item`)
- **WHEN** you press Comment on an option, type and press Enter
- **THEN** `take` prints a comment whose anchor names the option, quotes its name and has no part or offsets, and focus is back on the icon

#### Scenario: Touch (`item_icons_always_show_on_touch`)
- **WHEN** an options page is open in a window whose main pointer can't hover
- **THEN** every item's icons show, each at least 40 px square

#### Scenario: Nothing under them (`nothing_lies_under_the_item_icons`)
- **WHEN** at 1280, 600, 375 and 320 px, with a mouse and on touch, you click a link, and then a highlighted word, that ends the first line of a summary and of a text block, and a highlighted table header
- **THEN** each link opens, each highlight pins its thread, and no compose box opens

### Requirement: Commenting Never Picks
Pressing an item's icon, or within 6 px of it, and clicking highlighted words SHALL never change a pick, words in an option's label included. Every other click on an option card SHALL pick it as before. A comment SHALL never stage, clear or submit anything, unlock a form or change Waiting on You, and icons and selections SHALL work on a read-only form and a closed page.

#### Scenario: Icons and the card (`item_icons_never_pick_the_option`)
- **WHEN** you press an option's Comment icon, then click 4 px beside it, then click the card's summary
- **THEN** the first opens the box and picks nothing, the second does nothing, and the third picks the option

#### Scenario: Highlighted words (`clicking_a_highlight_in_an_option_never_picks`)
- **WHEN** an option's name and a word of its summary are commented on, and you click each, then the word beside it
- **THEN** each highlight's card is pinned with nothing picked, a double-click on the name picks nothing, and the last click picks the option

#### Scenario: A drag in a label (`selecting_words_in_a_label_never_picks`)
- **WHEN** you drag across an option's name and let go
- **THEN** the control shows and nothing is picked

#### Scenario: Locked and closed (`comments_work_on_locked_and_closed_pages`)
- **WHEN** you submit an options page and comment while it is read-only, and the agent then closes it and you comment again
- **THEN** both comments are sent, and the form's picks, tags and lock are unchanged

### Requirement: Ask From the Page
Ask SHALL open the compose box headed "Ask", with its text box named "Ask" and the line "The agent answers here and changes nothing.", and send the comment with `ask: true`, the status then saying "Question sent". An Ask's thread SHALL carry an Ask tag in its card and its row in the list.

#### Scenario: Ask from both places (`ask_sends_a_comment_that_wants_an_answer`)
- **WHEN** you ask from a selection and from an item's icon
- **THEN** the status says "Question sent", `take` prints both with `"ask":true`, and their cards and rows show the Ask tag

### Requirement: Comments Carry Across Versions
A comment from another version SHALL sit on the version shown when its item and part are there and its quote is at its offsets, or exactly once in that part, within one cell or row; a whole-item comment while its item is there; a report comment likewise over the report. Its card SHALL say "Made on version N". A plan section matches by heading (by index among equals); a block without an id by position and type, and as a whole by name too. Live text SHALL follow this on its own version too.

#### Scenario: Its words are still there (`comment_carries_to_a_version_that_keeps_its_words`)
- **WHEN** an option's con and its name are commented on, and the agent publishes a version that rewrites the option's summary and moves the option last
- **THEN** both comments show on their words in the new version, and each card says "Made on version 1"

#### Scenario: Found twice (`comment_with_an_ambiguous_quote_is_outdated`)
- **WHEN** a commented word is no longer at its offsets and is in its part twice in the new version
- **THEN** the comment is Outdated, and neither word is highlighted

#### Scenario: Across two cells (`carried_quote_never_joins_two_cells`)
- **WHEN** "12" was quoted from a table cell, and the next version has "1" and "2" in neighbouring cells and no "12"
- **THEN** the comment is Outdated; with a cell holding "12", wherever it now is, it is on that cell

#### Scenario: A block without an id (`whole_block_by_position_keeps_only_its_own_name`)
- **WHEN** a whole block without an id is commented on, and in the next version another block of its type has its position
- **THEN** the comment is Outdated, and stays placed when the block there has the name it quotes

#### Scenario: A report edited elsewhere (`report_comment_carries_past_an_edit`)
- **WHEN** a report's second paragraph is commented on and version 2 rewrites the first
- **THEN** the comment is highlighted on its paragraph

#### Scenario: Live text (`step_comment_is_outdated_when_the_step_is_rewritten`)
- **WHEN** a checks step's detail is commented on and a state patch rewrites it
- **THEN** without a reload the highlight goes and the comment is Outdated on that step

### Requirement: Outdated Comments
A comment that no longer sits on the version shown SHALL be Outdated, never highlighted, and listed with its old quote. While its item is drawn, the item's marker SHALL stand for it. If the item exists but isn't drawn, because a condition hides it or a draft shows your own text, the comment SHALL say "Not shown now" instead, and be back in place when the text is.

#### Scenario: On its item (`outdated_comment_marks_its_item`)
- **WHEN** a commented con is rewritten in version 2
- **THEN** the option carries one dashed marker, its card shows the old quote and "Made on version 1", and the list row says "Outdated"

#### Scenario: Item gone (`comment_on_a_removed_item_is_listed_only`)
- **WHEN** version 2 drops a commented option
- **THEN** no marker is drawn, and the list row says "Outdated"

#### Scenario: Hidden, not outdated (`hidden_item_comment_is_not_outdated`)
- **WHEN** a commented block is hidden by its condition, and then shown again
- **THEN** its row says "Not shown now", and then the highlight is back

### Requirement: Item Markers
An item with comments that have no highlight (on the whole item, or Outdated) SHALL carry one marker beside its icons, on its top edge or, in an item with no head, on its first line, drawn in the comment layer: a button named with the item, the count and the state, with the count shown from two up, and dashed when all of them are Outdated. Pressing it SHALL pin the first thread, whose card SHALL offer Previous and Next through the rest.

#### Scenario: Several on one item (`item_marker_steps_through_its_threads`)
- **WHEN** an option has a whole-item comment and an Outdated one, and you press its marker, then Next
- **THEN** one marker shows 2 and isn't dashed, the first thread is pinned, then the second, with focus in the card

### Requirement: Item Icons From the Keyboard
A question's or option input's icons and its options' icons SHALL share one Tab stop: Left and Right move between Comment and Ask, Up and Down between the question and its options, Home and End to the ends. Any other item's icons SHALL be one Tab stop. Closing a box opened from an icon SHALL return focus to it. Focus on an icon SHALL follow its item, without scrolling, when the page changes. While the comment control shows and focus is in no control or box, Tab SHALL go to the control.

#### Scenario: One stop per question (`item_icons_take_one_tab_stop_per_question`)
- **WHEN** a page has two questions of three options, and you Tab through it, using the arrows in the first question's icons
- **THEN** each question's icons take one Tab stop, the arrows reach all eight of the first question's buttons, and no radio changes

#### Scenario: Comment without a mouse (`whole_item_comment_works_from_keyboard`)
- **WHEN** you Tab to a question's icons, press Down to an option, press Enter, type and press Enter
- **THEN** the comment is sent on that option and focus is on its Comment icon

#### Scenario: A box whose item moved (`closing_a_box_finds_its_item_where_it_moved`)
- **WHEN** you open a box from a plan section's icon, a version puts a new section before it, and you press Escape; and the same with a block that has no id
- **THEN** focus is on the same icon of the item you opened it from, not of the one in its old place

#### Scenario: An item that moves (`focus_on_an_icon_stays_with_its_item`)
- **WHEN** focus is on an icon of a checks step, an option or a plan section, and a state patch or a version moves the item, then a version drops the option, and then its question
- **THEN** focus stays on the item's same icon with no scroll, then goes to the question's, and then to the page's heading

#### Scenario: From a selection in a form (`tab_from_a_form_selection_reaches_comment`)
- **WHEN** you select words in the first option of a page and press Tab
- **THEN** focus is on Comment, not on the next radio

### Requirement: Ask Pill
While your Ask on the page awaits the agent, the pill SHALL say "Waiting for the agent's answer", or "Waiting for N answers". Then it SHALL say "The agent answered", or "The agent answered in N threads", with Show (none while a compose box holds the sheet), until the answer is in sight in its card or Show is pressed; its list row doesn't count. Unseen replies SHALL come before waiting. Hide SHALL put it away in this tab until you ask again or a reply comes. No toast or notification SHALL come.

#### Scenario: From Ask to answer (`ask_pill_waits_then_shows_the_answer`)
- **WHEN** you ask about an option, keep typing in a note, and the agent replies
- **THEN** the pill waits, then says the agent answered without moving focus, caret or scroll, and Show pins the thread and clears it

#### Scenario: Which words (`ask_pill_states`)
- **WHEN** the pill is worked out for one awaiting Ask, two, an awaiting plain comment, one answered Ask with another awaiting, an answered Ask with a replied message, and a set-aside Ask
- **THEN** it says waiting, waiting for 2, nothing, answered, "The agent replied in 2 threads", and nothing

#### Scenario: Hide (`ask_pill_hides_until_something_new`)
- **WHEN** you press Hide while waiting, reload, press Hide again, and the agent replies
- **THEN** the pill goes, is back after the reload, goes again, and comes back with the answer

### Requirement: Drafts Open as Text
An editable draft SHALL be shown as text, drawn as Markdown where it is Markdown, with Edit Text, which opens the text box with focus in it, and Show Text (Show Rendered for Markdown) to go back. It SHALL show the current text, your edit included, and open in the box only when the form isn't read-only and holds an edit you haven't sent. While the text shown is your edit rather than the agent's, it SHALL offer no comment on its words.

#### Scenario: Text first (`draft_opens_as_text_with_edit_text`)
- **WHEN** you open a plain draft, press Edit Text, change a word, and reload
- **THEN** the draft opens as text, the box takes focus with the text in it, and after the reload the box is open with your change; a version published while that box has focus leaves it open with focus; and once submitted and reloaded, your text is shown as text

#### Scenario: Your words aren't the agent's (`edited_draft_text_offers_no_comment`)
- **WHEN** you edit a draft, press Show Text and select words in it
- **THEN** no control is offered, while the draft's own icons still are

### Requirement: Comments Stay Out of Previews
A preview SHALL draw no item icon, marker, highlight or comment control, and mark no item, whatever page type it shows.

#### Scenario: Preview of a commented page (`preview_draws_no_comment_controls`)
- **WHEN** the finder previews an options page that has comments, over an open page with a highlight
- **THEN** the preview has no `[data-ao-item]`, icon or marker, and the open page's highlights are unchanged

### Requirement: Comments on Paper
On paper the page SHALL show no item icon, comment control, compose box, thread card, bottom sheet or pill.

#### Scenario: Ways to start one (`comment_controls_do_not_print`)
- **WHEN** the comment control and an item's icons show, and the page is printed
- **THEN** neither is on paper

#### Scenario: Open over the page (`open_comment_surfaces_do_not_print`)
- **WHEN** a thread card, and then a compose box, is open, beside its text and in the bottom sheet at 375 px, and the page is printed
- **THEN** none of them is on paper, and each is still open after

### Requirement: Comments on Item Pages Are Accessible
The end-to-end suite SHALL check an options page and a block page with an item's icons focused, the compose box open for an Ask, an item marker, an Outdated one, a pinned card and the waiting and answered pill, and at 375 px the bottom sheet and the icons on touch, with axe in light and in dark, and fail on any serious or critical finding.

#### Scenario: Axe (`a11y_item_comments_light_and_dark`)
- **WHEN** each of those states is checked in light and in dark
- **THEN** axe reports no serious or critical violations

### Requirement: Reply in the Thread Card at Once
Once a comment you made is stored, its card SHALL offer Reply, which opens in the card a text box named "Reply" with the counter, the hint, Cancel and Send, focused, its keys as in the compose box. Sending SHALL hand a person-made message whose `data.thread` is the comment's id to the outbox, for the version shown. Cancel and Escape SHALL close the reply box, keep the card and return focus to Reply. Until then, and on a comment an agent made, the card SHALL show the state and no Reply.

#### Scenario: Reply from the card (`reply_from_the_thread_card_reaches_the_agent`)
- **WHEN** the agent has replied to your comment, you pin its card, press Reply, type and press Enter
- **THEN** the reply-back shows in the card with its state, not in the message list, and `take` prints a person-made message whose `data.thread` is the comment's id

#### Scenario: Reply at once (`thread_card_offers_reply_before_the_agent_replies`)
- **WHEN** you open the card of a comment whose send is held back, then let it through, press Reply and send a line before the agent has taken anything
- **THEN** the card has no Reply and then has one, and `take` prints the comment and then the message naming it as `thread`

#### Scenario: An agent's comment (`no_reply_on_an_agents_comment`)
- **WHEN** the card of a stored comment that an agent made is open
- **THEN** it has no Reply

### Requirement: Comments List Notes and Show
The index row of a comment made on another version SHALL say "Made on version N", and one that sits nowhere on the version shown SHALL say "Outdated" or "Not shown now" ("Outdated Comments"), beside its state. Show SHALL open a folded group its item is in, and code or a diff file closed over its words; for a comment with neither highlight nor marker it SHALL pin the thread beside the row at 56 rem and wider, else in the sheet. No row SHALL say "Outdated" before the page is drawn.

#### Scenario: Listed, not highlighted (`older_version_comment_is_listed_not_highlighted`)
- **WHEN** you comment on version 1 of a report and the agent publishes version 2 without the quoted text, and you press Show on its row
- **THEN** no highlight is painted for it, its row says "Made on version 1" and "Outdated", and its card opens pinned beside the row with its thread

#### Scenario: Not before the report is drawn (`index_says_outdated_only_once_the_page_is_drawn`)
- **WHEN** a report with code and a comment on its text is opened while its colours are held back, and then let through
- **THEN** no row says "Outdated" at any time, and once drawn the comment's row has no note

#### Scenario: Show in a folded group (`index_show_unfolds_the_group_of_a_comment`)
- **WHEN** a comment sits on text in a block page's folded group and you press Show on its row
- **THEN** the group opens, the words are in view and highlighted, and the card is pinned

#### Scenario: Show on closed code (`show_opens_closed_code_over_its_comment`)
- **WHEN** an Ask sits on a folded line of code and one in a collapsed diff file, both closed by hand, another comment is drawn, and you press Show on each row and then on the pill once it is answered
- **THEN** the code and the file stay closed until Show, which opens the one its comment is in, and the highlight and the card are both in the window

## MODIFIED Requirements

### Requirement: Comment Control at the Selection's End
A Comment control SHALL appear only once a selection of agent text is finished (pointer up, a key up with Shift up leaving a selection, or a quiet touch selection), never while the pointer is held down. It SHALL sit just after the end of the selection's last line box, whichever way it was made, on Elevation 3, or left of that point and below the line where it would leave the window. It SHALL be a group of two icon buttons, Comment and Ask, with tooltips. Pressing one SHALL keep the selection.

#### Scenario: Nothing mid-drag (`comment_control_waits_for_the_selection_to_finish`)
- **WHEN** you press the mouse at a sentence's start in a report, drag to its end in steps, checking at each step, and then release
- **THEN** no Comment control is in the page at any step while the button is held, and after the release one shows

#### Scenario: Placed at the end (`comment_control_sits_at_the_selection_end`)
- **WHEN** you select a phrase that wraps onto a second line, once dragging forwards and once backwards
- **THEN** both times the control's left edge is within 8 px right of the end of the selection's last line box, its top within that line box's height, and it covers no selected text

#### Scenario: Keyboard selections (`comment_control_follows_a_keyboard_selection`)
- **WHEN** a selection in the report is extended with Shift and the arrow keys, in caret browsing
- **THEN** the control shows once Shift is released, at the selection's end

### Requirement: When the Comment Control Is Offered
A selection that is collapsed, only white space, not starting and ending in commentable text ("Comment on Any Page"), or starting or ending in a chart host or a code view's part SHALL offer no Comment control. Text at its ends that isn't drawn, such as folded code, SHALL be left out. A selection over 500 characters SHALL show "Comments can quote at most 500 characters." in its place. The control SHALL go when the selection is cleared or changed, and on Escape.

#### Scenario: Too long (`long_selection_says_the_quote_limit`)
- **WHEN** you select 520 characters of a report
- **THEN** "Comments can quote at most 500 characters." shows at the selection's end, the polite status says it too, and no Comment button is offered

#### Scenario: Before hidden text (`triple_click_quotes_only_text_that_shows`)
- **WHEN** you triple-click the last line shown of folded code, the last line of a diff's file, and one with a collapsed file after it, on a block page and in a report
- **THEN** each comment quotes that line alone, and nothing folded opens

#### Scenario: Gone with the selection (`comment_control_goes_with_the_selection`)
- **WHEN** the control shows and you click elsewhere in the page, and when it shows again and you press Escape
- **THEN** each time the control is gone

#### Scenario: Outside the report (`selection_outside_the_report_offers_no_comment`)
- **WHEN** you select the page title, and a stretch of white space between two paragraphs of the report
- **THEN** no control is offered either time

### Requirement: Reply Pill
When a reply arrives after the tab's first read of the page and is not in view, a pill at the bottom edge of the window SHALL say the agent replied, with a Show button, apart from the toasts. A reply that is in view when it arrives, and replies already there at the first read, SHALL raise no pill. With more than one thread waiting, the pill SHALL say how many. While a compose box holds the bottom sheet, the pill SHALL have no Show, since nothing can open behind it.

#### Scenario: The pill leaves controls uncovered (`send_stays_clear_of_the_pill_when_narrow`, `pill_and_toast_never_overlap_when_narrow`)
- **WHEN** the pill shows in a 375 or 500 px wide window, scrolled to the bottom, with a toast showing
- **THEN** the pill covers neither Send Message nor the toast

#### Scenario: Pill without moving the screen (`reply_out_of_view_shows_pill_without_moving_screen`)
- **WHEN** you are typing in the message box at the bottom of a long page and the agent replies to a message scrolled out of view
- **THEN** the pill says the agent replied, what's on screen doesn't move (the message box keeps its place in the window), and focus, caret and typed text are unchanged

#### Scenario: Reply in view (`reply_in_view_shows_no_pill`)
- **WHEN** the agent replies to a message whose thread is on screen
- **THEN** no pill shows

#### Scenario: No Show behind a compose box (`no_show_behind_a_compose_box`)
- **WHEN** a 375 px wide window has a compose box open in the bottom sheet and the agent replies to a message, and then to a comment
- **THEN** each time the pill says so with no Show, nothing scrolls and the reply stays unread, and Show is there once the box closes

#### Scenario: The window narrows (`narrowing_with_a_compose_box_keeps_focus_in_the_pill`)
- **WHEN** a compose box is open, focus is on the pill's Show, and the window goes from 1000 to 375 px wide
- **THEN** Show goes, focus is on Hide (with no Hide, on the thread), and the box keeps its text

#### Scenario: Which replies raise it (`new_replies_out_of_view_raise_the_pill`)
- **WHEN** the reply notes are given a first read with replies, then a read with a new reply in a thread out of view, then one with new replies in two more threads, one of them in view
- **THEN** the first read raises nothing, the second raises the pill for one thread, and the third for two, oldest first

### Requirement: Comment States
A comment thread's state SHALL follow its newest entry. An agent reply makes it Replied. Otherwise it takes your newest entry's state: Not Delivered while sending, waiting to retry, held or claimed; Taken; Set Aside with its reason; or Not Sent with the refusal's code and Dismiss once the outbox gives up. A thread awaits the agent while Not Delivered or Taken. A refused reply-back SHALL leave the highlight, marker and wait; while it waits it says "Reply Not Sent (code), waiting for the agent".

#### Scenario: A refused reply-back (`refused_card_reply_can_be_dismissed`)
- **WHEN** the agent has replied to your comment, and your reply in its card is refused with `version_gone`
- **THEN** the reply says "Not Sent (version_gone)" with Dismiss, the comment keeps its highlight, underline and marker, and Dismiss removes the reply

#### Scenario: Refused while the agent has the comment (`refused_reply_leaves_the_ask_waiting`)
- **WHEN** the agent has taken your Ask and your reply in its card is refused with `version_gone`
- **THEN** the marker's name and the row say "Reply Not Sent (version_gone), waiting for the agent" with the clock, the pill still waits, and in windows 1280, 600, 375 and 320 px wide nothing in the row is cut or leaves it

#### Scenario: States from entries (`comment_states_follow_the_newest_entry`)
- **WHEN** comment threads are built from a comment in the outbox, one held, one claimed, one taken, one set aside with a reason, one refused with `version_gone`, one with an agent reply, and one with an agent reply and then your held reply-back
- **THEN** their states are Not Delivered, Not Delivered, Not Delivered, Taken, Set Aside with the reason, Not Sent (version_gone), Replied, and Not Delivered, and those awaiting the agent are the first, second, third, fourth and last

### Requirement: What Clears the Pill
Show SHALL scroll the oldest waiting reply into view (at least half, or its end if taller than the window) and focus its thread (for a comment, see "Comment Threads and the Reply Pill"). A thread stops waiting once a new reply in it comes into view or its Show is pressed; the pill SHALL go once none is waiting and no Ask awaits. If it goes while focus is in it, focus SHALL move to that thread, without scrolling. Only your own input SHALL scroll or move focus.

#### Scenario: Show (`show_scrolls_to_thread_and_focuses_it`)
- **WHEN** the pill shows for a reply out of view and you press Show
- **THEN** the thread is in view, focus is on the thread, and the pill is gone

#### Scenario: A tall thread (`show_brings_the_waiting_reply_into_view_in_a_tall_thread`)
- **WHEN** a reply waits at the end of a thread taller than the window and you press Show
- **THEN** at least half the waiting reply is in view and focus is on its thread

#### Scenario: Focus on Hide (`ask_pill_gives_focus_to_the_thread_when_it_goes`)
- **WHEN** focus is on the waiting pill's Hide and the agent sets the Ask aside, and, on another Ask, you press Hide from the keyboard
- **THEN** each time the pill goes, focus is on that Ask's list row, and nothing scrolls

#### Scenario: Scrolling there yourself (`pill_goes_when_thread_scrolled_into_view`)
- **WHEN** the pill shows and you scroll until the reply is in view
- **THEN** the pill goes away without being pressed, and focus is where you left it

### Requirement: Compose Box in Place
Pressing Comment SHALL open a compact compose box in place of the control, anchored under the selection's end on Elevation 3 and kept inside the window, with focus in its text box. It SHALL hold the quote on one line, cut with "…" to fit, a text box named "Comment" (or "Ask"), a counter of the 4,000-character limit, Cancel and Send, and the hint "Enter to send, Shift with Enter for a new line", which describes the text box.

#### Scenario: Write and send in place (`compose_box_opens_in_place_and_enter_sends`)
- **WHEN** you select a sentence, press Comment, type "One", press Shift+Enter, type "two" and press Enter
- **THEN** the box sat under the selection's end showing the quote and the hint, focus was in its text box, one comment was sent whose text is "One" and "two" on two lines, and the box is gone

### Requirement: Focus When a Comment Surface Closes
Closing the compose box SHALL return focus to where it was before Comment was pressed, or to the text, as Keyboard Comment Returns to the Text says, and always to its item's icon when that opened it. Closing a reply box SHALL return it to its card's Reply, and closing a pinned card to its marker when focus was in the card.

#### Scenario: Focus back from the compose box (`compose_box_cancel_and_escape_send_nothing`)
- **WHEN** Escape closes a compose box opened while focus was on Message, and then one opened from Comment's own button
- **THEN** focus is back on Message the first time, and on Comment, with the selection back, the second

### Requirement: Rings and Markers Stay on the Comment's Text
Rings SHALL cover only text the anchor counts, never a chart host or a code view's parts. Rings and markers over a code view that scrolls sideways SHALL be clipped to that view, and a marker whose highlight's end is scrolled out of the view SHALL be hidden until it is back. The layer SHALL draw nothing outside the page's column. A marker that draws nothing SHALL let the pointer through, and no marker SHALL cover the middle of the next character, except one kept down at the layer's top edge.

#### Scenario: Clipped to a scrolled code view (`markers_clip_to_a_scrolled_code_view`)
- **WHEN** a comment sits on the end of a long line in a code view that scrolls sideways, and the view is scrolled to its start and then to its end
- **THEN** at the start no ring box lies outside the view's box and the marker is hidden; at the end the marker shows within 4 px of the highlight's end

#### Scenario: A press beside a highlight selects (`selection_from_just_after_a_highlight_finishes`)
- **WHEN** you drag from the middle of the first letter after a highlight, once with its marker idle and once with its card pinned
- **THEN** both times the text is selected and the Comment control shows

#### Scenario: No ring over a chart (`ring_skips_a_chart_host`)
- **WHEN** the pointer rests on a comment that quotes text before and after a chart
- **THEN** no ring box intersects the chart host's box

### Requirement: Comment Layer Beside the Report
Markers, rings, the Comment control, the compose box and thread cards SHALL be drawn outside the report's shadow root, so they change neither its DOM nor its text. Markers and rings SHALL follow the text when the report's layout changes (resize, folds, Split, a new fill, recolouring, a chart redrawn from live state, a font that loads late, a banner arriving above it), without moving the page.

#### Scenario: Report DOM untouched (`comment_layer_leaves_the_report_dom_alone`)
- **WHEN** a Markdown report with no code and three comments is drawn, each card is opened and pinned in turn, and one is replied to
- **THEN** a mutation observer on the report's shadow root records no change, and the anchor walker's text is unchanged

#### Scenario: Markers follow the text (`markers_follow_the_text_on_resize`)
- **WHEN** the window is narrowed so a highlighted phrase rewraps, a folded code view holding another highlight is opened, and a live state patch redraws a chart above a third highlight with more rows in its open table, changing its height
- **THEN** each marker stays within 4 px of the end of its highlight's last line box, and the page's scroll position is unchanged

#### Scenario: A banner arrives (`markers_follow_a_banner_that_arrives`)
- **WHEN** a checks page's summary and a step hold comments, and the page starts an unattended run, whose banner shows above them
- **THEN** each marker and ring stays on its text within 1 px

#### Scenario: Rings follow a late font (`rings_follow_a_late_font`)
- **WHEN** a pinned comment's text grows, as a late web font would make it, with the report's height held so nothing is resized, and the document's fonts report `loadingdone`
- **THEN** the ring lies on the text's new line box within 1 px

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
- **WHEN** `web/src/comment/highlight.css` is read
- **THEN** `[data-ao-ui]` and its descendants set `::highlight(ao-comment)` and `::highlight(ao-comment-pinned)` `background-color: transparent`, as chart hosts do

#### Scenario: A comment opens folded code (`comment_on_folded_code_unfolds_its_view`)
- **WHEN** a report whose comments sit on line 30 of a folded 45-line fence and on a line of the sixth file of a seven-file ` ```diff ` fence is opened
- **THEN** the code view shows all its lines with its toggle reading "Show first 20 lines", the sixth file is open, and each highlight covers its quoted text

### Requirement: Comment Highlight States
A comment that sits on words of the version shown SHALL be highlighted in `highlight` with `ink` text. The pointer over it SHALL draw a 2 px `waiting` ring around its line boxes; while its card is pinned it SHALL also be underlined in `ink`, so hover and pinned read apart. A comment awaiting the agent SHALL carry a clock marker at its end in `waiting`, and one with an unseen reply an accent dot in `primary`. A comment the outbox gave up on SHALL not be highlighted.

#### Scenario: States drawn (`comment_highlights_show_their_states`)
- **WHEN** a report holds a comment Not Delivered, one Taken, one Replied, and one whose reply arrives while the page is open and out of view
- **THEN** the first two carry a clock marker, the third none, the fourth an accent dot, and all four are in the `ao-comment` highlight

#### Scenario: Hover and pinned differ (`hover_rings_and_pinned_underlines`)
- **WHEN** the pointer rests on one highlight while another's card is pinned
- **THEN** the first shows the ring and is not in `ao-comment-pinned`, the second shows the ring and is in `ao-comment-pinned`, and `highlight.css` underlines `::highlight(ao-comment-pinned)` in `ink`

### Requirement: Thread Card on Hover
Resting the pointer on a highlight, or keyboard focus on its marker, SHALL show its thread in a floating preview card on Elevation 3: "On" and the quote on one line, your comment, the agent's replies (marked Agent, drawn as Markdown) and your reply-backs in the order made, Reply as "Reply in the Thread Card at Once" says, and a pin button named "Pin thread". It SHALL sit below the highlight's last line, or above its first when there is more room there, never over the highlight.

#### Scenario: Hover shows the thread (`hovering_a_highlight_shows_its_thread`)
- **WHEN** the pointer rests on a replied comment's highlight, moves onto the card, then leaves both
- **THEN** after the rest the card shows the quote line, the comment, the agent's reply and Reply, without covering the highlight; it stays while the pointer is on it, and is gone 250 ms after the pointer leaves

### Requirement: Comments Index Order
Comments that sit on the version shown SHALL be listed in the order of their places on the page (a report's body where it stands), a whole item's before its words', then the others, newest version first and oldest first within a version.

#### Scenario: Order (`comments_index_follows_the_report_then_older_versions`)
- **WHEN** a report shown at version 3 has comments made in the order: on its last paragraph, on version 1, on its first paragraph, on version 2, and the older two quote words that are gone
- **THEN** the index lists the first paragraph's, the last paragraph's, version 2's, then version 1's

#### Scenario: In a report and around it (`comments_in_a_report_and_around_it_show_together`)
- **WHEN** a report's body is commented on, then its summary, and a version is published that keeps both quotes
- **THEN** both are highlighted with their markers, and the index lists the summary's first

### Requirement: Answer Status on the Page
Each page SHALL list its answers and messages with when they were made, whether a person made them, and their status: Held, Delivering (Claimed), Taken, or Set Aside with its reason, updated live. Comments SHALL show the states of "Comment States" in the Comments index instead. Each answer of kind `answer` SHALL also list what it sent, one plain-text line per item named from the version on screen (an item that version lacks is named by its id), each line at most 200 characters.

#### Scenario: Status follows delivery (`answer_status_goes_held_then_taken`)
- **WHEN** you submit an answer and an agent then runs `agent-office take`
- **THEN** the answer shows Held, then Taken, without a reload

#### Scenario: Answer rows say what was sent (`answer_row_lists_what_was_sent`)
- **WHEN** you submit an options page with a pick, an Other text and a note
- **THEN** its row lists the question and option names, the Other text and the note

### Requirement: Comments Index
When a page has comments, Answers and Messages SHALL begin with a list headed "Comments" and the count, then the message rows under "Messages". Each comment SHALL be one row: its quote and its text, one line each, its state in words with its icon (the accent dot when a reply is unseen), and Show, which scrolls the highlight into view and pins its card with focus inside. Comments still in the outbox SHALL be listed too. Without comments the section SHALL be drawn as before.

#### Scenario: Index rows (`comments_index_lists_every_comment`)
- **WHEN** a report has two comments on the version shown, one replied and one taken, one comment on version 1, and a message
- **THEN** the section shows "Comments (3)" with each row's quote, text and state, and under "Messages" the message alone; a comment on an options page is listed the same way

#### Scenario: Show (`index_show_pins_the_thread_at_its_highlight`)
- **WHEN** you scroll to the index and press Show on a comment whose highlight is out of view
- **THEN** the highlight is in view, its card is pinned, and focus is in the card

#### Scenario: A refused comment (`refused_comment_shows_in_the_index_until_dismissed`)
- **WHEN** a comment is refused with `version_gone`
- **THEN** no highlight is painted for it, its index row says "Not Sent (version_gone)" with Dismiss, and pressing Dismiss removes the row

### Requirement: Comment Threads and the Reply Pill
For a reply in a comment thread (an Ask's: see "Ask Pill"), "in view" in "Reply Pill" SHALL mean the comment's index row is in view, by its last sighting even if already watched, or its card or sheet is open. Show SHALL scroll the highlight into view and pin its card with focus inside, or, with no highlight, open the card at its index row; focus left on Show when the pill goes SHALL move to that row. A reply SHALL count as unseen until then, and stop waiting once its index row comes into view.

#### Scenario: A comment reply out of view (`comment_reply_out_of_view_raises_the_pill`)
- **WHEN** the report is scrolled so neither the Comments index nor any thread card is on screen, and the agent replies to a comment; then, on another comment, the agent replies while that comment's card is pinned open; then you scroll the first comment's index row into view; then the agent replies to a third comment while the index is in view
- **THEN** the first reply raises the pill, the second doesn't, the pill goes when the first row comes into view with focus where it was, and the third raises no pill

#### Scenario: Show on a comment thread (`show_pins_the_comment_thread_at_its_highlight`)
- **WHEN** the pill shows for a reply to a report comment out of view and you press Show
- **THEN** the comment's highlight is in view, its card is pinned with the reply in it and focus inside it, and the pill is gone

### Requirement: Comment Controls From the Keyboard
A comment SHALL be started from a selection, which keyboard users make with the browser's caret browsing, or from an item's icons; Tab from a selection SHALL reach Comment before any marker. Every marker SHALL be a button named "Comment: " with its quote and state. The Comment control, compose box, cards, index and sheet SHALL be usable from the keyboard with a visible focus mark; the compose box, cards and sheet SHALL be labelled; and states SHALL be told by words and icons, not colour alone.

#### Scenario: Comment first (`keyboard_comment_reaches_comment_past_markers`)
- **WHEN** a report has three comments, and you select text after them and press Tab
- **THEN** focus is on Comment

#### Scenario: Keyboard (`comment_threads_work_from_keyboard`)
- **WHEN** you Tab from the report to its first marker, see its hover card, press Enter, Tab to Reply and press Enter, press Escape twice, then Tab on to the index and press Show on its second row
- **THEN** the card pinned with focus inside, the reply box opened, the first Escape closed the reply box and the second the card with focus back on the marker, Show pinned the second thread with focus in its card, and every focused control showed a focus mark

### Requirement: Threads in Answers and Messages
Answers and Messages SHALL draw each message thread as one group: the first message, then the agent's replies and your reply-backs in the order made (yours first at the same millisecond). An agent reply SHALL be marked as the agent's, show when it was made, show no status, and draw its text as Markdown by "Markdown Fields Drawn as Elements". A reply-back shows as a message, with its status, inside its thread only. Comments and their threads SHALL NOT be rows here.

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

## REMOVED Requirements

### Requirement: Replying in the Thread Card
**Reason**: Reply no longer waits for the agent, so its scenario without Reply no longer holds (12/17/2026 D21).

**Migration**: See "Reply in the Thread Card at Once".

### Requirement: Comments on Older Versions
**Reason**: Comments now carry across versions (12/23/2026), so "On version N" and "Text not found" go.

**Migration**: See "Comments Carry Across Versions", "Outdated Comments" and "Comments List Notes and Show".
