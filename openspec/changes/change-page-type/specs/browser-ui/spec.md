# browser-ui Delta

## MODIFIED Requirements

### Requirement: Carry-Over on a New Version
When a new version of the open page arrives, of the same type, the UI SHALL show it at once, carry each staged choice to the item with the same id if that item and the chosen option or choice still exist and the item's content is unchanged, and mark every item that is new or whose content changed. A pick on an item whose content changed SHALL be cleared, so you pick again against the text on screen (plan page, 12/3/2026).

#### Scenario: Picks survive a new version (`staged_choices_carry_over_and_changes_are_highlighted`)
- **WHEN** you stage picks on two questions and the agent publishes a version that rewords one of them and adds a third
- **THEN** the pick on the unchanged question stays chosen, the pick on the reworded question is cleared, and the reworded and the new question are marked

### Requirement: New Version Starts From Your Last Answer
When an open version you haven't answered is shown with nothing staged, and your last answer is to an earlier version of the same type, still kept, the form SHALL pre-pick that answer as unsent work: only picks and notes on unchanged items that still offer your pick carry, with a line naming the version. Unsent work wins, a pre-fill SHALL NOT overwrite picks made while it loads, and a pruned or unreadable version leaves the form empty.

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

### Requirement: Race Banner and Stale Reload
If a newer version arrives while a submit is in flight, the UI SHALL show a short banner saying which version the answer was for. If the service refuses an `Answer` as `stale_version`, the UI SHALL read the page again, keep every staged choice (carried over as above), and show a banner asking you to review the changes and submit again; if the page has changed type, "Typed Text Is Kept Across a Type Change" applies instead.

#### Scenario: Race banner (`race_banner_names_saved_version`)
- **WHEN** you press Submit, the agent publishes version 2 while the request is held, and the service saved the answer for version 1 before the publish
- **THEN** the banner says the answer was saved for version 1 and version 2 has arrived

#### Scenario: Stale refusal keeps choices (`stale_refusal_reloads_and_keeps_staged_choices`)
- **WHEN** you press Submit and the agent publishes version 2 before the answer is saved
- **THEN** the service refuses it, the UI shows version 2 with your picks still staged and the banner, and nothing was stored

### Requirement: Answer Status on the Page
Each page SHALL list its answers and messages with when they were made, whether a person made them, and their status: Held, Delivering (Claimed), Taken, or Set Aside with its reason, updated live. Comments SHALL show the states of "Comment States" in the Comments index instead. Each answer of kind `answer` SHALL also list what it sent, one plain-text line per item named from the version shown (ids for items it lacks) or by "Answers From Another Type", each line at most 200 characters.

#### Scenario: Status follows delivery (`answer_status_goes_held_then_taken`)
- **WHEN** you submit an answer and an agent then runs `agent-office take`
- **THEN** the answer shows Held, then Taken, without a reload

#### Scenario: Answer rows say what was sent (`answer_row_lists_what_was_sent`)
- **WHEN** you submit an options page with a pick, an Other text and a note
- **THEN** its row lists the question and option names, the Other text and the note

### Requirement: Earlier Edits Are Kept
An edit of yours that a new version sets aside, because the agent's text changed, SHALL become an earlier edit of that draft, with the version it was last on. A later edit, a new version, a pre-fill or a reload SHALL NOT replace or drop it, nor a version without its draft, should the draft come back; a version of another type SHALL move it to the kept text instead. The same text SHALL be kept once per draft, and an emptied box SHALL NOT count as an edit.

#### Scenario: Two rewrites (`second_rewrite_keeps_the_first_earlier_edit`)
- **WHEN** the agent rewrites a draft you edited, you type one more key, and the agent rewrites it again
- **THEN** both edits are listed, the newer first, each with its version

#### Scenario: Reload (`reload_keeps_earlier_edits`)
- **WHEN** you reload the page while an earlier edit is on offer
- **THEN** it is still listed, with its text exactly as typed

#### Scenario: Pre-fill (`prefill_keeps_earlier_edits`)
- **WHEN** you edit a draft after Change Answer, and the agent rewrites it, so the form is picked from your last answer
- **THEN** the edit is listed

#### Scenario: Draft removed and back (`earlier_edit_waits_for_a_draft_that_comes_back`)
- **WHEN** a draft with an earlier edit is missing from one version and back in the next
- **THEN** the edit is listed again

## ADDED Requirements

### Requirement: Nothing Picked Crosses a Type Change
When the page shown has another type than your unsent work, stored or in the open tab, the form SHALL start empty, with no New or Changed marks and nothing pre-picked. No pick, verdict, note or value made on one type SHALL be sent, shown as staged, or pre-picked on another.

#### Scenario: Every pair (`nothing_staged_crosses_a_type_change`)
- **WHEN** you pick and type on a page of each question type, with an identical question where the types share one, and the agent publishes it as each other type
- **THEN** the form is empty and unmarked each time, and nothing breaks

#### Scenario: While the tab was closed (`stored_work_of_another_type_is_not_restored`)
- **WHEN** you leave a pick and a page note on a plan, close the tab, the plan becomes an options page with the same question, and you open it
- **THEN** nothing is picked and the note box is empty

#### Scenario: Answered before (`no_pre_fill_from_an_answer_of_another_type`)
- **WHEN** you answered an options page and it becomes a plan with the same question
- **THEN** nothing is picked and no pre-fill line shows

### Requirement: Typed Text Is Kept Across a Type Change
Text you typed and hadn't sent (notes, Other text, draft edits and earlier edits, text, number and date inputs, row notes) SHALL be listed above the page once it is another type, a report included, each under what it was for and its version, with Copy. It SHALL never be put in the form or sent. An unchanged pre-fill or a saved answer SHALL leave none. A Submit refused because of the change SHALL say it wasn't saved and that what you typed is kept.

#### Scenario: Listed to copy (`typed_text_is_listed_after_a_type_change`)
- **WHEN** you type a page note and an Other text on an options page and pick an option, and it becomes a decisions page
- **THEN** both texts are listed by the names of what they were for, exactly as typed, the pick isn't, and Copy puts one on the clipboard

#### Scenario: From blocks and drafts (`typed_text_from_blocks_and_drafts_is_listed`)
- **WHEN** you fill a text, a number and a date input and a row note on a blocks page, and separately edit a draft that has an earlier edit, and each page becomes a report
- **THEN** every one of those texts is listed on the report

#### Scenario: Tab closed (`typed_text_is_listed_when_the_tab_was_closed`)
- **WHEN** you type a note, close the tab, the page changes type, and you open it, with the old version kept and with it pruned
- **THEN** the note is listed both times, by its item's name while the version is kept

#### Scenario: Submit caught by the change (`submit_caught_by_a_type_change_keeps_the_text`)
- **WHEN** you press Submit with a note, and the page changes type before the service gets it
- **THEN** nothing is stored, the page says so, and the note is listed

#### Scenario: Saved just before (`submit_saved_before_a_type_change_keeps_no_text`)
- **WHEN** the service saves your Submit, and the page changes type before the reply arrives
- **THEN** once the reply is in, nothing is listed

### Requirement: How Long Kept Text Lasts
Kept text SHALL last across reloads, further versions and type changes until an answer sent with it listed is saved, you press Dismiss, or the page is closed or gone. The same text for the same thing SHALL be listed once, whichever tab kept it.

#### Scenario: Cleared (`kept_text_goes_on_submit_dismiss_and_close`)
- **WHEN** kept text is listed and you reload, then submit; or press Dismiss; or the agent closes the page
- **THEN** it is there after the reload, and gone after each of the others, from local storage too

#### Scenario: Two tabs (`two_tabs_keep_typed_text_once`)
- **WHEN** a page is open in two tabs, you type a note in one, and the page changes type
- **THEN** the note is listed once in the tab you typed in, and once in either after a reload

### Requirement: An Open Page Says Its Type Changed
When a page you have open changes type, a line SHALL say from which type to which, announced politely, with a Got It button. Until you press it or change something on the form, Submit SHALL be off and say why; either SHALL take the line away. Nothing SHALL move focus or scroll until you press Got It, which SHALL move focus to the form's first control, or to the page's heading on a page without one. A page opened or reloaded after the change SHALL show no line.

#### Scenario: Submit waits (`submit_waits_after_a_type_change`)
- **WHEN** an open options page becomes a blocks page whose only input is a toggle with a default, and you click where Submit is
- **THEN** nothing is sent, the line and the reason show, and after Got It Submit is on and sends the default

#### Scenario: Changing the form is enough (`changing_the_form_ends_the_type_notice`)
- **WHEN** an open options page becomes a decisions page and you pick a choice
- **THEN** the line is gone and Submit is on

#### Scenario: Fresh page (`no_type_notice_on_a_fresh_page`)
- **WHEN** you reload a page that has changed type, or open it for the first time
- **THEN** there is no line and Submit is on as usual

#### Scenario: Accessible (`type_notice_and_kept_text_pass_axe`)
- **WHEN** axe runs on a page with the line and kept text, in light, dark and a 320 px window
- **THEN** it finds nothing, and nothing scrolls sideways

### Requirement: Answers From Another Type
An answer made on another type than the page's SHALL list what it sent by its own type's rules, with items named from the version it answered while that is kept, and by their ids after.

#### Scenario: Answer from another type (`answer_row_from_another_type_says_what_was_sent`)
- **WHEN** you answer an options page and it becomes a decisions page, and later a version 12 leaves version 1 pruned
- **THEN** the row lists the question and option names at first, and their ids once version 1 is gone, never blank

### Requirement: Comments Stay Through a Type Change
Comments SHALL stay on the page through a type change, by the rules of "Comments Carry Across Versions" and "Outdated Comments": in place where their item and words are still there, else Outdated. A report's comments SHALL be Outdated while the page is another type. A comment being written SHALL keep its text and still be sent.

#### Scenario: From a report and back (`report_comments_wait_through_a_type_change`)
- **WHEN** a commented report becomes a plan, then a report with the same words
- **THEN** the comment is listed as Outdated on the plan, with no highlight left on the page, and is back on its words after

#### Scenario: Half-written (`half_written_comment_survives_a_type_change`)
- **WHEN** you are writing a comment on an option and the page becomes a decisions page
- **THEN** your text is still in the box, and Send stores it on the version it was made on
