# Design: Add Comments Everywhere

## Context

See the proposal for why. What the code does, read on `main` at `823cfde`:

- **Service.** `check_answer` (`crates/ao-core/src/shapes.rs`) takes a `Comment` on a report only, with `data` `{text}` and `anchor` `{start, end, quote}`, unknown fields refused. It already receives the data of the version the comment names.
- **Threads.** `Entry::role` (`replies.rs`) lets a comment start a thread on a report only. `check_reply_back` wants an agent reply first.
- **Pruning.** `prune` (`answers.rs`) drops Taken and SetAside answers after 7 days, except thread entries and the answer that keeps a page off Waiting on You.
- **Runs.** One predicate, `eligible_sql!`, decides both what starts a run (`CANDIDATES_SQL`, `runs.rs`) and what an open run may claim (`CLAIM_SQL`). `open_run` claims up to 8 in `seq` order. The runner looks again on answer, page, setting, session and run events.
- **Browser.** `web/src/report/ReportView.vue` (1,133 lines) holds all comment behaviour, over one shadow root. `anchor.ts` counts text nodes outside `[data-ao-chart]` and `[data-ao-ui]`. `AnswerList` drops comments from its rows on every type and is given comment threads only on reports.
- **Forms.** A click anywhere on an option card picks it (`pickCard`, `OptionCard.vue`), except on controls and links, or when it ends a text selection. Previews draw the same components with `interactive` off.
- **Drafts.** A plain editable draft is always a text box. A Markdown one shows its text, with Edit Text.
- **Item ids.** `stage.ts` and `blocks/items.ts` already key items for carry-over. Plan sections and blocks without an id go by position.

## Goals and Non-Goals

**Goals:** comment and ask on every page type, on words or a whole item; tell the agent what the comment is on; keep comments with their words across versions; show an Ask's answer where the owner waits; nothing the agent does moves the screen.

**Non-goals:**

- Resolve: `add-comment-resolve`, next. The state model leaves room for it.
- A "+" on code and diff lines, moving by line from the keyboard, and selecting in Split's copied lines: `add-line-comments`, after that. Selected code and diff text works here, and its line is recorded.
- Comments on pictures, on Work Status rows, on the status line, on agent replies, on your own text (notes, Other, your edit to a draft), on the page's own title, or on labels the UI draws.
- Compact and standard layout settings: an idea for the roadmap.
- Telling the owner whether a session is listening, and grouping a burst when waking a session: the reconnect work.

## Decisions

D1 to D10 are the owner's, 12/23/2026, on the decisions page (two rounds). D11 onward are planning's.

### D1. Three Changes (Owner)

This change, then `add-comment-resolve`, then `add-line-comments`. Each is reviewable alone, and only the second needs a migration.

### D2. Ask Means Answer Me, Change Nothing (Owner)

Two verbs. **Comment** is feedback the agent may act on, in its own work. **Ask** wants an answer in the thread and nothing changed because of it. A reply-back such as "yes, do that" may then be acted on. Neither ever authorises anything consequential, such as an outward write, a delete, a merge or a paid change. Only a Submit does.

It is stored as `ask: true` in the comment's `data`. The thread keeps an Ask tag.

### D3. Icons Inside the Card, and the Rest Still Picks (Owner)

Every item carries two icon buttons, Comment and Ask, inside its top right corner. They show while the pointer is over the item or focus is in them, and always where the main pointer can't hover. Each has a tooltip with its word.

- The icons and a small margin around them never pick an option. Everything else on the card picks as today. The owner wants that click area kept generous.
- Nothing but an image block's picture lies under them or that margin, shown or not. A head keeps room for them. In an item without one, its first line or two wrap round them, and a table, or code or a table its text opens with, starts on the line below them.
- Only the innermost item under the pointer shows its icons, so an option shows its own and not its question's.
- The selection control uses the same two icons.
- From the keyboard, a question and its options are one Tab stop. Arrow keys move between them.

Passed over: icons always shown, icons outside the card, focus selecting a card first (the owner saw it clash with picking), and the printed word.

### D4. A Comment Carries While Its Quote Is Still There (Owner; Amends D12 of 12/17/2026)

A comment from an earlier version sits on the version shown when its item still exists, the same part still exists, and the quote is at its offsets or found exactly once in that part (D17 has the edge cases). A comment on a whole item sits while the item exists. Its card says "Made on version N".

D12 also wanted the item unchanged. A report is one item, so one fixed typo would have outdated every comment on it.

### D5. Outdated: a Marker on the Item, and the List (Owner)

An Outdated comment's words are gone, so nothing can be underlined, which was D7's earlier idea. Its item carries one dashed marker with the count. When the item itself is gone, the comment is in the list only.

### D6. Live Text: Steps, Results and Summaries (Owner)

Checks steps, the result box and every page's summary can be commented on. The status line, Work Status rows and agent replies can't.

### D7. Which Comments Start an Unattended Run (Owner; Amends D14 of 12/17/2026)

- An Ask, and a reply in an Ask's thread, can start a run.
- A plain comment, and a reply in its thread, ride along while the page is Waiting on You. Once the page isn't waiting, they can start one.
- Reports, checks and work pages never wait on you, so comments there can start a run, as reports' do today.

Why: ten comments made while reading would start the agent on the first, then make the Submit wait out the 5-minute gap.

### D8. The Pill, From Ask to Answer (Owner)

The bottom pill says "Waiting for the agent's answer" while an Ask awaits, then "The agent answered" with Show. It is for Asks, on that page. No toast and no macOS notification. The owner is tired of notifications, and is usually looking at the page.

### D9. Drafts Open as Text (Owner)

An editable draft shows its text, with Edit Text. It opens in the box when it holds an edit you haven't sent: the form isn't read-only, and the staged text differs from the agent's and from your submitted edit. The text shown is always the current one, your edit included. Going back is Show Text, or Show Rendered on a Markdown draft, as today. On a read-only form Edit Text still opens the box, disabled, as today.

As built (group 8): an edit picked again from your answer to an earlier version was sent already, so it opens as text until you change something on the form. A form that becomes read-only while focus is in a box puts it on that draft's Edit Text, without scrolling. A new version that moves a card or rewrites the text of an open box puts focus and scroll back. The caret goes back too while the words before it are the same; when they were rewritten it goes to the end, so what you type next never lands in the middle of a word. The buttons are named with their draft: "Edit Text of <name>", "Show Text of <name>", "Show Rendered Text of <name>", "Reset to Agent Text of <name>", and, from group 9, "Restore Your Edit of <name>".

### D10. Either Side Resolves (Owner)

You or the agent can resolve a thread. Built in `add-comment-resolve`.

### D11. The Anchor

```json
{"item": {"kind": "option", "of": "cache", "id": "disk"}, "part": "cons",
 "start": 0, "end": 14, "quote": "Needs clean-up"}
```

- `item` says what it is on, and `part` which of its texts. `start` and `end` count UTF-16 units in that part's text as drawn.
- Without `part`, `start` and `end` the comment is on the whole item, and `quote` is its name. All three are there, or none. No optional field may be `null`.
- `code`, on code and diff text, is where the selection starts: `{"line": 41}` in a code block, `{"file": "web/app.ts", "side": "new", "line": 12}` in a diff, plus `last` when it ends on a later line of the same side. A removed line counts on the old side, any other on the new. A line numbered below 1, which a hunk such as `@@ -0,2 +0,3 @@` gives, is left out, and `code` with it.
- On a report, no `item` means the report's body, and `{start, end, quote}` is required. That is today's shape, so stored comments and older agents carry on.

| `item` | Pages | Parts |
|---|---|---|
| `{"kind": "summary"}` | every type, when it has a summary | `summary` |
| `{"kind": "question", "id"}` | options, plan, draft | `title`, `why` |
| `{"kind": "option", "of", "id"}` (`of` is the question, or a block page's input) | options, plan, draft, blocks | `name`, `summary`, `pros`, `cons`, `cost` |
| `{"kind": "ask", "id"}` | decisions | `name`, `change`, `reason`, `risk` |
| `{"kind": "section", "index", "heading"}` | plan | `heading`, `body` |
| `{"kind": "draft", "id"}` | draft | `name`, `why`, `text` |
| `{"kind": "input", "id"}` | blocks | `label`, `help`, `cells` (a `rows` input) |
| `{"kind": "block", "id"}` or `{"kind": "block", "type": "table", "path": [2, 0]}` (no id: its type, and its position in each group from the top) | blocks | by type: `body` (text, callout), `caption` and `cells` (table), `source` (code), `patch` (diff), `caption` (image), none (group) |
| `{"kind": "step", "id"}` | checks | `name`, `detail` |
| `{"kind": "result"}` | options, decisions, plan, draft, blocks | `heading`, `text`, `rows` |

An image with no caption takes no comment: pictures are skipped (owner, 12/17/2026). A code, diff or group title sits among controls, so its words can't be selected. It is still the block's name.

The browser reads these from the page's data. The text used where a name is missing is the text as drawn.

A whole item's `quote` is its name: a question's title, an option's, ask's, draft's or step's name, a section's heading, an input's label, the result's heading. A block uses its title or caption. Without one, or for a summary, it is its text; for a table, its column names joined with `, `; for a diff, its first file's path. Any item with a blank name uses its text the same way: its first part that isn't blank, in the table's order. With none, its kind ("Result").

How it is cut, counting characters as Unicode code points, never UTF-16 units:

- Text that stands in for a missing or blank name is trimmed of white space at both ends, then cut to its first 80 characters.
- A real name, a title, a caption, joined column names and a diff's file path are cut only at 500, like every quote. One whose first 500 characters are white space counts as blank, since a blank quote is refused.

A step whose id is over 200 characters is no item: the service refuses a comment on it, so the browser offers none.

Passed over: an opaque key such as `a:cache/disk` (the agent reads this, and shouldn't need a legend), and offsets over the whole item (one added pro would move everything after it).

### D12. What the Service Checks

The item exists in the version named, the part belongs to that kind and is present in that item, offsets run forwards, the quote isn't blank for an item, and `code` sits only on a block's `source` or `patch`. A bad one fails with `InvalidData` at `anchor.item`, `anchor.part`, `anchor.start`, `anchor.end`, `anchor.quote` or `anchor.code`; an error anywhere inside `item` or `code` is reported at that field.

What is stored is the JSON as sent, so its form is checked strictly, and each case is in the fixture's `refused` list:

- `item` and `code` are objects, never arrays (`objects_only!`), with no unknown field. `summary` and `result` are empty struct variants, not unit ones, which would ignore extra fields.
- A block has either `id`, or `type` and `path`, the latter only when the block there has no id and is of that type.
- An explicit `null` is refused for every optional anchor field and for `ask` (the `present` helper).

It does not check the quote or offsets against the text. The browser draws Markdown, so its text differs from the source. `step` and `result` live in state, which changes under you, so the service checks only their form and page type.

One fixture, `crates/ao-core/tests/fixtures/comment_items.json`, holds a page of each type with its items and parts, and bad anchors. The Rust check and the browser's item list are both tested against it, as show-if is.

### D13. Threads, Reply and Retention

- A person's comment starts a thread on any page type. An agent's comment (`agent-office answer --kind comment`) doesn't, and the service refuses a reply-back to it, so its card offers no Reply (`byPerson`).
- A reply-back may name a comment that has no agent reply yet. A message still needs one: another message does the same job.
- **Comments are never pruned while their page lives.** The owner's rule of 12/10/2026 drops an unthreaded one after 7 days. With carrying (D4) that would make a marker vanish from text it still sits on, and with Reply at once a reply-back could point at a pruned comment. The owner confirmed the reversal at plan approval (12/23/2026). Unthreaded messages keep the 7-day rule.

### D14. Run Starters

Two questions are kept apart, because a Submit takes its page off Waiting on You the moment it is stored: what may start a run, and what goes first in one.

- **Plain** (`plain_sql!`) is a comment without `ask`, or a message whose thread is one, whatever its page. `json_extract` gives NULL for a missing `ask`, so the test is `IS NOT 1`.
- **May start** (`starts_sql!`) is `eligible_sql!`, and not both plain and on a page Waiting on You. `CANDIDATES_SQL` uses it, so its settle time follows the newest starter. `open_run` opens nothing without one.
- **Goes first:** `open_run` claims what isn't plain, then plain ones that may start, then riders, each in `seq` order. Eight older comments can't crowd out the Submit that started the run.
- **The waiting test** becomes one macro, `waiting_sql!`, shared with `waiting_on_you`. It depends only on the page alias `p` and reads state through a subquery, since `s` is the session in `CANDIDATES_SQL`.
- **The lead** is the first of those three classes present. `OpenedRun.lead` says how many of the claimed answers are in it. If the run's text can hold none of them (a very long Submit), the runner releases the rest and ends the run `failed` as today. The failure cap then counts against the lead alone. The fallback to the first answer that fits alone looks at the lead only.
- **The run's fixed note** (`NOTE`, `runner.rs`) says "Do what the answers below ask". It gains: for a comment with `"ask": true`, answer in its thread with `agent-office reply` and change nothing because of it. For the same reason it says that only a Submit is a yes to anything consequential, while a message or comment never is and never closes a page that still waits for its Submit; outside writes wait for the owner even after a Submit. A resumed conversation may hold an older copy of the skill.
- **More held:** the run's text ends with the hooks' line, "More answers are held", when the run claimed a full 8 or left answers out for not fitting. As in the hooks, a full 8 means there may be more, not that there are. An answer given alone that fits only without the line goes without it.
- Hooks inside a run keep claiming by `eligible_sql!`, so riders reach the agent there too.

A comment made on a version just replaced is `on_requested = 0` and never rides or starts, as any answer today. It is delivered when the session is next used.

### D15. One Comment Surface, Moved Out of the Report

`ReportView`'s comment behaviour moves to `web/src/comment/CommentSurface.vue`, mounted once by `PageView` for every page type, outside `.answer-form` and `.blocks-page`. The move is its own task group with no behaviour change, and the existing tests are its gate.

- **Roots:** the page's `article` (light DOM) on every type, and a report's shadow root as well. Marks (D16) say what counts in the article, so the message box and lists in it are never read. Group 4 has the report's root alone; group 5 adds the article.
- **Place in the DOM:** inside the article, right after the form or the report and before the submit row, so markers keep their Tab order on reports.
- **One layer,** placed from a zero-height `position: relative` anchor as today, and covering the article's box from group 5 on (the report's until then). Neither the article nor the report is positioned: that changed how Chromium paints charts (12/17/2026 D17). Everything in it is placed from the anchor.
- **When it places again:** a resize of the article or a root, D20's mutations, and today's scroll, fold and font events. A banner that arrives above a commented summary is a mutation of the article.

### D16. Text Is Marked, Never Guessed

Components mark an item's element with `data-ao-item` and each element holding only agent text with `data-ao-part`. A selection is first trimmed to its first and last selected characters that aren't white space, since a triple-click ends at the start of the next block. Text the browser won't select (`user-select: none`, such as a code view's Copy) isn't a selected character, though a range can pass over it. Neither is text that isn't drawn: folded lines, a collapsed file, a diff's header lines. So a triple-click on the last line before a fold quotes that line alone. Only the ends are trimmed: a quote is one run of text, so hidden text between two selected files stays in it. A report's body leaves undrawn text off its ends in the same way, and keeps its white space as before. The control sits at the end of what is quoted. It stays, quote and all, when a fold opens inside the same selection, as a triple-click on a closed `<details>` summary does. If the quoted text itself changes, the selection is read again. It is offered only when it then starts and ends in marked parts, outside `[data-ao-ui]` and charts. Anything unmarked (labels, tags, counters, your own text) offers nothing. New markup is therefore safe by default.

- A selection that spans several parts is cut to its first part. So is one that starts in the article and ends in a report's body, or the other way round: it keeps the part in the root it starts in reading order.
- A triple-click on a line that starts with an unmarked label or tag (an option's cost, a step's name) starts in that label, so it offers nothing. Dragging over the words does, and the item's icons (group 6) are the other way in.
- Same-named parts of one item (a table's head and body cells, a list of pros) are one text, joined in document order, and offsets count through it.
- If an item is drawn more than once (a question listed in two plan sections), only its first element counts.
- A blank text, required or not (`summary: ""`, a section's empty `body`), has nothing to select and isn't a part, on either side.
- A question's Other choice is drawn by `OptionCard` but is no item: it gets no marks and no icons.
- Item attributes hold a key. The surface looks the item up in the page's item list, so page text can't name one. A report's body is one part and its attributes are never read.
- A `rows` input marks its Pick column and note rows `data-ao-ui`.
- A draft's text is marked only while it shows the agent's text, not your edit.
- In a preview there is no surface to inject, so no marks, icons or listeners are drawn.

### D17. Where a Thread Sits

`placeOfThread` gives one of:

| Place | When | Drawn |
|---|---|---|
| Placed | its words are found (D4), or it is on a whole item | highlight and marker, or the item's marker |
| Hidden | the item exists but isn't drawn (`showIf`, a draft being edited or showing your edit) | list only, "Not shown now" |
| Outdated | the item exists and is drawn, its words are gone | the item's dashed marker, and the list |
| Gone | the item isn't in the version shown | list only, "Outdated" |

Whether an item exists comes from the page's data, not the DOM, so a hidden block never reads as gone. A plan section matches the only section with its heading, or, among several, the one at its index. A block without an id matches the block without an id at its path, of its type. A comment on the whole of such a block, made on another version, also needs the block there to have the name it quotes. Otherwise it is Outdated, on that block's marker: another block may have taken the place, and its name would then stand on a comment that was never about it.

A quote found away from its offsets counts only when it lies in one marked element. "12" from one table cell isn't found in a "1" beside a "2". At its own offsets it may cross cells, as the selection did. A report's body has no marks, so this doesn't apply there.

On the version it was made on, published text keeps today's rule (at its offsets, else the nearest occurrence). Live text (steps, the result) uses the strict rule always, because it changes within a version. Comments with no item follow the same rules over the report's body, which has no item marker: its Outdated comments are in the list only. An item in a folded group keeps its place, but its marker isn't drawn until the group opens.

### D18. Markers on Items

One marker sits on an item's top edge at its right end, left of its icons and never over them, in the comment layer, for threads that have no highlight: comments on the whole item, and Outdated ones. It shows their state as other markers do, and the count when there are two or more. It is dashed and `muted` when all of them are Outdated. Pressing it pins the first thread. The card then offers Previous and Next.

As built (group 7):

- The summary, a step and a text block have no room on their top edge: it is 2 px above their words and 10 px or less below the line before. Their marker stands beside the icons, on the first line, in 32 px always kept there.
- A highlight's marker never moves for an item's. The item's slides left along the edge, or up or down beside the icons.
- `app.css` gives each kind of item its height (`--comment-marker-top`), next to where it puts the icons; `CommentLayer.vue` reads it.
- The count, Previous and Next (icon buttons) are on the line of the quote and Close, 32 px high with or without them. A new version can bring them to an open card, and must move nothing in it. "Made on version N", which comes the same way, never wraps: the time before it is cut short to give it room (task 8.5).
- Previous and Next stay for as long as the card is open, and the card is keyed by the thread it was opened for, so stepping, or a thread leaving the marker, keeps focus.
- A marker with focus that goes, as when its words become Outdated, hands focus to its thread's new marker or row, without scrolling.

### D19. Clicks on Highlighted Words

Clicking a highlight inside an option or its label opens the thread and never picks. The surface listens in the capture phase, and prevents the default and stops the event, for every click of a double-click too: an option's name is in a label, which would pick by itself. Links and controls still work. The rest of the card picks.

### D20. Repainting

A `MutationObserver` on each root schedules one repaint per frame, which finds every thread's place in one walk per part. Places are ordered by root first (the article's in DOM order, with a report's body where it stands in the article), then by range within a root: ranges in different roots can't be compared (`compareBoundaryPoints` throws). Highlights, markers and the index all use that order. Changes inside the comment surface itself are ignored. A page with no comment has nothing to place, so its items aren't listed, its texts aren't read, its changes aren't watched, no layer is drawn, and the surface hands the page nothing. Nothing is repainted or shown while a pointer is down in a selection. A repaint opens a code fold only for a comment newly placed there, as today, never one you closed. Show is a request to see the comment, so it does open one, or a collapsed diff file: it opens it, waits for it to be drawn, then scrolls and places the card. The `::highlight` rules move to `web/src/comment/highlight.css`, which both the document and the report's shadow root load.

### D21. Keyboard

Each item's icons form a toolbar. In a question (or a `choice` or `multi` input), the question's and its options' toolbars share one roving Tab stop: Left and Right move between Comment and Ask, Up and Down between the question and its options, Home and End to the ends. Every other item is one Tab stop.

While the selection control shows and focus isn't in a control or box, Tab goes to it first. In the report this came from DOM order, which a form can't give.

The 6 px margin belongs to the toolbar element, so a click on it reaches no label.

Closing a box opened from an icon, Send included, returns focus to that icon. If its item has gone from the page, focus goes to its question's icon, or else to the page's heading.

A new version can draw another item in the same elements: plan sections and blocks without an id are drawn by position. So "that icon" is the same verb's icon on the same item, wherever it is now. A block without an id is found by its name when another block has its place.

Focus resting on an icon follows the same rule. When a version or a state patch moves the item, focus stays on, or goes back to, its same icon, without scrolling. With the item gone it goes where a closing box would send it, the question's icon or the page's heading, rather than falling to the top of the document, from where the next Tab would start the page again. If the item was changed in place (a renamed section, say) or replaced and its icon still has focus, it stays there, since moving it would be the surprise. Focus you moved away yourself is left alone.

### D22. The Ask Pill

One pill, in this order: replies unseen, then waiting.

- **Unseen, all from Asks:** "The agent answered", or "The agent answered in N threads". Any other mix keeps "The agent replied" wording.
- **Waiting:** a person's Ask thread that awaits the agent and has no unseen reply. "Waiting for the agent's answer", or "Waiting for N answers".
- An Ask's reply is seen when it is in sight in its open card, or Show is pressed. In sight: at least half of it, or enough to fill half its card or sheet, shows inside both the card and the window, with nothing over most of that (a dialog, say), in a tab that is itself in view. Until then it stays unread, and it is read once it comes into sight. Its list row coming into view isn't enough, unlike other comments: the pill is the owner's cue.
- If the pill goes while focus is on Show or Hide, focus moves to the thread's list row, without scrolling, as Show's does today.
- Hide, on both Ask forms, hides the pill in this tab until you send an Ask or a message in an Ask's thread, or a new reply arrives.
- An Ask that is set aside or not sent stops the wait. The list says why. "Not sent" means the Ask itself: a refused reply on an Ask the agent still has leaves it waiting. Its row and its marker's name then say both, "Reply Not Sent (code), waiting for the agent", with the clock, and the row has Dismiss for the reply; the pill waits. A refused Ask, or a refused reply once the agent has answered, says "Not Sent (code)".

As built (group 9):

- Hide is kept per page for the tab, with the number of replies known then, so it outlasts leaving the page and coming back but not a reload. So is what you haven't read of your Asks, answers that came while you were away included. Unread replies to messages and plain comments are still forgotten when you leave.
- While an unread answer is in an open card, the page looks every half second whether it is in sight, since scrolling, a dialog or another card can each change that. No timer runs otherwise. Show scrolls the card to the answer.
- With two or more threads in the pill when it goes, focus moves to the last of them. When only the focused button goes (an answer read while others wait, or a message's reply making it a reply pill), focus moves to the pill's other button. An Ask and its answer that come in one read change the pill once, so Hide keeps focus.
- In a window under 40 rem a compose box holds the sheet, so no card can open. The pill then has no Show, whatever the reply is to, and nothing is read; Show is back when the box closes. If the window narrows while focus is on Show, so that the box takes the sheet, focus goes to Hide, or to the thread's row when the pill has no Hide (group 10).
- The hidden status keeps its one line, "The agent replied", for an answer too ("Replies Are Announced"). The wait is not announced: sending has just said "Question sent".
- What Tab or an arrow key moves focus to stops above the pill, which can now stay for long. The scroll padding for that is there only while the key press is handled: left on, it would scroll the page as you type near the window's edge. The pill doesn't print.

### D23. What the Agent Is Told

The skill says: answer an Ask in its thread and change nothing because of it; treat a comment as feedback, act on it within the work and say so in its thread; neither is a yes to an outward write or anything else consequential; comments and messages on an older version are not stale; read the comments delivered with a Submit before acting on it; while the owner still has the page to answer, reply rather than publish a new version for each comment; take until none are held, since comments come in bursts.

As built (group 10): where a comment contradicts the Submit it came with, the agent holds back that part, says so in the thread, does the rest and asks about that part in the next round, since a comment is never a yes: not to an outward write, nor to anything else consequential, such as a delete, a merge or a paid change. An Ask holds nothing back. Messages and comments never close a question page. A page where the agent replied in a thread, an Ask's or any other, since the owner last wrote to it is kept, since deleting it deletes the reply.

### D24. Comments Don't Touch the Form

A comment never blocks Submit, changes Waiting on You, stages anything or unlocks a read-only form (D13 of 12/17/2026). Icons and selections work while the form is read-only and on a closed page.

## Global Constraints

- **Schema stays at 11.** No migration, route or event. `data` and `anchor` stay JSON columns.
- **Limits:** quote 500 characters, text 4,000, answer data and anchor 32 KiB each, a delivery 8 answers and 9,000 UTF-16 units. All unchanged.
- **Compatibility:** a report comment without `item` is valid forever. An older build keeps comments, apart from its 7-day pruning, but knows nothing of `item`. It takes a comment on a report's summary words for one on the body: it highlights matching words there, or lists it as "Text not found". It shows no other comment on an item.
- **The report's DOM is untouched** by comments, as today. On other pages the layer adds nothing inside a marked part.
- **CSP unchanged.** No inline style in `.blocks-page`, no new Trusted Types policy, no HTML sink. Quotes and names are text nodes.
- **Tokens:** existing `--ao-*` only.
- **Words:** "Comment", "Ask", "Comment on <name>", "Ask about <name>", "Send", "Reply", "Previous", "Next", "Hide", "Made on version N", "Outdated", "Not shown now", "Waiting for the agent's answer", "Waiting for N answers", "The agent answered", "The agent answered in N threads", "The agent answers here and changes nothing.", "Reply Not Sent (code), waiting for the agent", "Edit Text", "Show Text", "Show Rendered". "On version N" and "Text not found" go.
- **Logs hold ids only.** No quote, item name or comment text.
- **No absolute local paths; unsigned commits; the clean-room rule.**

## Interfaces per Task Group

### Group 1: Anchors and Ask in the Service

- Consumes: `check_answer(page_type, version_data, kind, data, anchor)`.
- Produces, in `shapes.rs`: `CommentAnswer {text, ask: Option<bool>}` (only `true` accepted); `Anchor {item: Option<CommentItem>, part: Option<String>, start: Option<u64>, end: Option<u64>, quote, code: Option<CodeAt>}`.
- Produces, in `comment_items.rs`: `CommentItem` (an enum tagged by `kind`), `CodeAt {file, side, line, last}`, `check_item(page_type, &PageData, &CommentItem, part: Option<&str>) -> Result<(), Error>`.
- Fixture: `comment_items.json`, `[{type, data, state, items: [{item, name, parts}], refused: [{anchor, path}]}]`. `parts` maps each part the item has to its text: a list, a table's cells or the result's rows joined in document order with nothing between, as D16 counts offsets. `items` lists every item of the page once, in the order drawn: the summary, the result, then the page's own body. Texts drawn as Markdown hold none, so written and drawn are the same. A number in a cell is its drawn text, as `numberText` (`web/src/blocks/context.ts`) writes it: thousands grouped by commas and every digit of the fraction kept, so `1234.5` is `1,234.5`; an empty cell adds nothing.

### Group 2: Threads and Retention

- Consumes: Group 1's comment data.
- Produces: `ThreadEntry.ask: Option<bool>`; `Entry::role` without the page type.

### Group 3: What Starts a Run

- Consumes: `data_json.$.ask`, `$.thread`.
- Produces: `plain_sql!`, `starts_sql!`, `waiting_sql!`; `claim_for_run`, used by `open_run` in place of `claim_in`; `OpenedRun {run, claimed, lead: usize, cut_off}`, with `claimed[..lead]` the lead.

### Group 4: The Comment Surface

- Produces, in `web/src/comment/`: `anchor.ts`, `threads.ts` (from `comments.ts`), `layer.ts`, `finish.ts`, `highlight.css`, `CommentSurface.vue` and the moved `CommentControl`, `CommentBox`, `CommentLayer`, `CommentSheet`, `CommentStatus`, `ThreadCard`.
- `CommentSurface` props `{page, roots: Root[], unseen}`; emits `comments`, `seen`; exposes `showThread(id)` and `drawn(how)`. `Drawn` is `filled`, `recoloured` or `charted`; it and `Root` are in `roots.ts`. `Root = {node: ShadowRoot | HTMLElement, host: HTMLElement, body: boolean}`, where `body` means the whole root is the report's body. Group 4 passes the report's shadow root, group 5 the article too. From group 5 `roots` is a function that reads them, `() => readonly Root[]`: they are known only once the page is drawn, and as a prop they would draw the whole page again.
- `ReportView` keeps the report body and emits `root(node, host)` and `drawn(how)`, which `PageView` passes to the surface.

### Group 5: Items, Parts and Places

- Consumes: Group 1's fixture; Group 4's surface.
- Produces, in `web/src/comment/items.ts`: `type Item`, `itemKey(item)`, `itemsOf(page): ItemInfo[]` with `ItemInfo {key, item, name, parts, live}`.
- Produces, in `anchor.ts`: `Anchor` with `item?, part?, start?, end?, code?`; `readTexts(roots): Texts`, which walks each marked text once; `placeOfThread(thread, items, texts, shown): Place`, given those texts so one read serves every thread; `selectionAnchor(texts, items, range)`, giving the anchor, the range and the text of a selection, or null where it offers nothing.
- Produces, in `web/src/text/Markdown.ts`: `markdownText(text)`, Markdown's text as it is drawn. In `threads.ts`: `CommentsShown.hidden: ReadonlySet<string>`, the comments whose item isn't drawn now.
- Produces, in `context.ts`: `provideComments`, and `useComments()` returning `{item(item): attrs, part(name): attrs}`, both giving nothing without a provider. They take the item each call, since several components draw items in a loop.

### Group 6: Icons, Ask and the Keyboard

- Produces: `CommentTools.vue` (`{item, name}`), `ToolsTip.vue` (their one tooltip, `{host}`), `roving.ts`; `verbs.ts`: `Verb = 'comment' | 'ask'` and `VERBS`, each verb's words; the surface's `start(verb, target, opener?)`, with `target = {anchor, version, at}`.
- Produces, in `items.ts`: each kind's own `…Info` function, `blockName(block, path)` and `nameOf(name, info)`; in `context.ts`, `useComments().on`.
- Produces, in `threads.ts`: `takesReply(thread)`, D13's Reply rule. In `web/src/icons/Icon.vue`: `drawIcon(name, size, label)`, an icon's elements without a component of its own.
- `CommentThread.ask: boolean` and `byPerson: boolean` (from `made_by_person`; an outbox item is yours).

### Group 7: Item Markers and the List

- Produces: `CommentsShown.places: ReadonlyMap<string, Sits>` in place of `located` and `hidden`, those with a place first, in page order. `Sits = Place['kind'] | 'folded'`: the list needs each comment's order and kind, and a map of ranges would redraw the page view on every repaint. `folded` is a placed comment in a folded group, which says "Not shown now".
- `ItemMarker.vue`; in `layer.ts`, `ItemMark`, `Spot` and `placeItemMarker(spot, width, height, taken)`, and `spreadMarkers` takes a `limit` for each marker. `CommentLayer` takes `marks` and exposes `itemMarkerBox(id)`.
- `ThreadCard` takes `step?: {at, of}` and emits `step`.
- `BlocksPage` exposes `reveal(key): Promise<void>`, which opens the folded groups around an item, and the item's own, reached through `PageView`'s body component.

### Group 8: Drafts as Text

- Produces: D9's rule sets only a draft's starting state in `Draft.vue`, once its staged work is restored. After that only Edit Text, Show Text and the form becoming read-only (which closes the box) change it. A new version never closes an open box.
- `Draft` takes `restoring?: boolean`, true while `PageView` still checks your stored work, so the rule waits for it.
- `CardQuote.vue` takes `quote`: a thread card's first line, a button when the quote is cut (task 8.5).

### Group 9: The Ask Pill

- Consumes: `CommentThread.ask`, `awaiting`; `replyNotes.ts`.
- Produces: `pillOf(notes, threads, hidden): Pill`, `Pill = {kind: 'none'} | {kind: 'waiting', count} | {kind: 'answered' | 'replied', count}`, where `notes` may be undefined before the first read; `pillThreads`, with the same arguments, the threads it counts; `isYourAsk(thread)`; `joinAgain(before, replies, asks)`, the first read of a page this tab left; and `sightOf`'s last two arguments, the Asks' threads and whether a reply can be read in its card.
- `inSight(row): boolean` (`web/src/comment/sight.ts`): whether an answer's row in a card can be read now.
- `pillHidden` and `pageNotes` (`web/src/answer/pillHidden.ts`): the replies known when Hide was pressed, and the notes, by page. `ReplyPill` takes `{pill, arrivals, boxed}` and emits `show` and `hide`.
- `CommentSurface` emits `asked` when you send an Ask or a reply in an Ask's thread, and `box` as a compose box takes or leaves the sheet, and `showThread(id)` says whether the card opened.

### Group 10: The Skill, Accessibility and Docs

- Produces: `threadWord(thread: Pick<CommentThread, 'state' | 'awaiting'>): string` (`web/src/comment/threads.ts`), a thread's words on its marker and its index row; `stateWord` stays the words of one state. `forgetPill(id: string): void` (`web/src/answer/pillHidden.ts`) drops what the tab keeps of a page that is gone.
- The Comments index caps its state column at 15 rem, so a long state wraps, and keeps at least 10 rem for the comment's text. Its narrow layout starts under 48 rem, not 40.

### Group 12: Branch Review Fixes

- Produces, in `anchor.ts`: `itemNow(item, name, items): ItemInfo | undefined`, the item once called `name` on a page that may have a newer version (D21).
- Changes: `showThread(id): Promise<boolean>`, since it may wait for code to open; `unfoldTouched(root, ranges): boolean`, whether any fold it told to open was closed; `AgentHost::delivery_text(claimed, more)`, where `more` says that more answers may be held.

## Review Focus

- **Picking.** No comment gesture may change a staged pick, and no pick gesture may be lost: the icons' margin, highlighted words in a label, a drag that starts in a label, a locked form.
- **The run rules.** Riders never start a run, never crowd out a starter, and take no failure when the lead can't be shown. Once the run has its text, a failure counts for every answer in it, as before.
- **Same rules on both sides.** The Rust and TypeScript item lists agree through the fixture.
- **What an old comment lands on.** Never on the wrong words: strict across versions, strict on live text.
- **Nothing moves by itself.** Repaints, the pill and markers never scroll, open or take focus.
- **The extraction (Group 4)** changes no behaviour.

## Risks and Trade-Offs

- **Many buttons on big block pages** (300 blocks make 600). They are plain buttons with one shared tooltip, not a component each. Group 6 measures a 300-block page before and after and records it. The bar is 200 ms p95, as for page load.
- **Highlighted words don't pick.** On an option commented heavily, less of the card picks. The rest and the radio still do.
- **Positions shift.** A section or block without an id can shift. The quote rule then makes the comment Outdated, not wrong; a comment on a whole block by position does too, unless the block there now has the same name, when it can land on that twin. A renamed block without an id loses its whole-block comments to Outdated the same way. The skill already asks for ids.
- **An Ask nobody answers** keeps its waiting pill each time the page opens. Hide covers it. The reconnect work and `add-comment-resolve` shorten it.
- **Bursts.** Each comment can wake an idle session. The skill says to take until none are held. The reconnect work was told.

## Migration Plan

- No data step. Report comments made before show as before, and older-version ones start carrying.
- Going back a release needs no step. The older build hides comments on items, except one on a report's summary words, which it draws on matching words in the body, if there are any (Global Constraints). It prunes unthreaded ones after 7 days again. If it prunes one you had replied back to before any agent reply, that thread can no longer be read or replied to, even after upgrading again.
- After the merge, with the owner's yes: install the release and run the hands-on check (`tasks.md`, Workflow Follow-Up).

## Ordering and Overlap

Checked 12/23/2026: `origin/main` is `1a95c0cb`, merged into this branch. `add-issue-parity` is in it. No pull request is open.

| Work | Shared Files | Order |
|---|---|---|
| `fix-narrow-nav` (being built on its own branch) | `web/src/app.css`, `DESIGN.md`, `web/src/icons/map.ts`, `web/e2e/{layout,a11y}.spec.ts`, `docs/architecture/README.md`, `docs/roadmap.md`, the `browser-ui` spec (other requirements) | Merge it first. It is small and restyles the page header, whose summary gets icons here |
| `add-session-reconnect` (being built on its own branches) | `plugin/skills/agent-office/SKILL.md`, `crates/agent-office/tests/plugin_files.rs`, `crates/agent-office/src/cli/mod.rs`, `docs/`, the `claude-code-plugin` and `cli` specs (other requirements) | Either order; whichever lands second rechecks |
| `add-listening-display` (planned on its own branch) | `web/src/app.css`, `web/src/icons/map.ts`, `DESIGN.md`, `crates/agent-office/src/service/{runner,browser_api}.rs`, `crates/agent-office/tests/browser_api.rs`, `docs/`, the `browser-ui` spec (other requirements) | Either order; whichever lands second rechecks |

None of them adds a migration.

Rechecked 12/23/2026 after approval: `fix-narrow-nav` is built but not merged. The owner said to start the service groups (1 to 3) ahead of it, since they share only docs with it. Groups 4 on wait for its merge.

Task 0.1 checks again before any code, and the last group again before the pull request.

Last check, 12/23/2026, before the branch review: `origin/main` is `ec545267`, already in this branch, and no pull request is open. `add-listening-display` is still a plan.

Merged 12/23/2026, after the branch review: `origin/main` at `c4a57520`, with `fix-deleted-page-still-listed` (PR 28, `PageView.vue` and the page list) and a test fix (PR 27). One import and the roadmap's summary conflicted; no requirement is shared.

## Assumptions

- The owner reads pages in a Chromium browser, as `add-comment-popover` assumed (`getComposedRanges`, CSS highlights).
- Comments on `work` pages reach only the summary (D6), so the Work Status board gets nothing on its rows.
- An agent may post comments with `agent-office answer --kind comment`, `ask` included. They never start a run or raise the pill, because they aren't person-made.

## Open Questions

None. The owner approved the plan on 12/23/2026 and answered its one question: comments are kept as long as their page (D13).

## Baseline

12/23/2026, at `115a21e6`, before any code: every Acceptance command passes. Rust 929 passed and 3 ignored; web unit 463 passed; browser 384 passed. Nothing pre-existing fails.

12/23/2026, at `a52eed3c`, with `main` (`ec545267`) merged in and groups 1 to 3 built: Rust 978 passed and 3 ignored; web unit 463 passed; browser 392 passed. `page_load_p95_under_200ms` failed once at 258 ms on a heavily loaded machine. In four alternating runs under that load, `main` gave 167 to 278 ms and this branch 165 to 183 ms, with equal medians, so the load is the cause.

12/23/2026, page load with the item icons (group 6) against group 5's commit (`2c03393a`), in alternating pairs of 20 loads each, both debug builds, on a machine under heavy load:

| Page | Pairs | Group 5, Median p95 | Group 6, Median p95 | Median Difference Between Medians |
|---|---|---|---|---|
| The plan of `page_load_p95_under_200ms` | 6 | 118 ms | 119 ms | +1.4 ms |
| 300 blocks (text, callouts, tables, fields) | 14 | 141 ms | 158 ms | +11 ms |

The plan page stayed under 200 ms in every run. The 300-block page went over in 2 of 14 runs on each build (group 5 at 226 and 285 ms, group 6 at 201 and 211 ms), so the load is the likelier cause there. The +11 ms is real: about 0.04 ms an item, for the 600 buttons themselves. Two savings are in it: each verb's drawing is made once and copied, and hidden drawings aren't laid out. Leaving the drawings out altogether saved nothing more. Three more pairs on the 300-block page, measured in review at a load of 8 to 10, gave p95s of 107, 118 and 110 ms for group 5 and 119, 119 and 128 ms for group 6.

12/23/2026, at group 8 (`87510d08`): `delete_page_from_header_with_confirm` failed once in the full browser run, the deleted page still in the list after 5 s. Repeated 30 at a time under load, alternating builds, it failed 10 of 120 times on `main` (`ec545267`) and 9 of 120 here, always at that same check. So it predates this change, which doesn't touch `live.ts`. `fix-deleted-page-still-listed` has since fixed it on `main`.

12/23/2026, at `c1ef0362`, groups 1 to 10 built: every Acceptance command passes in one run, with no reruns. Rust 980 passed and 3 ignored; web unit 494 passed; browser 482 passed; page load p95 94 ms.

12/23/2026, with the branch review's fixes (group 12): every Acceptance command passes in one run, with no reruns. Rust 983 passed and 3 ignored; web unit 498 passed; browser 487 passed; page load p95 99 ms.

12/23/2026, page load against `main` (`ec545267`) at `c1ef0362`, six alternating pairs of 20 loads, both debug builds, load average 5 to 9: the plan page's median was 1.1 to 5.6 ms higher (p95 96 to 107 ms against 92 to 101 ms), and the 300-block page's 12 to 18 ms higher (p95 119 to 132 ms against 107 to 119 ms).

12/23/2026, at `0b6ba529`, with `main` (`c4a57520`) merged in, every review fix and the archive: every Acceptance command passes in one run, with no reruns (the change itself is validated with `openspec validate --all --strict` now). Rust 984 passed and 3 ignored; web unit 500 passed; browser 489 passed; page load p95 95 ms.

The same at `a560690c`, the last commit that changes code: Rust 984 passed and 3 ignored; web unit 500 passed; browser 492 passed, with no reruns; page load p95 95.1 ms.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1, 12/23/2026 | Service side, fresh | 4: a Submit turned riders into starters, so older comments could still crowd it out; two unmodified requirements contradicted the claim order; a run's fixed note told the agent to do what an Ask asks; the anchor's form let arrays, extra fields and `null` through | D14 keeps "may start" and "goes first" apart, with a lead; Run Input and Claim Order modified; the note covers Asks; D12 lists the strict form |
| 1, 12/23/2026 | Browser side, fresh | 7: a block without an id couldn't be matched by type; code, diff and group titles can't be selected; a triple-click was refused; tests that change weren't named; a sent draft edit opened a disabled box; the pill left focus nowhere and couldn't tell whose Ask it was; roots and the layer's place were undefined | D11, D15, D16, D17, D9 and D22 say each; tasks name the tests; seven more requirements modified |
| 2, 12/23/2026 | Whole change, fresh | 3: Reply was offered on an agent's own comment, which the service refuses; places in a report's body and in the page around it had no common order, and comparing them throws; the draft box rule, read as live, kept a box open or closed one in use | D13 and the card specs say "a comment you made"; D16 and D20 order by root, with a new test; the rule sets the starting state only |
| 3, 12/23/2026 | Whole change, fresh | None: "No further material findings" | Six minors taken: D9, D16, D17, tasks 6.2 and 8.1, and one scenario's order |
| Branch review, 12/23/2026, at `19d1ca49` | Six reviewers and a verifier | 4: a quote could take in hidden text after a fold or a diff file; Show left code you had closed shut over its comment; a long word in a plan heading ran under the icons; a run's note didn't say that a comment is never a yes | All four, and 11 minors, in `tasks.md` group 12; D11, D14, D16, D17, D20, D21 and D23 say what changed |
| Confirmation, 12/23/2026, at `193cec97` | Two fresh reviewers, over the fixes and the merge of `main` | None in the code: "No further material findings". The drafted pull request text had old test counts | Nine minors taken, in `tasks.md` 12.15 and 12.16 |
| Confirmation, 12/23/2026, `4e55344b` to `a560690c` | The browser-side reviewer again, four passes over those minors' fixes | Three, each found and fixed in turn: an old quote after text changed in place, a selection lost to late colours, Escape undone by an opened fold. Closed at `a560690c`: "No further material findings" | `tasks.md` 12.17 to 12.19 |
