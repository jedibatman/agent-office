## ADDED Requirements

### Requirement: Choices an Ask Offers
A decision's `choice` SHALL be the text of one of the ask's buttons: a string in `choices`, or the `name` of an object in it. Without `choices` it SHALL be Approve or Reject, and Defer too when the ask has no `ifRejected`, as in a version published before that field.

#### Scenario: Each kind of ask (`each_kind_of_ask_takes_its_own_choices`)
- **WHEN** Approve, Reject, Defer, a named choice's `name` and its `effect` are each submitted to a yes-or-no ask, to a stored ask from before `ifRejected`, and to an ask with named choices
- **THEN** the first takes Approve and Reject, the second Defer as well, and the third only the `name`; every other is refused with `InvalidData` naming the path

## MODIFIED Requirements

### Requirement: Answer Checks Against the Answered Version
An `Answer` SHALL be checked against the version it answers, failing with `InvalidData{path}`: question, ask and draft ids exist in it; a decision's `choice` is one of the ask's (Choices an Ask Offers); `other` text only where the question's `other` isn't false; a `note` on an options page only where the page's `allowNote` isn't false, else `InvalidData{path:"note"}` (owner decision 12/3/2026); non-optional questions answered unless the page sets `allowPartial`.

#### Scenario: Unknown id (`answer_ids_must_exist_in_current_version`)
- **WHEN** an options answer names a question id or option id that is not in the current version
- **THEN** it fails with `InvalidData` naming the path

#### Scenario: Choice not offered (`decision_choice_must_be_listed`)
- **WHEN** a decisions answer gives a `choice` that is not one of the ask's
- **THEN** it fails with `InvalidData` naming the path

#### Scenario: Other text not allowed (`other_refused_when_question_disallows_it`)
- **WHEN** an answer gives `other` text for a question whose `other` is false
- **THEN** it fails with `InvalidData` naming the path

#### Scenario: Note not allowed (`note_refused_when_page_disallows_it`)
- **WHEN** an options answer carries a `note` and the page sets `allowNote` to false
- **THEN** it fails with `InvalidData{path:"note"}` and nothing is stored, while the same answer without a note is accepted

#### Scenario: Required question left out (`unanswered_required_question_refused_unless_allow_partial`)
- **WHEN** an answer leaves out a question that isn't optional, or an ask, on a page without `allowPartial`
- **THEN** it fails with `InvalidData` naming the path, and the same answer is accepted when the page sets `allowPartial`
