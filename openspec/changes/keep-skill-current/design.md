## Context

`service install` writes the plugin to `<home>/claude-plugin/`, and the installed service brings it to its own version at start. A conversation keeps the skill text it loaded, and Claude Code re-attaches that text after a compaction. The hooks run the `agent-office` on `PATH`, so after an update they are new even in a conversation whose skill is old: a hook can tell the agent what its text can't.

Checked on 12/29/2026: a Claude Code process started before 0.2.0 was installed got the 0.2.0 text when it loaded the skill again.

## Decisions

D1 and D2 are the owner's, 12/29/2026; the owner left the rest to planning and review.

- **D1 (owner): fix both.** Widen the rule and tell running conversations that the skill has changed.
- **D2 (owner): a simple, local, general rule,** in which the agent checks its skill against the version that is installed.
- **D3: the hook says it, not only the skill.** The line stands alone, so it also works in a conversation whose skill text has no version, which is every one open when this ships.
- **D4: the version is the first 8 hex digits of the SHA-256 of `SKILL.md`,** stamped into the text when the plugin is written. The app's version would make every conversation read the whole skill again (about 13,000 tokens) after each update, even when the text is the same.
- **D5: the hook reads the version from the installed `SKILL.md`,** not from the binary, so it names what loading the skill gives, also in the moment between a new binary and its plugin. With no installed skill, or one with no version, it says nothing.
- **D6: nothing is stored.** The line comes with every delivery and with SessionStart, and an up-to-date agent has nothing to do. Remembering who has read what would need a new table, and would be wrong after a compaction brings the old text back. The cost is about 80 tokens per delivery.
- **D7: it goes where the agent is about to act:** right after a delivery's first line, before the answers, and in SessionStart's text. SessionStart gives it in an unattended run and in a session nobody attends too, where only the advice to keep a wait is left out. The Stop nudge, `take` and the reconnect message don't carry it.
- **D8: load once.** If the skill can't be loaded, or the new text still gives another version (Claude Code using a stale copy of the plugin), the agent carries on rather than loading it again and again.
- **D9: the test for Rewriting is "would you act on a Submit now, as the page stands?"** If not, mark it. Starting on the next version counts, and so does having it reviewed. Small feedback that leaves the page good to answer still waits for the next round, so the page doesn't change under the owner. This widens D14 of `rewriting-state-and-sent-threads`.
- **D10: Closed means done.** A page that will ask again is never closed to hold it back.
- **D11: a turn may end with the page locked only while a background task the agent started is running and will wake it.** A reviewer usually runs that way, and the turn can't stay open for it. The page's status says what it waits on, and the agent keeps its `agent-office wait` running, so the owner's comments still reach it. Not in a reopened run or a session nobody attends, where nothing wakes it. If the app quits meanwhile, the page stays locked until a message or a reconnect, as the owner chose for an agent that stops partway (D5 of `rewriting-state-and-sent-threads`).

## Limits

- A conversation with old skill text that has no pages and nothing held hears nothing until its first delivery or its next start.
- The agent has to follow the line; nothing enforces it.

## Global Constraints

- Delivery text stays within 9,000 UTF-16 units, the new line included.
- A hook never fails a turn: a skill file that can't be read means no line.
- The line is fixed text around 8 hex digits; nothing else from the file reaches the agent.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
