# Spec Delta: Browser UI

## ADDED Requirements

### Requirement: Nothing an Agent Does Moves the Screen
No event, toast, indicator or list change SHALL change the route, move keyboard focus, scroll the view, or open a dialog or finder. Only the person's own input MAY do those things. The one exception is the page you are on being deleted or closed by its agent: the existing deleted notice or disabled controls apply, and focus stays where the browser leaves it, never moved by the UI to another page or control.

#### Scenario: Live changes while typing (`live_changes_never_move_focus_or_route`)
- **WHEN** you are typing in a page's message box, and meanwhile another session publishes a page that starts waiting, this page's session changes its turn, another page is pinned in a second tab, and a third page is deleted
- **THEN** the URL, the focused element, the caret position and the scroll position are unchanged, and the typed text is intact

### Requirement: Page List Rows
Each row in the page list and in Waiting on You SHALL show the page's title as a link, its type, Waiting when it is in `waiting` or else Closed when it is closed, the owner's label, the agent indicator, its age from `updated_ms`, and Pinned when it is pinned. Each row SHALL have Pin (or Unpin) and Delete buttons, always visible and named with the page's title. Rows SHALL be one line high, with long titles cut short on screen and given in full to assistive technology.

#### Scenario: Row content (`list_row_shows_state_owner_and_age`)
- **WHEN** a waiting options page from a session in folder `/u/repos/alpha` changed 5 minutes ago, and a closed plan page, are listed
- **THEN** the first row shows Waiting, `alpha` and "5 min ago", and the second shows Closed

#### Scenario: Ages (`age_text_steps_from_just_now_to_date`)
- **WHEN** ages of 30 s, 5 min, 3 h, 2 days and 20 days are formatted
- **THEN** they read "just now", "5 min ago", "3 h ago", "2 d ago" and the date as m/d/yyyy

### Requirement: Search, Sort and Filter
The page list SHALL have a search box, a filter (All, Waiting, Open, Closed) and a sort (Recently Changed, which is the default, Newest, Oldest, A to Z), kept in the URL query as `q`, `show` and `sort` so they survive reload and the back button. Search SHALL match a page when every word typed appears in its title, id or owner label, ignoring case and accents. Pinned pages SHALL come first in every sort and filter. With no match, the list SHALL say so and offer to clear the search.

#### Scenario: Matching (`match_needs_every_word_ignoring_case_and_accents`)
- **WHEN** "Café plan" is matched against a page titled "Plan: cafe menu", one titled "Plan" and one whose label is "cafe-tools" titled "Plan"
- **THEN** the first and third match and the second doesn't

#### Scenario: URL keeps them (`list_filter_sort_and_search_follow_url`)
- **WHEN** you pick Closed and A to Z and search "plan", reload, then go back
- **THEN** after the reload the same pages show in the same order with the controls set, and back shows Closed with Recently Changed and no search

#### Scenario: Pinned first (`pinned_pages_sort_first`)
- **WHEN** a pinned page is the oldest and the sort is Newest
- **THEN** it is the first row

#### Scenario: No match (`search_with_no_match_offers_clear`)
- **WHEN** you search for a word no page has
- **THEN** the list says no pages match and Clear Search brings every page back

### Requirement: Command-K Finder
Command-K or Ctrl-K SHALL open a finder dialog from any screen, with focus in its search field. It SHALL list matching pages (with the search rule above), Waiting pages first, then by last change, at most 50, each with its owner label and age. Up and Down SHALL move the highlight, Enter SHALL open the highlighted page, and Escape SHALL close the finder and return focus to where it was.

#### Scenario: Open a page from the keyboard (`finder_opens_page_from_keyboard`)
- **WHEN** you press Control-K, type part of a title, press Down and Enter
- **THEN** the second matching page opens

#### Scenario: Escape (`finder_escape_returns_focus`)
- **WHEN** focus is on a draft's text box, you open the finder and press Escape
- **THEN** the finder is gone and focus is back on that text box with its text unchanged

### Requirement: Finder Highlight Follows the Page
While the finder is open, live changes SHALL keep the highlight on the same page by id, and SHALL NOT reorder the results while the pointer is over them; if the highlighted page goes away, the highlight SHALL move to the first row.

#### Scenario: Highlight survives live changes (`finder_keeps_highlight_when_list_changes`)
- **WHEN** the finder highlights a page, the pointer rests over the results, and an agent publishes a new waiting page that sorts above it
- **THEN** the highlight stays on the same page and the results' order doesn't change while the pointer stays

### Requirement: Pin From the List
A row's Pin and Unpin buttons SHALL send `PUT /api/pages/{id}/pin`, and every open tab SHALL follow the change live.

#### Scenario: Pin in one tab (`pin_from_row_moves_page_first_in_every_tab`)
- **WHEN** you pin the third row in one tab while a second tab shows the list
- **THEN** in both tabs that page is first and shows Pinned, without a reload

### Requirement: Delete From the List
A row's Delete button SHALL open the same confirm step as the page header, for that page, with its counts following live, and on success SHALL stay on the list and return focus to the list.

#### Scenario: Delete a row (`delete_from_row_uses_confirm_step_and_stays_on_list`)
- **WHEN** you press Delete on a row whose page has one Held message and confirm
- **THEN** the confirm step named one undelivered item, the page is gone from the list in every tab, and the URL is still the list

### Requirement: Clear Closed Pages
The page list SHALL have a Clear Closed Pages button, enabled while any closed, unpinned page is listed. It SHALL open a confirm step listing by title the pages it will delete (closed, unpinned, with no Held or Claimed answers) and, separately and linked, the closed, unpinned pages it will keep because an answer hasn't reached their session. Both lists SHALL stay as they were when the step opened.

#### Scenario: Only safe pages go (`clear_closed_removes_only_closed_unpinned_delivered_pages`)
- **WHEN** the list holds a closed page, a closed pinned page, a closed page with a Held answer, and an open page, and you clear closed pages and confirm
- **THEN** the confirm step listed only the first and named the third as kept, and afterwards only the first is gone

### Requirement: Sending a Clear
Confirming a clear SHALL delete the pages listed, one request each with `held_shown: 0`, except any that the latest listing shows reopened, republished or pinned since the step opened, which SHALL be kept. It SHALL then say how many were deleted and name any that were kept or refused, with the reason. A page already gone SHALL count as deleted.

#### Scenario: A new answer refuses one (`clear_closed_reports_page_refused_after_new_answer`)
- **WHEN** the confirm step lists two closed pages and a message is submitted to one of them over the socket before you confirm
- **THEN** the other is deleted, the result names the first as not deleted because an answer hasn't reached its session, and it is still listed

#### Scenario: The step holds still and keeps changed pages (`clear_closed_list_holds_and_keeps_changed_pages`)
- **WHEN** the confirm step lists two closed pages, then an agent republishes one of them and closes a third page, and you confirm
- **THEN** the step still listed the same two pages, only the unchanged one is deleted, and the result names the republished one as not deleted because it changed after the step opened

### Requirement: The List Holds Still Under the Pointer
While the pointer or keyboard focus is inside a page list (on the list view or in Waiting on You), changes from listing reads SHALL NOT add, remove or reorder its rows. The UI SHALL update shown rows in place, grey out rows whose page was deleted so that they can't be used (inert once focus is outside them, so focus never moves), and show inside the list, in space kept for it, how many changes are waiting with a Show Now button.

#### Scenario: Order held (`list_holds_order_while_pointer_inside`)
- **WHEN** the pointer rests on the second row and an agent publishes a new page
- **THEN** the rows don't move and "1 change waiting" shows, and moving the pointer out of the list puts the new page at the top

#### Scenario: Deleted row greyed (`deleted_row_greys_in_place_while_held`)
- **WHEN** the pointer rests on the list and another row's page is deleted
- **THEN** that row stays in place, greyed and not clickable, until the pointer leaves

#### Scenario: Focus stays on a deleted row (`deleted_row_keeps_keyboard_focus_while_held`)
- **WHEN** keyboard focus is on a row's Pin button, the pointer is outside the list, and an agent deletes that row's page
- **THEN** focus stays on that button, the row stays in place greyed, its buttons do nothing, and once focus moves on the row is inert and the list still holds

### Requirement: What Releases the Hold
Search, filter and sort changes SHALL apply at once. Leaving the list with pointer and focus, pressing Show Now, or the first listing that shows a pin or delete you made from that list SHALL apply every waiting change. If focus was inside the list, it SHALL stay on the same control of the same row when that page is still listed, else go to the list; otherwise the release SHALL NOT touch focus.

#### Scenario: Own actions apply (`own_pin_and_search_apply_while_held`)
- **WHEN** the pointer rests on the list, an agent publishes a new page, and you pin the third row
- **THEN** the pinned page moves first, the new page appears, focus is on that row's Unpin, and typing in the search box filters the rows at once; and when you then type in the search box with the pointer back on the list, moving the pointer away keeps focus in the search box

### Requirement: Toast When a Page Starts Waiting
When a page enters `waiting` in a listing read that follows an earlier one in the same tab, the UI SHALL show a toast naming it, with Open and Dismiss, at the bottom right of the window, in a polite live region. It SHALL NOT toast for pages already waiting at the tab's first read, nor for the page the tab shows.

#### Scenario: Toast without moving focus (`toast_appears_when_page_starts_waiting_without_moving_focus`)
- **WHEN** you are typing in a message box on page A and an agent publishes question page B
- **THEN** a toast names B, focus stays in the message box, and pressing the toast's Open goes to B

#### Scenario: No toast for these (`no_toast_for_open_page_or_pages_waiting_at_load`)
- **WHEN** a tab loads while page C is waiting, and then the page the tab shows is republished and starts waiting
- **THEN** no toast shows for either

### Requirement: Toast Lifetime
A toast SHALL hide after 10 seconds, with the countdown paused while the pointer or focus is on it, and SHALL go away when its page stops waiting, except that a toast the pointer or focus is on SHALL stay until both have left. At most three toasts SHALL show; a fourth SHALL replace the oldest toast that neither the pointer nor focus is on, and while every other toast is held the newer one SHALL show over the limit until a hold ends.

#### Scenario: Timer (`toast_timer_hides_after_ten_seconds_and_pauses_on_hover`)
- **WHEN** a toast shows, the pointer rests on it from 5 s to 20 s, then leaves
- **THEN** it is still shown at 20 s and hides 5 s after the pointer left

#### Scenario: Cap (`at_most_three_toasts`)
- **WHEN** four pages start waiting within a second
- **THEN** three toasts show, for the three newest by `updated_ms` and then id

### Requirement: Agent Indicator
The page header and each list row SHALL show the owning session's state, live: Running Unattended while it has an open run, else Working while its turn is busy, else Idle, as a dot with its word. A busy turn SHALL read Idle once more than 30 minutes have passed since `last_hook_ms`, without a new event; the UI SHALL set one shared timer for the earliest such moment rather than poll.

#### Scenario: Follows the turn (`agent_indicator_follows_turn_live`)
- **WHEN** a page is open and listed in a second tab, and its session sends `user_prompt_submit` and then `stop_idle`
- **THEN** both tabs show Working and then Idle, without a reload

#### Scenario: Stale busy turn (`busy_turn_reads_idle_after_30_minutes_without_event`)
- **WHEN** the indicator is shown for a busy turn whose last hook was 29 minutes ago, and 2 minutes pass with no event
- **THEN** it reads Working and then Idle

### Requirement: Made-By Line and Message Button
The page header SHALL show a line with the owner's label, the agent indicator and the page's age ("changed 4 min ago"), and a Message button that scrolls to the page's message box and focuses it.

#### Scenario: Made-by line (`page_header_shows_made_by_line`)
- **WHEN** a page from a session in folder `/u/repos/alpha`, patched a minute ago, is opened
- **THEN** the header shows `alpha`, the indicator and "changed 1 min ago"

#### Scenario: Message button (`message_button_focuses_message_box`)
- **WHEN** you press Message on a long plan page
- **THEN** the message box is in view and focused

### Requirement: Try Again on Read Errors
When a page can't be read for any reason but `not_found`, the page view SHALL show the error code and a Try Again button that reads the page again.

#### Scenario: Try again (`read_error_shows_try_again_that_reads_again`)
- **WHEN** the browser clock is frozen, the page read fails with a 500 that the test injects, the view shows the error and Try Again, and the test then lets reads through and presses Try Again
- **THEN** a read is sent by the press and the page shows, though the tracker's own retry timer never fired

### Requirement: Accessibility Check
The end-to-end suite SHALL check the page list with rows, a page view, the finder, the delete confirm step, the Clear Closed confirm step and a toast with axe, in light and in dark, and fail on any finding of serious or critical impact. Every control SHALL be reachable and usable from the keyboard with a visible focus mark, and icon-like controls SHALL have names.

#### Scenario: Axe (`a11y_no_serious_violations_light_and_dark`)
- **WHEN** each of those screens is checked in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Keyboard (`row_actions_and_finder_work_from_keyboard`)
- **WHEN** you Tab to a row's Pin, press Enter, Tab to its Delete, press Enter and then Escape
- **THEN** the page is pinned, the confirm step opened and closed, focus is back on Delete, and every focused control showed a focus mark
