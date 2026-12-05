## MODIFIED Requirements

### Requirement: Nothing an Agent Does Moves the Screen
No event, toast, indicator, list change, store read or page card update SHALL change the route, move keyboard focus, scroll the view, or open a dialog, finder or page card. Only the person's own input MAY do those things. The one exception is the page you are on being deleted or closed by its agent: the existing deleted notice or disabled controls apply, and focus stays where the browser leaves it, never moved by the UI to another page or control.

#### Scenario: Live changes while typing (`live_changes_never_move_focus_or_route`)
- **WHEN** you are typing in a page's message box, and meanwhile another session publishes a page that starts waiting, this page's session changes its turn, another page is pinned in a second tab, and a third page is deleted
- **THEN** the URL, the focused element, the caret position and the scroll position are unchanged, and the typed text is intact

#### Scenario: No event opens a dialog or card (`no_event_opens_a_dialog`)
- **WHEN** the list is open and another session publishes a waiting page, a page is deleted, and one is pinned in a second tab
- **THEN** no dialog, finder or page card opens and focus is unchanged

### Requirement: Page List Rows
Each row in the page list and in Waiting on You SHALL show the page's type as a named icon, its title as a link, the owner's label, Waiting when it is in `waiting` or else Closed when it is closed, the agent indicator as a named icon, its age from `updated_ms`, one Pin toggle whose pressed state says whether the page is pinned, and a Delete icon button, the buttons always visible and named with the page's title. Long titles SHALL be cut short on screen and given in full to assistive technology.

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

### Requirement: Delete Control and Confirm Step
Every page view SHALL have a Delete control in its header. Choosing it SHALL open a modal confirm dialog that says the delete can't be undone and gives the number of answers, messages and comments not yet delivered (Held), which will be discarded. On a work page it SHALL also say that other sessions write rows there. While any answer of the page is Claimed, it SHALL say one is being delivered and keep Delete disabled.

#### Scenario: Work page warning (`delete_work_page_confirm_names_shared_rows`)
- **WHEN** you choose Delete on a work page
- **THEN** the confirm dialog says other sessions write rows on this page

#### Scenario: Delivery in progress (`delete_disabled_while_answer_claimed`)
- **WHEN** you choose Delete on a page with a Claimed answer, and the answer is then acked
- **THEN** Delete is disabled with the "being delivered" line, and becomes enabled once the page shows the answer taken

### Requirement: Delete From the List
A row's Delete button SHALL open the same modal confirm dialog as the page header, for that page, with its counts following live, and on success SHALL stay on the list and put focus on the list view's main heading.

#### Scenario: Delete a row (`delete_from_row_uses_confirm_step_and_stays_on_list`)
- **WHEN** you press Delete on a row whose page has one Held message and confirm
- **THEN** the confirm dialog named one undelivered item, the page is gone from the list in every tab, and the URL is still the list

### Requirement: Clear Closed Pages
The page list SHALL have a Clear Closed Pages button, enabled while any closed, unpinned page is listed. It SHALL open a modal confirm dialog listing by title the pages it will delete (closed, unpinned, with no Held or Claimed answers) and, separately and linked, the closed, unpinned pages it will keep because an answer hasn't reached their session. Both lists SHALL stay as they were when the dialog opened.

#### Scenario: Only safe pages go (`clear_closed_removes_only_closed_unpinned_delivered_pages`)
- **WHEN** the list holds a closed page, a closed pinned page, a closed page with a Held answer, and an open page, and you clear closed pages and confirm
- **THEN** the confirm dialog listed only the first and named the third as kept, and afterwards only the first is gone

### Requirement: Run Banner and Stop
While the page's owner session has an open run, the page SHALL show "Running unattended since <time>" and a Stop button. Stop SHALL ask for confirmation in a modal dialog ("Stop this run? The answers it started with, and any still waiting for this session, are set aside.") and then show "Stopped. <n> answers set aside." ("answer" when <n> is 1). Once a Stop lands, that run's banner SHALL not show again, after a reload or in another tab too. The banner SHALL appear and disappear live.

#### Scenario: Stop from the page (`run_banner_stop_ends_run`)
- **WHEN** a fake `claude` run is open for the page's session and you press Stop, then Stop Run
- **THEN** the result line shows, the banner disappears, and the run's answers show as set aside

#### Scenario: Modal stop (`stop_confirm_is_modal`)
- **WHEN** you press Stop
- **THEN** the confirmation is a modal dialog with a backdrop and focus on Cancel

### Requirement: Command-K Finder
Command-K or Ctrl-K SHALL open a finder dialog from any screen, with focus in its search field. It SHALL list matching pages (with the search rule above), Waiting pages first, then by last change, at most 50, each with its type icon, owner label and age. Up and Down SHALL move the highlight, Enter SHALL open the highlighted page, and Escape SHALL close the finder and return focus to where it was.

#### Scenario: Open a page from the keyboard (`finder_opens_page_from_keyboard`)
- **WHEN** you press Control-K, type part of a title, press Down and Enter
- **THEN** the second matching page opens

#### Scenario: Escape (`finder_escape_returns_focus`)
- **WHEN** focus is on a draft's text box, you open the finder and press Escape
- **THEN** the finder is gone and focus is back on that text box with its text unchanged

### Requirement: Accessibility Check
The end-to-end suite SHALL check the page list table with rows, its loading skeleton, a page view, the finder with its preview pane, each modal confirm dialog, an open page card with its preview, a tooltip and a toast with axe, in light and in dark, and fail on any finding of serious or critical impact. Every control SHALL be reachable and usable from the keyboard with a visible focus mark, and icon-only controls and cells SHALL have names.

#### Scenario: Axe (`a11y_no_serious_violations_light_and_dark`)
- **WHEN** each of those screens is checked in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Keyboard (`row_actions_and_finder_work_from_keyboard`)
- **WHEN** you Tab to a row's title and wait, press Escape, Tab to its Pin, press Enter, Tab to its Delete, press Enter and then Escape
- **THEN** the page card opened and closed with focus back on the title, the page is pinned, the confirm dialog opened and closed, focus is back on Delete, and every focused control showed a focus mark

### Requirement: Agent Indicator
The page header and each list row SHALL show the owning session's state, live: Running Unattended while it has an open run, else Working while its turn is busy, else Idle. The header SHALL show a dot with its word; a row SHALL show a dot named "Agent working", "Running unattended" or "Agent idle", with that name as its tooltip. A busy turn SHALL read Idle 30 minutes after `last_hook_ms` with no new event, from one shared timer, never by polling.

#### Scenario: Follows the turn (`agent_indicator_follows_turn_live`)
- **WHEN** a page is open and listed in a second tab, and its session sends `user_prompt_submit` and then `stop_idle`
- **THEN** both tabs show Working and then Idle, without a reload (the header by its word, the row by its agent cell's name)

#### Scenario: Stale busy turn (`busy_turn_reads_idle_after_30_minutes_without_event`)
- **WHEN** the indicator is shown for a busy turn whose last hook was 29 minutes ago, and 2 minutes pass with no event
- **THEN** it reads Working and then Idle

### Requirement: Pin From the List
A row's Pin toggle SHALL send `PUT /api/pages/{id}/pin`, and every open tab SHALL follow the change live. The toggle SHALL keep the name "Pin <title>" and say whether the page is pinned by its pressed state.

#### Scenario: Pin in one tab (`pin_from_row_moves_page_first_in_every_tab`)
- **WHEN** you pin the third row in one tab while a second tab shows the list
- **THEN** in both tabs that page is first and its Pin toggle is pressed, without a reload

## ADDED Requirements

### Requirement: List Table Layout
The page list and Waiting on You SHALL be tables with a heading row (Page, Repo, State, Agent, Age) and one shared column template, so every field sits in the same column on every row whatever its length. Rows SHALL be one line high; every second row SHALL be striped and Waiting rows SHALL carry an edge in the waiting colour.

#### Scenario: Fixed columns (`list_is_a_table_with_fixed_columns`)
- **WHEN** three rows with titles of 5, 40 and 120 characters and repos of different lengths are listed
- **THEN** the list is a table with the five headings, and each column starts at the same position on every row

#### Scenario: Stripes and edge (`rows_are_striped_and_waiting_rows_have_an_edge`)
- **WHEN** the list shows a waiting row and a closed row
- **THEN** the second row has the stripe background and the waiting row has the waiting-colour edge

### Requirement: Finder Preview Pane
Beside its results, the finder SHALL show the highlighted page's card once the highlight has rested 120 ms, so holding an arrow key does not read every page it passes.

#### Scenario: Preview pane (`finder_shows_preview_of_highlight`)
- **WHEN** the finder is open and you hold Down across 10 rows, then rest
- **THEN** the pane shows the highlighted page's card, and at most 2 preview requests were sent

### Requirement: Modal Confirm Dialogs
Every confirm step (page Delete, row Delete, Clear Closed, Stop) SHALL be a modal dialog with a backdrop: the rest of the page inert, focus on Cancel when it opens, Tab kept inside, Escape and Cancel closing it, a click on the backdrop doing nothing, and on close focus returned to the control that opened it, or, after a successful row delete, to that list view's main heading; a finished clear keeps focusing its result. A confirm dialog SHALL open only from the person's own click or key press.

#### Scenario: Modal with backdrop (`delete_confirm_is_modal_with_backdrop`)
- **WHEN** you press Delete in a page header
- **THEN** a modal dialog with a backdrop opens with focus on Cancel and the page behind it inert

#### Scenario: Stop stays open when the run ends (`stop_confirm_says_when_the_run_ends_under_it`)
- **WHEN** the Stop dialog is open and the run ends by itself
- **THEN** the dialog stays open, says the run has already ended, offers only Close, and focus moves to the page's heading only after you close it

#### Scenario: Delete stays open when the page is replaced (`delete_confirm_says_when_the_page_is_replaced`)
- **WHEN** the page Delete dialog is open and the page is republished under the same id
- **THEN** the dialog stays open, says the page was replaced, offers only Close, and does not move focus

#### Scenario: Focus kept and returned (`confirm_traps_focus_and_returns_it`)
- **WHEN** you Tab past the dialog's last control, then press Escape
- **THEN** focus wraps to its first control, and after Escape it is back on the Delete that opened it

#### Scenario: Backdrop does nothing (`backdrop_click_keeps_confirm_open`)
- **WHEN** you click the backdrop of an open confirm dialog
- **THEN** it stays open

### Requirement: Turn On Waiting Modal
While a Turn On request for unattended reopen waits on the native Mac dialog, the browser SHALL show a modal saying to confirm in the dialog on the Mac. It SHALL close when the request returns, and its Close SHALL dismiss only the browser modal; the Mac dialog still decides.

#### Scenario: Points to the Mac (`turn_on_shows_waiting_modal_while_mac_dialog_is_up`)
- **WHEN** you press Turn On and the service holds the request for the native dialog
- **THEN** a modal says to confirm on the Mac, and it closes when the request returns

### Requirement: Page Card Opens Only From the Person
A page card SHALL open beside a row only when the pointer rests 500 ms on the row (not on its buttons), when its title keeps keyboard focus for 500 ms, or when the person clicks its type, state or agent cell, which keeps the card open until closed. At most one card SHALL be open.

#### Scenario: Rest opens it (`card_opens_after_rest_on_row_and_closes_on_leave`)
- **WHEN** the pointer rests on a row for 500 ms
- **THEN** the card opens beside it

#### Scenario: Focus and Escape (`card_opens_on_title_focus_and_escape_returns_focus`)
- **WHEN** a row's title has focus for 500 ms and you press Escape
- **THEN** the card opened and closed and focus is on the title

#### Scenario: Click keeps it (`click_on_type_icon_pins_card_until_closed`)
- **WHEN** you click a row's type icon and move the pointer away
- **THEN** the card stays open until you press Escape or its close button

### Requirement: Page Card Closes
An open page card SHALL close when the pointer has left the row and the card for 250 ms (unless kept open by a click), when focus leaves both, on Escape (returning focus to the title link when focus was in the card), on a click outside, and when the list scrolls.

#### Scenario: Leave closes it (`card_opens_after_rest_on_row_and_closes_on_leave`)
- **WHEN** a card opened by rest is open and the pointer leaves the row and the card
- **THEN** the card closes 250 ms later

### Requirement: Page Card Content
A page card SHALL show the page's type, title, state, owner label, agent state and last activity, age, undelivered answers, whether it is pinned, and a live preview. Its content SHALL follow live changes; if the page is deleted it SHALL say so.

#### Scenario: What it says (`card_shows_state_owner_agent_and_undelivered`)
- **WHEN** a waiting page with two Held answers, owned by a working session labelled `alpha`, opens its card
- **THEN** the card shows Waiting, `alpha`, the working state with its last hook, and "2 answers not yet delivered"

#### Scenario: Live and deleted (`card_says_deleted_when_page_goes`)
- **WHEN** the card is open and the page's agent deletes the page
- **THEN** the card says "This page was deleted" and focus did not move

### Requirement: Live Preview
A page card SHALL show the page drawn by the same components as the page view, at half size, inside a frame that is inert and hidden from assistive technology, with no answers and no staging. While the preview loads the frame SHALL show a skeleton; if the read fails it SHALL say "Preview unavailable".

#### Scenario: Inert drawing (`card_preview_draws_the_page_inert_and_hidden`)
- **WHEN** an options page's card opens
- **THEN** the preview frame holds the page's question text, is `inert` and `aria-hidden`, and nothing in it is in the tab order

### Requirement: Previews Stay Apart From the Page
Element ids inside a preview SHALL never repeat an id on the page behind it. Reports SHALL be drawn through the report sanitiser into their own shadow root, without touching the document's comment highlights, the outbox or selection handling.

#### Scenario: No duplicate ids (`no_duplicate_ids_with_preview_over_page`)
- **WHEN** the finder shows the preview of an options page over the page view of another options page
- **THEN** no element id appears twice in the document

#### Scenario: Reports stay sanitised (`report_preview_is_sanitised`)
- **WHEN** a report holding `<script>`, an `onerror` image and a `javascript:` link is previewed
- **THEN** nothing runs and the link is not followed

#### Scenario: Open report keeps its highlights (`report_preview_keeps_open_report_highlights`)
- **WHEN** a report with a comment is open and the finder pane previews another report
- **THEN** the open report's comment highlight ranges are unchanged

### Requirement: Shared Page Store
Previews SHALL read through one page store provided to components. It SHALL batch the ids asked for within 16 ms (or 50 ids) into one `POST /api/page-previews`, fetch each id at most once at a time, re-read watched entries when a newer event names their page or owner session, when the stream reopens or a `resync` arrives, drop stale unwatched entries, keep unwatched entries at most 60 s and at most 100 entries, and retry network errors after 1 s doubling to 5 s.

#### Scenario: Previews use the batch route (`previews_read_only_through_the_batch_route`)
- **WHEN** a page card and the finder pane each show a preview
- **THEN** the reads went to `POST /api/page-previews` and none to `GET /api/pages/{id}`

#### Scenario: Resync (`store_rereads_watched_and_drops_unwatched_on_resync`)
- **WHEN** a `resync` event arrives while two entries are watched and one is not
- **THEN** one request re-reads the two and the unwatched entry is dropped

#### Scenario: Batching (`store_batches_ids_asked_within_one_window`)
- **WHEN** three components watch three ids within 16 ms
- **THEN** one request carries all three

#### Scenario: Catch-up (`store_rereads_watched_entries_on_relevant_events_only`)
- **WHEN** events arrive for a watched page, an unwatched page, and an older `seq` of the watched page
- **THEN** only the watched page is read again, once

### Requirement: Loading States
Until its data arrives, each view SHALL show a skeleton of its layout instead of a word: the list its heading row and six striped skeleton rows with a "Loading pages" status for assistive technology, the page view its header and three card blocks, the finder five rows, the page card its preview frame, and Settings one line.

#### Scenario: List skeleton (`list_shows_skeleton_until_first_listing`)
- **WHEN** the first listing is delayed
- **THEN** skeleton rows and the "Loading pages" status show, then the real rows replace them
