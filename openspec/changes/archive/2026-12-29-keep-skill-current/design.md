## Context

`service install` writes the plugin to `<home>/claude-plugin/`, and the installed service brings it to its own version at start. A conversation keeps the skill text it loaded, and Claude Code re-attaches that text after a compaction: whole in 2.1.358, cut to 20,000 characters with a marker up to 2.1.354 (from this machine's transcripts). The hooks run the `agent-office` on `PATH`, so after an update they are new even in a conversation whose skill is old: a hook can tell the agent what its text can't.

Checked on 12/29/2026: a Claude Code process started before 0.2.0 was installed got the 0.2.0 text when it loaded the skill again.

## Decisions

D1 and D2 are the owner's, 12/29/2026; the owner left the rest to planning and review.

- **D1 (owner): fix both.** Widen the rule and tell running conversations that the skill has changed.
- **D2 (owner): a simple, local, general rule,** in which the agent checks its skill against the version that is installed.
- **D3: the hook says it, not only the skill.** The line stands alone, so it also works in a conversation whose skill text has no version, which is every one open when this ships.
- **D4: the version is the first 8 hex digits of the SHA-256 of `SKILL.md`,** stamped into the text when the plugin is written. The app's version would make every conversation read the whole skill again (about 13,000 tokens) after each update, even when the text is the same.
- **D5: the hook reads the version from the installed `SKILL.md`,** not from the binary, so it names what loading the skill gives, also in the moment between a new binary and its plugin. With no installed skill, or one with no version, it says nothing.
- **D6: nothing is stored.** The line comes with every delivery and with SessionStart, and an up-to-date agent has nothing to do. The line also covers a copy that was cut short, which can carry the right version and lack the rules. Remembering who has read what would need a new table, and would be wrong after a compaction brings the old text back. The cost is about 80 tokens per delivery.
- **D7: it goes where the agent is about to act:** right after a delivery's first line, before the answers (first of all when no answer fits), and in SessionStart's text. SessionStart gives it in an unattended run and in a session nobody attends too, where only the advice to keep a wait is left out. The Stop nudge, `take` and the reconnect message don't carry it.
- **D8: load once.** If the skill can't be loaded, or was loaded again and still gives another version (Claude Code using a stale copy of the plugin), the agent carries on rather than loading it again and again.
- **D9: the test for Rewriting is "would you act on any of a Submit that came now?"** It is asked only while a page waits for its Submit. If not, mark it. Making the next version counts, and so does having the page's content reviewed. Feedback that changes only part of the page still waits for the next round, so the page doesn't change under the owner; on a page with one draft, that part can be the whole page, which then is marked. This widens D14 of `rewriting-state-and-sent-threads`.
- **D10: Closed means done.** A page that will ask again is never closed to hold it back.
- **D11: a turn may end with the page locked only while a background task the agent started is running and will wake it.** A reviewer usually runs that way, and the turn can't stay open for it. The page's status says what it waits on, and the agent keeps its `agent-office wait` running, so the owner's comments still reach it. Not in a reopened run or a session nobody attends, where nothing wakes it. A task the agent can't confirm is running counts as gone. If the app quits meanwhile, the page stays locked until a message or a reconnect, as the owner chose for an agent that stops partway (D5 of `rewriting-state-and-sent-threads`).

- **D12: reviews come before publishing,** also for what a comment changed while the first review ran. Publishing first is what made the owner object on 12/29/2026.
- **D13: `status` never says "working on it" on a page that still asks for a Submit.** The reply in the thread says what happens to a comment.

## Limits

- A conversation with old skill text hears nothing until its next delivery, or its next start with pages of its own. A line on every prompt would cost more than that gap does.
- The agent has to follow the line; nothing enforces it.

## Global Constraints

- Delivery text stays within 9,000 UTF-16 units, the new line included.
- A hook never fails a turn: a skill file that can't be read means no line.
- The line is fixed text around 8 hex digits; nothing else from the file reaches the agent.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Design 1 | Mechanism | A copy cut short by a compaction can match the version and lack the rules; Hooks Know When Nobody Attends contradicts the new SessionStart rule | The line covers a cut copy; the requirement is in the deltas |
| Design 1 | Wording | The test also caught answered pages; small comments had two answers; Status and Result still asked for a "working" line; a dead reviewer could leave a page locked; comments made during a review went out unreviewed | D9 reworded, D11 to D13 and their rules added |
| Branch 1 | Mechanism | None | Operations page corrected |
| Branch 1 | Wording | A clean review of a new version would have dropped it unpublished | The rule tells the two kinds of review apart |
| Branch 1 | Fresh, whole branch | The skill didn't say that a single draft's wording can be the whole page (D9); one assertion could not fail | Both added; dropped clauses restored; `session-wake` delta added; the line says to load only once |
