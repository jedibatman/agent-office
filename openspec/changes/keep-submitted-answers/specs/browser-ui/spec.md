## ADDED Requirements

### Requirement: Submitted Answer Stays on the Form
On options, decisions, plan and draft pages, while you aren't changing your answer, the form SHALL show your latest person-made answer to the version on screen, read back from the answer the service saved, so it shows after Submit, after a reload and on a closed page. Each pick it holds (an option, a decision choice, a plan verdict, a draft verdict) SHALL carry a Submitted tag, which stays on that pick while you change your answer. Answers made by agents SHALL NOT be shown on the form.

#### Scenario: Picks stay after Submit and reload (`submitted_picks_stay_on_the_form`)
- **WHEN** you pick options on an options page and submit while the next page read is held back, then let it through, then reload the tab
- **THEN** the form shows your picks with Submitted tags throughout, never empty, and local storage holds no staged work for the page

#### Scenario: Every type reads back (`each_type_shows_its_submitted_answer`)
- **WHEN** you submit a decisions page with a note, a plan with Other text and Request Changes, and a draft with an edited text
- **THEN** each form shows exactly what was sent: the choices and note, the Other text and verdict, and the edited text with its verdict

### Requirement: Read-Only While the Agent Works
While your answer to the version on screen is Held, Delivering or Taken, you aren't changing it, the page isn't closed and its state has no `result`, the form SHALL be read-only: its choices disabled and greyed, a Read Only tag on the form, Submit off, and a line saying when you submitted and either that it waits for the agent to take it (Held) or that the agent has it and is working on it (Delivering, Taken).

#### Scenario: Locked until the agent replies (`form_is_read_only_until_the_agent_replies`)
- **WHEN** you submit, focus Change Answer, an agent takes the answer and patches a `status`, then patches a `result`, then publishes a new version
- **THEN** the form is read-only with the waiting line, then the working line after the take, stays read-only after the `status`, unlocks with your picks still shown once the `result` arrives, and shows the new version empty, with focus on Change Answer throughout

### Requirement: What Ends the Read-Only State
The read-only state SHALL end when the state gains a `result` or `closed: true`, when a newer version is shown, when the answer is set aside, when another tab submits different work, or when you press Change Answer. A second answer on a version whose state already has a `result` is not locked. On an open page you have answered, Change Answer SHALL stay in the page, marked unavailable with its reason, whenever the form isn't locked, so nothing an agent does drops focus from it.

#### Scenario: A set-aside answer unlocks (`set_aside_answer_unlocks_the_form`)
- **WHEN** your answer is set aside while the form is locked
- **THEN** the form unlocks with your picks shown, Submit is on, and pressing it sends the same picks again

#### Scenario: A stale resend keeps the picks (`set_aside_resend_refused_as_stale_keeps_the_picks`)
- **WHEN** your answer is set aside, you press Submit, and the agent publishes a new version with the same questions before it is saved
- **THEN** the new version shows your picks carried over with the review banner

#### Scenario: Another tab's answer shows over yours (`other_tab_answer_shows_over_your_locked_answer`)
- **WHEN** this tab is locked and another tab submits a changed answer, which is then saved; and separately, while this tab sends changed work, another tab edits its copy back to your answer
- **THEN** this tab shows the other tab's work as submitted in another tab, then that answer read-only, never an empty form; and this tab keeps its own in-flight work

### Requirement: Change Answer
The read-only form SHALL offer a Change Answer button that unlocks it at once, starting from your submitted picks, and moves focus to the form's first control.

#### Scenario: Change Answer unlocks early (`change_answer_unlocks_the_form`)
- **WHEN** the form is locked and you press Change Answer
- **THEN** the choices are enabled with your picks still chosen and focus is on the first choice, Submit stays off until you change one, and after a change the Submitted tag stays on the pick you sent; pressing Change Answer while it is unavailable does nothing

### Requirement: Submit Only for a Changed Answer
While the form holds work whose payload equals your latest answer to the version on screen, and that answer isn't set aside, Submit SHALL be off with the reason "Nothing changed since you submitted". Such unchanged work SHALL NOT be kept in local storage: saving it, or loading it, clears the stored record. Work that differs SHALL be stored and turn Submit on.

#### Scenario: Unchanged answer can't be sent twice (`unchanged_answer_keeps_submit_off`)
- **WHEN** the agent replies with a `result`, you change a pick and change it back, then change it again
- **THEN** Submit is off with the reason and local storage holds nothing while the form matches your answer, Submit is on and the work is stored once it differs, and pressing it stores a second answer, which leaves the form unlocked because the `result` is still there

#### Scenario: A reload mid-send keeps the lock (`reload_during_send_restores_the_lock`)
- **WHEN** you submit, the service saves the answer, and you reload before the reply reaches the tab
- **THEN** the form shows your answer read-only, and local storage holds no staged work for the page

### Requirement: New Version Starts Empty
When the agent publishes a newer version, the form SHALL show that version with no picks from your answer to an earlier version; staged work you had not sent still carries over by the carry-over rule, and your earlier answer stays listed with its summary.

#### Scenario: Earlier answer stays in the list only (`new_version_starts_without_your_earlier_answer`)
- **WHEN** you submit on version 1, press Change Answer, and the agent publishes version 2 with the same questions
- **THEN** the form for version 2 has nothing picked and is not read-only, and the answer list still summarises your version 1 answer

## MODIFIED Requirements

### Requirement: Staged Choices Kept Until Sent
Staged picks, notes and edited draft text SHALL be kept in local storage under `ao:staged:<page id>` with their version and the page's creation time, restored on load with the carry-over rule only when the creation time matches, and removed once the answer is accepted, the page is closed or gone, or the work equals your standing answer. A stored record with no creation time SHALL be treated as matching.

#### Scenario: Reload keeps staged work (`reload_keeps_staged_choices_and_draft_edits`)
- **WHEN** you stage picks and edit a draft's text, then reload the tab
- **THEN** the picks and the edited text are back, after a successful Submit they are gone from local storage, and after Change Answer and a change back to what you sent, storage holds nothing

#### Scenario: Staged work from a deleted page is not restored (`staged_work_from_deleted_page_is_dropped_on_recreated_page`)
- **WHEN** staged work for a page is in local storage from a tab that was closed, the page is deleted and the same id is published again with the same content, and you open it
- **THEN** nothing is restored, and the stored record is replaced

### Requirement: Closed Pages
A page whose state has `closed: true` SHALL show its `result` and disable its choices and Submit; the message box stays usable. Your latest answer to the version on screen SHALL stay shown, greyed, with its Submitted tags, without the Read Only tag or Change Answer.

#### Scenario: Closed page is read-only (`closed_page_shows_result_and_disables_choices`, `closed_page_disables_submit`)
- **WHEN** the agent patches `closed: true` and a `result` onto an open page
- **THEN** the result appears live and Submit and the choices are disabled

#### Scenario: Closed page keeps your answer (`closed_page_shows_your_submitted_answer`)
- **WHEN** you submit and the agent then closes the page with a `result`
- **THEN** the form shows your picks greyed with Submitted tags, and no Read Only tag or Change Answer

### Requirement: Answer Status on the Page
Each page SHALL list its answers, messages and comments with when they were made, whether a person made them, and their status: Held, Delivering (Claimed), Taken, or Set Aside with its reason, updated live. Each answer of kind `answer` SHALL also list what it sent, one plain-text line per item named from the version on screen (an item that version lacks is named by its id), each line at most 200 characters.

#### Scenario: Status follows delivery (`answer_status_goes_held_then_taken`)
- **WHEN** you submit an answer and an agent then runs `agent-office take`
- **THEN** the answer shows Held, then Taken, without a reload

#### Scenario: Answer rows say what was sent (`answer_row_lists_what_was_sent`)
- **WHEN** you submit an options page with a pick, an Other text and a note
- **THEN** its row lists the question and option names, the Other text and the note
