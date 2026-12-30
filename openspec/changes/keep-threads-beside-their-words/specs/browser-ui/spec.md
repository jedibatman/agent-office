## ADDED Requirements

### Requirement: Open Comment Surfaces Move With the Page
When the page changes around an open docked thread card or compose box, it SHALL move as far as what it is on moves: its words, else its item, else the index row it is docked to. Where that has not moved, neither SHALL it. A hover card and the Comment control SHALL stay at their words. Focus, the caret and what is written SHALL be left alone, and the UI SHALL NOT scroll the page for it.

#### Scenario: Beside its words (`open_thread_moves_with_its_words`)
- **WHEN** a thread is pinned by a click on its highlight and a new version makes the drafts above a little shorter
- **THEN** the card is as far from its words as before

#### Scenario: Hover card and control (`comment_control_and_hover_card_move_with_their_words`)
- **WHEN** the Comment control is open on selected words, or a hover card on a highlight, and a new version makes the drafts above a little shorter
- **THEN** it is still open, as far from its words as before

### Requirement: Open Comment Surfaces Stay in the Window
A docked thread card or compose box that was in the window SHALL be wholly inside it after the page has changed around it, unless it stands where it did in the window. A card SHALL be fitted as a sent thread is ("A Sent Thread Fits the Window"). One you had scrolled away from SHALL NOT be brought back.

#### Scenario: Its words go (`open_thread_stays_in_sight_when_its_words_go`)
- **WHEN** a thread you sent is open on words of the last of three drafts, and the agent publishes a version with other words there and much shorter drafts above, then replies
- **THEN** the card is wholly inside the window after the new version, and after the reply, which shows in it

#### Scenario: Its words stay (`open_thread_stays_in_sight_when_the_page_above_shrinks`, `open_thread_stays_in_sight_when_the_page_above_grows`)
- **WHEN** a new version keeps the words, and the drafts above them get much shorter, or much longer
- **THEN** the card is wholly inside the window

#### Scenario: Docked by a wider window (`thread_docked_by_a_wider_window_moves_with_the_page`)
- **WHEN** a thread is open in the bottom sheet, the window widens in one step so that it docks, and a new version makes the drafts above much shorter
- **THEN** the card is wholly inside the window

#### Scenario: A page cut far shorter (`open_thread_holds_no_blank_page_open`, `open_compose_box_holds_no_blank_page_open`)
- **WHEN** a thread or the compose box is open many windows down the page, in a browser that keeps no scroll anchor, and a new version leaves the page a few windows long
- **THEN** the page is scrolled no further than its own end, and the card or box is wholly inside the window

#### Scenario: Scrolled away (`thread_scrolled_away_stays_away_through_a_new_version`)
- **WHEN** you send a comment, scroll back to the top of the page until its card is out of sight, and a new version changes its words and the drafts above
- **THEN** the card is still out of sight, as far from its draft as before, and the page has not scrolled

#### Scenario: Still writing (`compose_box_stays_in_sight_when_the_page_moves`)
- **WHEN** you are writing in the compose box and a new version takes the words it quotes and makes the drafts above much shorter
- **THEN** the box is wholly inside the window with its text, and the next key lands at the caret

## MODIFIED Requirements

### Requirement: Agents Open No Comment Surface
No event, agent reply or new version SHALL open a thread card, bottom sheet, Comment control or compose box, move one that is open except with the page ("Open Comment Surfaces Move With the Page"), close a pinned card or a compose box, or move focus or scroll, by the rule in "Nothing an Agent Does Moves the Screen".

#### Scenario: A reply opens no thread (`agent_reply_opens_no_thread_card`)
- **WHEN** you are typing in a report's compose box, a thread card is pinned for another comment, and the agent replies to a third comment and then publishes a new version of the report
- **THEN** no other card or sheet opens, the compose box and the pinned card keep their place and text, and focus, caret and scroll position are unchanged

### Requirement: Closing a Pinned Card
A pinned card SHALL stay until its close button, its highlight or its marker's Enter is pressed again, Escape closes it, you click outside it ("A Click Outside Closes a Thread"), or another thread is pinned. Closing it from the keyboard SHALL return focus to the marker, or to the comment's index row when a new version has left its quote unfound and the marker is gone. It SHALL NOT close or move when the agent replies or publishes, except with the page, or upward when held by its bottom edge.

#### Scenario: Pin from the keyboard (`marker_enter_pins_and_returns_focus`)
- **WHEN** you Tab to a highlight's marker, press Enter, then press Escape
- **THEN** the card is pinned with focus inside it, then closed with focus back on the marker

#### Scenario: A pinned card stays put (`pinned_card_stays_through_a_reply`)
- **WHEN** a thread card is pinned and the agent replies in it
- **THEN** the reply shows in the card, the card's top is where it was, and focus and scroll are unchanged

#### Scenario: Its quote gone (`closing_a_card_whose_quote_went_returns_to_its_row`)
- **WHEN** a card is pinned from its marker, the agent publishes a version without its quote, and you press Escape in the card
- **THEN** the card stayed open through the new version, and on Escape it closes with focus on the comment's index row

### Requirement: Compose Box Keeps Its Place
An open compose box SHALL keep its place beside what it was opened on ("Open Comment Surfaces Move With the Page") and its text across new versions, recolouring and live changes, and SHALL send against the version, offsets and quote it was started with. Comment pressed on a newer selection while it is open SHALL start it again there, keeping its text.

#### Scenario: A new version meanwhile (`compose_box_survives_a_new_version`)
- **WHEN** you are typing in the box and the agent publishes a new version that no longer holds the quote, and you then press Enter
- **THEN** the box kept its place and text, and the comment is sent with the version and anchor it was started on

#### Scenario: Selecting again keeps the text (`comment_on_a_newer_selection_keeps_the_draft_text`)
- **WHEN** you type in the box, select other text in the report and press its Comment, then press Enter
- **THEN** the box shows the new quote with your text, focused, and the comment is sent with that text on the new quote
