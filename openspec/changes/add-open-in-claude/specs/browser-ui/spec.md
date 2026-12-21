## ADDED Requirements

### Requirement: Open the Page's Session
The UI SHALL offer a control that opens the page's session wherever the owner status has an `open_label`: at the end of the header's made-by line, as an icon and the label, and before Pin in every page list and Waiting on You row and every card, as an icon button named with the label and the page's title, with the label as its tooltip. Where `open_label` is null it SHALL NOT be drawn, and Pin and Delete SHALL stay where they are.

#### Scenario: From the page (`header_opens_the_session`)
- **WHEN** you press Open in Claude in the header of a page whose session has a desktop id
- **THEN** the service's opener is given that session's link once, the route and scroll position are unchanged, and focus is on the control

#### Scenario: From a row (`row_opens_the_session`)
- **WHEN** you press the open button of a row in the page list, and of one in Waiting on You
- **THEN** each opens that row's session, the page doesn't open, and no page card opens

#### Scenario: From a card (`card_opens_the_session`)
- **WHEN** you press the open button of a card
- **THEN** that card's session opens and the page doesn't

#### Scenario: Terminal session (`header_has_no_control_without_a_link`)
- **WHEN** a page's session has no desktop id
- **THEN** its header has no Open in Claude control and the made-by line ends with the page's age

#### Scenario: Columns hold (`rows_keep_columns_without_a_link`)
- **WHEN** a row with the control and a row without it are listed
- **THEN** Pin, Delete and every other column start at the same position in both, and the empty place holds nothing that can be focused

#### Scenario: Appears live (`control_appears_when_the_session_reports`)
- **WHEN** a page is open and its session's next signal carries its first desktop id
- **THEN** the control appears without a reload, and focus and scroll position are unchanged

### Requirement: A Focused Open Control Stays
One exception to a control not being drawn without a label: when the page's session stops having a link, because a session without one took the page over, or a listed page is deleted while the list is held, a control that has focus SHALL stay where it is, marked unavailable and doing nothing, until focus leaves it. The window losing focus SHALL NOT count as focus leaving.

#### Scenario: Another session takes the page over (`taken_over_page_keeps_focus_on_its_control`, `taken_over_row_keeps_focus_on_its_open_button`, `taken_over_card_keeps_focus_on_its_open_button`, `taken_over_card_that_moves_keeps_a_clicks_focus`)
- **WHEN** the control has focus, on a page, in a row or in a card, and a session without a desktop id publishes the page
- **THEN** the control keeps focus and is marked unavailable, pressing it opens nothing, and once focus leaves it is no longer drawn

#### Scenario: Deleted row (`deleted_row_keeps_focus_on_its_open_button`)
- **WHEN** a row's open button has focus and its page, the session's only one, is deleted
- **THEN** the button keeps focus and is marked unavailable, and pressing it opens nothing

### Requirement: Opening a Session Reports Failure
When opening fails the UI SHALL say "Not opened" with the error code, beside the header's control or in the row's or card's problem line, announced to assistive technology, until the next press. A press while one is on its way SHALL do nothing. The control SHALL keep focus throughout. Success SHALL show no message.

#### Scenario: Failure shown (`header_says_when_opening_fails`)
- **WHEN** the opener fails, and you then press again and it works
- **THEN** the header says "Not opened (open_failed)" after the first press and nothing after the second, and focus stays on the control

#### Scenario: Double press (`ignores_a_second_press_while_opening`)
- **WHEN** the control is pressed twice before the first reply
- **THEN** one request is sent

### Requirement: Open Control Fits and Is Accessible
The card footer SHALL hold the type, state, agent and three buttons without overflow or overlap at the narrowest card width, and the control SHALL pass the accessibility check in light and dark.

#### Scenario: Narrowest card (`narrowest_card_footer_fits_three_buttons`)
- **WHEN** a waiting page with the control is shown in a 19 rem card
- **THEN** no footer control overflows the card or overlaps another

#### Scenario: Axe and keyboard (`open_in_claude_is_accessible`)
- **WHEN** a page, the list and the cards show the control, in light and dark
- **THEN** axe finds nothing, and Tab reaches the control before Pin
