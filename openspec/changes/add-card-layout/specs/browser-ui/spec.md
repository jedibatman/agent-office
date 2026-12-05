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
In the Cards layout each section SHALL be a list of cards, three across at the full main column. Each card SHALL show the page's live preview, its title as a link, and one line with its type and agent as named icons, its owner label, Waiting or Closed, its age, and always-visible Pin and Delete buttons named with the page's title, each field in a fixed position. A card SHALL say how many answers are undelivered when there are any.

#### Scenario: Card content (`card_shows_row_fields_and_undelivered_line`)
- **WHEN** a waiting options page from a session in folder `/u/repos/alpha` with two Held answers, changed 5 minutes ago, is shown as a card
- **THEN** the card shows its preview, its title, the "Options page" icon, `alpha`, Waiting, the agent icon, "5 min ago", Pin and Delete named with its title, and "2 answers not yet delivered"

#### Scenario: Three across (`card_grid_is_three_across_with_aligned_fields`)
- **WHEN** six pages are shown as cards in a 1280 px wide window
- **THEN** the cards sit three to a row, and each card's state, agent, age, Pin and Delete start at the same offset from the card's left edge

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
- **WHEN** an agent changes a page whose card is far below the window, and you then scroll to it
- **THEN** its preview shows the change at once, read once when the change came and not again on scroll

### Requirement: Card Grid Holds Only While Focus Is Inside
In the Cards layout a listing read SHALL apply to the grid at once while keyboard focus is outside it, wherever the pointer is. While focus is inside, the grid SHALL hold as the table does (no card appears, vanishes or moves; a deleted page's card greys in place; waiting changes show with Show Now) until focus leaves, Show Now is pressed, or a pin or delete made from it is listed. Applying a listing SHALL NOT scroll the view or move focus.

#### Scenario: Pointer does not hold (`grid_applies_changes_under_a_still_pointer`)
- **WHEN** the pointer rests on the second card, focus is outside the grid, and an agent publishes a new page
- **THEN** the new page's card appears first, the others slide one place on, no "change waiting" shows, and focus is unchanged and the UI made no scroll call

#### Scenario: Focus holds (`grid_holds_while_focus_inside`)
- **WHEN** focus is on a card's Pin and an agent publishes a new page and deletes another shown page, then you press Show Now
- **THEN** until Show Now no card moves, the deleted page's card is greyed in place, and "1 change waiting" shows; after it the new card is first, the greyed one is gone, and focus is on the same Pin

#### Scenario: Nothing opens or takes focus (`grid_changes_never_open_or_focus`)
- **WHEN** focus is in the search box, the pointer is on the grid, and an agent publishes a page, another is deleted and a third is pinned in a second tab
- **THEN** no dialog, finder or page card opens and focus and caret stay in the search box

### Requirement: Card Grid Changes Slide
When a listing changes the card grid, cards that change place SHALL slide there, new cards fade in and removed cards fade out, with no jump. A pointer press on a card that is moving, or stopped moving less than 300 ms before, SHALL do nothing.

#### Scenario: Slide, not jump (`grid_moves_slide_and_stop_under_reduced_motion`)
- **WHEN** an agent's change moves a card while focus is outside the grid, first with normal motion and then with reduced motion emulated
- **THEN** with normal motion the moving card runs a transform transition of 200 ms, and with reduced motion it reaches its new place with no transition

#### Scenario: Click guard (`click_on_a_card_that_just_moved_does_nothing`)
- **WHEN** a card slides under the pointer and you click it 100 ms after it stopped, then click it again 400 ms after
- **THEN** the first click opens nothing and the second opens the page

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
