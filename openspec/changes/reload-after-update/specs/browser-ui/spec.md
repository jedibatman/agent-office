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
The top bar SHALL stay at the top of the window on every screen, however far the page is scrolled. It SHALL be drawn above everything on the page, open comment cards, compose boxes and page previews included, whichever opened last. Only a dialog you opened over the whole page MAY cover it. At the top of a page it SHALL cover nothing, and printed it SHALL come once, on the first page.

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

### Requirement: An Out-of-Date Tab Says So
An out-of-date tab SHALL show, attached under the top bar on every screen, an update bar that says "Agent Office was updated. Reload to use the new version." with a Reload button. It SHALL stay in view with the top bar until the tab reloads, with nothing to dismiss it. It SHALL NOT take focus, and SHALL be announced once, politely. Reload SHALL load the same address again.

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
As the update bar appears at the top of a page, it SHALL push the page down rather than cover it. On a scrolled page, what shows in the window SHALL stay where it is, an open comment card included.

#### Scenario: At the top (`update_bar_pushes_the_page_down`)
- **WHEN** a tab that isn't scrolled goes out of date
- **THEN** the page's title is wholly below the update bar

#### Scenario: Scrolled (`update_bar_keeps_your_place`)
- **WHEN** a tab that is scrolled, with a thread pinned beside its words, goes out of date
- **THEN** the words and the card are where they were in the window

### Requirement: The Update Bar Warns of Loss and Fits
While anything was typed, or picked in the form, since the screen was opened, or anything sent isn't stored yet, the update bar SHALL add "Text you typed and haven't sent may be lost." In a window 320 px wide the bar SHALL fit without sideways scrolling.

#### Scenario: Something typed (`update_bar_warns_about_typed_text`)
- **WHEN** you have typed in the message box of an out-of-date tab
- **THEN** the update bar adds "Text you typed and haven't sent may be lost."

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

### Requirement: An Out-of-Date Tab Reloads in the Background
An out-of-date tab in the background SHALL reload by itself when nothing is left in it: nothing typed, picked or clicked since the screen was opened, no dialog open, the page not scrolled, no reply you haven't seen, no change marked, no message about your answer or a Stop showing, and nothing that would hold a reload on a screen change.

#### Scenario: In the background (`background_tab_reloads_itself`)
- **WHEN** a tab you have left nothing in goes out of date in the background, or goes there once out of date
- **THEN** it reloads at the same address

#### Scenario: Something is left in it (`background_tab_with_work_waits`)
- **WHEN** a tab with a half-written message, an empty comment box, a Replying To chip, a pick made on a card or in the full-size view, an open dialog, a scrolled page, an unseen reply, a card marked Changed, or an answer on its way is out of date in the background
- **THEN** it isn't reloaded, and shows the bar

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
A tab SHALL reload by itself at most once for the same new web app, so a shell that never matches can't make it reload again and again; the bar still shows. With session storage unavailable it SHALL NOT reload by itself.

#### Scenario: Never a loop (`reloads_once_for_the_same_web_app`)
- **WHEN** a tab has reloaded by itself and the shell still names another script than the tab loaded
- **THEN** it isn't reloaded again by itself for that web app
