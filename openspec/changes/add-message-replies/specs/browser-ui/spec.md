## MODIFIED Requirements

### Requirement: Markdown Fields Drawn as Elements
The Markdown fields (`summary`, `questions[].why`, `options[].summary`, `sections[].body`, `asks[].change`, `asks[].reason`, `asks[].risk`, `drafts[].why`, `drafts[].text` when drawn as Markdown, `steps.*.detail`, `items.*.next`, `result.text` and an agent reply's `text`) SHALL be parsed with `marked`'s lexer and built into elements by the UI. A raw HTML token SHALL be shown as literal text, and a Markdown image SHALL be shown as a link.

#### Scenario: Raw HTML in Markdown (`raw_html_token_renders_as_text`)
- **WHEN** a summary holds `<b>bold</b>` and `![x](https://example.com/x.png)`
- **THEN** the tags show as literal text and the image shows as a link, with no `b` or `img` element

### Requirement: Message Box on Every Page
Every page SHALL have a box that sends a `Message` answer `{text}` of at most 4,000 characters, for the version on screen, with a ULID client id. While a Replying To chip is set it SHALL send `{text, thread}` instead (see Reply Control and Chip).

#### Scenario: Send a message (`message_box_sends_message_answer`)
- **WHEN** you type a message on a checks page and send it
- **THEN** `take` prints a person-made `message` with that text

## ADDED Requirements

### Requirement: Threads in Answers and Messages
Answers and Messages SHALL draw each thread as one group: its first message or comment as today, then the agent's replies and your reply-backs in the order made (at the same millisecond, yours first). An agent reply SHALL be marked as the agent's, show when it was made, show no delivery status, and draw its text as the same Markdown as summaries, by the rule in "Markdown Fields Drawn as Elements". A reply-back shows as a message, with its status, inside its thread and nowhere else.

#### Scenario: Reply under its message (`reply_shows_under_its_message`)
- **WHEN** you send two messages and the agent replies to the first
- **THEN** without a reload the reply shows under the first message, marked as the agent's with no status, and the second message stays a row of its own

#### Scenario: Reply under a report comment (`reply_on_report_comment_shows_under_it`)
- **WHEN** you comment on a report and the agent replies to the comment
- **THEN** the reply shows under the comment, below its quote

#### Scenario: Reply Markdown is safe (`reply_markdown_raw_html_renders_as_text`)
- **WHEN** the agent replies with a code span, a list, `<b>bold</b>`, `![x](https://example.com/x.png)` and `[x](javascript:alert(1))`
- **THEN** the code span and list are drawn as elements, the tags show as literal text, the image shows as a link, and the `javascript:` link shows as plain text `x` with no link, with no `b` or `img` element and no `javascript:` href

#### Scenario: Grouping rules (`threads_group_replies_under_their_message`)
- **WHEN** answers and replies are grouped, with a reply-back, a reply aimed at that reply-back, an agent-made message, and a reply-back whose thread is missing from the list
- **THEN** each thread lists its entries in time order with yours first on a tie, the agent-made message and the orphan reply-back stand as rows of their own, and Submits are never threads

### Requirement: Reply Control and Chip
Each thread SHALL offer a Reply button. Pressing it SHALL set a Replying To chip above the message box, quoting the first 80 characters of the thread's first message, scroll the box into view and focus it. The chip SHALL have a Clear button that removes it and returns focus to the box. While the chip is set, the send button reads Send Reply and sends the message tied to that thread; once it is handed to the outbox the chip clears.

#### Scenario: Reply-back reaches the agent (`reply_back_through_chip_reaches_agent_with_thread`)
- **WHEN** the agent has replied to your message, you press Reply on that thread, type and press Send Reply
- **THEN** the box shows the chip quoting your message while you type, the chip is gone after sending, the reply-back shows inside the thread, and `take` prints a person-made message whose `data.thread` is your first message's id

#### Scenario: Cleared chip (`cleared_chip_sends_an_unthreaded_message`)
- **WHEN** you press Reply on a thread, press Clear, and send a message
- **THEN** focus is back in the box after Clear, the button reads Send Message, and the message is sent without `thread` and shows as a row of its own

### Requirement: Reply Pill
When a reply arrives after the tab's first read of the page and is not in view, a pill at the bottom edge of the window SHALL say the agent replied, with a Show button, apart from the toasts. A reply that is in view when it arrives, and replies already there at the first read, SHALL raise no pill. With more than one thread waiting, the pill SHALL say how many.

#### Scenario: The pill leaves controls uncovered (`send_stays_clear_of_the_pill_when_narrow`, `pill_and_toast_never_overlap_when_narrow`)
- **WHEN** the pill shows in a 375 or 500 px wide window, scrolled to the bottom, with a toast showing
- **THEN** the pill covers neither Send Message nor the toast

#### Scenario: Pill without moving the screen (`reply_out_of_view_shows_pill_without_moving_screen`)
- **WHEN** you are typing in the message box at the bottom of a long page and the agent replies to a message scrolled out of view
- **THEN** the pill says the agent replied, what's on screen doesn't move (the message box keeps its place in the window), and focus, caret and typed text are unchanged

#### Scenario: Reply in view (`reply_in_view_shows_no_pill`)
- **WHEN** the agent replies to a message whose thread is on screen
- **THEN** no pill shows

#### Scenario: Which replies raise it (`new_replies_out_of_view_raise_the_pill`)
- **WHEN** the reply notes are given a first read with replies, then a read with a new reply in a thread out of view, then one with new replies in two more threads, one of them in view
- **THEN** the first read raises nothing, the second raises the pill for one thread, and the third for two, oldest first

### Requirement: Replies Are Announced
Every arrival of new replies after the tab's first read, in view or not, SHALL be announced once ("The agent replied") in one polite status outside the page's main region, with no scroll or focus change. The pill's own words SHALL be hidden from screen readers, so a count going down announces nothing.

#### Scenario: Announced once (`each_arrival_is_announced_once`)
- **WHEN** the reply notes settle new replies in view and out of view, then a read with nothing new, and Show
- **THEN** each settle of new replies counts one arrival, and nothing else does

#### Scenario: A reply in view is heard (`reply_in_view_shows_no_pill`)
- **WHEN** the agent replies to a message whose thread is on screen
- **THEN** the hidden status says "The agent replied" while no pill shows

### Requirement: What Clears the Pill
Show SHALL scroll the oldest waiting reply into view (at least half of it, or its end if it is taller than the window), even in a thread taller than the window, and move focus to that reply's thread. A thread stops waiting once a new reply in it comes into view or its Show is pressed; the pill SHALL go once no thread is waiting. If the pill goes while focus is on Show, focus SHALL move to the thread just seen, without scrolling. Nothing but your own input SHALL scroll or move focus.

#### Scenario: Show (`show_scrolls_to_thread_and_focuses_it`)
- **WHEN** the pill shows for a reply out of view and you press Show
- **THEN** the thread is in view, focus is on the thread, and the pill is gone

#### Scenario: A tall thread (`show_brings_the_waiting_reply_into_view_in_a_tall_thread`)
- **WHEN** a reply waits at the end of a thread taller than the window and you press Show
- **THEN** at least half the waiting reply is in view and focus is on its thread

#### Scenario: Scrolling there yourself (`pill_goes_when_thread_scrolled_into_view`)
- **WHEN** the pill shows and you scroll until the reply is in view
- **THEN** the pill goes away without being pressed, and focus is where you left it

### Requirement: Thread Controls Are Accessible
The end-to-end suite SHALL check a page with a thread, the Replying To chip and the reply pill with axe, in light and in dark, and fail on any serious or critical finding. Reply, Clear and Show SHALL be reachable and usable from the keyboard with a visible focus mark, each Reply SHALL be named for its thread ("Reply: " and its quote), and the chip SHALL describe the message box.

#### Scenario: Axe (`a11y_threads_light_and_dark`)
- **WHEN** a page with a thread, a set chip and a showing pill is checked in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Keyboard (`thread_controls_work_from_keyboard`)
- **WHEN** you Tab to a thread's Reply and press Enter, Shift+Tab to Clear and press Enter, then, with the pill showing, Tab to Show and press Enter
- **THEN** focus went to the message box with the chip naming it, back to the box after Clear, then to the thread, and every focused control showed a focus mark
