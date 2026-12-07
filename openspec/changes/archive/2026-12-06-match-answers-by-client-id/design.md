# Design: Match Sent Answers by Client Id

## Context

Submit keeps the answer's client id with the staged work in local storage (`sending`) until its reply, so that a reload or another tab sends the same id and the service stores one answer (browser-ui "One Answer From Several Tabs"). A reload or a closed tab loses the in-memory outbox and its reply, so the page has to tell from what it lists whether a stored copy was already sent. Today it compares payloads, in two places in `web/src/views/PageView.vue`:

- **The saved check** (page watcher): staged work with `sending` whose payload equals your standing answer to the version shown.
- **`usedUp`** (page watcher and restore): staged work with `sending`, not in this tab's outbox, whose payload equals any listed person-made `answer` to its version, whatever its status.

`usedUp` skips this tab's own sends because a payload match can't tell an identical resend from the answer it resends. It can't skip another tab's, so the gap remains: after an answer is set aside and the same picks are sent again under a new client id, a reload or a second tab clears that copy while it is still on its way. If the sending tab is gone too, the next Submit mints a third id; should the second send have landed after all, the service stores the answer twice.

The service already stores every answer's client id (`answers.client_id`, `NOT NULL`, `UNIQUE (page_id, client_id)`, migration 0001). Only the browser's answer view leaves it out: browser-api "Page With Its Answers" says "never with a claim token or client id". No earlier design records why the client id was left out; the claim token is a secret that fences a claim, the client id isn't.

## Goals / Non-Goals

**Goals**
- A stored copy for the version shown counts as sent exactly when the page lists an answer with its client id.
- Nothing an agent receives changes.

**Non-Goals**
- The "just your answer" rules stay payload rules: work equal to your standing answer is nothing to store or send (browser-ui "Submit Only for a Changed Answer"), on the version shown and when restored work from an earlier version is checked against that version's data (`finishRestore`). Those ask whether the work differs, not whether a send happened.
- No change to the outbox, `clientIdFor`, the stored record's shape, or the service's dedupe.

## Decisions

### D1. The Page Read Lists Each Answer's Client Id (Owner, 12/6/2026)

`AnswerView` in `ao-core` gains `client_id: String`, filled from `answers.client_id` by `answers_for_page`. `AnswerView` is read only by `GET /api/pages/{id}`, the paired browser's page read; the agent paths use `Claimed` and the `take` line, and the page previews carry no answers, so none of them change. Every answer carries its id, agent-made ones too: the browser compares only against the id it sent, and an agent's id gives it nothing (a browser submit under it is refused as `client_id_reused`, since who made the answer differs).

Why it's safe to show: the client id is a dedupe key the browser itself made, not a credential. Knowing one lets a caller resubmit the identical answer and get its id back, or be refused; the browser routes already sit behind pairing (browser-access).

Alternatives for the plan page:
- **A lookup route**, `GET /api/pages/{id}/answers/by-client/{client_id}`, answering whether that id was used: keeps the page read as it is, but adds a route and a round trip on every reload or storage event that holds a sent copy, and a second read that can race the page read.
- **A hash of the client id** in the view: hides nothing worth hiding (the browser knows its own ids) and makes both sides compute it.

Owner's pick on the plan page (12/6/2026): the plain field. The lookup route and the hash were not chosen.

### D2. One Used-Up Rule, by Client Id

`usedUp(p, work)` becomes: `work.sending` is set and the page's answers (with the stand-in, D3) include one whose `client_id` equals it, whatever its status or kind. Both call sites apply it only to work on the version shown; work restored from an earlier version keeps the payload path through `finishRestore` and `moveToVersion`, where carry-over drops `sending` (a Non-Goal). It replaces the payload `usedUp`; the saved check survives only as the payload "just your answer" clause below (`unchangedOn`):

- **Page watcher:** when the work on the version shown is used up, or carries `sending` and is just your standing answer (`unchangedOn`, the payload "just your answer" rule, as "Staged Choices Kept Until Sent" asks; added after branch review), start over (clearing storage only while it still holds that send, as now) and drop the other-tab note. The untouched pre-fill branch is unchanged. A standing answer is never set aside, so this can't clear an identical resend after a set-aside.
- **Restore:** a restored copy for the version shown that is used up, or is just your standing answer (`unchangedOn`, unchanged), is nothing staged, as now.

The outbox exception goes: a listed answer with this tab's in-flight id is that very send, saved, which the saved check already treated as done before the reply. A send listed as set aside before its reply is also done; its reply then finds no matching `sending`, resets nothing it shouldn't (the existing `!hasChoices` guard), and its stand-in is dropped at once because the page already lists it.

No payload fallback: the UI is served by the same binary as the API, so every listed answer has `client_id`. A tab still running an older UI bundle ignores the new field. The one exception is a tab left open on this UI while the service is rolled back to a build without the field: there `usedUp` never fires, so a used-up copy stays stored until that tab reloads. Nothing is stored twice (a resend reuses the id and the service dedupes it), but a copy whose answer was set aside would be resent under its used id, which the service answers with the set-aside answer, so the agent gets nothing new. This needs a rollback with a tab open across it; a reload loads the old bundle and its old rule.

### D3. The Stand-In Answer Carries Its Client Id

The stand-in answer held between a successful reply and the page read that lists it (keep-submitted-answers D4) gains `client_id` from the outbox item, so `Answered` picks `client_id` too and the rule in D2 sees it the same way as a listed answer.

### D4. Docs

`docs/roadmap.md` gains a row for this change. No README or `DESIGN.md` text describes the payload rule, so neither changes.

## Global Constraints

- No schema change and no new migration; `answers.client_id` is read as stored.
- The browser page read never carries a claim token (`token`, `claim_token`).
- The `take` and hook line keeps exactly `{id, page, version, kind, data, anchor, made_ms, by_person}`; the socket API and `Claimed` don't change.
- The page previews reply still carries no answers or client ids.
- Staged storage keeps its key `ao:staged:<page id>` and record shape.
- Clean room: no It source, binary or repository.

## Interfaces per Task Group

| Group | Consumes | Produces |
|---|---|---|
| 1 Service | `answers` table, `AnswerView`, `answers_for_page`, `GET /api/pages/{id}` | `AnswerView.client_id: String` (serialized as `client_id`), filled by `answers_for_page` |
| 2 Browser | group 1's field; `PageView.vue` page watcher, restore path, `handleReply` | `AnswerView.client_id: string` in `web/src/types.ts`; `Answered` with `client_id`; `usedUp(p: PageWithAnswers, work: Staged): boolean` by client id; the saved check reduced to `unchangedOn` on sent work |
| 3 Docs and acceptance | groups 1–2 | roadmap row; validation |

## Review Focus

- No path loses a copy that hasn't been sent, and no path keeps a copy whose id is listed: reload mid-send, a second tab, a set-aside resend, a send listed before its reply, a stale refusal, another page under the same id.
- The existing two-tab, reload-mid-send, set-aside and closed-tab e2e tests still pass unchanged.
- Agents see no new field anywhere.

## Risks / Trade-offs

- [Wider page read] The browser sees client ids, including agents'. Mitigation: D1; they are not credentials, and the routes need pairing.
- [Ordering with `add-block-pages`] That change will also edit `PageView.vue`'s submit and staging paths. Mitigation: this change is small and lands first; the later branch merges `main` once.

## Assumptions

- The owner is the only person answering, so every person-made answer is "yours".
- `page.answers` is re-read on answer and state events, as today.

## Baseline

`main` at 5e5d238.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | Fresh plan reviewer | 1: the new requirement cleared copies on any version, but both call sites check only the version shown. 4 minor (TS fixtures need `client_id`; task 1.1 needs `submit_with`; e2e details: `unroute` after reload, per-tab route, `withHooks`, a `status` patch, `take` is no proof; D1 still open) | Requirement and D2 scoped to the version shown, earlier versions keep carry-over; fixtures added to 2.1; 1.1 names `submit_with`; 2.3 pinned; D1 goes to the plan page |
| 2 | Fresh plan reviewer (confirmation) | None. 1 minor (Goals wording, fixed) | Goals in design and proposal say "for the version shown". Reviewer: no further material findings |
| 3 | Owner, plan page | Approved; client ids as a plain field (recommended) | D1 recorded as decided |
| 4 | Branch review, T2 (4 reviewers; no verifier: no Important findings) | 0 material; 11 minor (tasks 1.2 wording raised by 4; D2's rollback wording by 3; the PR text by 3) | Fixed: tasks 1.2 wording; D2 names the rollback exception; the watcher also clears a sent copy that is just your standing answer (`unchangedOn`), with a component test; the `answers` spec delta for the store's listing; 2.4 names the pre-existing e2e flake; PR text. Deferred: `handleReply` clears storage on any successful reply, even when it holds a newer send (pre-existing, narrow window) |
| 5 | Fresh reviewer (confirmation of round 4) | None. 1 minor (D2 and tasks 2.2 still said the saved check was removed; fixed) | Reviewer: no further material findings |

## Hands-On Check

Run 12/7/2026 on release v0.1.0-pre.498 (built from main at e32e4d4, installed with the owner's yes after a database backup), in the in-app browser on a two-question options test page, deleted afterwards. What was seen:

- **Send never stored:** the first Submit got a 401 because the browser's pairing had lapsed, so nothing reached the store. Local storage kept the picks and the send's client id.
- **Reload, nothing listed:** after re-pairing and a reload, the page listed no answers. The picks came back, the copy and its client id stayed in storage, and the form stayed open.
- **Resend reuses the id:** with a page-script `fetch` wrapper that let the answer request through but hid its reply and the next page reads, Submit sent the same client id as the first try. The service stored the answer (200).
- **Reload, answer listed:** after a reload without the wrapper, the page read listed one answer with that `client_id` and no token or claim token field. The form showed the read-only lock with "The agent has your answer and is working on it.", the picks tagged Submitted, one answer row, and nothing left in local storage.
- **Agent side:** the hook line for the answer carried `id`, `page`, `version`, `kind`, `data`, `anchor`, `made_ms` and `by_person`, with no `client_id`; `agent-office take` had nothing left to hand over.
- **Not covered by hand:** the set-aside resend itself needs an unattended run and a Stop, so the e2e tests `set_aside_resend_survives_a_reload` and `set_aside_resend_survives_another_tab` cover it.
