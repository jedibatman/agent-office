## ADDED Requirements

### Requirement: Asks Already Made
A comment stored with `ask: true` SHALL carry an Ask tag in its card and its row in the list, whichever build made it. The page SHALL offer no way to make a new one.

#### Scenario: From before (`earlier_asks_keep_their_tag_and_pill`)
- **WHEN** a page holds an Ask that a tab from before this change sent
- **THEN** its card and its row show the Ask tag, and the pill waits for its answer

### Requirement: A Thread's Top Line Stays in View
While a thread scrolls inside its card or the bottom sheet, its top line SHALL stay at the top, over the entries: "On" and the quote, Previous and Next, and the pin or close button. In a hover card with several threads, each line SHALL stay while its own thread shows. A whole quote SHALL scroll inside past 160 px, sooner in a short window. A control focused in the card SHALL be clear of the line, and an answer SHALL count as in sight only by what shows below it.

#### Scenario: A long thread (`long_thread_keeps_its_top_line_in_view`)
- **WHEN** a thread longer than its card is scrolled to its end, docked and then in the sheet at 375 px, and its long quote is then shown whole
- **THEN** each time the quote and the close button are in view, no entry shows beside, above or through them, and pressing the button closes the thread

#### Scenario: Focus under it (`focus_in_a_long_thread_stays_clear_of_its_top_line`)
- **WHEN** a long thread with links in its replies is scrolled to its end, with its quote cut and then whole, and you press Shift+Tab until focus leaves the entries
- **THEN** every link that takes focus shows whole below the line

#### Scenario: A long answer (`long_answer_under_a_whole_quote_counts_as_read`)
- **WHEN** in a 600 px high window an Ask with a long quote, shown whole, has an answer longer than its card, and you scroll into the answer
- **THEN** the pill goes

#### Scenario: A sliver of one (`sliver_of_an_answer_in_a_hover_card_stays_unread`)
- **WHEN** a hover card opens on two answered Asks, and only the first lines of the second's long answer show at its foot
- **THEN** the pill stays until you scroll into that answer

#### Scenario: A short window (`whole_quote_leaves_room_in_a_short_window`)
- **WHEN** a long quote is shown whole in windows 1,280 by 340 px and 320 by 256 px
- **THEN** at least a third of the card or sheet is left below it

#### Scenario: Two threads (`hover_card_keeps_each_threads_line`)
- **WHEN** a hover card lists two long threads, and you scroll to the middle of each
- **THEN** that thread's quote and pin button are at the card's top, and the pin pins that thread

### Requirement: A Click Outside Closes a Thread
A primary click or tap that begins and ends outside the comment surfaces, moving at most 4 px, SHALL close the pinned card, docked or in the sheet, and SHALL still do what it does on the page. It SHALL move no focus. A drag, a Shift-click, a press that began in a comment surface, a press from the keyboard, and one on the reply pill or in a dialog or popover SHALL NOT count, and a click on a highlight SHALL do only what highlights do.

#### Scenario: Outside (`click_outside_closes_a_pinned_thread`)
- **WHEN** a thread is pinned with a half-written reply, and you click an option beside it, then pin it again and click the page's margin, then pin it again and click a toast
- **THEN** each time the card closes, the option is picked by the first click, focus isn't on the marker, and pinned again the card holds the reply

#### Scenario: Not a click (`click_outside_keeps_what_is_not_a_click`)
- **WHEN** a thread is pinned and you drag over words beside it, drag from inside the card to the page, press a button on the page with Enter, and open and close the finder with a click in it
- **THEN** the card is still open after each

#### Scenario: What the click opens (`click_outside_leaves_what_it_opens`)
- **WHEN** a thread is pinned and you press an item's icon, then with a thread pinned press another's Show in the list, then the same one's Show, then click another's highlight
- **THEN** the first closes the thread and leaves its new box open, and each of the others leaves the thread it names pinned

#### Scenario: The sheet (`click_outside_closes_the_sheet`)
- **WHEN** in a 375 px wide touch window a thread is open in the sheet and you tap the page above it
- **THEN** the sheet closes

### Requirement: A Click Outside Closes a Blank Box
While its text is blank, an open compose box SHALL close on any click that counts in "A Click Outside Closes a Thread", on a highlight too, moving no focus. With text in it, it SHALL stay.

#### Scenario: The box you write in (`click_outside_keeps_a_box_with_text`)
- **WHEN** you open a compose box and click the page's margin, then open it again, type, and click there
- **THEN** the first box closes, with focus not on the icon, and the second stays with its text

#### Scenario: A blank box and a highlight (`blank_box_gives_way_to_a_highlight`)
- **WHEN** a blank compose box is open and you click a highlight in a 1,280 px wide window, and tap one in a 375 px wide touch window
- **THEN** each time the box closes and the highlight's thread is pinned

#### Scenario: The page moves as it closes (`blank_box_tap_on_a_highlight_never_picks`)
- **WHEN** in a 430 px wide touch window a blank box is open, the page is scrolled to its end, and you tap highlighted words in an option
- **THEN** the page scrolls back as the sheet goes, the words' thread is pinned and nothing is picked

### Requirement: Thread Card Width
A hover card and a docked pinned card SHALL be 26 rem wide, 44 rem in a window of 90 rem or wider and 52 rem from 120 rem, and never wider than the window.

#### Scenario: Wider in a wide window (`thread_card_widens_with_the_window`)
- **WHEN** a thread's hover card shows and is then pinned in windows 1,000, 1,440 and 1,920 px wide
- **THEN** both cards are 416, 704 and 832 px wide

## MODIFIED Requirements

### Requirement: Comment Control at the Selection's End
A Comment control SHALL appear only once a selection of agent text is finished (pointer up, a key up with Shift up leaving a selection, or a quiet touch selection), never while the pointer is held down. It SHALL sit just after the end of the selection's last line box, whichever way it was made, on Elevation 3, or left of that point and below the line where it would leave the window. It SHALL hold one icon button, Comment, with a tooltip. Pressing it SHALL keep the selection.

#### Scenario: Nothing mid-drag (`comment_control_waits_for_the_selection_to_finish`)
- **WHEN** you press the mouse at a sentence's start in a report, drag to its end in steps, checking at each step, and then release
- **THEN** no Comment control is in the page at any step while the button is held, and after the release one shows

#### Scenario: Placed at the end (`comment_control_sits_at_the_selection_end`)
- **WHEN** you select a phrase that wraps onto a second line, once dragging forwards and once backwards
- **THEN** both times the control's left edge is within 8 px right of the end of the selection's last line box, its top within that line box's height, and it covers no selected text

#### Scenario: Keyboard selections (`comment_control_follows_a_keyboard_selection`)
- **WHEN** a selection in the report is extended with Shift and the arrow keys, in caret browsing
- **THEN** the control shows once Shift is released, at the selection's end

### Requirement: Compose Box in Place
Pressing Comment SHALL open a compact compose box in place of the control, anchored under the selection's end on Elevation 3 and kept inside the window, with focus in its text box. It SHALL hold the quote on one line, cut with "…" to fit, a text box named "Comment", a counter of the 4,000-character limit, Cancel and Send, and the hint "Enter to send, Shift with Enter for a new line", which describes the text box.

#### Scenario: Write and send in place (`compose_box_opens_in_place_and_enter_sends`)
- **WHEN** you select a sentence, press Comment, type "One", press Shift+Enter, type "two" and press Enter
- **THEN** the box sat under the selection's end showing the quote and the hint, focus was in its text box, one comment was sent whose text is "One" and "two" on two lines, and the box is gone

### Requirement: Item Icons
Every item SHALL carry one icon button inside its top right corner, named "Comment on" with the item's name, with a tooltip. It SHALL show while the pointer is over the item, and no item inside it, or focus is on it, and always where the main pointer can't hover. Showing it SHALL move nothing. No words, link or highlight SHALL ever lie under it. Pressing it SHALL open the compose box under it with the item's name as the quote, and send an anchor with no part.

#### Scenario: Hover shows the innermost (`item_icons_show_for_the_innermost_item`)
- **WHEN** the pointer rests on a question's title, then on one of its options, then leaves
- **THEN** the question's icon shows, then only that option's, then none, and no element of the form moves

#### Scenario: Whole item (`comment_on_a_whole_item`)
- **WHEN** you press Comment on an option, type and press Enter
- **THEN** `take` prints a comment whose anchor names the option, quotes its name and has no part or offsets, and focus is back on the icon

#### Scenario: Touch (`item_icons_always_show_on_touch`)
- **WHEN** an options page is open in a window whose main pointer can't hover
- **THEN** every item's icon shows, at least 40 px square

#### Scenario: Nothing under them (`nothing_lies_under_the_item_icons`)
- **WHEN** at 1280, 600, 375 and 320 px, with a mouse and on touch, you click a link, and then a highlighted word, that ends the first line of a summary and of a text block, and a highlighted table header
- **THEN** each link opens, each highlight pins its thread, and no compose box opens

#### Scenario: One button (`one_comment_button_from_both_places`)
- **WHEN** you comment from a selection and from an item's icon
- **THEN** each place offers Comment and no Ask, the status says "Comment sent", and `take` prints both with no `ask`

### Requirement: Item Icons From the Keyboard
A question's or option input's icon and its options' icons SHALL share one Tab stop: Up and Down move between the question and its options, Home and End to the ends. Any other item's icon SHALL be one Tab stop. Closing a box opened from an icon SHALL return focus to it, except by a click outside. Focus on an icon SHALL follow its item, without scrolling, when the page changes. While the comment control shows and focus is in no control or box, Tab SHALL go to the control.

#### Scenario: One stop per question (`item_icons_take_one_tab_stop_per_question`)
- **WHEN** a page has two questions of three options, and you Tab through it, using the arrows in the first question's icons
- **THEN** each question's icons take one Tab stop, the arrows reach all four of the first question's buttons, and no radio changes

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
- **WHEN** your Ask about an option is on the page, you keep typing in a note, and the agent replies
- **THEN** the pill waits, then says the agent answered without moving focus, caret or scroll, and Show pins the thread and clears it

#### Scenario: Which words (`ask_pill_states`)
- **WHEN** the pill is worked out for one awaiting Ask, two, an awaiting plain comment, one answered Ask with another awaiting, an answered Ask with a replied message, and a set-aside Ask
- **THEN** it says waiting, waiting for 2, nothing, answered, "The agent replied in 2 threads", and nothing

#### Scenario: Hide (`ask_pill_hides_until_something_new`)
- **WHEN** you press Hide while waiting, reload, press Hide again, and the agent replies
- **THEN** the pill goes, is back after the reload, goes again, and comes back with the answer

### Requirement: Closing a Pinned Card
A pinned card SHALL stay until its close button, its highlight or its marker's Enter is pressed again, Escape closes it, you click outside it ("A Click Outside Closes a Thread"), or another thread is pinned. Closing it from the keyboard SHALL return focus to the marker, or to the comment's index row when a new version has left its quote unfound and the marker is gone. It SHALL NOT close or move when the agent replies or publishes.

#### Scenario: Pin from the keyboard (`marker_enter_pins_and_returns_focus`)
- **WHEN** you Tab to a highlight's marker, press Enter, then press Escape
- **THEN** the card is pinned with focus inside it, then closed with focus back on the marker

#### Scenario: A pinned card stays put (`pinned_card_stays_through_a_reply`)
- **WHEN** a thread card is pinned and the agent replies in it
- **THEN** the reply shows in the card, the card's top is where it was, and focus and scroll are unchanged

#### Scenario: Its quote gone (`closing_a_card_whose_quote_went_returns_to_its_row`)
- **WHEN** a card is pinned from its marker, the agent publishes a version without its quote, and you press Escape in the card
- **THEN** the card stayed open through the new version, and on Escape it closes with focus on the comment's index row

### Requirement: Comments on Item Pages Are Accessible
The end-to-end suite SHALL check an options page and a block page with an item's icon focused, the compose box open for an item, an item marker, an Outdated one, a pinned card and the waiting and answered pill, and at 375 px the bottom sheet and the icons on touch, with axe in light and in dark, and fail on any serious or critical finding.

#### Scenario: Axe (`a11y_item_comments_light_and_dark`)
- **WHEN** each of those states is checked in light and in dark
- **THEN** axe reports no serious or critical violations

### Requirement: Escape Closes One Surface at a Time
Each Escape not already handled (`defaultPrevented`) SHALL close one comment surface: the one focus is in, else, unless focus is in another text box, dialog or popover, the first open of the hover card, the compose box, a card's reply box, the pinned card, then the Comment control. Focus SHALL then return as Focus When a Comment Surface Closes says.

#### Scenario: One per press (`escape_closes_one_surface_at_a_time`)
- **WHEN** a card is pinned with its reply box open, a new selection shows the Comment control, and focus is on the page body, and you press Escape three times
- **THEN** the first press closes the reply box, the second the pinned card, the third the Comment control, and nothing is sent

#### Scenario: Other dialogs keep their Escape (`escape_leaves_other_dialogs_alone`)
- **WHEN** a card is pinned and you open the page's delete dialog from the keyboard and press Escape
- **THEN** the delete dialog closes and the pinned card stays

### Requirement: Focus When a Comment Surface Closes
Closing the compose box SHALL return focus to where it was before Comment was pressed, or to the text, as Keyboard Comment Returns to the Text says, and always to its item's icon when that opened it. Closing a reply box SHALL return it to its card's Reply, and closing a pinned card to its marker when focus was in the card. A click outside that closes either SHALL leave focus where the click puts it.

#### Scenario: Focus back from the compose box (`compose_box_cancel_and_escape_send_nothing`)
- **WHEN** Escape closes a compose box opened while focus was on Message, and then one opened from Comment's own button
- **THEN** focus is back on Message the first time, and on Comment, with the selection back, the second

### Requirement: Commenting Never Picks
Pressing an item's icon, or within 6 px of it, and clicking highlighted words SHALL never change a pick, words in an option's label included. Every other click on an option card SHALL pick it as before. A comment SHALL never stage, clear or submit anything, unlock a form or change Waiting on You, and icons and selections SHALL work on a read-only form and a closed page.

#### Scenario: Icons and the card (`item_icons_never_pick_the_option`)
- **WHEN** you press an option's Comment icon, then click 4 px beside it, then click the card's summary
- **THEN** the first opens the box and picks nothing, the second picks nothing, and the third picks the option

#### Scenario: Highlighted words (`clicking_a_highlight_in_an_option_never_picks`)
- **WHEN** an option's name and a word of its summary are commented on, and you click each, then the word beside it
- **THEN** each highlight's card is pinned with nothing picked, a double-click on the name picks nothing, and the last click picks the option

#### Scenario: A drag in a label (`selecting_words_in_a_label_never_picks`)
- **WHEN** you drag across an option's name and let go
- **THEN** the control shows and nothing is picked

#### Scenario: Locked and closed (`comments_work_on_locked_and_closed_pages`)
- **WHEN** you submit an options page and comment while it is read-only, and the agent then closes it and you comment again
- **THEN** both comments are sent, and the form's picks, tags and lock are unchanged

### Requirement: A Half-Written Reply Is Kept
A card's reply box with text in it SHALL keep that text when its card closes (a click outside it or on its highlight, a double-click there, or the compose box taking the sheet) and show it again, without taking focus, when the thread is next pinned.

#### Scenario: Through clicks on the highlight (`pinned_reply_survives_clicks_on_its_highlight`)
- **WHEN** you type in a pinned card's reply box, double-click and then triple-click a word in its highlight, then click the highlight to close the card and again to pin it, in a browser that counts clicks at the press and in one that doesn't
- **THEN** the card stays pinned through the double- and triple-click with the reply, and pinned again it holds the reply with focus where it was

#### Scenario: Through the compose box in the sheet (`comment_on_a_newer_selection_keeps_the_draft_text`)
- **WHEN** in a 375 px wide window you type a reply in a thread's sheet, select text, press Comment, press Cancel, and pin the thread again
- **THEN** its reply box holds the reply

### Requirement: Narrow Windows Use a Bottom Sheet
Under 56 rem wide, pinning SHALL open the thread in a bottom sheet across the window, on Elevation 3, at most 70% of its height, scrolling inside, with focus in it, a close button, closing on Escape. Under 40 rem, hovering SHALL open no card, a tap on a highlight SHALL open the sheet unless a compose box with text in it does, Comment SHALL open the compose box in the sheet, and the Comment control SHALL sit below the selection's last line. The page SHALL NOT stop the system's selection menu.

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

### Requirement: Comment Controls From the Keyboard
A comment SHALL be started from a selection, which keyboard users make with the browser's caret browsing, or from an item's icon; Tab from a selection SHALL reach Comment before any marker. Every marker SHALL be a button named "Comment: " with its quote and state. The Comment control, compose box, cards, index and sheet SHALL be usable from the keyboard with a visible focus mark; the compose box, cards and sheet SHALL be labelled; and states SHALL be told by words and icons, not colour alone.

#### Scenario: Comment first (`keyboard_comment_reaches_comment_past_markers`)
- **WHEN** a report has three comments, and you select text after them and press Tab
- **THEN** focus is on Comment

#### Scenario: Keyboard (`comment_threads_work_from_keyboard`)
- **WHEN** you Tab from the report to its first marker, see its hover card, press Enter, Tab to Reply and press Enter, press Escape twice, then Tab on to the index and press Show on its second row
- **THEN** the card pinned with focus inside, the reply box opened, the first Escape closed the reply box and the second the card with focus back on the marker, Show pinned the second thread with focus in its card, and every focused control showed a focus mark

### Requirement: Item Markers
An item with comments that have no highlight (on the whole item, or Outdated) SHALL carry one marker beside its icon, on its top edge or, in an item with no head, on its first line, drawn in the comment layer: a button named with the item, the count and the state, with the count shown from two up, and dashed when all of them are Outdated. Pressing it SHALL pin the first thread, whose card SHALL offer Previous and Next through the rest.

#### Scenario: Several on one item (`item_marker_steps_through_its_threads`)
- **WHEN** an option has a whole-item comment and an Outdated one, and you press its marker, then Next
- **THEN** one marker shows 2 and isn't dashed, the first thread is pinned, then the second, with focus in the card

### Requirement: Drafts Open as Text
An editable draft SHALL be shown as text, drawn as Markdown where it is Markdown, with Edit Text, which opens the text box with focus in it, and Show Text (Show Rendered for Markdown) to go back. It SHALL show the current text, your edit included, and open in the box only when the form isn't read-only and holds an edit you haven't sent. While the text shown is your edit rather than the agent's, it SHALL offer no comment on its words.

#### Scenario: Text first (`draft_opens_as_text_with_edit_text`)
- **WHEN** you open a plain draft, press Edit Text, change a word, and reload
- **THEN** the draft opens as text, the box takes focus with the text in it, and after the reload the box is open with your change; a version published while that box has focus leaves it open with focus; and once submitted and reloaded, your text is shown as text

#### Scenario: Your words aren't the agent's (`edited_draft_text_offers_no_comment`)
- **WHEN** you edit a draft, press Show Text and select words in it
- **THEN** no control is offered, while the draft's own icon still is

### Requirement: Comments on Paper
On paper the page SHALL show no item icon, comment control, compose box, thread card, bottom sheet or pill.

#### Scenario: Ways to start one (`comment_controls_do_not_print`)
- **WHEN** the comment control and an item's icon show, and the page is printed
- **THEN** neither is on paper

#### Scenario: Open over the page (`open_comment_surfaces_do_not_print`)
- **WHEN** a thread card, and then a compose box, is open, beside its text and in the bottom sheet at 375 px, and the page is printed
- **THEN** none of them is on paper, and each is still open after

## REMOVED Requirements

### Requirement: Ask From the Page
**Reason**: The owner wants one button (12/28/2026). The agent tells a question from feedback by its words.
**Migration**: Asks already made keep their tag and pill ("Asks Already Made", "Ask Pill").
