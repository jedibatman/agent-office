# Design: Add Message Replies

## Context

See the proposal for why. What the code does today:

- **Messages and comments are answers.** A `message` (any page type) and a `comment` (reports only) are rows in `answers`, with `data_json` `{text}` checked by `TextAnswer` in `crates/ao-core/src/shapes.rs` (`deny_unknown_fields`). They move Held → Claimed → Taken like a Submit, and reach the agent through `take` and the hooks as one JSON line each: `{id, page, version, kind, data, anchor, made_ms, by_person}` (`Line` in `crates/agent-office/src/cli/take.rs`; `delivery_text` in `crates/agent-office/src/cli/hook.rs` prints the same line).
- **The agent can't answer back in place.** Its only replies are live state (`status`, `result`, `closed`), a new version, or chat. The page draws state at the top; the message box and Answers and Messages sit at the bottom (`web/src/views/PageView.vue`), and `AnswerList.vue` shows every answer as one flat list sorted by `made_ms`.
- **Retention.** `Store::prune` (`crates/ao-core/src/answers.rs`) deletes Taken and SetAside answers 7 days after they finished (`KEEP_FINISHED_MS`), except a Taken person-made Submit to the current version. It runs hourly.
- **Delete.** `Store::delete_page` (`crates/ao-core/src/pages.rs`) deletes answers, versions, state and the page in one transaction. Foreign keys are on (`db::open`).
- **Events.** `Event` in `crates/ao-core/src/events.rs` has seven kinds plus `Resync`. The browser's page view reads again on `page_changed`, `answer_changed` and `page_deleted` for its page (`web/src/live.ts`); `runner.rs` matches `Event` exhaustively in `names_session`.
- **The screen.** browser-ui "Nothing an Agent Does Moves the Screen" forbids any event-driven scroll, focus move or route change. Toasts sit bottom right in a polite live region and mean another page needs you (browser-ui "Toast When a Page Starts Waiting").

Where the code differs from what the plan request assumed:

- **Messages have no lower length bound in the service.** `encode_answer` checks only `> 4,000` characters; an empty `{text: ""}` from the socket is stored. Only the browser refuses blank text (`MessageBox.vue` trims and needs at least one character). Replies get both bounds in the service: 1 to 4,000 characters, not only white space (Global Constraints).
- **No delivery-text code changes.** The thread rides in the message's `data` (D2), so `take` and the hooks show it with no edit to `hook.rs` or `take.rs`. The overlap with `add-agent-host-seam` is smaller than expected: a new test in `crates/agent-office/tests/hooks.rs`, not an edit to the delivery text (Ordering and Overlap).
- **`Socket Routes` is edited by the seam branch.** Its `agent-socket-api` delta modifies that requirement, so this change adds the reply route as its own requirement rather than editing the route list.

## Goals / Non-Goals

**Goals**
- A reply shows directly under the message or comment it answers, live, without moving the screen.
- The owner's reply-back is an ordinary message: held, claimed, taken, delivered once, with its thread visible to the agent.
- Threads last as long as their page.
- The reply store can later take comments anchored on any page type (item 3) without a new table.

**Non-Goals**
- Comments on non-report pages, or anchored to lines (item 3).
- Markdown in the owner's messages and reply-backs: those stay plain text. Only agent replies are drawn as the same Markdown as summaries (D16).
- Writing to a thread from `agent-office thread`: it only reads (D17).
- Editing or deleting a single reply, or folding old threads on long-lived pages.
- Notifications or toasts for replies.
- Changes to the delivery text, `take`'s line shape, Waiting on You or unattended reopen.

## Decisions

### D1. Replies Live in Their Own Table (Owner, 12/10/2026)

Agent replies go in a new `replies` table, not a column on `answers` and not page live state. The plan request recommended the column; the owner chose the table. Making it work well:

```sql
CREATE TABLE replies (
    seq        INTEGER PRIMARY KEY AUTOINCREMENT,
    id         TEXT    NOT NULL UNIQUE,
    page_id    TEXT    NOT NULL REFERENCES pages (id),
    to_id      TEXT    NOT NULL REFERENCES answers (id),
    thread_id  TEXT    NOT NULL REFERENCES answers (id),
    session_id TEXT    NOT NULL,
    client_id  TEXT    NOT NULL,
    text       TEXT    NOT NULL,
    made_ms    INTEGER NOT NULL,
    UNIQUE (page_id, client_id)
) STRICT;

CREATE INDEX replies_by_thread ON replies (thread_id);
CREATE INDEX replies_by_page ON replies (page_id, seq);
```

- `seq` gives the stored order, as `answers.seq` does; `id` is a ULID (`ReplyId`).
- `to_id` is the answer replied to; `thread_id` is the thread's first entry. They differ only when the target is a reply-back (D6).
- Both point at `answers (id)` (unique, so a valid parent key). With foreign keys on, a prune or delete that would leave a reply pointing nowhere fails loudly instead of orphaning it. Delete removes replies first (D3).
- `session_id` is the session that wrote it, kept for the dedupe rule and the log; no read returns it.
- Client ids are unique per page among replies, a namespace apart from answers' client ids.
- The migration is plain (`rebuild: false`): a new table needs no rebuild and no `.pre-vN` backup.

A reply is not an answer: it has no status, is never claimed or delivered, and doesn't count for Waiting on You, held counts or reopen.

### D2. A Reply-Back Is a Message That Names Its Thread (Owner, 12/10/2026)

The owner replies back through the page's main message box (D11). That reply-back must reach the agent through the normal held, claimed, taken path, so it stays a `message` answer. It records its thread as an optional field in its own payload: `data` becomes `{text, thread?}` for messages, `thread` the id of the thread's first entry.

Why `data.thread`:
- **No change to `answers`.** No migration on the busiest table, no new column in `answers_for_page`, `Claimed` or `AnswerView`.
- **The agent sees it for free.** `take` and the hooks print `data` as stored, so the thread appears in every delivery path, including a reopened run's input, with no code change and within the budget (D9).
- **Dedupe still works.** `submit_answer` compares `data`, so a resend with the same thread returns the same answer, and one with another thread is `client_id_reused`.
- **Prune can read it.** SQLite's JSON functions (already used in `waiting_on_you` and `not_in_open_run_sql`) find thread members with `json_extract(data_json, '$.thread')`.

Alternatives:
- **A `thread_id` column on `answers`:** a plain `ALTER TABLE ADD COLUMN`, a clean foreign key, but it changes the answers table and three readers, and the agent would still need it added to the take line, which browser-api "Client Ids Only in the Page Read" pins to exactly eight fields.
- **A row in `replies` for each reply-back:** keeps threads in one table, but the reply-back would then need its own delivery path or a second write in the submit transaction. Rejected: two stores of one fact.
- **The comment `anchor` field:** messages must have no anchor (`check_answer`), and the anchor means "where in the report". Rejected.

The check (submit rule 4, after the payload shape, in the same transaction): a new `MessageAnswer { text, thread: Option<String> }` replaces `TextAnswer` for messages only (comments keep `TextAnswer`, so a comment with `thread` fails at `thread`). An explicit `null` is refused (`present_text`, as block notes do). When `thread` is present, `submit_answer` reads the answer it names and refuses with `InvalidData{path:"thread"}` unless: the message is person-made; the named answer is on the same page; it is a person-made `message` or `comment`; it names no thread itself; and at least one reply has it as `thread_id`. The last rule means the Reply control only exists for real threads, and every thread a reply-back names is one prune already keeps (D3).

### D3. Threads Are Kept Until Their Page Is Deleted (Owner, 12/10/2026)

`prune` keeps its rules, and also never deletes:
- an answer that some reply names as `thread_id` (a thread's first entry), whatever its status or age;
- a `message` whose `data_json` has a `thread` (a reply-back).

```sql
DELETE FROM answers
 WHERE (<today's taken and set-aside conditions>)
   AND NOT EXISTS (SELECT 1 FROM replies r WHERE r.thread_id = answers.id)
   AND NOT (kind = 'message' AND json_extract(data_json, '$.thread') IS NOT NULL)
```

Every `to_id` is either a thread's first entry or a reply-back, so both foreign keys stay valid. Replies themselves are never pruned. `delete_page` deletes `replies` for the page first, then answers, versions, state and the page, in its one transaction; a page published again under the id starts with no replies, and old reply client ids are free again.

A message nobody replied to keeps the 7-day rule. If the agent replies to it after it was pruned, the reply fails with `invalid_data: to`; the skill says to reply when acting, and to use `status` for anything older.

**Accepted consequence: growth.** A page that is never deleted keeps every thread forever. The Work Status board is never deleted (work pages need `--force`, and the skill keeps the board), so its threads only grow, and so does its page read, which returns every answer and reply. At an assumed 10 threads a day of 3 entries at about 1 KB each, that is about 30 KB a day, about 11 MB a year, in the store and in that page's read. The owner accepted this on 12/10/2026 by choosing "kept until the page is deleted". Folding old threads is a possible later change, not part of this one.

### D4. An Arrival Pill, Never a Scroll (Owner, 12/10/2026)

When a reply lands and its thread is not in view, a pill at the bottom edge of the page says the agent replied, with Show. The page never scrolls on its own. Show scrolls to the thread and moves focus there. The pill goes once the thread comes into view or Show is pressed. A reply already in view gets no pill. It is not a toast: toasts mean another page needs you. Mechanics in D12.

### D5. What an Agent May Reply To (Owner, 12/10/2026)

A person-made `message` on any page type, or a person-made `comment` on a report page. Not a Submit (`answer` kind): its outcome stays in the result box. Not an agent-made message. Anything else is `invalid_data: to`. The target check reads the page type too, though comments exist only on reports today, so item 3 widens one rule rather than finding it.

### D6. Threads Are One Level (12/10/2026)

A thread is its first entry (the owner's message or comment), then agent replies and the owner's reply-backs in time order. A reply whose target is a reply-back gets that reply-back's `thread` as its `thread_id`, and `to_id` the reply-back, so it lands in the same thread. A reply-back always names the first entry, never another reply-back or a reply. Replies have no ids an answer can name: an agent can reply only to answers.

Order inside a thread: by `made_ms`; at the same millisecond the owner's message first, since a reply to it can't come before it.

### D7. The Reply Route and Command (12/10/2026)

**Store.** `Store::reply(ReplyInput) -> Result<Replied, Error>` in a new `crates/ao-core/src/replies.rs`, in one write transaction, checking in order:
1. The client id is 1 to 128 bytes (`invalid_data: client_id`); then dedupe: an existing `(page, client_id)` with the same session, `to` and text returns its `{id, thread}`; anything else under that id is `ClientIdReused`. First, like answers, so a retry always gets its reply back.
2. The page exists (`NotFound`) and the session owns it (`NotOwner`).
3. Text: over 4,000 characters is `TooLarge{what:"chars"}`; empty or only white space is `InvalidData{path:"text"}`.
4. The target (D5, D6): `InvalidData{path:"to"}`, which also covers a `to` that isn't a ULID.

It stores the reply with `made_ms` from the service clock, queues `ReplyAdded` (D8) and commits.

**Socket.** `POST /pages/{id}/replies` with `{session, to, client_id, text}` (all required, `deny_unknown_fields`) replies `{id, thread}`. `session` goes through `SessionId::parse`; an undecodable page id is `invalid_data: id` as on the other page routes. Status codes follow "Error to HTTP Status". The INFO log line carries the route (`reply`), page id and reply id; a refusal carries the code. Text is never logged.

**CLI.** `agent-office reply <page> --to <answer-id> --text <file|-> [--client-id X] [--session S]`:
- the session from `SessionArg` (exit 2 when missing or bad);
- a page id outside `[a-z0-9-]{1,64}` exits 2 before any request, as `delete` does;
- `--text` is read as UTF-8 from the file or stdin; invalid UTF-8, a missing `--text`, or a file that can't be read exits 2; every `\n` and `\r` at the end of the text is removed (`trim_end_matches(['\n', '\r'])`; a heredoc file ends with one), and nothing else: leading text, inner line breaks and spaces before the final breaks stay; nothing else is checked locally, so the service is the one place the rules live;
- `--client-id` defaults to a new ULID;
- prints `{"id", "thread"}`; refusals exit 3 with `{code, detail}`, unreachable 4, a 5xx 1 (the Exit Codes and Output rule).

`--to` takes the answer id the agent got as `id` in a take line. The command is named `reply`, not an `answer` kind, because it is not an answer: nothing is held for anyone.

### D8. A New Event, `reply_added` (12/10/2026)

`Event::ReplyAdded { reply: ReplyId, page: PageId, thread: AnswerId, session: SessionId }`, `session` being the page's owner, sent after commit. A dedupe hit commits nothing and sends nothing; replies deleted with a page send nothing, as answers don't.

Why not an existing event:
- **`page_changed`** carries a `version` and `revision` that didn't change, and every listener acts on it: the list re-reads, the notifier reads Waiting on You (`notify.rs`), and the reopen runner scans for candidates (`wakes` in `runner.rs`). A reply should cost one page read and nothing else.
- **`answer_changed`** needs an answer id and status; a reply has neither, and `wait` and the runner treat a Held status as a reason to act.

Listeners: the page view reads its page again (`live.ts`); nothing else acts. `runner.rs` gains the arm in `names_session` (the match is exhaustive), returning `None` beside `PagePinned`, so a reply never adds its session to `blocked.named` (`runner.rs:544-548`) and the runner doesn't act, as live-updates "Who Listens for Replies" says; `wakes` stays false. `wait` and the notifier match only their own kinds. Older browser bundles ignore an unknown type (live-updates "Session and Pin Events").

### D9. Delivery and `take` Show the Thread Unchanged (12/10/2026)

A reply-back's take and hook line is the usual eight fields with `"kind": "message"` and `"data": {"text": "...", "thread": "<26-character id>"}`. The thread adds `,"thread":"<26-character id>"`, 38 UTF-16 units (11 for `,"thread":"`, 26 for the id, 1 for the closing quote), to that line; `delivery_text` already measures each line against `MAX_TEXT_UNITS` (9,000), so a 4,000-character reply-back still fits alone, and nothing in the delivery code changes. The skill explains `thread` (D13).

### D10. The Page Read Lists Replies (12/10/2026)

`GET /api/pages/{id}` gains `replies: [{id, to, thread, text, made_ms}]` in stored order, read in the same store call as the page and its answers (`get_page` in `browser_api.rs`), so both carry one position. No client id or session id. The page previews route doesn't change: it carries no answers and no replies.

### D11. Threads and the Replying To Chip in the UI (Owner, 12/10/2026)

The chip is the owner's decision. The thread's look is **option A, the owner's pick on the plan page (question `thread_look`, 12/10/2026)**:
- **A (recommended):** entries indented under the first entry with a left rule; agent entries tagged Agent and showing no delivery status.
- **B:** chat bubbles, the owner's on the right and the agent's on the left.
- **C:** a flat list in time order, each reply with a "Reply to: <quote>" line.

The plan and the tasks are written for A. B or C changes only Group 5: the drawing in `AnswerList.vue`, the `app.css` classes, the `DESIGN.md` Threads entry, the guide's wording (task 5.5), the look-specific assertions in `reply_shows_under_its_message` and `a11y_threads_light_and_dark`, and the text of browser-ui "Threads in Answers and Messages" and visual-identity "Threads in the Design" (and its `design_md_covers_threads` scenario). For C, `groupThreads` still groups (the Reply control, `data-reply-id` and the pill need a thread element), but the thread's entries sit in time order beside the other rows with the quote line instead of an indent. The store, routes, events, the chip and the pill don't change with the pick.

- **Grouping.** A pure function `groupThreads(answers, replies)` in `web/src/answer/threads.ts` turns the page's answers and replies into rows: a plain answer row, or a thread (its first entry, then entries). A reply-back whose thread isn't listed (not expected, D3) stays a row of its own. Submits and agent-made messages are never threads.
- **Drawing (A).** `AnswerList.vue` takes `replies` too. A thread is one `role="group"` element with `tabindex="-1"`, an id from the first entry's id, and the name "Thread: " plus the chip quote. The first entry draws as today. Entries are indented under it with a left rule: an agent reply with an Agent tag, its time, its text drawn by the existing `Markdown` component (`web/src/text/Markdown.ts`, D16), no status tag, and `data-reply-id` set to the reply's id; a reply-back as a message row with its status. A Reply button ends the thread.
- **The chip.** Reply calls `MessageBox`'s exposed `replyTo({thread, quote})`, which sets the chip above the text box, scrolls the box into view and focuses it (the person's own input, as the header's Message button does today). The chip shows "Replying To" and the quote: the first 80 code points of the first entry's text, with "…" when cut. The chip's text describes the text box (`aria-describedby`), so a screen reader hears it on focus. Clear removes the chip and focuses the box. While set, the button reads Send Reply and the outbox body's data is `{text, thread}`; the chip clears once the message is handed to the outbox. A refused reply-back (say the page was deleted) shows in the box's pending list as any refused message does.
- **Design.** `DESIGN.md` gets a Threads entry under Components (the indent and rule, the agent mark, the chip, the pill); styles in `web/src/app.css` from `--ao-*` properties only.

### D12. How the Pill Works (12/10/2026)

- **State.** `web/src/answer/replyNotes.ts` holds plain functions over `Notes { known: Set<string>; candidates: {thread, reply}[]; waiting: {thread, reply}[] }`: `readReplies(notes, replies)` records every reply id; on the tab's first read of the page (`notes` undefined) every reply is known and nothing waits; later, each new id joins `candidates`. `settle(notes, inView)` moves each candidate to `waiting` if `inView(reply)` is false and drops it otherwise. `markSeen(notes, thread)` drops a thread from `waiting`. `nextThread(notes)` is the waiting thread with the oldest unseen reply (D18).
- **In view.** `PageView.vue` keeps one `IntersectionObserver` over reply rows (`data-reply-id`). A reply counts as in view when at least half of it is in the viewport, or it covers at least half the viewport's height (a long reply can't be half visible). `AnswerList.vue` sets `data-reply-id` on each agent reply row (D11). A new reply waits only if the observer's first report after it renders says it isn't in view (`settle`), so a reply in view never flashes a pill.
- **The pill.** `web/src/answer/ReplyPill.vue`, outside the article, fixed at the bottom edge, centred, never over the toasts' corner. Text: "The agent replied", or "The agent replied in 2 threads", hidden from screen readers (`aria-hidden`); Show's name is "Show the agent's reply". Replies are announced instead through one visually hidden polite status (`role="status"`, outside `main`), always present: `Notes.arrivals` counts the settles that resolved new replies, in view or out, and the status reads "The agent replied" from the first arrival, with a no-break space added on every other one so the same words are read again; Show or a count going down changes nothing there. Show scrolls the oldest waiting reply's row (`data-reply-id`) into view (`block: 'center'`, or `'end'` when the row is taller than the window; instant), or the thread's element when the row is missing, focuses the thread (`preventScroll: true`), and marks it seen. A page view's `main` always has extra bottom padding (`body:has(.reply-pill-region) .main`), so the pill never covers Send Message and nothing shifts when the pill comes or goes. A thread whose new reply comes into view is marked seen, whether that reply was waiting or arrived in view (`settle` clears the thread of a candidate it finds in view). The pill goes when nothing waits; if focus was on Show then, it moves to the thread just seen (`preventScroll: true`), or to the message box if that thread isn't on the page, rather than falling to the page. The in-view rule is the pure `inViewEntry(entry, windowHeight)` in `replyNotes.ts`. Below 40 rem of width the pill spans the bottom edge and, while it shows, the toasts rise above it (`body:has(.reply-pill) .toasts`).
- **Never moves the screen.** Nothing but Show and Reply scrolls or moves focus. Content added above the viewport is held in place by the browser's scroll anchoring, as new answers already are; `reply_out_of_view_shows_pill_without_moving_screen` and `show_scrolls_to_thread_and_focuses_it` check that what's on screen doesn't move (the message box, and a row mid-window, keep their place in the window).
- **Leaving the page.** The notes reset when the page id or its `created_ms` changes, as the message box's key does.

### D13. The Skill (12/10/2026)

In `plugin/skills/agent-office/SKILL.md`:
- **Rounds, Links and Replies:** answer a person's message, or a report comment, in its thread with `agent-office reply <page> --to <id> --text -`, not in `status`, `result` or chat; `status` stays for "working on it"; a Submit gets no reply, its outcome goes in `result`; `agent-office answer --kind message` is not a reply (it posts a new message from you, and nobody gets a thread).
- **How Answers Reach You:** message `data` is `{"text", "thread"?}`; a message with `thread` is a reply-back in the thread started by the answer with that id; reply to its own `id` and the reply lands in the same thread. `reply` prints `{"id", "thread"}`.
- **Answer Rules:** act once per id still holds; a reply is not an action on a Submit.
- **Lost context:** `agent-office thread <page> <answer-id>` prints a thread's entries as JSON lines, so after a compaction an agent can see what it already said before replying again (D17).
- Replies may use the same Markdown as summaries (code spans, lists), drawn safely (D16).

### D14. Docs (12/10/2026)

Per AGENTS.md "Keeping Docs Current", in the group whose work each one describes:
- `docs/architecture/storage.md`: the `replies` table in the diagram and list, its migration row, and Retention rows for threads and replies with the growth note (group 1).
- `docs/architecture/README.md` (group 1): a component-table row for `replies.rs` (reply, replies for a page, read a thread) beside `answers.rs`; Domain Model and Glossary entries for Reply and Thread; a Known Gaps entry for the accepted unbounded thread growth on pages never deleted, such as the Work Status board (D3).
- `docs/architecture/flows.md` (group 1 for the lifecycle and delete, group 2 for the Replies section): the Answer Lifecycle diagram's "pruned 7 days after" arrows say thread entries are kept until page delete, with a bullet on it; Publish, Answer, Delivery step 4's check order gains the thread check for a message naming `thread`; the Delete text (both the lifecycle bullet and the Delete section's "removes the page, its versions, state and answers") names replies; a Replies section after Publish, Answer, Delivery, which step 8 points to.
- `docs/architecture/concepts.md` (group 2): the Answer Ledger role holds replies too ("every answer, and the agent's replies in their threads"); a Replies bullet in "Agent to Office Service"; "Person-made answers" says a message may name its thread; glossary entries for Reply and Thread. No rule in "Rules That Hold Everywhere" changes: an event still carries ids only, and a reply is not an answer.
- `docs/architecture/bindings/agent-host/claude-code.md` (group 2): the Session Identity row's list of commands that take `--session` gains `reply` and `thread`. Its delivery and hook rows don't change.
- `docs/architecture/README.md` and `docs/operations.md`: `reply` and `thread` in the command lists (group 2).
- `docs/architecture/runtime.md`: `reply_added` in the event list (group 4).
- `docs/guide.md`: threads, Reply and the chip, and the pill under Answering a Page (groups 5 and 6).
- `docs/roadmap.md`: the Replies on Messages row In progress with a link to this change (group 0).

### D15. Room for Comments on Any Line (Item 3) (12/10/2026)

Replies point at answer ids, not at report text, so a later comment kind anchored to "file, line" on any page type gets threads by widening D5's page-type rule. The reply-back's `thread` field, the event and the UI's grouping don't depend on the anchor. Nothing here builds item 3.

### D16. Agent Replies Are Drawn as Markdown (Owner, 12/10/2026)

**The owner's pick on the plan page (question `reply_format`, 12/10/2026): Markdown.**
- **Markdown (recommended):** agent reply text goes through the existing `Markdown` component (`web/src/text/Markdown.ts`), the same renderer as summaries: `marked`'s lexer only splits tokens, the UI builds each element, raw HTML shows as literal text, images as links, links through `safeHref`. Code spans and lists help answers about code.
- **Plain text:** reply text drawn as text, like messages.

The owner's messages and reply-backs stay plain text either way. Plain text would change only Group 5 (the one `Markdown` use in `AnswerList.vue`, browser-ui "Threads in Answers and Messages", the browser-ui MODIFIED "Markdown Fields Drawn as Elements" (dropped), and the `reply_markdown_raw_html_renders_as_text` test) and one line of the skill (D13, task 7.2). The service stores the text as given in both cases.

### D17. An Agent Can Read a Thread Back (Owner, 12/10/2026)

**The owner's pick on the plan page (question `read_back`, 12/10/2026): yes.**
- **Yes (recommended):** `agent-office thread <page> <answer-id> [--session S]` prints the thread the answer starts or belongs to, one JSON line per entry in thread order: `{"id", "kind", "by_person", "made_ms", "text"}`, `kind` being `message`, `comment` or `reply`, plus `to` on a reply and `anchor` on a comment. An agent that lost context after a compaction can see what it already said.
- **No:** the agent relies on the first message's id from its earlier take line.

How it works:
- **Store.** `Store::read_thread(page, session, answer) -> Result<ThreadRead, Error>` in `replies.rs`, a read transaction: the page exists (`NotFound`), the session owns it (`NotOwner`), the answer resolves to a thread's first entry (itself if it can start a thread under D5, its `data.thread` if it is a reply-back, else `InvalidData{path:"answer"}`, which also covers a non-ULID). It returns the first entry, then the replies and reply-backs merged in D6's order: by `made_ms`, and at the same millisecond the owner's entry first; two entries of the same kind at the same millisecond keep their own table's `seq` order. Reply and answer `seq` counters are never compared. It reads statuses but returns none, and never returns a client id. It claims nothing and sends no event.
- **Socket.** `GET /pages/{id}/threads/{answer}?session=`, its two path segments taken with `Result<Path<(String, String)>, PathRejection>` and turned into `invalid_data` naming `id` (bad page id or undecodable path) or `answer`, as `path_page_id` does for one segment, replies `{"thread": string, "entries": [...]}` in the line shape above; refusals per "Error to HTTP Status"; the log carries the route (`thread`), page id and entry count, never text.
- **CLI.** `crates/agent-office/src/cli/thread.rs`; exit codes as `reply`'s; output one JSON line per entry, so it reads like `take`.

Choosing no drops: answers "Reading a Thread" and task 1.3's `read_thread` part with its two `replies.rs` tests; agent-socket-api "Thread Route"; cli "Thread Command"; Group 2's thread tests and tasks 2.2a and 2.3a; the `thread` mentions in task 2.4's docs (flows.md Replies section, the binding page's `--session` list, the architecture README and operations.md command lists); in claude-code-plugin "Skill Covers Message Replies", the `agent-office thread` clause and the `agent-office thread` string in `skill_covers_message_replies`; the skill's Lost context bullet (D13, task 7.2); and the Risks line that relies on it. Nothing else depends on it.

### D18. The Pill Shows the Oldest Unseen Reply First (Owner, 12/10/2026)

**The owner's pick on the plan page (question `pill_order`, 12/10/2026): oldest first.**
- **Oldest first (recommended):** with replies waiting in several threads, the pill shows the count and Show goes to the thread with the oldest unseen reply, then the next; reading order.
- **Newest first:** Show goes to the thread with the newest unseen reply.

Newest first would change only Group 6: `nextThread` in `replyNotes.ts`, the order asserted in `new_replies_out_of_view_raise_the_pill` and `show_goes_oldest_first_and_clears` (renamed), the text of browser-ui "What Clears the Pill" (and "Reply Pill" if it names the order), and the guide's Show wording (task 6.4).

## Global Constraints

- **Text.** Message and reply text at most 4,000 characters, counted as Unicode scalar values (`MAX_TEXT_CHARS` in `shapes.rs`; `LIMIT` in `MessageBox.vue`). Reply text at least one character and not only white space.
- **Client ids.** 1 to 128 bytes (`MAX_CLIENT_ID_BYTES` in `answers.rs`), unique per page: answers among answers (existing), replies among replies. Dedupe returns the existing id for identical content and refuses other content with `client_id_reused`.
- **Ids.** Answer and reply ids are ULIDs, 26 characters. Page ids `[a-z0-9-]{1,64}`; session ids `[A-Za-z0-9_-]{1,128}`, not starting with `-`.
- **Delivery.** `MAX_TEXT_UNITS` = 9,000 UTF-16 units, `MAX_ANSWERS` = 8, the first line and the eight-field line unchanged (`hook.rs`, `take.rs`).
- **Retention.** `KEEP_FINISHED_MS` = 7 days, prune hourly; thread entries and replies kept until page delete.
- **Chip quote.** 80 code points, then "…".
- **Events** carry ids only. **Logs** carry routes, ids and codes, never text.
- **Screen.** Only the person's input scrolls or moves focus (Reply, Show, Clear).
- **Owner picks on the plan page (12/10/2026):** `thread_look` A (D11), `reply_format` Markdown (D16), `read_back` yes (D17), `pill_order` oldest first (D18). The owner approved the plan (version 2) the same day.
- **No new runtime dependency** in `web/` or the service; CSP, the sanitiser and `no-html-sinks.test.ts` unchanged; agent reply text drawn through the existing `Markdown` component (D16), never as HTML.
- **Clean room:** nothing from It's source, binary or repository.

## Interfaces per Task Group

### Group 1: Store and Migration

- **Consumes:** `answers`, `pages`, `WriteTx`, `shapes::check_answer`, `typed`, `present_text`, `Store::prune`, `Store::delete_page`, `Event`, `MIGRATIONS`.
- **Produces:**
  - `crates/ao-core/src/migrations/00NN_replies.sql` (D1; `NN` per Ordering and Overlap), a `MIGRATIONS` entry with `rebuild: false`, `SCHEMA_VERSION` one higher.
  - `model.rs`: `pub struct ReplyId(pub ulid::Ulid)` (Display, Serialize as a string); `pub struct ReplyView { pub id: ReplyId, pub to: AnswerId, pub thread: AnswerId, pub text: String, pub made_ms: i64 }` (Serialize).
  - `replies.rs`: `pub struct ReplyInput { pub page: PageId, pub session: SessionId, pub to: String, pub client_id: String, pub text: String }`; `pub struct Replied { pub id: ReplyId, pub thread: AnswerId }`; `impl Store { pub fn reply(&self, input: ReplyInput) -> Result<Replied, Error>; pub fn replies_for_page(&self, page: &PageId) -> Result<Vec<ReplyView>, Error> }` (`NotFound` for an unknown page).
  - `shapes.rs`: `pub struct MessageAnswer { pub text: String, #[serde(default, deserialize_with = "present_text")] pub thread: Option<String> }`, used by `check_answer` for `Message`.
  - `answers.rs`: `submit_answer` runs the thread check (D2); `prune` keeps threads (D3).
  - `pages.rs`: `delete_page` deletes `replies` first.
  - `events.rs`: `Event::ReplyAdded { reply: ReplyId, page: PageId, thread: AnswerId, session: SessionId }`, wire `{"type": "reply_added", "reply", "page", "thread", "session"}`.
  - `replies.rs` (D17): `pub struct ThreadEntry { pub id: String, pub kind: &'static str, pub by_person: bool, pub made_ms: i64, pub text: String, pub to: Option<AnswerId>, pub anchor: Option<serde_json::Value> }` (Serialize, `to` and `anchor` skipped when `None`); `pub struct ThreadRead { pub thread: AnswerId, pub entries: Vec<ThreadEntry> }`; `impl Store { pub fn read_thread(&self, page: &PageId, session: &SessionId, answer: &str) -> Result<ThreadRead, Error> }`.
  - `crates/agent-office/src/service/runner.rs`: `names_session` returns `None` for `ReplyAdded`, beside `PagePinned`.

### Group 2: Socket Route and CLI

- **Consumes:** `Store::reply`, `Replied`, `Store::read_thread`, `ThreadRead`, `parse_body`, `path_page_id`, `SessionId::parse`, `SessionArg`, `Client::post`, `emit`.
- **Produces:**
  - `POST /pages/{id}/replies`: request `{"session": string, "to": string, "client_id": string, "text": string}`; 200 `{"id": string, "thread": string}`; errors as agent-socket-api "Reply Route Errors".
  - `GET /pages/{id}/threads/{answer}?session=`: 200 `{"thread": string, "entries": [ThreadEntry]}`; errors as agent-socket-api "Thread Route" (D17).
  - `crates/agent-office/src/cli/thread.rs`: `pub struct ThreadArgs { page: String, answer: String, #[command(flatten)] session: SessionArg }`; `pub async fn run(args: ThreadArgs, client: &Client) -> Result<(), CliError>`; `AgentCommand::Thread`. Stdout: one `ThreadEntry` JSON line per entry.
  - `crates/agent-office/src/cli/reply.rs`: `pub struct ReplyArgs { page: String, #[arg(long)] to: String, #[arg(long, value_name = "FILE|-")] text: String, #[arg(long)] client_id: Option<String>, #[command(flatten)] session: SessionArg }`; `pub async fn run(args: ReplyArgs, client: &Client) -> Result<(), CliError>`; `AgentCommand::Reply` in `cli/mod.rs`.
  - Stdout: `{"id": string, "thread": string}`.

### Group 3: Delivery and Take

- **Consumes:** group 1's `data.thread` on messages; `take`, `hook post-tool-use`, `wait` as they are.
- **Produces:** tests only; no code change.

### Group 4: Browser API and Events

- **Consumes:** `Store::replies_for_page`, `Event::ReplyAdded`.
- **Produces:**
  - `GET /api/pages/{id}`: `"replies": [{"id": string, "to": string, "thread": string, "text": string, "made_ms": number}]`.
  - `web/src/types.ts`: `export interface ReplyView { id: string; to: string; thread: string; text: string; made_ms: number }`; `PageWithAnswers.replies: ReplyView[]`; `Event` adds `{ type: 'reply_added'; reply: string; page: string; thread: string; session: string }`.
  - `web/src/live.ts`: the page tracker's `mine` includes `reply_added` for its page; the list tracker doesn't.

### Group 5: UI Threads and Chip

- **Consumes:** `PageWithAnswers.replies`, `AnswerView`, `send` (outbox), `sentText`, `statusWord`, `Markdown` (`web/src/text/Markdown.ts`).
- **Produces:**
  - `web/src/answer/threads.ts`: `export type ThreadEntry = { kind: 'reply'; reply: ReplyView } | { kind: 'reply_back'; answer: AnswerView }`; `export interface Thread { first: AnswerView; entries: ThreadEntry[] }`; `export type AnswerRow = { kind: 'answer'; answer: AnswerView } | { kind: 'thread'; thread: Thread }`; `export function groupThreads(answers: AnswerView[], replies: ReplyView[]): AnswerRow[]`; `export function chipQuote(text: string): string`; `export function threadDomId(first: string): string`.
  - `AnswerList.vue`: props add `replies: ReplyView[]`; emits `reply(target: { thread: string; quote: string })`; each agent reply row carries `data-reply-id="<reply id>"` (the Group 6 observer's hook); agent reply text through `Markdown` (D16).
  - `MessageBox.vue`: `defineExpose({ focus, replyTo })`, `replyTo(target: { thread: string; quote: string }): void`; sends `data: { text, thread }` while the chip is set.
  - `DESIGN.md` Threads; `web/src/app.css` classes.
  - As built, also: `threadQuote(first: AnswerView): string` in `threads.ts` (the chip quote of a first entry's text, used for the group's name and by Reply), and `web/src/answer/AnswerEntry.vue`, one answer's row contents, shared by plain rows, a thread's first entry and reply-backs.

### Group 6: UI Pill

- **Consumes:** group 5's thread elements, `threadDomId` and `data-reply-id` rows, `PageWithAnswers.replies`.
- **Produces:**
  - `web/src/answer/replyNotes.ts`: `export interface Notes { known: Set<string>; candidates: { thread: string; reply: string }[]; waiting: { thread: string; reply: string }[] }`; `export function readReplies(notes: Notes | undefined, replies: ReplyView[]): Notes`; `export function settle(notes: Notes, inView: (reply: string) => boolean): Notes` (candidates become waiting or seen); `export function markSeen(notes: Notes, thread: string): Notes`; `export function nextThread(notes: Notes): string | undefined`.
  - `web/src/answer/ReplyPill.vue`: props `{ count: number }`, emits `show`.
  - `PageView.vue`: the observer, the notes, the pill.
  - As built: `settle`'s `inView` returns `boolean | undefined`, `undefined` meaning the observer hasn't reported on that row yet, so the candidate stays a candidate (a reply whose row reports later never waits by mistake, and `waiting` is kept oldest first whatever order reports come in); `waitingThreads(notes): string[]` gives the waiting threads once each, oldest first, for the pill's count. The pill is teleported to `body`, beside the toasts, so it sits outside the page's `main` region.

### Group 7: Skill

- **Consumes:** groups 2 and 3's command and line shapes.
- **Produces:** `SKILL.md` text per D13.

## Review Focus

- **Persistence (group 1):** the migration count and number; the prune SQL keeps every thread entry and nothing else; foreign keys hold through prune and delete; delete order; a page id published again starts clean.
- **The submit path (group 1):** the thread check runs inside the submit transaction, after dedupe and shape, so an identical resend still returns its id; agent-made messages and comments can't carry `thread`.
- **Reply checks (groups 1 and 2):** order, codes and statuses; ownership after a take-over; dedupe includes the session; text and ids never logged.
- **Agent-visible shapes (groups 2 and 3):** the take and hook lines keep their eight fields; the budget holds; no client id or status reaches an agent through `thread`; `thread` changes nothing.
- **Events (groups 1 and 4):** sent only after commit; none on a dedupe hit or a delete; no listener but the page view acts.
- **Agent text in the page (group 5):** reply text only through `Markdown`; no HTML sink.
- **The screen (groups 5 and 6):** no scroll or focus move except on Reply, Clear and Show; no pill for replies in view or present at the first read; the pill is not a toast; accessibility in both modes.

## Assumptions

- The owner is the only person answering, so every person-made message is the owner's.
- Agents are trusted (concepts rule 13); the ownership check guards against mistakes, not hostile agents.
- The owner's browser is Chromium-family, whose scroll anchoring keeps the viewport still as content grows above it; the e2e suite runs Chromium.
- The agent replies while it acts on a message, usually within minutes, well inside the 7 days before an unreplied message is pruned.

## Risks / Trade-offs

- [Unbounded threads on long-lived pages, above all the Work Status board] → Accepted by the owner (D3); the growth is stated; folding old threads is a later change. A looping agent isn't limited either: nothing caps its replies, and the only recovery is deleting the page.
- [A content shift above the viewport when a reply lands] → Scroll anchoring; `reply_out_of_view_shows_pill_without_moving_screen` and `show_scrolls_to_thread_and_focuses_it` check that what's on screen doesn't move; the existing answer list already grows live the same way.
- [A prune bug that would orphan replies] → Foreign keys make it fail loudly; `prune_keeps_threads_until_page_delete` covers each kind of entry.
- [The agent loses a thread's context after a compaction] → The reply-back names the first message's id, and `agent-office thread` reads the thread back (D17). If the owner picks no, the skill says to keep that id with the work.
- [Agent Markdown in replies draws something unsafe] → It goes through the same `Markdown` component as summaries, which builds elements itself and shows raw HTML as text; `reply_markdown_raw_html_renders_as_text` and `no-html-sinks.test.ts` cover it.
- [Two migrations claim the same number] → Ordering and Overlap.
- [Pill and toasts crowd a narrow window] → The pill sits centred at the bottom edge and the toasts bottom right; `DESIGN.md` sets the gap.
- [A reply to an already-pruned message] → `invalid_data: to`; the skill says to answer older items through `status`.

## Migration Plan

- One plain migration adds `replies` and its indexes; existing rows are untouched, so no rebuild and no `.pre-vN` copy.
- There is no downgrade: an older build refuses the newer schema (operations.md, No Downgrade). Fix forward, as the owner decided for the trial.
- After merge, with the owner's yes (it changes the machine and migrates the live store): back up the database, install the release, publish a test page, check the thread, the chip and the pill in the owner's browser, then delete the test page.

## Ordering and Overlap

Checked 12/10/2026 against `origin/main` at `eced583`, where the last migration is `0006_blocks_type.sql` (schema 6).

- **`chore/add-agent-host-seam`** (`add-agent-host-seam`, being built): claims migration `0007_records_dir.sql`; moves the delivery text from `crates/agent-office/src/cli/hook.rs` to `crates/agent-office/src/host/claude_code/delivery.rs`; renames `POST /sessions/hook` to `POST /signals` and `config_dir` to `records_dir`; edits `runner.rs`, `agent_api.rs`, `cli/mod.rs` and the tests; modifies agent-socket-api "Socket Routes" and live-updates "Session and Pin Events".
- **`add-self-update`** (planned, not started): the seam's plan points it at migration 8.

**Picking the migration number.** The schema version is the count of migrations ([storage.md](../../../docs/architecture/storage.md#schema-version-and-the-concurrent-branch-hazard), AGENTS.md "Migration Numbers"). At task 0.2 this change takes the next number after the highest on `origin/main` and after every number an open branch already claims. Expected at planning: `0008_replies.sql` (after the seam's `0007`); superseded at task 0.2, below. The tests that check the migration carry no number in their names (`migration_adds_replies_table`), so a renumber renames only the file, its `MIGRATIONS` position and the expected versions.

**The schema requirement.** The seam bumps `SCHEMA_VERSION` to 7 without editing service-lifecycle "Single Writer Store" or the other requirements that state the schema version; this change modifies them (its service-lifecycle delta). Whichever change lands second writes the final number N there. Expected order: the seam first, so this change writes 8, as the delta does. If this change merges first, the version is still the count of migrations, so the file, tests and delta say 7 (task 8.2), and the seam, landing second, writes 8 in those requirements. Task 0.2 sets every number in the delta to the version this change produces: the MODIFIED requirements' versions and the ADDED "Replies Table Migration"'s "Migration N" and ".pre-vN".

**Task 0.1 and 0.2 record (12/10/2026).** Fetched: `origin/main` is still `eced583`, so no merge was needed. `add-agent-host-seam` has not merged; its branch is local only (not pushed) and holds `0007_records_dir.sql`. `add-self-update` has not started; its design on `main` still names `0006_updates.sql` (stale). Task 0.2's expectation of 8 assumed the seam would be on `main` first; it isn't, and the version is the count of migrations, so on a branch from `main` this migration is the 7th and can't be numbered 8. **Owner decision, 12/10/2026: `0007_replies.sql`, schema 7**, built and tested against `main` as it is. Both this change and the seam now hold a 7: whichever merges second renumbers (this change by task 8.2; the seam by the same AGENTS.md rule), which is a file rename, its `MIGRATIONS` place and the expected versions. `add-self-update` takes the next free number when it is built. The service-lifecycle delta now says 7 (".pre-v7", "Migration 7").

**Seam merged first (12/10/2026).** `add-agent-host-seam` merged to `main` as `fc8f6ba` (PR 33) with `0007_records_dir.sql`, so under the owner's rule (whichever merges second renumbers) this change merged `main` and renumbered its migration to `0008_replies.sql`, schema 8: the file, its `MIGRATIONS` place after `0007_records_dir`, the expected versions in `crates/ao-core/tests/db.rs`, the service-lifecycle delta and storage.md. The seam changed none of the service-lifecycle requirements this delta modifies, so their in-force text is the delta's base with the numbers moved. `add-self-update` (not started) still plans `0008_updates.sql`; it takes the next free number when it is built.

**Recheck before merging** (task 8.2): fetch, list `crates/ao-core/src/migrations/` on `origin/main`, and confirm this change's file is the highest and no other file holds its number. If `main` has taken it: merge `main`, renumber the file to the next free number, move its `MIGRATIONS` entry last, update the expected schema versions in `crates/ao-core/tests/db.rs`, every number in this change's service-lifecycle delta ("Single Writer Store" and the other MODIFIED versions, plus "Migration N" and "no `.pre-vN` file" in the ADDED "Replies Table Migration"), and the migrations table in `docs/architecture/storage.md`, then run the Acceptance commands again.

**Task 8.2 check (12/10/2026).** Fetched: `origin/main` is still `fc8f6ba`, already merged into this branch, so no merge or renumber was needed. Its last migration is `0007_records_dir.sql`; this change's `0008_replies.sql` is the highest file under `crates/ao-core/src/migrations/`, no other file holds 8, and no other branch adds a migration past 7.

**Delivery text.** This change doesn't edit the delivery text (D9). Whichever of the two branches lands second rebases onto the other: if the seam lands second, nothing in the delivery code conflicts; if this change lands second, its hook test (`post_tool_use_delivers_reply_back_with_its_thread`) runs `agent-office hook post-tool-use` as before, wherever the text then lives. Expected textual conflicts, resolved by keeping both sides: the `MIGRATIONS` list and `SCHEMA_VERSION` expectations; the route list in `agent_api.rs` (the new reply route beside the renamed signal route); `AgentCommand` in `cli/mod.rs`; `names_session` in `runner.rs`; `docs/architecture/storage.md`, `runtime.md` and `flows.md`. No spec requirement is edited by both changes; the schema-version requirements are the exception in effect, handled above.

## Open Questions

Four owner questions go on the plan page: `thread_look` (D11), `reply_format` (D16), `read_back` (D17) and `pill_order` (D18). The plan is written for each recommended answer. Folding old threads on long-lived pages would be its own change.

## Baseline

`main` at `eced583` (checked again at task 0.1 on 12/10/2026; unchanged).

Task 0.3 run (12/10/2026, branch at `77e1fd0`, no code changes yet, so every result is `main`'s): `cargo clippy` clean; `cargo test --workspace` all passed (one ignored); `pnpm --dir web build`, `cargo build` and `typecheck` clean; `pnpm --dir web test` 272 passed in 45 files; `pnpm --dir web e2e` 195 passed; `design:lint` 0 errors; `check-links.sh` clean. **Pre-existing failure:** `cargo fmt --check` reports one formatting difference in `crates/agent-office/tests/plugin_files.rs` (an `assert!` near line 383 that rustfmt wraps). Group 7 edits that file, and running `cargo fmt` there clears it.

Task 8.1 run (12/10/2026, branch at `b8ff7be`, `origin/main` `fc8f6ba` merged): `cargo fmt --check` clean (the earlier `plugin_files.rs` difference is gone); `cargo clippy --all-targets -- -D warnings` clean; `cargo test --workspace` 644 passed in 26 test binaries (one ignored); `pnpm --dir web build`, `cargo build` and `typecheck` clean; `pnpm --dir web test` 281 passed in 47 files; `pnpm --dir web e2e` 208 passed; `design:lint` 0 errors (16 warnings, 1 info); `check-links.sh` clean; `openspec validate add-message-replies --strict` valid.

## Hands-On Check

Run 12/10/2026 on release v0.1.0-pre.664 (built from main at 7efb813, which also carries `add-agent-host-seam`), installed with the owner's yes after a database backup. The store moved from schema 6 to 8 and has the `replies` table. The owner used a long Markdown report test page in their own browser, deleted afterwards. What was seen:

- **Reply to a message:** the owner sent a message; `agent-office reply --to <id>` stored a reply, and `agent-office thread` listed the message, then the reply with `to` naming it.
- **Reply-back:** the owner answered through the Reply button; the hook line carried `data.thread` naming the thread, and a reply to the reply-back joined the same thread (4 entries, in order).
- **Report comment:** the owner commented on a selected line; the reply and the owner's reply-back joined that comment's thread the same way (4 entries).
- **In the browser:** the owner found the replies good overall. The pill for a reply out of view, Show, the in-view case and light and dark were not reported one by one, so this check does not confirm them separately; the e2e tests cover them. Asked for next: Enter sends a message, with Cmd+Enter or similar for a new line. Comments need work: the Comment button flickers in while the selection is still being dragged, and sits awkwardly below and outside the content; comment threads mixed into the message list are hard to map back to their lines. These are recorded in the [roadmap](../../../../docs/roadmap.md#owner-requests-12102026) (items 3 and 6).

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | Independent plan reviewer | M1: the schema bump had no service-lifecycle delta. M2: docs upkeep missed the architecture README (component row, glossary, Known Gaps), flows.md (lifecycle diagram, step 4, delete text), concepts.md Roles and the Claude Code binding page. M3: the thread look was not an owner decision. Also four owner questions to put on the plan page (`thread_look`, `reply_format`, `read_back`, `pill_order`) and eight minor findings. | Added a service-lifecycle delta (schema 8, `replies` in `open_creates_schema_v1`, `migration_adds_replies_table`) and the proposal capability; task 1.1 covers the schema test and finds indexes by name; Ordering and Overlap covers the seam's schema bump. D14 and tasks 1.6, 2.4 name every page; the binding page claim is gone. D11 is a pending pick, planned A, with B and C confined to Group 5. D16–D18 record `reply_format` (Markdown), `read_back` (`agent-office thread`, with its requirements, route and tasks) and `pill_order` (oldest first). Minors: D12 matches the interface; `data-reply-id` in task 5.3 and Group 5; task 0.2 checks design.md claims; pass-unchanged tests named in 1.4 and 1.5; the two usage cases added; `names_session` returns `None`; 38 units; the exact line-break rule, tested. |
| 2 | Independent plan reviewer (confirmation pass) | None. | Eight minor fixes folded: `thread` has its own exit-2 list and `thread_usage_errors_exit_2`; D9's arithmetic (11 + 26 + 1); the Thread Route's session and undecodable-id refusals and its two-segment path extractor; `read_thread` orders ties by D6's rule; `read_thread_refuses_other_ids` covers an answer on another page; reply Markdown adds a `javascript:` link case, a MODIFIED "Markdown Fields Drawn as Elements" listing reply text, and "the same Markdown as summaries"; D11, D16, D17 and D18 list every requirement and doc a different pick would change; tasks 0.2 and 8.2 update the ADDED migration requirement's numbers too. |
| 3 | Implementation reviews, groups 1–6 (one independent reviewer per group) | None in any group. | Each group's minor findings were folded in its own commit ("Fold group 2 review", "Fold groups 3 and 4 review", "Fold groups 5 and 6 review") and confirmed by the reviewer. |
| 4 | T3 branch review: 6 reviewers and 1 verifier | 1, verified: Show centred the whole thread, so in a thread taller than the window the waiting reply could be off screen (0% visible at 1000×800 for a 1,770 px thread) while the pill was gone. Minors: replies in view were never announced and the pill re-announced as its count fell; the pill covered Send Message on narrow windows; every thread's button was named just "Reply"; the skill gave no 7-day or retry guidance and used "reply" for live state too; no cap on a looping agent's replies was stated; proposal.md named an unchanged e2e spec. Also, the drafted PR description linked the archive before archiving, said `wait` delivers answers, and claimed this review before it closed; fixed in the PR text. | Show scrolls the waiting reply's row (`'end'` when taller than the window), tested with `show_brings_the_waiting_reply_into_view_in_a_tall_thread`. One hidden polite status announces each arrival (`Notes.arrivals`), the pill's words are `aria-hidden`. `main` keeps room under the pill (`send_stays_clear_of_the_pill_when_narrow`). Reply is named "Reply: <quote>". The skill says to reply while acting, use `status` past 7 days, run `agent-office thread` before retrying, and calls live state Status and Result. The Known Gaps entry and the Risks line name the uncapped agent. proposal.md lists the e2e specs changed. Confirmation pass (cycle 2): all fixed; two minors folded (the bottom room is now permanent on a page view, so it can't shift the page when the pill goes; tasks 6.1 and 6.3 name the new tests and the announcement). No further material findings. |

No further material findings: round 1's were confirmed fixed in round 2, round 3 had none, and round 4 closed with its confirmation pass.
