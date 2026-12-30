# Design: Require a Reason for Every Recommendation

## Context

The options shape (`QuestionOption` in `crates/ao-core/src/shapes.rs`) serves options, plan and draft questions and the block inputs `choice` and `multi`. It has `summary`, `pros`, `cons`, `cost` and `recommended`. The question has a `why`, which agents use for background.

Page data is parsed by one function, `parse_data`, at publish and again whenever a stored version is answered or commented on.

## Goals and Non-Goals

- **Goal:** the owner never has to ask why an option on a page is recommended.
- **Goal:** it holds for a session with old skill text, or none.
- **Non-goal:** judging whether a reason is good.
- **Non-goal:** finding recommendations inside free text.

## Decisions

- **D1. Both layers (owner, 12/30/2026).** agent-office requires the reason on pages, and one global rule in the owner's instructions covers chat. The service can't see chat, and a rule alone was read and then followed only in form.
- **D2. A field of its own on the option: `why`.** The owner asked for the reasoning "in the item on the page". The question's `why` and a thread reply had both been tried and weren't enough. A field can be checked and always looks the same; a phrase inside `summary` can't.
- **D3. Checked at publish only.** Pages already waiting have recommended options with no reason. The check is therefore a step of its own in `publish`, not part of `parse_data`; inside it, those pages would refuse their Submit and comments after the update.
- **D4. An error of its own that says what to do: `missing_why`, 422.** The refusal reaches agents whose skill text doesn't know the field. A bare path would tempt them to drop `recommended` instead. The detail is the path and one fixed sentence, never page data. It speaks of every recommended option, since only the first one missing is named:

  > every recommended option needs a `why` (Markdown): in full sentences the owner can weigh without reading code, why it beats the other options here, what it costs, and what would change your pick. A "Because..." fragment isn't enough. Add one to each and publish again; don't drop `recommended` instead

- **D5. Only a recommended option takes a `why`.** Its label is "Why I Recommend This", which would be false on another option. One on an option that isn't recommended is refused with its own error, `stray_why`, at publish only. A bare path would read as "unknown field", and an agent that only forgot the flag would delete its reason. The detail says to set `recommended`, or to move the text to the `summary`.
- **D6. No check of length or wording.** A minimum length would be met with padding, and refuse a good short reason. The skill and its examples carry the quality. A weak reason can still get through.
- **D7. A proposed change's `reason` stays optional.** Agents already fill it in about three times in four. The skill now asks for it always. Requiring it can follow if that isn't enough.
- **D8. The reason sits under the summary, above pros and cons.** The summary says what the option is, then the reason says why it is the pick. It uses the card's existing small label and body text: no new colour, box or token.

## Limits

- A `why` is part of its question's content. When an agent republishes a waiting page and adds reasons, the question is marked Changed and an unsent pick on it is cleared, as for any reworded question.
- A bad reason passes the check.
- An agent can still leave out `recommended` to avoid writing one. The refusal and the skill both tell it not to.
- Recommendations in a report, a plan's section text or a reply are covered by the skill and the global rule only.

## Global Constraints

- No migration, and no change to stored data or to answers.
- Agent text is drawn through the existing Markdown component, never as HTML.
- The error's detail holds no page data.

## Review Focus

- That every kind of option is checked: options, plan and draft questions, `choice` and `multi`, and inputs inside groups.
- That a stored version without reasons still takes a Submit and comments.
- That the refusal alone is enough for an agent with old skill text.

## Review Record

| Round | Reviewer | Material Findings | What Changed |
|---|---|---|---|
| Plan 1 | Fresh, whole plan | The refusal of a stray `why` would lead an agent to delete its reason; the `missing_why` sentence wasn't written out and its test let a weak one pass; two examples inside `SKILL.md` had no reason and one wasn't published by a test | `stray_why` added; the sentence is in D4 and each part is tested; both examples fixed, checked and published |
| Branch 1 | Fresh, whole branch | The specs' lists of Markdown fields left out the option's `why`; two example reasons named no cost of their own | Both lists are modified here; both examples name their cost. Minors too: the publish flow, where to say what a choice turns on, the width rule's list, a plan page in the browser test |
| Branch 2 | Same reviewer, the fixes | No further material findings | The PR text says no tests run on pull requests; acceptance tasks ticked |
