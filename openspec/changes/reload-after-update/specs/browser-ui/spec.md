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
A shell that names no script or style sheet of the app, or can't be read, SHALL NOT make a tab out of date. One that can't be read SHALL be asked for again after 1 s, doubling to 5 s.

#### Scenario: Nothing to compare (`a_shell_without_assets_is_ignored`)
- **WHEN** the shell read, or the tab's own page, names no script or style sheet of the app
- **THEN** the tab isn't out of date

#### Scenario: The shell can't be read (`a_failed_shell_read_is_tried_again`)
- **WHEN** reading the shell fails once and then works, and it names another script
- **THEN** the tab is out of date after the second read

### Requirement: An Out-of-Date Tab Says So
An out-of-date tab SHALL show, under the top bar on every screen, a bar that says "Agent Office was updated. Reload to use the new version." with a Reload button. The bar SHALL stay until the tab reloads, with nothing to dismiss it, and stay in view as the page scrolls. It SHALL NOT take focus or cover the page, and SHALL be announced once, politely. Reload SHALL load the same address again.

#### Scenario: It stays until you reload (`update_bar_stays_until_reload`)
- **WHEN** a visible tab goes out of date, the page is scrolled and an agent publishes a new version of it
- **THEN** the bar is still in view, and pressing Reload loads the same address with the new web app and no bar

#### Scenario: Focus and typing are left alone (`update_bar_leaves_focus_and_text`)
- **WHEN** the tab goes out of date while you type in the message box
- **THEN** focus, the caret and the text stay as they were, and the tab isn't reloaded

### Requirement: The Update Bar Warns of Loss and Fits
While something typed or picked since the screen was opened, or anything sent and not yet stored, may be lost, the bar SHALL add "Anything you typed and haven't sent will be lost." In a window 320 px wide the bar SHALL fit without sideways scrolling.

#### Scenario: Something typed (`update_bar_warns_about_typed_text`)
- **WHEN** you have typed in the message box of an out-of-date tab
- **THEN** the bar says that anything typed and not sent will be lost

#### Scenario: Narrow window (`update_bar_fits_320`)
- **WHEN** the bar shows in a window 320 px wide
- **THEN** its words and button are in view and the page doesn't scroll sideways

### Requirement: An Out-of-Date Tab Reloads on a Screen Change
When you go to another screen in an out-of-date tab, it SHALL reload by itself once the address has changed, unless an answer, message or comment is still on its way or was refused, or an answer to an Ask of yours is unread.

#### Scenario: Going to another screen (`out_of_date_tab_reloads_on_navigation`)
- **WHEN** you follow a link to a page in an out-of-date tab, then press Back
- **THEN** the page opens at its own address in the new web app, and Back returns to the screen you came from

#### Scenario: An answer on its way (`navigation_waits_for_the_outbox`)
- **WHEN** you go to another screen while an answer is still on its way
- **THEN** the tab isn't reloaded, the answer is sent, and the bar still shows

### Requirement: An Out-of-Date Tab Reloads in the Background
An out-of-date tab in the background SHALL reload by itself when nothing is left in it: nothing typed or picked since the screen was opened, no dialog open, the page not scrolled, nothing still on its way or refused, and no reply you haven't seen. It SHALL do so whether it went out of date there or went there later. A tab in view SHALL NOT reload by itself except on a screen change.

#### Scenario: In the background (`background_tab_reloads_itself`)
- **WHEN** a tab you have left nothing in goes out of date in the background, or goes there once out of date
- **THEN** it reloads at the same address

#### Scenario: Something is left in it (`background_tab_with_work_waits`)
- **WHEN** a tab with a half-written message, a pick, an open dialog, a scrolled page, an unseen reply, or an answer on its way is out of date in the background
- **THEN** it isn't reloaded, and shows the bar

### Requirement: No Reload Loop
A tab SHALL reload by itself at most once for the same new web app, so a shell that never matches can't make it reload again and again; the bar still shows. With session storage unavailable it SHALL NOT reload by itself.

#### Scenario: Never a loop (`reloads_once_for_the_same_web_app`)
- **WHEN** a tab has reloaded by itself and the shell still names another script than the tab loaded
- **THEN** it isn't reloaded again by itself for that web app
