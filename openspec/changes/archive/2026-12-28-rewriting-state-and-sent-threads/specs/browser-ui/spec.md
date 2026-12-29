## ADDED Requirements

### Requirement: A Sent Comment Shows Its Thread
Sending a comment SHALL close its box and pin its thread at once, docked or in the sheet as "Pinned Thread Card" says. The card SHALL stay through the comment being stored, its reply and new versions, and close as any pinned card does. With no highlight or marker to hang from, it SHALL open where the box was and keep that place on resize. Docked, it SHALL take no focus. A refused comment's card SHALL stay, with Not Sent and Dismiss. Enter held down to send SHALL open no other box.

#### Scenario: The reply arrives in it (`sending_a_comment_shows_its_thread`)
- **WHEN** you select a sentence, send a comment on it with the mouse, and the agent takes it and replies
- **THEN** the thread is pinned as soon as the comment is sent, stays open as it goes from Not Delivered to Taken, and shows the reply with nothing pressed; a click on the page then closes it

#### Scenario: A whole item (`first_whole_item_comment_shows_its_thread`)
- **WHEN** you send a page's first comment from an option's icon, with the keyboard
- **THEN** its thread is pinned beside the option, over neither its marker nor its icon, and focus is on the icon

#### Scenario: Enter held down (`held_enter_opens_no_second_box`)
- **WHEN** you send a comment from an option's icon and keep Enter held down
- **THEN** its thread is open, focus is on the icon and no compose box opens, until you press Enter again

#### Scenario: Enter held down in a reply (`held_enter_opens_no_second_reply_box`)
- **WHEN** you send a reply from a card's reply box and keep Enter held down
- **THEN** the reply is sent once, focus is on Reply and no reply box opens, until you press Enter again; held inside the box, Space and Shift with Enter write as before

#### Scenario: Enter held down on Close (`held_enter_on_close_keeps_the_thread_closed`)
- **WHEN** you press Enter on an open thread's close button and keep it held down
- **THEN** the thread is closed, focus is on its marker and the thread stays closed, until you press Enter again

#### Scenario: Its words gone (`sent_thread_opens_where_the_box_was_when_its_words_go`)
- **WHEN** the agent publishes a version without the quote while you type, and you then send
- **THEN** the thread opens within the window where the box was, nothing scrolls, and it is still in the window after a resize

#### Scenario: Refused (`refused_comment_keeps_its_thread_open`)
- **WHEN** a comment you send is refused, in windows 1280 and 375 px wide, and you press Dismiss
- **THEN** its card stays open and says Not Sent until then, and afterwards it is gone, focus is on the message box and nothing scrolled

#### Scenario: In the sheet (`narrow_send_shows_the_thread_in_the_sheet`)
- **WHEN** you send a comment in windows 800 and 375 px wide
- **THEN** its thread is in the bottom sheet with focus in it, and closing it puts focus on the comment's marker

#### Scenario: Another straight after (`second_comment_replaces_the_sent_thread`)
- **WHEN** with a sent thread open you drag over other words, press Comment and send
- **THEN** the second thread is open in place of the first

### Requirement: A Sent Thread Fits the Window
A docked card opened by Send SHALL be wholly inside the window, and stay so on a resize unless scrolled out of sight. With its usual top above the window it SHALL be held by its top at the window's; with under 60% of the window's height below that top, by its bottom edge, a reply growing it upward. Neither it nor its growth SHALL cover its words that show, its marker or its item's icon: it SHALL go above or below them, where there is more room, no taller than that, unless both have under 96 px.

#### Scenario: Near the bottom (`sent_thread_near_the_bottom_opens_inside_the_window`)
- **WHEN** you comment on words at the bottom edge of a 1280 px wide window, and the agent sends a reply of several lines; and again on words halfway down it
- **THEN** before and after the reply the whole card, the reply included, is inside the window and covers none of the words, and nothing scrolled

#### Scenario: Words scrolled away (`sent_thread_opens_inside_the_window_when_its_words_scrolled_away`)
- **WHEN** you select words, press Comment and type, scroll the words off the top of the window, and send; and again with them scrolled off the bottom
- **THEN** each time the whole card is inside the window, before and after a reply of several lines, and sending scrolled nothing

#### Scenario: A resize after scrolling on (`resize_leaves_a_sent_thread_scrolled_away`)
- **WHEN** you send a comment, scroll until its card is out of sight, and resize the window; and again after a version took its words
- **THEN** the card stays out of sight, at its words, or where it was once they are gone

#### Scenario: A resize that rewraps the page (`resize_that_rewraps_the_page_keeps_a_sent_thread_in_sight`)
- **WHEN** a sent card is in sight low in the window, far down a long report, and a wider window makes the text above take fewer lines, so the browser moves the scroll
- **THEN** the whole card is still inside the window

#### Scenario: A reply that grows it (`reply_never_grows_a_sent_thread_over_its_words`)
- **WHEN** you comment on several short paragraphs and a long line under them, and the agent sends a reply of several lines
- **THEN** the card covers none of those words and is inside the window

#### Scenario: No room beside the words (`sent_thread_covers_words_that_fill_the_window`)
- **WHEN** you comment on words that leave under 96 px above and below them in a low window, and send
- **THEN** the card is over them at the window's bottom edge, wholly inside it

#### Scenario: A double-click elsewhere (`double_click_elsewhere_leaves_a_sent_thread_scrolled_away`)
- **WHEN** a sent card is scrolled out of sight, you double-click a word in another highlight, and you then resize the window
- **THEN** the sent thread is still the open one, in the same place on the page, and stays out of sight

### Requirement: A Reply Box Opens in View
Reply SHALL scroll the docked card or the sheet, and never the page, until the reply's text box shows under the quote's line, as much of it as there is room for.

#### Scenario: A low card (`reply_opens_in_view_in_a_squeezed_sent_thread`)
- **WHEN** in windows 420 and 330 px high a sent card is squeezed beside a quote of several lines, and you press Reply
- **THEN** the text box has focus and shows whole, or fills the card under the quote's line, and the page hasn't scrolled

#### Scenario: A long thread in the sheet (`reply_opens_in_view_in_a_long_sheet`)
- **WHEN** in windows 800 and 375 px wide a thread longer than its sheet is open, and you press Reply
- **THEN** the text box has focus, it and Send show, and the page hasn't scrolled

### Requirement: A Page Being Rewritten Is Locked
While a page's state has `rewriting: true` and not `closed`, the page SHALL show a Rewriting tag and, above its form, a banner saying the agent is rewriting it, with the `status` in it as the reason rather than in the header. A question page's choices and Submit SHALL be disabled, Change Answer unavailable with its reason, and the banner, a polite status, SHALL say the version can't be submitted. Comments and the message box SHALL work. A closed page SHALL show as closed.

#### Scenario: Locked (`page_being_rewritten_locks_and_says_why`)
- **WHEN** the agent patches `rewriting: true` and a `status` onto an open plan page, and later publishes the next version
- **THEN** the tag, the banner with the reason (in a `status` role) and the disabled form show without a reload, a comment and a message still send, and the new version shows with the form open and no banner

#### Scenario: After a Submit (`rewrite_after_a_submit_holds_change_answer`)
- **WHEN** you submit Request Changes, focus Change Answer, and the agent sets `rewriting: true`
- **THEN** Change Answer keeps focus, says it is not available, and does nothing when pressed

#### Scenario: An open draft box (`lock_leaves_an_open_draft_box_in_place`)
- **WHEN** you are typing in a draft's box as the agent sets `rewriting: true`, and it then sets `null`, or publishes a new version
- **THEN** the box stays open with your text, disabled while the page is locked, nothing below it moves, focus goes to no button, further keys do nothing, and afterwards you can type in it again

#### Scenario: Lines about submitting (`lock_hides_lines_about_submitting`)
- **WHEN** a version picked from your earlier answer, or one that asks you to review its changes and submit again, starts being rewritten, and the agent then drops the rewrite
- **THEN** the line asking you to check or review before you submit is hidden while the page is locked, and is back afterwards

#### Scenario: An unfinished form (`lock_hides_what_a_block_page_still_needs`)
- **WHEN** a Submit finds inputs missing on a block page, the agent sets `rewriting: true`, and then `null`
- **THEN** the line by Submit and the message on each input are hidden while the page is locked, and are back afterwards with nothing scrolled and focus where it was; a refusal from the service, such as `too_large`, stays throughout

#### Scenario: Text boxes (`locked_text_boxes_look_locked`)
- **WHEN** a question page of any type is locked
- **THEN** each text box in its form, an open draft box included, is greyed like its choices, and the message box is not

#### Scenario: A report (`report_being_rewritten_says_so`)
- **WHEN** the agent sets `rewriting: true` on a report
- **THEN** the tag and the banner show, without the words about submitting

#### Scenario: Closed too (`closed_wins_over_rewriting`)
- **WHEN** a page has both `closed: true` and `rewriting: true`
- **THEN** it shows Closed, on the page and in the list, and no banner

#### Scenario: Axe (`a11y_rewriting_light_and_dark`)
- **WHEN** a page being rewritten and its row are checked with axe in light and in dark
- **THEN** there are no serious or critical violations

### Requirement: Unsent Work Survives a Rewrite
Setting `rewriting` SHALL keep unsent picks, notes, Other text and draft edits, stored as before. They SHALL carry over to the next version by the usual rules, or be there again if the agent sets `rewriting` to `null` or `false`. A Submit refused as `page_rewriting` SHALL leave its work staged, and say, until a new version, another Submit or a close, that it wasn't saved because the agent was rewriting the page and that the choices are kept.

#### Scenario: Carried over (`unsent_work_survives_a_rewrite`)
- **WHEN** you pick an option and edit a draft, the agent sets `rewriting: true`, you reload, and it publishes a version keeping those items
- **THEN** your pick and your edit are on the new version

#### Scenario: Another tab (`new_version_keeps_work_from_another_tab`)
- **WHEN** you pick an option and edit a draft in one tab, with the page also open in a tab with nothing picked and in one with an older pick, and a new version comes, after a lock or without one
- **THEN** your pick and your edit are still there after you reload the first tab

#### Scenario: Another tab's pre-fill (`pre_fill_leaves_work_from_another_tab`)
- **WHEN** you change your answer in one tab, and a new version is pre-picked from the sent answer in another
- **THEN** the change is still there after you reload the first tab

#### Scenario: Change Answer in another tab (`change_answer_leaves_work_from_another_tab`)
- **WHEN** you change your answer in one tab, press Change Answer in another and touch nothing there, and a new version comes, drawn first by either tab
- **THEN** the change stays stored throughout, and is still there after you reload the first tab

#### Scenario: Cleared by you (`work_you_clear_leaves_the_store`)
- **WHEN** you undo your only edit, in the tab you made it in or in one opened since
- **THEN** nothing is kept for the page

#### Scenario: Dropped (`dropped_rewrite_gives_the_form_back`)
- **WHEN** the agent sets `rewriting: true` and then `null` on a page with your unsent pick
- **THEN** the form is open again with the pick, and Submit is on

#### Scenario: Caught in flight (`submit_caught_by_a_rewrite_keeps_your_picks`)
- **WHEN** you press Submit and the page starts being rewritten before the service gets it
- **THEN** nothing is stored, the page says so in words, and on the next version your picks are there and those words are gone

#### Scenario: No longer true (`caught_submit_words_go_once_untrue`)
- **WHEN** a Submit is refused that way, and the agent then closes the page, or drops the rewrite and you submit from another tab
- **THEN** the words about your choices being kept are gone, and don't come back when the form opens again

#### Scenario: Closed before the refusal (`refusal_after_a_close_says_it_was_not_saved`)
- **WHEN** a Submit is refused that way, and the agent closes the page before the refusal arrives
- **THEN** the page says your answer wasn't saved, and nothing about your choices, until a new version shows

#### Scenario: Refused late (`refusal_after_the_new_version_asks_for_a_review`)
- **WHEN** the new version is shown before the refusal of a Submit for the old one arrives
- **THEN** the page says it changed before your answer was saved and to review it, and your picks are there

## MODIFIED Requirements

### Requirement: Compose Box Keys and Sending
In the compose, reply and message boxes, Enter SHALL send, unless held since before the box had focus; Enter with any modifier SHALL add a line break, and an input method's Enter SHALL be left to it. Send SHALL be disabled for blank text or over 4,000 characters. Sending SHALL hand the comment to the outbox, close the box and show its thread. Cancel and Escape SHALL close it unsent and return focus to where it was before Comment was pressed, or to the text when that was the control's own button.

#### Scenario: Cancel (`compose_box_cancel_and_escape_send_nothing`)
- **WHEN** you open the box, type, and press Cancel; then open it again, type, and press Escape; then select again, Tab to Comment, press Enter, type, and press Escape twice
- **THEN** nothing is sent any time and the box is gone; from the keyboard the first Escape brings back the selection and the control with focus on Comment, and the second closes the control

#### Scenario: Enter held down on Dismiss (`held_enter_on_dismiss_sends_no_message`)
- **WHEN** a message is half-written, and you press Enter on a refused comment's Dismiss and keep it held down
- **THEN** the comment is gone, focus is on the message box and the message is still there, unsent, until you press Enter again

#### Scenario: Enter held down on another icon (`held_enter_on_another_icon_sends_nothing`)
- **WHEN** a comment is half-written in the compose box, and you press Enter on another item's icon and keep it held down
- **THEN** the box is on that item with its text, and nothing is sent until you press Enter again

#### Scenario: Enter held down on Reply (`held_enter_on_reply_sends_no_kept_reply`)
- **WHEN** a thread has a kept, half-written reply, and you press Enter on Reply in its hover card and keep it held down
- **THEN** the thread is pinned with the reply in its box, and nothing is sent until you press Enter again

### Requirement: Keyboard Comment Returns to the Text
After Comment is pressed from the keyboard, closing the box with focus still in it and nothing newer selected in the report SHALL return to the text: Cancel and Escape SHALL restore the selection and the control, with focus on Comment, if the quote is where it was selected on the version shown; Sending, or a moved quote, SHALL leave a collapsed selection at the quote's end, with focus in the sheet if the thread opens there. Otherwise the selection, the control and focus SHALL be left alone.

#### Scenario: Caret after a keyboard send (`keyboard_comment_leaves_the_caret_at_the_quote_end`)
- **WHEN** you select a sentence, Tab to Comment, press Enter, type, and press Enter
- **THEN** the comment is sent, no control shows, and the selection is collapsed at the quote's end

#### Scenario: A newer selection stays (`keyboard_comment_leaves_a_newer_selection`)
- **WHEN** you Tab to Comment, press Enter and type; then select other text in the report with the mouse, and press Escape
- **THEN** the box is gone, and the new selection, its control and focus are as they were

#### Scenario: Limits (`compose_box_refuses_blank_and_overlong_text`)
- **WHEN** the box holds only spaces, then 4,001 characters
- **THEN** Send is disabled both times, Enter sends nothing, and the counter is marked over the limit the second time

### Requirement: Focus When a Comment Surface Closes
Closing the compose box SHALL return focus to where it was before Comment was pressed, or to the text, as Keyboard Comment Returns to the Text says, and always to its item's icon when that opened it, unless its sent thread opens in the sheet, which takes focus. Closing a reply box SHALL return it to its card's Reply, and closing a pinned card to its marker when focus was in the card. A click outside that closes either SHALL leave focus where the click puts it.

#### Scenario: Focus back from the compose box (`compose_box_cancel_and_escape_send_nothing`)
- **WHEN** Escape closes a compose box opened while focus was on Message, and then one opened from Comment's own button
- **THEN** focus is back on Message the first time, and on Comment, with the selection back, the second

### Requirement: Comment Threads and the Reply Pill
For a reply in a comment thread (an Ask's: see "Ask Pill"), "in view" in "Reply Pill" SHALL mean the comment's index row is in view, by its last sighting even if already watched, or the reply is in sight in its open card. Show SHALL scroll the highlight into view and pin its card with focus inside, scrolled to the reply, or, with no highlight, open the card at its index row; focus left on Show when the pill goes SHALL move to that row. It SHALL stop waiting once its index row comes into view.

#### Scenario: A comment reply out of view (`comment_reply_out_of_view_raises_the_pill`)
- **WHEN** the report is scrolled so neither the Comments index nor any thread card is on screen, and the agent replies to a comment; then, on another comment, the agent replies while that comment's card is pinned but off screen; then you scroll both index rows into view; then the agent replies to a third comment while the index is in view
- **THEN** the first reply raises the pill, the second makes it name 2 threads, the pill goes when the rows come into view with focus where it was, and the third raises no pill

#### Scenario: Show on a comment thread (`show_pins_the_comment_thread_at_its_highlight`)
- **WHEN** the pill shows for a reply to a report comment out of view and you press Show
- **THEN** the comment's highlight is in view, its card is pinned with the reply in it and focus inside it, and the pill is gone

#### Scenario: Open but out of sight (`reply_in_a_card_scrolled_away_raises_the_pill`, `sight_of_a_reply_in_an_open_card`)
- **WHEN** a sent thread is open, you scroll until neither it nor its index row is on screen, and the agent replies
- **THEN** the pill says so, and goes once you scroll the reply back into sight

#### Scenario: A long thread (`show_scrolls_to_the_reply_in_a_long_thread`)
- **WHEN** a reply waits at the end of a comment thread longer than its card and you press Show
- **THEN** the reply is in sight in the card and the pill is gone

### Requirement: Closing a Pinned Card
A pinned card SHALL stay until its close button, its highlight or its marker's Enter is pressed again, Escape closes it, you click outside it ("A Click Outside Closes a Thread"), or another thread is pinned. Closing it from the keyboard SHALL return focus to the marker, or to the comment's index row when a new version has left its quote unfound and the marker is gone. It SHALL NOT close or move when the agent replies or publishes, except that a card held by its bottom edge grows upward.

#### Scenario: Pin from the keyboard (`marker_enter_pins_and_returns_focus`)
- **WHEN** you Tab to a highlight's marker, press Enter, then press Escape
- **THEN** the card is pinned with focus inside it, then closed with focus back on the marker

#### Scenario: A pinned card stays put (`pinned_card_stays_through_a_reply`)
- **WHEN** a thread card is pinned and the agent replies in it
- **THEN** the reply shows in the card, the card's top is where it was, and focus and scroll are unchanged

#### Scenario: Its quote gone (`closing_a_card_whose_quote_went_returns_to_its_row`)
- **WHEN** a card is pinned from its marker, the agent publishes a version without its quote, and you press Escape in the card
- **THEN** the card stayed open through the new version, and on Escape it closes with focus on the comment's index row

### Requirement: Unsent Submissions Are Retried
A submit, message or comment that fails with a network error or a 5xx SHALL stay in an in-memory outbox and be retried with the same client id, after 1 s doubling to 30 s and at once when the event stream reconnects, until the service answers with a success or a 4xx. The UI SHALL show "Not sent yet" on a submit or message meanwhile, and Not Delivered on a comment. A 4xx SHALL end the retries and show the error code, or words in its place for `stale_version` and `page_rewriting`.

#### Scenario: Retry after an outage (`outbox_retries_with_same_client_id`)
- **WHEN** you submit while the service is stopped, and the service is started again
- **THEN** Submit stays disabled while the answer waits, and the answer is stored once, with the client id it was first sent with

### Requirement: What Ends the Read-Only State
The read-only state SHALL end when the state gains a `result` or `closed: true`, when a newer version is shown, when the answer is set aside, when another tab submits different work, or when you press Change Answer. A second answer on a version whose state already has a `result` is not locked. On an open page you have answered, Change Answer SHALL stay in the page, marked unavailable with its reason, whenever the form isn't locked or the page is being rewritten, so no agent drops its focus.

#### Scenario: A set-aside answer unlocks (`set_aside_answer_unlocks_the_form`)
- **WHEN** your answer is set aside while the form is locked
- **THEN** the form unlocks with your picks shown, Submit is on, and pressing it sends the same picks again

#### Scenario: A stale resend keeps the picks (`set_aside_resend_refused_as_stale_keeps_the_picks`)
- **WHEN** your answer is set aside, you press Submit, and the agent publishes a new version with the same questions before it is saved
- **THEN** the new version shows your picks carried over with the review banner

#### Scenario: Another tab's answer shows over yours (`other_tab_answer_shows_over_your_locked_answer`)
- **WHEN** this tab is locked and another tab submits a changed answer, which is then saved; and separately, while this tab sends changed work, another tab edits its copy back to your answer
- **THEN** this tab shows the other tab's work as submitted in another tab, then that answer read-only, never an empty form; and this tab keeps its own in-flight work

### Requirement: Page List Rows
Each row in the page list and in Waiting on You SHALL show the page's type as a named icon, its title as a link, the owner's label, Waiting when it is in `waiting`, else Closed, else Rewriting, the agent indicator as a named icon, its age from `updated_ms`, one Pin toggle whose pressed state says whether the page is pinned, and a Delete icon button, the buttons always visible and named with the page's title. Long titles SHALL be cut short on screen and given in full to assistive technology.

#### Scenario: Row content (`list_row_shows_state_owner_and_age`)
- **WHEN** a waiting options page from a session in folder `/u/repos/alpha` changed 5 minutes ago, and a closed plan page, are listed
- **THEN** the first row shows Waiting, `alpha` and "5 min ago", and the second shows Closed

#### Scenario: Ages (`age_text_steps_from_just_now_to_date`)
- **WHEN** ages of 30 s, 5 min, 3 h, 2 days and 20 days are formatted
- **THEN** they read "just now", "5 min ago", "3 h ago", "2 d ago" and the date as m/d/yyyy

#### Scenario: One pin toggle (`pin_is_one_toggle_with_pressed_state`)
- **WHEN** you press a row's Pin
- **THEN** its `aria-pressed` goes from false to true and no separate Pinned badge is shown

#### Scenario: Named icons (`icon_cells_have_names_and_tooltips`)
- **WHEN** a plan page whose agent is working is listed and you rest the pointer on its type and agent cells
- **THEN** they are named "Plan page" and "Agent working" and each shows its tooltip

#### Scenario: Being rewritten (`rewriting_page_is_tagged_and_not_waiting`)
- **WHEN** the agent sets `rewriting: true` on a waiting page while the list is open and nothing holds it
- **THEN** without a reload the page leaves the Waiting on You section and its count, and its row, card, finder result and page card say Rewriting; the Open filter lists it, and Waiting and Closed don't

### Requirement: Card Grid
In the Cards layout each section SHALL be a list of cards, three across in the 64 rem column. Each card SHALL show the page's live preview, its title as a link, a line with its owner label and age, and a line with its type and agent as named icons, Waiting, Closed or Rewriting, and always-visible Pin and Delete buttons named with the page's title, each field in a fixed position. A card SHALL say how many answers are undelivered when there are any.

#### Scenario: Card content (`card_shows_row_fields_and_undelivered_line`)
- **WHEN** a waiting options page from a session in folder `/u/repos/alpha` with two Held answers, changed 5 minutes ago, is shown as a card
- **THEN** the card shows its preview, its title, the "Options page" icon, `alpha`, Waiting, the agent icon, "5 min ago", Pin and Delete named with its title, and "2 answers not yet delivered"

#### Scenario: Three across (`card_grid_is_three_across_with_aligned_fields`)
- **WHEN** six pages are shown as cards in a 1280 px wide window
- **THEN** the cards sit three to a row, the owner label shows whole on each, and each card's state, agent, Pin and Delete start at the same offset from the card's left edge

#### Scenario: Loading (`card_grid_shows_skeleton_until_first_listing`)
- **WHEN** the Cards layout is chosen and the first listing is slow
- **THEN** skeleton cards and the "Loading pages" status show, then the cards

### Requirement: Nothing an Agent Does Moves the Screen
No event, toast, indicator, list change, store read or page card update SHALL change the route, move keyboard focus, scroll the view, or open a dialog, finder or page card. Only the person's own input MAY do those things. The one exception is the page you are on being deleted, closed or marked as being rewritten by its agent: the existing deleted notice or disabled controls apply, and focus stays where the browser leaves it, never moved by the UI to another page or control.

#### Scenario: Live changes while typing (`live_changes_never_move_focus_or_route`)
- **WHEN** you are typing in a page's message box, and meanwhile another session publishes a page that starts waiting, this page's session changes its turn, another page is pinned in a second tab, and a third page is deleted
- **THEN** the URL, the focused element, the caret position and the scroll position are unchanged, and the typed text is intact

#### Scenario: No event opens a dialog or card (`no_event_opens_a_dialog`)
- **WHEN** the list is open and another session publishes a waiting page, a page is deleted, and one is pinned in a second tab
- **THEN** no dialog, finder or page card opens and focus is unchanged
