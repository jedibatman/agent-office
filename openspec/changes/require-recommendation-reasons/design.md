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
- **D4. An error of its own that says what to do: `missing_why`, 422.** The refusal reaches agents whose skill text doesn't know the field. A bare path would tempt them to drop `recommended` instead. The detail is the path and one fixed sentence, never page data. The sentence states the rule for every recommended option, since only the first one missing is named.
- **D5. Only a recommended option takes a `why`.** Its label is "Why I Recommend This", which would be false on another option. One on an option that isn't recommended is `invalid_data` at its path, at publish only.
- **D6. No check of length or wording.** A minimum length would be met with padding, and refuse a good short reason. The skill and its examples carry the quality. A weak reason can still get through.
- **D7. A proposed change's `reason` stays optional.** Agents already fill it in about three times in four. The skill now asks for it always. Requiring it can follow if that isn't enough.
- **D8. The reason sits under the summary, above pros and cons.** The summary says what the option is, then the reason says why it is the pick. It uses the card's existing small label and body text: no new colour, box or token.

## Limits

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
