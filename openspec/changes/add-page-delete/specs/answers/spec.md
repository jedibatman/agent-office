# Spec Delta: Answers

## ADDED Requirements

### Requirement: Claimed Answers Block Every Delete
While any answer of a page, of any kind, is Claimed, a delete of that page by anyone SHALL fail with `AnswersPending{held, claimed}`, giving both counts, and change nothing; the claimer's renew, ack and release SHALL work as before.

#### Scenario: Claimed answer blocks every delete (`delete_refused_while_answer_claimed`)
- **WHEN** a page has a Claimed answer, and its owning session deletes it, and a person showing the right Held count deletes it
- **THEN** both fail with `AnswersPending` naming one claimed answer, and the claimer's ack still succeeds

### Requirement: Sessions Never Discard Held Answers
A delete by a session SHALL fail with `AnswersPending{held, claimed}` while any answer of the page is Held; the session takes them first. No socket route or CLI command SHALL discard a Held answer (owner decision, 12/4/2026).

#### Scenario: Session delete with a held answer (`session_delete_refused_while_answer_held`)
- **WHEN** the owning session deletes a page with one Held answer, then takes it and deletes again
- **THEN** the first delete fails with `AnswersPending{held: 1, claimed: 0}` and changes nothing, and the second succeeds

### Requirement: A Person Discards Held Answers Only at the Count Shown
A delete by a person SHALL carry the number of Held answers the person was shown. It SHALL succeed only when that number equals the page's Held count, and then discard the page's Held answers with it and report how many; otherwise it SHALL fail with `AnswersPending{held, claimed}` and discard nothing (owner decision, 12/4/2026).

#### Scenario: Person confirms the held answers (`person_delete_discards_exactly_the_held_answers_shown`)
- **WHEN** a page has two Held answers and a person deletes it showing 2
- **THEN** the page and both answers are gone, and the reply says two were discarded

#### Scenario: A new answer arrived after the confirm (`person_delete_with_stale_held_count_is_refused`)
- **WHEN** a page has two Held answers and a person deletes it showing 1
- **THEN** it fails with `AnswersPending{held: 2, claimed: 0}` and nothing is discarded
