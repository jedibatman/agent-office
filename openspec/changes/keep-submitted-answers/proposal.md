# Proposal: Keep Submitted Answers

## Why

A successful Submit clears the form, and a closed page shows no picks, so the owner can't see what they chose (owner report, 12/6/2026). They also want a distinct read-only state while the agent works on what they sent, so it's clear the page can't be changed meanwhile.

**Goal:** after Submit, the page shows what you sent, where you sent it from and in the answer list, stays read-only while the agent works on it, and unlocks when the agent replies or you choose to change your answer.

## What Changes

- **Your answer stays on the form.** On options, decisions, plan and draft pages, the form shows your latest answer to the version on screen, read back from the answer the service saved, so it survives a reload and shows on a closed page (greyed). Each pick it holds carries a Submitted tag.
- **Read-only while the agent works.** From Submit until the agent replies on the page (a `result`, a close or a new version), or the answer is set aside, the form is locked: greyed, marked Read Only, with a line saying the agent has your answer and is working on it.
- **Change Answer.** A button on the locked form unlocks it early, starting from your submitted picks.
- **Submit only for a changed answer.** While the form holds exactly what you last submitted for that version, Submit is off and says "Nothing changed since you submitted".
- **A new version starts from your last answer.** When the agent publishes the next round, your last answer's picks carry onto items that haven't changed and still offer them, as unsent work you check and submit; changed items start empty and are marked.
- **Answer rows say what was sent.** Each answer under Answers and Messages lists its picks by name (question: option, ask: choice, a plan's verdict, each draft's verdict), with its note.
- **Docs.** `DESIGN.md` gains the read-only state and the Submitted tag; the README's page notes follow.

## Capabilities

### Modified Capabilities

- `claude-code-plugin`: the skill states the item-id contract (keep an id only when the item still asks the same thing).
- `browser-api`: a read-only route for an earlier version's data, used by the pre-fill.
- `browser-ui`: the submitted answer on the form, the new-version pre-fill, the read-only state, Change Answer, Submit only for a changed answer, answer summaries, closed pages showing your picks, and staged work that matches your answer not being stored (Staged Choices Kept Until Sent).

## Impact

- **New code:** `web/src/answer/submitted.ts` (an answer read back into form state, the comparison with what is staged, the summary lines, the lock rule) and its unit tests; e2e tests in `web/e2e/answer.spec.ts`.
- **Changed code:** `web/src/views/PageView.vue` (which work the form shows, the lock, Change Answer, the Submit reason), `web/src/pages/{QuestionCard,Decisions,Plan,Draft,Options}.vue` (Submitted tags), `web/src/answer/AnswerList.vue` (summaries), `web/src/answer/staged.ts` (no stored copy of a sent answer), `web/src/api.ts` (`fetchVersion`), `web/src/app.css`, `DESIGN.md`, `README.md`, `docs/roadmap.md`.
- **Plugin:** `plugin/skills/agent-office/SKILL.md` gains the item-id contract; the installed plugin takes the binary's version (add-release-builds), so `plugin.json` is unchanged.
- **Service:** one read-only browser route, `GET /api/pages/{id}/versions/{v}` in `crates/agent-office/src/service/browser_api.rs` (D3a), and the read-only store method it uses, `version_data` in `crates/ao-core/src/pages.rs`. No schema change, store write or CLI change (D2).
- **No new dependencies.**
