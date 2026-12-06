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
- **THEN** the form is read-only with the waiting line, then the working line after the take, stays read-only after the `status`, unlocks with your picks still shown once the `result` arrives, and shows the new version unlocked with your picks carried, with focus on Change Answer throughout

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

### Requirement: Item Ids Carry Meaning Across Versions
A question's, decision ask's or draft's `id` SHALL name the same item across versions of a page. Carry-over, of unsent work and of the pre-fill, SHALL carry a pick only to an item with the same id and unchanged content, and only to an option id that question still offers; a changed item is marked Changed and its pick cleared. Plan sections match by position, and the plan verdict covers the whole plan.

#### Scenario: A new id starts empty (`new_id_for_same_words_starts_empty`)
- **WHEN** you answered version 1, and version 2 repeats a question word for word under a new id
- **THEN** that question starts empty and is marked New

### Requirement: New Version Starts From Your Last Answer
When an open version you haven't answered is shown with nothing staged, and you answered an earlier version still kept, the form SHALL pre-pick that answer as unsent work: only picks and notes on unchanged items that still offer your pick carry, with a line naming the version. Unsent work wins, a pre-fill SHALL NOT overwrite picks made while it loads, and a pruned or unreadable version leaves the form empty.

#### Scenario: Compatible picks carry (`new_version_pre_picks_from_your_last_answer`)
- **WHEN** you submit picks on two questions of version 1, and the agent publishes version 2 changing one question's options
- **THEN** version 2 shows the unchanged question's pick, the changed question empty and marked Changed, the pre-fill line, no Submitted tags, the form unlocked with Submit on, and the list still summarises your version 1 answer

#### Scenario: An untouched pre-fill is redone on the next version (`untouched_prefill_is_redone_on_the_next_version`)
- **WHEN** you leave a pre-filled version 2 untouched and the agent publishes version 3 changing an item you had a note on
- **THEN** version 3 is pre-filled from your version 1 answer with the line, and the note on the changed item is gone

#### Scenario: A pruned version pre-picks nothing (`pruned_version_pre_picks_nothing`)
- **WHEN** you answered version 1 and the agent publishes 11 more versions
- **THEN** the latest version shows nothing picked and no pre-fill line

#### Scenario: A slow pre-fill never overwrites your picks (`prefill_never_overwrites_your_picks`)
- **WHEN** the earlier version's read is held back, you pick an option, and the read is then let through
- **THEN** your pick stays and nothing else is pre-picked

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
