## ADDED Requirements

### Requirement: A Tab Notices a New Web App
Each time the event stream opens or reopens, every open tab SHALL read the app shell the service serves now and compare the scripts and style sheets it names with those the tab itself was loaded with. When they differ the tab is out of date, and SHALL stay so until it reloads or a later check finds them the same.

#### Scenario: Another web app is served after a restart (`tab_notices_a_new_web_app`)
- **WHEN** two tabs of one browser are open, and the service restarts serving a shell with another script
- **THEN** both tabs show the update bar with no refresh

#### Scenario: The same web app after a restart (`restart_with_the_same_web_app_shows_no_bar`)
- **WHEN** the service restarts serving the same shell
- **THEN** the tab reconnects, shows no update bar and isn't reloaded

#### Scenario: Only the style sheet changed (`a_new_style_sheet_alone_counts`)
- **WHEN** the shell read names the same script and another style sheet
- **THEN** the tab is out of date

### Requirement: Only a Different Web App Counts
A shell that names no script or style sheet of the app, or can't be read, SHALL NOT make a tab out of date. A reply that isn't a success counts as one that can't be read. One that can't be read SHALL be asked for again after 1 s, doubling to 5 s.

#### Scenario: Nothing to compare (`a_shell_without_assets_is_ignored`)
- **WHEN** the shell read, or the tab's own page, names no script or style sheet of the app
- **THEN** the tab isn't out of date

#### Scenario: The shell can't be read (`a_failed_shell_read_is_tried_again`)
- **WHEN** reading the shell fails once and then works, and it names another script
- **THEN** the tab is out of date after the second read

### Requirement: The Top Bar Stays in View
The top bar SHALL stay at the top of the window on every screen, however far the page is scrolled. It SHALL be drawn above everything on the page, open comment cards, compose boxes and page previews included, whichever opened last, once focus is out of the bar. Only a dialog you opened over the whole page MAY cover it. At the top of a page it SHALL cover nothing, and printed it SHALL come once, on the first page. Dragging a selection onto it SHALL NOT change where the selection starts.

#### Scenario: A long page (`top_bar_stays_in_view_as_you_scroll`)
- **WHEN** a long page, the page list and Settings are each scrolled to the end in a window 320, 375 and 1,000 px wide
- **THEN** the top bar is at the top of the window, whole, and its links work

#### Scenario: Over a comment card (`top_bar_shows_over_open_cards`)
- **WHEN** a comment thread, a compose box or a page preview opens, and the page is scrolled until it would reach the top of the window
- **THEN** it passes behind the top bar, and every control in the bar can be pressed

#### Scenario: A dialog (`top_bar_returns_after_a_dialog`)
- **WHEN** a dialog over the whole page is opened, a comment card or preview having opened before it, and is closed or goes with a screen change
- **THEN** the dialog's own buttons work while it is open, and after it the top bar is above everything again

#### Scenario: Focus in the bar (`top_bar_keeps_focus_when_a_card_opens`)
- **WHEN** focus is on a link in the top bar and a page preview opens under the pointer
- **THEN** focus stays on the link, and once focus leaves the bar it is drawn over the preview

#### Scenario: Clicking it with a thread open (`click_on_the_top_bar_closes_a_thread`)
- **WHEN** a thread is pinned and you click an empty part of the top bar
- **THEN** the thread closes, as for a click anywhere else outside it

#### Scenario: Selecting up to it (`selecting_up_to_the_top_bar_keeps_the_selection`)
- **WHEN** you drag a selection up a scrolled report, or a scrolled page of questions, and let go over the top bar
- **THEN** the selection starts near where the drag ended, and the Comment control shows

### Requirement: Nothing Is Left Behind the Top Bar
What the UI scrolls to, a control you move focus to with the keyboard, and a comment card, compose box, page preview or bottom sheet as it opens SHALL be clear of the top bar, and of the update bar while it shows. A reply behind them SHALL NOT count as in view.

#### Scenario: Moving by keyboard (`focus_stops_below_the_top_bar`)
- **WHEN** you Shift+Tab from the end of a long page to its start
- **THEN** every control that takes focus is wholly below the top bar and the update bar

#### Scenario: Scrolled to (`what_is_scrolled_to_stops_below_the_top_bar`)
- **WHEN** you press Message, Show on the reply pill, an index row's Show, and Submit with a required input unanswered
- **THEN** what each brings into view is wholly below the top bar and the update bar

#### Scenario: Cards (`cards_open_below_the_top_bar`)
- **WHEN** a thread, a compose box and a page preview open for something near the top of the window, and a thread opens in the bottom sheet of a window 320 by 400 px
- **THEN** each has its top edge below the top bar and the update bar

#### Scenario: A reply behind the bar (`reply_behind_the_top_bar_raises_the_pill`)
- **WHEN** a reply arrives in a row or a card that lies behind the top bar
- **THEN** the reply pill shows

#### Scenario: A low window (`text_boxes_stay_in_view_in_a_low_window`)
- **WHEN** you press Message, or Comment on selected words, in a window 320 by 256 px, and type
- **THEN** the text box is wholly in the window, below the top bar and the update bar

### Requirement: An Out-of-Date Tab Says So
An out-of-date tab SHALL show, attached under the top bar on every screen, an update bar that says "Agent Office was updated. Reload to use the new version." with a Reload button. In a window less than 400 px high it MAY leave out the second sentence. It SHALL stay in view with the top bar until the tab reloads, with nothing to dismiss it. It SHALL NOT take focus, and SHALL be announced once, politely. Reload SHALL load the same address again.

#### Scenario: It stays until you reload (`update_bar_stays_until_reload`)
- **WHEN** a tab in view goes out of date, 30 seconds pass, the page is scrolled to its end and an agent publishes a new version of it
- **THEN** the update bar is still in the window under the top bar, and pressing Reload loads the same address with the new web app and no update bar

#### Scenario: Focus and typing are left alone (`update_bar_leaves_focus_and_text`)
- **WHEN** the tab goes out of date while you type in the message box
- **THEN** focus, the caret and the text stay as they were, and the tab isn't reloaded

#### Scenario: Announced once (`update_bar_is_announced_once`)
- **WHEN** a tab goes out of date and you then open a comment thread
- **THEN** the update bar's words are put in a polite status once

### Requirement: The Update Bar Moves Nothing You Are Reading
As the update bar appears or grows at the top of a page, it SHALL push the page down rather than cover it, unless you are typing in the page. While you are, as far as the page can scroll, and on a scrolled page, what shows in the window SHALL stay where it is, an open comment card included, and the bar covers the strip just under the top bar until you scroll.

#### Scenario: At the top (`update_bar_pushes_the_page_down`)
- **WHEN** a tab that isn't scrolled goes out of date
- **THEN** the page's title is wholly below the update bar

#### Scenario: Scrolled (`update_bar_keeps_your_place`)
- **WHEN** a tab that is scrolled goes out of date with a thread pinned beside its words, and again with a compose box open under them, and again on a list with a page preview open
- **THEN** the words, the row, and the card, box or preview are where they were in the window

#### Scenario: Typing (`update_bar_keeps_the_box_you_type_in_still`)
- **WHEN** you type the first character in the message box of an out-of-date tab that isn't scrolled, in a window 375 px wide, and the warning takes another line
- **THEN** the message box is where it was in the window

### Requirement: The Update Bar Warns of Loss and Fits
Once anything was typed, or picked in the form, since the screen was opened, even if it was sent since, and while anything sent isn't stored yet, the update bar SHALL add "Text you typed and haven't sent may be lost.", which SHALL describe the Reload button too. A pick made with Pick This in the full-size view, which is kept, doesn't count. In a window 320 px wide the bar SHALL fit without sideways scrolling.

#### Scenario: Something typed (`update_bar_warns_about_typed_text`)
- **WHEN** you have typed in the message box of an out-of-date tab
- **THEN** the update bar adds "Text you typed and haven't sent may be lost.", and the Reload button is described by it

#### Scenario: Narrow window (`update_bar_fits_320`)
- **WHEN** the update bar shows with its warning in a window 320 px wide
- **THEN** its words and button are in view and the page doesn't scroll sideways

### Requirement: An Out-of-Date Tab Reloads on a Screen Change
When you go to another screen in an out-of-date tab, it SHALL reload by itself once the address has changed, unless something that outlasts the screen would be lost: an answer, message or comment still on its way or refused, Clear Closed Pages still deleting, or what the tab remembers of a page with an Ask of yours. A change to the search, filter or order of a list, and a link to the page already open, SHALL NOT count as going to another screen.

#### Scenario: Going to another screen (`out_of_date_tab_reloads_on_navigation`)
- **WHEN** you follow a link to a page in an out-of-date tab, then press Back
- **THEN** the page opens at its own address in the new web app, and Back returns to the screen you came from

#### Scenario: An answer on its way (`navigation_waits_for_the_outbox`)
- **WHEN** you go to another screen while an answer is still on its way
- **THEN** the tab isn't reloaded, the answer is sent, and the bar still shows

#### Scenario: Searching the page list (`searching_the_list_never_reloads`)
- **WHEN** you type in the page list's search box in an out-of-date tab
- **THEN** the tab isn't reloaded, and the box keeps your text and focus

#### Scenario: A link to the page already open (`link_to_the_open_page_never_reloads`)
- **WHEN** you have a half-written message in an out-of-date tab and follow a link to the page you are on
- **THEN** the tab isn't reloaded, and the message is still there

#### Scenario: Clear Closed Pages under way (`navigation_waits_for_clear_closed`)
- **WHEN** you go to another screen, and then to a third, while Clear Closed Pages is still deleting
- **THEN** the tab isn't reloaded, and every page chosen is deleted

### Requirement: The Old Web App Draws Nothing More
Once a tab has started to reload by itself, the web app being replaced SHALL draw no screen until the new one loads or, if you stop the reload, until you go to another screen, so that it can't use up what the new one should show.

#### Scenario: The new web app is slow to come (`old_app_draws_nothing_on_the_screen_it_reloads_for`)
- **WHEN** you go to a page with a changed question you had picked on, in an out-of-date tab, and the shell takes half a second to come
- **THEN** after the reload the question is marked Changed

### Requirement: An Out-of-Date Tab Reloads in the Background
An out-of-date tab in the background SHALL reload by itself when nothing is left in it: nothing typed, picked or clicked since the screen was opened, no dialog open, the page not scrolled, no reply you haven't seen, no change marked, no message about your answer or a Stop showing, and nothing that would hold a reload on a screen change. A page you are leaving for another site isn't in the background.

#### Scenario: In the background (`background_tab_reloads_itself`)
- **WHEN** a tab you have left nothing in goes out of date in the background, or goes there once out of date
- **THEN** it reloads at the same address

#### Scenario: Something is left in it (`background_tab_with_work_waits`)
- **WHEN** a tab with a half-written message, an empty comment box, a Replying To chip, a pick made on a card or in the full-size view, an open dialog, a scrolled page, an unseen reply, a card marked Changed, or an answer on its way is out of date in the background
- **THEN** it isn't reloaded, and shows the bar

#### Scenario: Leaving Agent Office (`leaving_for_another_site_is_not_the_background`)
- **WHEN** you go to another site from an out-of-date tab you have left nothing in
- **THEN** the other site opens, and stays

### Requirement: When a Background Reload Is Judged
Whether a background tab can reload SHALL be judged when it goes out of date, when it goes to the background, and each time the stream reopens. A tab in view SHALL NOT reload by itself except on a screen change.

#### Scenario: A tab in view (`tab_in_view_is_not_reloaded`)
- **WHEN** a tab in view with nothing left in it goes out of date and you stay on its screen
- **THEN** it shows the bar and isn't reloaded

### Requirement: No Reload While the Service Is Away
A tab SHALL reload by itself only while its event stream is up, so an outage never swaps the app for the browser's error page.

#### Scenario: Service down (`no_reload_while_reconnecting`)
- **WHEN** an out-of-date tab shows Reconnecting…, and you go to another screen or put it in the background
- **THEN** it isn't reloaded while the service is away

### Requirement: No Reload Loop
A tab SHALL reload by itself at most once for the same new web app until it runs the one served, so a shell that never matches can't make it reload again and again; the bar still shows. With session storage unavailable it SHALL NOT reload by itself.

#### Scenario: Never a loop (`reloads_once_for_the_same_web_app`)
- **WHEN** a tab has reloaded by itself and the shell still names another script than the tab loaded
- **THEN** it isn't reloaded again by itself for that web app

#### Scenario: Back and forth (`a_reload_you_press_starts_the_count_again`)
- **WHEN** a tab reloads by itself for a new web app, the one before is served again and you press Reload, and the new one is then served once more
- **THEN** the tab can reload by itself for it again

### Requirement: A Deleted Page Is Left Alone
Once a tab has been told that its page doesn't exist, it SHALL ask for that page again only when an event is about that page, or the event stream opens again.

#### Scenario: Other pages change (`deleted_page_is_not_read_for_other_pages`)
- **WHEN** a tab's page was deleted, the service has restarted, the tab has read `not_found`, and another page is then published twice
- **THEN** the tab sends no request for its own page

#### Scenario: Published again (`deleted_page_comes_back_when_published_again`)
- **WHEN** the same tab's page is then published again under its id
- **THEN** the tab reads it and shows it without a refresh

## MODIFIED Requirements

### Requirement: Nothing an Agent Does Moves the Screen
No event, toast, indicator, list change, store read or page card update SHALL change the route, move keyboard focus, scroll the view, or open a dialog, finder or page card. Only the person's own input MAY do those things. Two exceptions: the update bar MAY move the scroll by its own height, so that nothing moves in the window; and when the page you are on is deleted, closed or marked as being rewritten, its notice or disabled controls apply, with focus left where the browser leaves it.

#### Scenario: Live changes while typing (`live_changes_never_move_focus_or_route`)
- **WHEN** you are typing in a page's message box, and meanwhile another session publishes a page that starts waiting, this page's session changes its turn, another page is pinned in a second tab, and a third page is deleted
- **THEN** the URL, the focused element, the caret position and the scroll position are unchanged, and the typed text is intact

#### Scenario: No event opens a dialog or card (`no_event_opens_a_dialog`)
- **WHEN** the list is open and another session publishes a waiting page, a page is deleted, and one is pinned in a second tab
- **THEN** no dialog, finder or page card opens and focus is unchanged

### Requirement: A Click Outside Closes a Thread
A primary click or tap that begins and ends outside the comment surfaces, moving at most 4 px, SHALL close the pinned card, docked or in the sheet, and SHALL still do what it does on the page. It SHALL move no focus. A drag, a Shift-click, a press that began in a comment surface, a press from the keyboard, and one on the reply pill or in a dialog, or a popover other than the top bar's, SHALL NOT count, and a click on a highlight SHALL do only what highlights do.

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

### Requirement: A Sent Thread Fits the Window
A docked card opened by Send SHALL be wholly inside the window below the top bar, and stay so on a resize unless scrolled out of sight. With its usual top above that, it SHALL be held by its top; with under 60% of the window's height below that top, by its bottom edge, a reply growing it upward. Neither it nor its growth SHALL cover its words that show, its marker or its item's icon: it SHALL go above or below them, where there is more room, no taller than that, unless both have under 96 px.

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
