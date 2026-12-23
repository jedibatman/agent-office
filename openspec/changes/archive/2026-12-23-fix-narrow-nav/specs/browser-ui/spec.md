## ADDED Requirements

### Requirement: The Top Bar Fits Narrow Windows

From 320 px wide up, the top bar SHALL fit the window: the document SHALL NOT be wider than the viewport. Below 45 rem each nav link SHALL show its icon only, the Waiting count SHALL stay, each link SHALL keep its accessible name, and a tooltip SHALL show its label on pointer rest or keyboard focus. Below 29 rem the brand SHALL show its mark only. At 49 rem and wider the bar SHALL show every word on one line.

#### Scenario: No sideways scroll at phone widths

- **WHEN** the page list or Waiting on You (as List or as Cards), a page view or Settings is open, with the live connection down, at 320, 375 or 414 px wide
- **THEN** the document's `scrollWidth` is at most its `clientWidth`, every nav link, the brand and the Reconnecting icon lie inside the window, the icon is visible, and the nav's links are named All Pages, Waiting on You (n) and Settings (`top_bar_fits_narrow_windows`)

#### Scenario: Icon-only links tell their label

- **WHEN** the window is 375 px wide and a nav link takes keyboard focus
- **THEN** its label shows in a tooltip, and the Waiting count is visible without one (`icon_only_nav_shows_its_label`)

#### Scenario: Wide windows keep the labels

- **WHEN** the window is 1,280 px wide, or 784 px wide with the live connection down
- **THEN** every nav link and the brand show their words on one line (`top_bar_keeps_its_labels_when_they_fit`)

#### Scenario: The bar gives way in order

- **WHEN** the live connection is down and the window narrows past 784, 720 and 464 px
- **THEN** the status turns into its icon first, then the nav's labels hide, then the brand's words (`top_bar_gives_way_in_order`)

#### Scenario: Accessible when narrow

- **WHEN** the page list is shown at 375 and 320 px, in light and dark, with the live connection down
- **THEN** axe finds nothing, and the focus ring inside the bar has at least 3:1 contrast (`narrow_top_bar_is_accessible`)

### Requirement: A Narrow Top Bar Keeps the Status

Below 49 rem the Reconnecting status SHALL show as an icon that takes keyboard focus and shows its words in a tooltip inside the window, while the words stay in a `role="status"` element for screen readers. At 49 rem and wider the status SHALL show its words and take no focus.

#### Scenario: Reconnecting at 320 px

- **WHEN** the live connection is down and the window is 320 px wide
- **THEN** the status icon is inside the window and visible, the status element reads "Reconnecting…", and focusing or resting on the icon shows the words in a tooltip that lies inside the window, with no sideways scroll (`narrow_top_bar_keeps_the_status`)

### Requirement: The Page Header Stacks in Narrow Windows

Below 40 rem wide, a page's header SHALL put the title on its own line, with Message and Delete under it at the right, so the title wraps between words. At 40 rem and wider, the title, Message and Delete SHALL share one row.

#### Scenario: A short title doesn't break mid-word

- **WHEN** a page titled "Comment Popover Check" is open at 375 px wide
- **THEN** the title is the full width of the column, no word in it is split across lines, and Message and Delete sit below it at the right (`page_header_stacks_in_narrow_windows`)

### Requirement: The Page List Fits Narrow Windows

Below 48 rem wide, each row of the page list and Waiting on You SHALL stack with no field dropped: type icon and title with age and state at the right, then agent, repo and buttons. A title SHALL take up to two lines, then an ellipsis, and a failed action's message SHALL sit under it. Tooltips SHALL lie inside the window. The heading row SHALL be hidden from sight but still name the columns, and loading rows SHALL take the same shape.

#### Scenario: Titles can be read on a phone

- **WHEN** pages with short and long titles are listed at 320 and 375 px wide
- **THEN** a short title shows whole, a long one takes two lines and ends in an ellipsis, the repo `agent-office` shows whole, no fields overlap, each tooltip lies inside the window, and the table still has its five column names (`list_rows_stack_in_narrow_windows`)

#### Scenario: A failed action keeps the title

- **WHEN** opening a page's session fails from its row at 320 px wide
- **THEN** "Not opened" with its code shows under the title, which keeps its width (`list_rows_stack_in_narrow_windows`)

#### Scenario: One line from 48 rem

- **WHEN** the window is 768 px wide or wider
- **THEN** each row is one line under a visible heading row (`list_rows_stack_in_narrow_windows`)

### Requirement: Cards Fit Narrow Windows

A card SHALL never be wider than the column, and down to a 320 px window its footer SHALL fit inside it with each field in a fixed position.

#### Scenario: A card on the narrowest window

- **WHEN** a waiting page with the open control, a closed page and an open one are shown as cards at 320 px wide
- **THEN** each card is as wide as the column, no footer control passes its padding or overlaps another, and each field starts at the same offset on all three (`narrowest_window_card_footer_fits`)

## MODIFIED Requirements

### Requirement: List Table Layout
In the List layout the page list and Waiting on You SHALL be tables with a heading row (Page, Repo, State, Agent, Age) and one shared column template, so every field sits in the same column on every row whatever its length, in a window 48 rem or wider (narrower: The Page List Fits Narrow Windows). There, rows SHALL be one line high. At every width, every second row SHALL be striped and Waiting rows SHALL carry an edge in the waiting colour.

#### Scenario: Fixed columns (`list_is_a_table_with_fixed_columns`)
- **WHEN** three rows with titles of 5, 40 and 120 characters and repos of different lengths are listed
- **THEN** the list is a table with the five headings, and each column starts at the same position on every row

#### Scenario: Stripes and edge (`rows_are_striped_and_waiting_rows_have_an_edge`)
- **WHEN** the list shows a waiting row and a closed row
- **THEN** the second row has the stripe background and the waiting row has the waiting-colour edge

### Requirement: Card Grid Widens With the Column
The page list's table SHALL be as wide as the column, and the card grid SHALL hold as many cards across as fit at 19 rem or wider, or one as wide as the column where the column is narrower than that: three in the 64 rem column, four in the 80 rem column and five in the 100 rem column.

#### Scenario: Wider columns (`page_list_uses_the_whole_column`)
- **WHEN** six pages are listed in windows 1,280, 1,440, 1,600 and 1,920 px wide, as the table and then as cards
- **THEN** the table is as wide as the column, and the cards sit three, four, four and five to a row, each at least 19 rem wide

### Requirement: Open Control Fits and Is Accessible
The card footer SHALL hold the type, state, agent and three buttons without overflow or overlap at 19 rem and at the narrowest card a 320 px window shows, and the control SHALL pass the accessibility check in light and dark.

#### Scenario: Narrowest card (`narrowest_card_footer_fits_three_buttons`)
- **WHEN** a waiting page with the control is shown in a 19 rem card
- **THEN** no footer control overflows the card or overlaps another

#### Scenario: Axe and keyboard (`open_in_claude_is_accessible`)
- **WHEN** a page, the list and the cards show the control, in light and dark
- **THEN** axe finds nothing, and Tab reaches the control before Pin

### Requirement: Loading States
Until its data arrives, each view SHALL show a skeleton of its layout instead of a word: the list its heading row and six striped skeleton rows (stacked below 48 rem, with the heading row out of sight; in Cards, six skeleton cards) with a "Loading pages" status for assistive technology, the page view its header and three card blocks, the finder five rows, the page card its preview frame, and Settings one line.

#### Scenario: List skeleton (`list_shows_skeleton_until_first_listing`)
- **WHEN** the first listing is delayed
- **THEN** skeleton rows and the "Loading pages" status show, then the real rows replace them
