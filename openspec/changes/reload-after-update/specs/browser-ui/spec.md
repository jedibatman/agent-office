## ADDED Requirements

### Requirement: A Tab Notices a New Web App
Each time the event stream opens or reopens, every open tab SHALL read the app shell the service serves now and compare the scripts and style sheets it names with those the tab itself was loaded with. When they differ the tab is out of date, and SHALL stay so until it reloads or a later check finds them the same.

#### Scenario: Another web app is served after a restart (`tab_notices_a_new_web_app`)
- **WHEN** two tabs of one browser are open, and the service restarts serving a shell with another script
- **THEN** both tabs show the update toast with no refresh

#### Scenario: The same web app after a restart (`restart_with_the_same_web_app_shows_no_toast`)
- **WHEN** the service restarts serving the same shell
- **THEN** the tab reconnects, shows no update toast and isn't reloaded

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

### Requirement: An Out-of-Date Tab Says So
An out-of-date tab SHALL show, on every screen, an update toast at the bottom right of the window that says "Agent Office was updated" and "Reload this tab to use the new version.", with a Reload button. It SHALL float in the window whatever the scroll position, and stay until the tab reloads, with no countdown and nothing to dismiss it. It SHALL NOT take focus. Reload SHALL load the same address again.

#### Scenario: It stays until you reload (`update_toast_stays_until_reload`)
- **WHEN** a tab in view goes out of date, 30 seconds pass, the page is scrolled and an agent publishes a new version of it
- **THEN** the update toast is still in the window at the same place, and pressing Reload loads the same address with the new web app and no update toast

#### Scenario: Focus and typing are left alone (`update_toast_leaves_focus_and_text`)
- **WHEN** the tab goes out of date while you type in the message box
- **THEN** focus, the caret and the text stay as they were, and the tab isn't reloaded

### Requirement: The Update Toast Is Announced Once
When the update toast first shows, a screen reader SHALL be told its words once, politely. Another toast coming or going, or the toast being drawn again over something you opened, SHALL NOT repeat them.

#### Scenario: Once (`update_toast_is_announced_once`)
- **WHEN** a tab goes out of date, a page then starts waiting on you, and you then open a comment thread
- **THEN** the update toast's words are put in a polite status once, and the live region of the page toasts never holds them

### Requirement: The Update Toast Stays Visible
The update toast SHALL be lowest in the toast stack, SHALL NOT count towards the three toasts shown, and SHALL never be replaced by another. While it shows, the stack SHALL be drawn above everything on the page, open comment cards, compose boxes and page previews included, whichever opened last. Only a dialog you opened over the whole page MAY cover it, until that dialog closes.

#### Scenario: Other toasts (`update_toast_is_never_pushed_out`)
- **WHEN** the update toast shows and four pages start waiting on you
- **THEN** three page toasts show above it, and it hasn't moved

#### Scenario: Over a comment card (`update_toast_shows_over_open_cards`)
- **WHEN** the update toast shows, and you then open a comment thread or a compose box that reaches the bottom right of the window
- **THEN** the toast is drawn over it, and its Reload button can be pressed

#### Scenario: Clicking it with a thread open (`click_on_the_update_toast_counts_as_outside`)
- **WHEN** a thread is pinned and you click the update toast's text
- **THEN** the thread closes, as for a click on any toast

#### Scenario: A dialog (`update_toast_returns_after_a_dialog`)
- **WHEN** a dialog over the whole page is opened and closed while the update toast shows, or is already open when the tab goes out of date and is then closed
- **THEN** the dialog's own buttons work while it is open, and once it closes the toast is in view and its button works

#### Scenario: Focus on its button (`update_toast_keeps_focus_when_a_card_opens`)
- **WHEN** focus is on Reload and a page preview opens under the pointer
- **THEN** focus stays on Reload, and once focus leaves the toast it is drawn over the preview

### Requirement: The Update Toast Leaves Controls Reachable
While the update toast shows, the page SHALL keep room for it at its foot, and a control you move focus to with the keyboard SHALL stop clear of it. It SHALL NOT make the page scroll as you type. In a narrow window it SHALL sit above the reply pill and a bottom sheet, and where there isn't room for that it SHALL still be wholly in the window. In a window 320 px wide it SHALL fit without sideways scrolling.

#### Scenario: The last control (`send_stays_clear_of_the_update_toast`)
- **WHEN** the update toast shows in a window 320, 375 or 1,000 px wide, scrolled to the end of a page
- **THEN** it covers neither Submit nor Send Message, and the page doesn't scroll sideways

#### Scenario: The pill and the sheet (`update_toast_clears_the_pill_and_the_sheet`)
- **WHEN** in a 375 px wide window a thread is open in the bottom sheet and the reply pill shows
- **THEN** the toast covers neither

#### Scenario: No room for all of them (`update_toast_stays_whole_in_a_small_window`)
- **WHEN** in a 320 by 568 px window the bottom sheet is at its full height, the reply pill shows, and the toast has its warning
- **THEN** the whole toast is in the window and its Reload button can be pressed

#### Scenario: Moving by keyboard (`tab_key_stops_clear_of_the_update_toast`)
- **WHEN** you Tab to a control that lies below the window's edge while the update toast shows
- **THEN** the page scrolls until the control is clear of the toast

#### Scenario: Typing (`typing_near_the_update_toast_never_scrolls`)
- **WHEN** you type in a text box at the foot of the window while the update toast shows
- **THEN** the page doesn't scroll

### Requirement: The Update Toast Warns of Loss
While anything was typed, or picked in the form, since the screen was opened, or anything sent isn't stored yet, the update toast SHALL add "Text you typed and haven't sent may be lost."

#### Scenario: Something typed (`update_toast_warns_about_typed_text`)
- **WHEN** you have typed in the message box of an out-of-date tab
- **THEN** the toast adds "Text you typed and haven't sent may be lost."

### Requirement: An Out-of-Date Tab Reloads on a Screen Change
When you go to another screen in an out-of-date tab, it SHALL reload by itself once the address has changed, unless something that outlasts the screen would be lost: an answer, message or comment still on its way or refused, Clear Closed Pages still deleting, or what the tab remembers of a page with an Ask of yours. A change to the search, filter or order of a list, and a link to the page already open, SHALL NOT count as going to another screen.

#### Scenario: Going to another screen (`out_of_date_tab_reloads_on_navigation`)
- **WHEN** you follow a link to a page in an out-of-date tab, then press Back
- **THEN** the page opens at its own address in the new web app, and Back returns to the screen you came from

#### Scenario: An answer on its way (`navigation_waits_for_the_outbox`)
- **WHEN** you go to another screen while an answer is still on its way
- **THEN** the tab isn't reloaded, the answer is sent, and the update toast still shows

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
- **THEN** it isn't reloaded, and shows the update toast

### Requirement: When a Background Reload Is Judged
Whether a background tab can reload SHALL be judged when it goes out of date, when it goes to the background, and each time the stream reopens. A tab in view SHALL NOT reload by itself except on a screen change.

#### Scenario: A tab in view (`tab_in_view_is_not_reloaded`)
- **WHEN** a tab in view with nothing left in it goes out of date and you stay on its screen
- **THEN** it shows the update toast and isn't reloaded

### Requirement: No Reload While the Service Is Away
A tab SHALL reload by itself only while its event stream is up, so an outage never swaps the app for the browser's error page.

#### Scenario: Service down (`no_reload_while_reconnecting`)
- **WHEN** an out-of-date tab shows Reconnecting…, and you go to another screen or put it in the background
- **THEN** it isn't reloaded while the service is away

### Requirement: No Reload Loop
A tab SHALL reload by itself at most once for the same new web app, so a shell that never matches can't make it reload again and again; the update toast still shows. With session storage unavailable it SHALL NOT reload by itself.

#### Scenario: Never a loop (`reloads_once_for_the_same_web_app`)
- **WHEN** a tab has reloaded by itself and the shell still names another script than the tab loaded
- **THEN** it isn't reloaded again by itself for that web app

## MODIFIED Requirements

### Requirement: Toast Lifetime
A toast for a page SHALL hide after 10 seconds, with the countdown paused while the pointer or focus is on it, and SHALL go away when its page stops waiting, except that a toast the pointer or focus is on SHALL stay until both have left. At most three toasts for pages SHALL show; a fourth SHALL replace the oldest toast that neither the pointer nor focus is on, and while every other toast is held the newer one SHALL show over the limit until a hold ends.

#### Scenario: Timer (`toast_timer_hides_after_ten_seconds_and_pauses_on_hover`)
- **WHEN** a toast shows, the pointer rests on it from 5 s to 20 s, then leaves
- **THEN** it is still shown at 20 s and hides 5 s after the pointer left

#### Scenario: Cap (`at_most_three_toasts`)
- **WHEN** four pages start waiting within a second
- **THEN** three toasts show, for the three newest by `updated_ms` and then id

### Requirement: A Click Outside Closes a Thread
A primary click or tap that begins and ends outside the comment surfaces, moving at most 4 px, SHALL close the pinned card, docked or in the sheet, and SHALL still do what it does on the page. It SHALL move no focus. A drag, a Shift-click, a press that began in a comment surface, a press from the keyboard, and one on the reply pill or in a dialog, or in a popover other than the toasts, SHALL NOT count, and a click on a highlight SHALL do only what highlights do.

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

### Requirement: The Sheet Keeps the Page Clear
While the bottom sheet shows, the reply pill and the toasts SHALL sit above it, and the page SHALL keep room at its foot and as scroll padding, so a control you focus or scroll to stops above it. The update toast MAY cover the sheet's top only in a window too short to hold both.

#### Scenario: Clear of the sheet (`sheet_keeps_the_pill_toasts_and_focus_clear`)
- **WHEN** in a 375 px wide window a thread is pinned in the sheet, a reply raises the pill, a toast shows, you Tab round the page, and you scroll to its end
- **THEN** the pill, the toast, every control focused outside the sheet, and Send Message sit above the sheet
