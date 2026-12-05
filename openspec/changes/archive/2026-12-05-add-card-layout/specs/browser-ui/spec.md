## ADDED Requirements

### Requirement: Layout Switch
The page list and Waiting on You SHALL each have a Layout control, a group of two toggle buttons named "List" and "Cards" whose pressed state shows the layout in use, at the right end of the toolbar. The choice SHALL be kept in this browser and used by both views and by every later visit; with no choice kept, the layout SHALL be List. Switching SHALL keep the search, filter and sort, leave focus on the button pressed, and not scroll the view.

#### Scenario: Switch and remember (`layout_switch_shows_cards_and_is_remembered`)
- **WHEN** you press Cards on the page list, reload, open Waiting on You, and open the list in a new tab of the same browser
- **THEN** each shows the card grid with Cards pressed, and the search, filter and sort you had are unchanged

#### Scenario: First visit (`layout_defaults_to_list_on_first_visit`)
- **WHEN** a browser with no kept choice opens the page list
- **THEN** it shows the table with List pressed

#### Scenario: Unknown value (`layout_reads_unknown_value_as_list`)
- **WHEN** the kept value is anything other than `cards`
- **THEN** the layout is List

### Requirement: Card Grid
In the Cards layout each section SHALL be a list of cards, three across at the full main column. Each card SHALL show the page's live preview, its title as a link, a line with its owner label and age, and a line with its type and agent as named icons, Waiting or Closed, and always-visible Pin and Delete buttons named with the page's title, each field in a fixed position. A card SHALL say how many answers are undelivered when there are any.

#### Scenario: Card content (`card_shows_row_fields_and_undelivered_line`)
- **WHEN** a waiting options page from a session in folder `/u/repos/alpha` with two Held answers, changed 5 minutes ago, is shown as a card
- **THEN** the card shows its preview, its title, the "Options page" icon, `alpha`, Waiting, the agent icon, "5 min ago", Pin and Delete named with its title, and "2 answers not yet delivered"

#### Scenario: Three across (`card_grid_is_three_across_with_aligned_fields`)
- **WHEN** six pages are shown as cards in a 1280 px wide window
- **THEN** the cards sit three to a row, the owner label shows whole on each, and each card's state, agent, Pin and Delete start at the same offset from the card's left edge

#### Scenario: Loading (`card_grid_shows_skeleton_until_first_listing`)
- **WHEN** the Cards layout is chosen and the first listing is slow
- **THEN** skeleton cards and the "Loading pages" status show, then the cards

### Requirement: Card Actions
A card's Pin, Delete and the Delete confirm step SHALL work as they do from a row, a click on its preview or title SHALL open the page, and no page card SHALL open over the grid.

#### Scenario: Pin and Delete (`card_pin_and_delete_work_like_rows`)
- **WHEN** you press a card's Pin, then its Delete and confirm
- **THEN** the card's Pin is pressed and the page moves first, the confirm dialog was modal with focus on Cancel, and after the delete the card is gone and focus is on the view's heading

#### Scenario: Preview opens the page (`card_click_on_preview_opens_page`)
- **WHEN** you click a card's preview
- **THEN** the page view of that page opens

#### Scenario: No page card (`no_page_card_opens_in_the_grid`)
- **WHEN** the pointer rests on a card for 1 s, its title keeps focus for 1 s, and you click its type icon
- **THEN** no page card opens

### Requirement: Card Previews Live and Drawn Near the Screen
In the Cards layout the UI SHALL keep the preview data of every page the grid shows current with live changes, and SHALL draw a card's preview only while the card is within one screen of the visible part of the window; a card further away SHALL show a still placeholder and draw its preview, from current data, when it comes near. Previews SHALL be read only through the batch preview route, many pages per request.

#### Scenario: Batched reads (`grid_reads_every_listed_preview_in_batches`)
- **WHEN** sixty pages are listed and you switch to Cards
- **THEN** the UI reads their previews in at most two `POST /api/page-previews` requests and sends no `GET /api/pages/{id}`

#### Scenario: Window (`grid_draws_previews_only_near_the_screen`)
- **WHEN** sixty pages are shown as cards in a 1280 × 800 window scrolled to the top
- **THEN** cards more than one screen below the window show the placeholder and no preview, and scrolling to them draws their previews with no new request

#### Scenario: Live off screen (`offscreen_preview_data_stays_live`)
- **WHEN** the grid is sorted Newest and an agent changes a page whose card is far below the window, and you then scroll to it
- **THEN** its preview shows the change at once, read once when the change came and not again on scroll

#### Scenario: List lets go (`switching_to_list_releases_every_preview_watch`)
- **WHEN** you switch from Cards to List and an agent then changes a listed page
- **THEN** no `POST /api/page-previews` request is made for it

### Requirement: Card Grid Holds Only While Keyboard Focus Is Inside
In Cards a listing read SHALL apply to the grid at once unless keyboard focus (shown as from the keyboard) is inside it or a confirm opened from it is open; the pointer and a mouse click's focus SHALL NOT hold it. While held, the grid SHALL hold as the table does: no card appears, vanishes or moves, and a deleted page's card greys in place. Applying a listing SHALL NOT scroll the view or open anything, and SHALL move focus only to put back focus it dropped (same control, else the grid).

#### Scenario: Pointer does not hold (`grid_applies_changes_under_a_still_pointer`)
- **WHEN** the pointer rests on the second card, focus is outside the grid, and an agent publishes a new page
- **THEN** the new page's card appears first, the others slide one place on, no "change waiting" shows, focus is unchanged and the UI made no scroll call

#### Scenario: Click focus does not hold (`grid_click_focus_does_not_hold`)
- **WHEN** you click a card's Pin with the mouse, then an agent publishes a new page
- **THEN** the new page's card appears first with no "change waiting"

#### Scenario: Keyboard focus holds (`grid_holds_while_focus_inside`)
- **WHEN** keyboard focus is on a card's Pin and an agent publishes a new page and deletes another shown page, then you press Show Now
- **THEN** until Show Now no card moves, the deleted page's card is greyed in place, and "2 changes waiting" shows; after it the new card is first, the greyed one is gone, and focus is on the grid

#### Scenario: Click focus survives (`click_focus_survives_a_card_moving_or_leaving`)
- **WHEN** you click a card's Pin with the mouse, then an agent publishes a page that moves that card, then deletes that card's page
- **THEN** after the move focus is on that Pin, after the delete it is on the grid, and never on the page body

#### Scenario: Focus stays on a gone card (`card_gone_page_greys_and_keeps_focus`)
- **WHEN** keyboard focus is on a card's Pin and an agent deletes that card's page
- **THEN** focus stays on that button, the card stays in place greyed, and its buttons do nothing

#### Scenario: Nothing opens or takes focus (`grid_changes_never_open_or_focus`)
- **WHEN** focus is in the search box, the pointer is on the grid, and an agent publishes a page, another is deleted and a third is pinned in a second tab
- **THEN** no dialog, finder, page card or tooltip opens, focus and caret stay in the search box, and the UI made no scroll call

### Requirement: What Releases the Grid
In the Cards layout, keyboard focus leaving the grid, the confirm dialog closing, pressing Show Now, or the first listing that shows a pin or delete made from the grid SHALL apply every waiting change, with focus on the same control of the same card when that page is still shown, else on the grid. A card on its way out SHALL never receive focus or a click.

#### Scenario: Leaving card is out of reach (`leaving_card_never_takes_focus`)
- **WHEN** the filter is Open, keyboard focus is on a card's Pin, its page is closed by its agent, and you press that Pin
- **THEN** the card leaves the grid and focus is on the grid, never on the leaving card or the page body

### Requirement: Card Grid Changes Slide
When a listing changes the card grid, cards that change place SHALL slide there, new cards fade in and removed cards fade out, and a section that appears or goes SHALL fade while the sections below it slide, with no jump. A pointer click on a card that is moving or arrived, or stopped less than 300 ms before, SHALL do nothing; keyboard activation SHALL never be blocked. A tooltip SHALL NOT open from a card sliding under a still pointer.

#### Scenario: Slide, not jump (`grid_moves_slide_and_stop_under_reduced_motion`)
- **WHEN** an agent's change moves a card while focus is outside the grid, first with normal motion and then with reduced motion emulated
- **THEN** with normal motion the moving card runs a 200 ms transform transition or animation, and with reduced motion it reaches its new place with neither

#### Scenario: Click guard (`click_on_a_card_that_just_moved_does_nothing`)
- **WHEN** a card slides under the pointer and you click its title 100 ms after it stopped, then its Pin 100 ms after, then its title 400 ms after; and the same with reduced motion emulated
- **THEN** the first two clicks do nothing in both cases and the last opens the page

#### Scenario: Sections slide (`waiting_section_comes_and_goes_without_a_jump`)
- **WHEN** the first page starts waiting, and later the last waiting page stops waiting, with focus outside the grid
- **THEN** each time the All Pages section runs a transform animation to its new place, and the Waiting on You section fades in and then out

#### Scenario: No tooltip from motion (`tooltip_never_opens_from_a_card_sliding_under_the_pointer`)
- **WHEN** the pointer rests still where a card's agent dot slides in under it
- **THEN** no tooltip opens until the pointer moves

## MODIFIED Requirements

### Requirement: The List Holds Still Under the Pointer
While the pointer or keyboard focus is inside a page list shown as a table (on the list view or in Waiting on You), changes from listing reads SHALL NOT add, remove or reorder its rows. The UI SHALL update shown rows in place, grey out rows whose page was deleted so that they can't be used (inert once focus is outside them, so focus never moves), and show inside the list, in space kept for it, how many changes are waiting with a Show Now button.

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
Search, filter and sort changes SHALL apply at once. In the List layout, leaving the list with pointer and focus, pressing Show Now, or the first listing that shows a pin or delete you made from that list SHALL apply every waiting change; the Cards layout follows What Releases the Grid. If focus was inside the list, it SHALL stay on the same control of the same row when that page is still listed, else go to the list; otherwise the release SHALL NOT touch focus.

#### Scenario: Own actions apply (`own_pin_and_search_apply_while_held`)
- **WHEN** the pointer rests on the list, an agent publishes a new page, and you pin the third row
- **THEN** the pinned page moves first, the new page appears, focus is on that row's Unpin, and typing in the search box filters the rows at once; and when you then type in the search box with the pointer back on the list, moving the pointer away keeps focus in the search box

### Requirement: List Table Layout
In the List layout the page list and Waiting on You SHALL be tables with a heading row (Page, Repo, State, Agent, Age) and one shared column template, so every field sits in the same column on every row whatever its length. Rows SHALL be one line high; every second row SHALL be striped and Waiting rows SHALL carry an edge in the waiting colour.

#### Scenario: Fixed columns (`list_is_a_table_with_fixed_columns`)
- **WHEN** three rows with titles of 5, 40 and 120 characters and repos of different lengths are listed
- **THEN** the list is a table with the five headings, and each column starts at the same position on every row

#### Scenario: Stripes and edge (`rows_are_striped_and_waiting_rows_have_an_edge`)
- **WHEN** the list shows a waiting row and a closed row
- **THEN** the second row has the stripe background and the waiting row has the waiting-colour edge

### Requirement: Shared Page Store
Previews SHALL read through one page store provided to components. It SHALL batch the ids asked for within 16 ms (or 50 ids) into one `POST /api/page-previews`, fetch each id at most once at a time, re-read watched entries when a newer event names their page or owner session, when the stream reopens or a `resync` arrives, drop stale unwatched entries, keep unwatched entries at most 60 s, hold at most 100 entries but never drop a watched one, and retry network errors after 1 s doubling to 5 s.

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
Until its data arrives, each view SHALL show a skeleton of its layout instead of a word: the list its heading row and six striped skeleton rows (in Cards, six skeleton cards) with a "Loading pages" status for assistive technology, the page view its header and three card blocks, the finder five rows, the page card its preview frame, and Settings one line.

#### Scenario: List skeleton (`list_shows_skeleton_until_first_listing`)
- **WHEN** the first listing is delayed
- **THEN** skeleton rows and the "Loading pages" status show, then the real rows replace them

### Requirement: Accessibility Check
The end-to-end suite SHALL check the page list table with rows, its loading skeleton, the card grid with cards and its loading skeleton, a page view, the finder with its preview pane, each modal confirm dialog, an open page card with its preview, a tooltip and a toast with axe, in light and in dark, and fail on any finding of serious or critical impact. Every control SHALL be reachable and usable from the keyboard with a visible focus mark, and icon-only controls and cells SHALL have names.

#### Scenario: Axe (`a11y_no_serious_violations_light_and_dark`)
- **WHEN** each of those screens is checked in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Keyboard (`row_actions_and_finder_work_from_keyboard`)
- **WHEN** you Tab to a row's title and wait, press Escape, Tab to its Pin, press Enter, Tab to its Delete, press Enter and then Escape
- **THEN** the page card opened and closed with focus back on the title, the page is pinned, the confirm dialog opened and closed, focus is back on Delete, and every focused control showed a focus mark

#### Scenario: Cards from the keyboard (`card_grid_works_from_keyboard`)
- **WHEN** in the Cards layout you Tab from the Layout control to the first card's title, then Pin, then Delete, press Enter, then Escape, then Tab on
- **THEN** focus went title, Pin, Delete, the confirm dialog opened and closed with focus back on Delete, the next Tab reached the second card's title, no page card opened, and every focused control showed a focus mark
