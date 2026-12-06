# Proposal: Match Sent Answers by Client Id

## Why

`keep-submitted-answers` left one known gap (its design's Review Record, rows 12 and 13, and the Known Limit in its PR). The browser decides that a stored copy of an answer is "used up" by comparing its payload with the answers the page lists, because listed answers don't carry the client id the copy was sent with. So when an answer is set aside and you send the same picks again (a new client id), a reload or a second tab mid-send sees the old, set-aside answer, takes the new copy for it, and clears it. If the tab that sent it is gone by then, the next Submit mints another client id, and the service can end up storing the same answer twice.

**Goal:** a stored copy for the version shown counts as sent only when the page lists an answer with its own client id.

## What Changes

- **Listed answers carry their client id.** `GET /api/pages/{id}` returns each answer's `client_id`. It still never returns a claim token, and nothing an agent receives changes: `take`, the hooks and the page previews keep their shapes.
- **The browser matches by client id.** A copy staged with a client id is used up, and cleared, once the page lists an answer with that client id, whatever its status. A set-aside answer with the same picks under another client id no longer clears it. This one rule replaces the payload "used up" match; a sent copy that is just your standing answer is still cleared by the payload "just your answer" rule.

## Capabilities

### Modified Capabilities

- `answers`: the store's listing of a page's answers carries each answer's client id (Answers for a Page).
- `browser-api`: the page read lists each answer's client id (Page With Its Answers), and only it does (new requirement: Client Ids Only in the Page Read).
- `browser-ui`: a stored copy is matched to the listed answers by client id (new requirement: Sent Copies Matched by Client Id).

## Impact

- **Changed code:** `crates/ao-core/src/model.rs` (`AnswerView.client_id`), `crates/ao-core/src/answers.rs` (`answers_for_page` reads the column), `web/src/types.ts`, `web/src/views/PageView.vue` (the used-up rule and the stand-in answer), and the `AnswerView` fixtures in three unit tests under `web/src/answer/`.
- **Tests:** `crates/ao-core/tests/answers.rs`, `crates/agent-office/tests/browser_api.rs`, `web/e2e/answer.spec.ts`.
- **No schema change:** `answers.client_id` has been stored, `NOT NULL` and unique per page, since the first migration.
- **Docs:** `docs/roadmap.md` gains a row.
