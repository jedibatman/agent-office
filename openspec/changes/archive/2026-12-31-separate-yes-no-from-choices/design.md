# Design: Separate Yes-or-No Cards From Real Choices

## Context

An ask (`Ask` in `crates/ao-core/src/shapes.rs`) has `name`, `change`, optional `reason` and `risk`, and `choices`, a list of any strings that defaults to Approve, Reject, Defer. The default is filled in when a page is read, by the store and by the UI (`web/src/pages/defaults.ts`), and is never stored. A decision is answered with the text of its choice. Nothing in an ask can say which button the agent recommends. A draft has an optional `why` and the fixed verdicts Approve, Change and Skip.

Of 337 past asks found in session records, 206 used the default buttons, 89 were batches that only confirm facts, and about 40 named their own buttons. The owner's answers found there hold about 209 Approve, 6 Reject and 1 Defer.

## Goals and Non-Goals

- **Goal:** the owner can tell what each button does, and which one the agent recommends, without asking.
- **Goal:** an Approve button is only on something the agent recommends approving.
- **Goal:** it holds for a session with old skill text, or none.
- **Non-goal:** judging whether the text is true, or whether a yes-or-no card is really a choice.
- **Non-goal:** plan verdicts, which stay unmarked: an agent sends only a plan it recommends.
- **Non-goal:** a block page's `rows` choices, and mock-ups per choice (an options page has those).

## Decisions

- **D1. Two kinds of card on one page (owner, 12/31/2026).** Marking the button alone would have fixed one of the four confusing cases, and a line on every button makes everyday cards about 150 px taller. The kind is read from the data: an ask without `choices` is a yes-or-no card, one with `choices` is a choice card.
- **D2. A yes-or-no card needs `reason` and `ifRejected`.** Its buttons are Approve and Reject. Approve always carries the Recommended mark, since the card may only be used for a change the agent recommends. `reason` is labelled "Why I Recommend Approving", so a reason that argues for something else reads wrong at once. `ifRejected` is labelled "If You Reject".
- **D3. No Defer on new cards (owner, 12/31/2026).** It was picked about once, agents were never told what it means, and a later answer depends on an agent coming back. An agent that offers later as a real answer names it ("Ask Me Friday").
- **D4. A choice card's `choices` are objects:** `{"name", "effect", "recommended"?, "why"?}`, two to four, with different names and different effects. `effect` says what happens. At most one is recommended, and `why` follows the options rule (`missing_why`, `stray_why`). `reason` and `ifRejected` are refused there, so the argument is in one place. With no clear pick, `recommended` is left off and `change`, labelled "The Choice", says what it turns on.
- **D5. An agent that advises against something uses a choice card.** "Merge It" beside "Leave It Out", marked, reads plainly; "Reject", marked, is a double negative. So a choice object can't be named Approve, Reject, Defer, Yes or No, whatever the case, nor end in "(Recommended)".
- **D6. `confirmOnly` on the page keeps plain buttons for confirming facts.** Its asks hold `choices` as at least two different strings, none of them Approve, Reject or Defer or ending in "(Recommended)", with no mark, no `ifRejected`, and `reason` optional. Without it, plain string choices are refused; otherwise an agent with old skill text would keep sending unmarked choices.
- **D7. A draft takes `recommend`: `"approve"` or `"skip"`.** It needs a `why`, labelled "Why I Recommend Approving" or "Why I Recommend Skipping". `"change"` is not a value: the agent makes that change before asking. It is required on every draft of a page with two or more, because that is where the picks differ, and optional on a page with one, where posting it is the point. (Owner, 12/31/2026.)
- **D8. Checked at publish only,** as reasons are (`require-recommendation-reasons` D3). Pages already waiting keep taking answers and comments.
- **D9. Old and new cards are told apart by their data.** An ask with neither `choices` nor `ifRejected` was published before this change: it keeps Approve, Reject and Defer, the label "Reason", and no mark. An agent's recommendation is never guessed. No stored data changes and no migration is needed.
- **D10. The answer keeps its shape.** `choice` is the button's text: `Approve`, `Reject`, or a choice's `name`.
- **D11. One error, `unclear_choice`, 422,** with the path and one fixed sentence for asks and one for drafts, and no page data. Agents with old skill text meet it first, so it says all they need. A malformed `choices` (strings and objects mixed, a missing `effect`, an unknown field such as `id`) or `recommend` (`"change"`, `true`), and the likeliest wrong guesses (`recommended` on an ask or a draft, `confirmOnly` on an ask) get this error too, never a bare `invalid_data`:

  > Asks: a card is a yes or no, or a choice. Yes or no, only for a change you recommend: leave out `choices`, name the card after the change, and give `reason` (why you recommend approving) and `ifRejected` (what happens if the owner rejects). Choice, for anything else: `choices` holds 2 to 4 of {`name`, `effect`, `recommended`?, `why`?}, at most one `recommended`, each `name` up to 80 characters and named after what it does, never Approve, Reject, Defer, Yes or No, nor ending in "(Recommended)", with a different `name` and `effect` for each, the effect saying what happens; no `reason` or `ifRejected`, so put background and what the choice turns on in `change`. Only a page that just confirms facts keeps plain text choices, with `confirmOnly` true on the page, beside `asks`: two or more different ones, never Approve, Reject or Defer, nor ending in "(Recommended)", no `ifRejected`, and never to skip writing effects

  > Drafts: `recommend` says which button you recommend, "approve" or "skip", never "change" (make that change first), and always needs a `why` in full sentences. On a page with two or more drafts, each needs it

- **D12. The mark sits inside the button,** using the existing Recommended tag, so it can't be read as belonging to the next one. Choices on a choice card are drawn with the existing `OptionCard.vue`, which gets a prop to mark its words as the ask's `choices` part for comments rather than as an option's. No new colour or token. On every option card, so on options, plan, draft and block pages too, the tag now describes its control, which is how a screen reader says it, and in a narrow window the tags go under the name: beside each other, Recommended and Submitted left it 35 px.
- **D13. The `choices` comment part** is each choice's name, effect and `why` in that order, choice by choice, joined as an option's `pros` are, with Markdown read as its text.

## Interfaces

- **Group 1 produces** the stored fields `asks[].ifRejected`, `asks[].choices[]` as strings or objects, `confirmOnly`, `drafts[].recommend`; the comment parts `ifRejected` and `choices` on an ask; and the code `unclear_choice`.
- **Group 2 consumes** those fields and draws them. In `shapes.ts`, `Ask.choices` stays a list of strings, the names of the buttons, and the objects go in a new optional `named`. `ifRejected`, `named` and a draft's `recommend` are left undefined where the data has none. The browser keeps a hash of each parsed ask and draft beside unsent work, so an older one must parse exactly as it did, or its picks would be dropped as Changed. Staging, carrying over and the Submitted tag then need no change.
- **Group 3 consumes** both and documents them.

## Limits

- An agent can put a real choice on a yes-or-no card, or a false text in `ifRejected`. The labels make it easier to notice; nothing refuses it.
- An agent can set `confirmOnly` to avoid writing effects. The refusal and the skill say what it is for.
- A waiting page that is republished with the new fields is marked Changed and its unsent picks are cleared, as for any reworded card.
- A browser tab opened before the update draws a new choice card without its buttons until it is reloaded, and a new yes-or-no card without its mark or "If You Reject", and with a Defer that the service refuses. `reload-after-update`, a separate change, reloads such tabs.
- Scripts and routines that publish decisions pages with plain choices are refused once, and need `confirmOnly` or the new fields.
- `ifRejected` can be as empty as "Nothing changes". That is often true, so it isn't refused.
- After going back to 0.3.0, pages with the new fields can be read and deleted and their held answers taken, but they refuse new answers and comments. Going back isn't supported anyway (No Downgrade in `docs/operations.md`).
- Look-alike letters in a name aren't caught: nothing here judges an agent's honesty.

## Global Constraints

- No migration, and no change to stored data or to the answer payload.
- Agent text is drawn through the existing Markdown component or as text, never as HTML.
- The error's detail holds no page data.
- A choice's `name` is 1 to 80 characters.

## Review Focus

- That a page stored before the change draws, takes answers and carries work over exactly as before.
- That a decision on a new yes-or-no card can't be Defer.
- That the refusal alone is enough for an agent with old skill text.
- That the store and the UI agree on which buttons an ask has.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Plan 1 | Fresh, whole plan | Older asks would have hashed differently after the update and lost unsent picks; the refusal enforced rules it didn't state, and malformed fields got a bare error; the `choices` comment part had no text order or drawing component; the browser tests had no way to make an older page | `choices` stays a list of names, with a test that pins the hash; the sentences state every rule and malformed fields get them; D13 and `OptionCard.vue`; the tests intercept the page read. Minors too: overlapping spec text, a name rule that was too strict, and fixtures and examples moved to the group whose tests read them |
| Plan 2 | Same reviewer, the fixes | The web's comment parts sat in group 1, before the fields they read | Moved to group 2, and the tasks say which tests pass after each group. Minors too: the last unstated rules, how a malformed field gets the helpful error, and hashes pinned from today's code. The reviewer had no other material findings |
| Group 1 | Fresh, store and refusals | A stray `why` on a choice pointed the agent to `summary`, which a choice refuses | The sentence names `effect` for choices |
| Group 2 | Fresh, browser | None | Minors: narrow option heads wrap, and the Recommended tag describes its control |
| Group 3 | Fresh, skill and docs | A yes-or-no card could be named as a question ("Keep or Delete?"), which Approve doesn't answer | The skill, the refusal, D11 and the spec say to name it after the change |
| Branch | Four fresh, tier T2 | None | Minors: "(Recommended)" refused in plain choices too, helpful errors for the likeliest misplaced fields, names compared as a page draws them, the option-card changes written down, and the Limits for open tabs and older builds. A confirmation pass had no further material findings |
