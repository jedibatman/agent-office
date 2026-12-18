## ADDED Requirements

### Requirement: The Top Bar Fits Narrow Windows

From 320 px wide up, the top bar SHALL fit the window: the document SHALL NOT be wider than the viewport. Where the nav's labels don't fit, each link SHALL show its icon only, the Waiting count SHALL stay, each link SHALL keep its accessible name, and a tooltip SHALL show its label on pointer rest or keyboard focus. At and above the measured breakpoints, the bar SHALL look as it did before this change.

#### Scenario: No sideways scroll at phone widths

- **WHEN** the page list, a page view, Waiting on You or Settings is open at 320, 375 or 414 px wide
- **THEN** the document's `scrollWidth` is at most its `clientWidth`, every nav link, the brand and the Reconnecting status lie inside the window, the status is visible, and the nav's links are named All Pages, Waiting on You (n) and Settings (`top_bar_fits_narrow_windows`)

#### Scenario: Icon-only links tell their label

- **WHEN** the window is 375 px wide and a nav link takes keyboard focus
- **THEN** its label shows in a tooltip, and the Waiting count is visible without one (`icon_only_nav_shows_its_label`)

#### Scenario: Wide windows keep the labels

- **WHEN** the window is 1,280 px wide
- **THEN** every nav link and the brand show their words, as before (`top_bar_keeps_its_labels_when_they_fit`)

### Requirement: The Narrowest Top Bar Keeps the Status

Where the icon-only nav still doesn't fit beside the brand's words, the brand SHALL show its mark only, and the Reconnecting status SHALL show as an icon whose words stay in its `role="status"` for screen readers and show in a tooltip.

#### Scenario: Reconnecting at 320 px

- **WHEN** the live connection is down and the window is 320 px wide
- **THEN** the status icon is inside the window and visible, the status is announced as "Reconnecting…", and focusing or resting on it shows the words in a tooltip (`narrow_top_bar_keeps_the_status`)

### Requirement: The Page Header Stacks in Narrow Windows

Below 40 rem wide, a page's header SHALL put the title on its own line, with Message and Delete under it at the right, so the title wraps between words. At 40 rem and wider, the header SHALL stay as it was.

#### Scenario: A short title doesn't break mid-word

- **WHEN** a page titled "Comment Popover Check" is open at 375 px wide
- **THEN** the title is the full width of the column, no word in it is split across lines, and Message and Delete sit below it (`page_header_stacks_in_narrow_windows`)
