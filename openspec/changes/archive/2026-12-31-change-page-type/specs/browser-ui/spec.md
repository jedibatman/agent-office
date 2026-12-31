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
If a newer version arrives while a submit is in flight, the UI SHALL show a short banner saying which version the answer was for. If the service refuses an `Answer` as `stale_version`, the UI SHALL read the page again, keep every staged choice (carried over as above), and show a banner asking you to review the changes and submit again; if the page has changed type, "A Submit Caught by a Type Change" applies instead.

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

### Requirement: Submit Waits for the Current Version
Submit SHALL be disabled while the version shown is older than the newest version the UI knows of, from the page read or any later event, and SHALL be enabled again once the newer version is drawn, or, if that has another type, as "An Open Page Says Its Type Changed" says. It SHALL also be disabled while an answer for the page is being sent or waiting to be retried. While the event stream is down, Submit SHALL stay enabled and the service's stale check is the guard.

#### Scenario: Disabled until current (`submit_disabled_until_version_shown_is_current`)
- **WHEN** a `page_changed` event for a newer version arrives and the page read for it is held back
- **THEN** Submit is disabled until the newer version is drawn

### Requirement: Staged Choices Kept Until Sent
Staged picks, notes and edited draft text SHALL be kept in local storage under `ao:staged:<page id>` with their version, their page type and the page's creation time, restored on load with the carry-over rule only when the creation time and the type match, and removed once the answer is accepted while storage holds that send, the page is closed or gone, or the work equals your standing answer. A stored record with no creation time, or no type, SHALL be treated as matching.

#### Scenario: Reload keeps staged work (`reload_keeps_staged_choices_and_draft_edits`)
- **WHEN** you stage picks and edit a draft's text, then reload the tab
- **THEN** the picks and the edited text are back, after a successful Submit they are gone from local storage, and after Change Answer and a change back to what you sent, storage holds nothing

#### Scenario: Staged work from a deleted page is not restored (`staged_work_from_deleted_page_is_dropped_on_recreated_page`)
- **WHEN** staged work for a page is in local storage from a tab that was closed, the page is deleted and the same id is published again with the same content, and you open it
- **THEN** nothing is restored, and the stored record is replaced

#### Scenario: Another tab's newer send survives this tab's reply (`other_tabs_newer_send_survives_this_tabs_reply`)
- **WHEN** you submit in one tab while that answer is held, a second tab changes the work and submits it while its answers can't get through, and then the first tab's answer is saved
- **THEN** local storage still holds the second tab's work with its client id, a reload of the second tab shows it, and its Submit sends that client id and stores a second answer

#### Scenario: The type is kept with the work (`staged_work_keeps_its_type_through_a_version_and_a_reload`)
- **WHEN** you pick an option, the agent publishes another options version, you close the tab, the page becomes a plan with the same question, and you open it
- **THEN** nothing is picked

### Requirement: Block Change Marks
On a new version of a page that was a blocks page already, every new or changed input and content block SHALL be marked New or Changed, as items on the other question pages are.

#### Scenario: Marks on blocks (`block_changes_are_marked`)
- **WHEN** the agent publishes a version that adds an input, rewords a text block and leaves the rest
- **THEN** the input is marked New, the text block Changed, and nothing else is marked

### Requirement: Submitted Block Answers on the Form
On a blocks page the submitted answer, the read-only state, Change Answer, Submit only for a changed answer and the pre-fill of a new version SHALL work as on options pages, each input with a value carrying a Submitted mark. The answer list SHALL show one line per value, named from the version on screen, or by "Answers From Another Type": label first, option names, Yes or No for a toggle, one line per row, the note last; an input or option that version lacks shows its id.

#### Scenario: Read back after Submit (`block_answer_stays_on_the_form`)
- **WHEN** you submit a blocks page, then reload it
- **THEN** each value shows on the form with a Submitted mark, the form is read-only until the agent replies, and the answer row lists `Label: value` lines

#### Scenario: Pre-fill from the last answer (`block_page_pre_fills_from_last_answer`)
- **WHEN** you answered version 1 and the agent publishes version 2 changing one input's bounds
- **THEN** version 2 shows the other values pre-filled with the pre-fill line, the changed input at its default and marked Changed

### Requirement: Unsent Work Survives a Rewrite
Setting `rewriting` SHALL keep unsent picks, notes, Other text and draft edits, stored as before. They SHALL carry over to the next version by the usual rules (to one of another type, only as kept text), or be there again if the agent sets `rewriting` to `null` or `false`. A Submit refused as `page_rewriting` SHALL leave its work staged, and say, until a new version, another Submit or a close, that it wasn't saved because the agent was rewriting the page and that the choices are kept.

#### Scenario: Carried over (`unsent_work_survives_a_rewrite`)
- **WHEN** you pick an option and edit a draft, the agent sets `rewriting: true`, you reload, and it publishes a version keeping those items
- **THEN** your pick and your edit are on the new version

#### Scenario: Another tab (`new_version_keeps_work_from_another_tab`)
- **WHEN** you pick an option and edit a draft in one tab, with the page also open in a tab with nothing picked and in one with an older pick, and a new version comes, after a lock or without one
- **THEN** your pick and your edit are still there after you reload the first tab

#### Scenario: Another tab's pre-fill (`pre_fill_leaves_work_from_another_tab`)
- **WHEN** you change your answer in one tab, and a new version is pre-picked from the sent answer in another
- **THEN** the change is still there after you reload the first tab

#### Scenario: Change Answer in another tab (`change_answer_leaves_work_from_another_tab`)
- **WHEN** you change your answer in one tab, press Change Answer in another and touch nothing there, and a new version comes, drawn first by either tab
- **THEN** the change stays stored throughout, and is still there after you reload the first tab

#### Scenario: Cleared by you (`work_you_clear_leaves_the_store`)
- **WHEN** you undo your only edit, in the tab you made it in or in one opened since
- **THEN** nothing is kept for the page

#### Scenario: Dropped (`dropped_rewrite_gives_the_form_back`)
- **WHEN** the agent sets `rewriting: true` and then `null` on a page with your unsent pick
- **THEN** the form is open again with the pick, and Submit is on

#### Scenario: Caught in flight (`submit_caught_by_a_rewrite_keeps_your_picks`)
- **WHEN** you press Submit and the page starts being rewritten before the service gets it
- **THEN** nothing is stored, the page says so in words, and on the next version your picks are there and those words are gone

#### Scenario: No longer true (`caught_submit_words_go_once_untrue`)
- **WHEN** a Submit is refused that way, and the agent then closes the page, or drops the rewrite and you submit from another tab
- **THEN** the words about your choices being kept are gone, and don't come back when the form opens again

#### Scenario: Closed before the refusal (`refusal_after_a_close_says_it_was_not_saved`)
- **WHEN** a Submit is refused that way, and the agent closes the page before the refusal arrives
- **THEN** the page says your answer wasn't saved, and nothing about your choices, until a new version shows

#### Scenario: Refused late (`refusal_after_the_new_version_asks_for_a_review`)
- **WHEN** the new version, of the same type, is shown before the refusal of a Submit for the old one arrives
- **THEN** the page says it changed before your answer was saved and to review it, and your picks are there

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

### Requirement: An Out-of-Date Tab Reloads in the Background
An out-of-date tab in the background SHALL reload by itself when nothing is left in it: nothing typed, picked or clicked since the screen was opened, no dialog open, the page not scrolled, no reply you haven't seen, no change marked, no message about your answer or a Stop showing, no line about a change of type, and nothing that would hold a reload on a screen change. A page you are leaving for another site isn't in the background.

#### Scenario: In the background (`background_tab_reloads_itself`)
- **WHEN** a tab you have left nothing in goes out of date in the background, or goes there once out of date
- **THEN** it reloads at the same address

#### Scenario: Something is left in it (`background_tab_with_work_waits`)
- **WHEN** a tab with a half-written message, an empty comment box, a Replying To chip, a pick made on a card or in the full-size view, an open dialog, a scrolled page, an unseen reply, a card marked Changed, or an answer on its way is out of date in the background
- **THEN** it isn't reloaded, and shows the bar

#### Scenario: A type line is showing (`background_tab_with_a_type_line_waits`)
- **WHEN** an open page changes type in the background, and its tab then goes out of date
- **THEN** it isn't reloaded, and the line and the hold on Submit are still there when you come back

#### Scenario: Leaving Agent Office (`leaving_for_another_site_is_not_the_background`)
- **WHEN** you go to another site from an out-of-date tab you have left nothing in
- **THEN** the other site opens, and stays

## ADDED Requirements

### Requirement: Nothing Picked Crosses a Type Change
When the page shown has another type than your unsent work, stored or in the open tab, the form SHALL start without that work: empty, with no New or Changed marks and nothing pre-picked, or with the work another tab has already stored on the new type. Unsent work on the new type SHALL stay, in its tab and in storage, whatever a tab still on the old type does. No pick, verdict, note or value made on one type SHALL be sent, shown as staged, or pre-picked on another.

#### Scenario: Every pair (`nothing_staged_crosses_a_type_change`)
- **WHEN** you pick and type on a page of each question type, with an identical question where the types share one, and the agent publishes it as each other type
- **THEN** the form is empty and unmarked each time, and nothing breaks

#### Scenario: While the tab was closed (`stored_work_of_another_type_is_not_restored`)
- **WHEN** you leave a pick and a page note on a plan, close the tab, the plan becomes an options page with the same question, and you open it
- **THEN** nothing is picked and the note box is empty

#### Scenario: Through a report (`nothing_staged_returns_after_a_report`)
- **WHEN** you pick an option on an open options page, it becomes a report, and then an options page with the same question
- **THEN** nothing is picked and nothing is marked

#### Scenario: Answered before (`no_pre_fill_from_an_answer_of_another_type`)
- **WHEN** you answered an options page and it becomes a plan with the same question
- **THEN** nothing is picked and no pre-fill line shows

#### Scenario: A tab that catches up late (`late_tab_leaves_the_other_tabs_new_picks`)
- **WHEN** two tabs hold unsent work on an options page, it becomes a plan, one tab draws the plan and you pick there, and the other draws it after
- **THEN** the pick is still there after you reload the first tab

#### Scenario: A read that arrives late (`late_read_leaves_newer_work_on_the_new_type`)
- **WHEN** an options page becomes decisions, then gains a second ask you type a note on in one tab, and another tab's read of the decisions page's first version arrives only then
- **THEN** once the other tab has caught up it shows the note too, and a pick made there leaves the note in place after you reload the first tab

#### Scenario: A late read with a pre-fill (`late_pre_fill_gives_way_to_newer_work`)
- **WHEN** another tab's first read, of a version you haven't answered, arrives late and starts from your last answer, while you have typed a note on a newer version of that type
- **THEN** once that tab has caught up, it shows the note

#### Scenario: Typing in a late tab (`typing_in_a_late_tab_leaves_the_other_tabs_form`)
- **WHEN** one tab shows the plan with your pick and note, you type in another that still shows the options page, and either tab then reads the page first
- **THEN** the first tab's pick and note are still on its form, and after a reload of it too, and what you typed last in the other is listed once

#### Scenario: Clearing or submitting in a late tab (`clearing_or_submitting_in_a_late_tab_leaves_the_other_tabs_work`)
- **WHEN** one tab shows the plan with your pick, and in another that still shows the options page you undo your only pick, or press Submit and it is refused
- **THEN** the first tab's pick is there after a reload of it

### Requirement: Typed Text Is Kept Across a Type Change
Text you had typed (notes, Other text, draft edits and earlier edits, text, number and date inputs, row notes) SHALL be listed above the page once it is another type, a report included, each under what it was for and its version. It SHALL never be put in the form or sent by itself. An unchanged pre-fill or a saved answer SHALL leave none. The page SHALL say that none of it is on the new page, not that it wasn't sent.

#### Scenario: Listed to copy (`typed_text_is_listed_after_a_type_change`)
- **WHEN** you type a page note and an Other text on an options page and pick an option, and it becomes a decisions page
- **THEN** both texts are listed by the names of what they were for, exactly as typed, and the pick isn't

#### Scenario: Sent, then reworded (`kept_text_never_claims_it_was_not_sent`)
- **WHEN** you submit an edited draft, the agent publishes a reworded one, and then the page becomes a report
- **THEN** your edit is listed, since you had changed the work it was in, and nothing there says whether it was sent

#### Scenario: From blocks and drafts (`typed_text_from_blocks_and_drafts_is_listed`)
- **WHEN** you fill a text, a number and a date input and a row note on a blocks page, and separately edit a draft that has an earlier edit, and each page becomes a report
- **THEN** every one of those texts is listed on the report

#### Scenario: Tab closed (`typed_text_is_listed_when_the_tab_was_closed`)
- **WHEN** you type a note, close the tab, the page changes type, and you open it, with the old version kept and with it pruned
- **THEN** the note is listed both times, by its item's name while the version is kept

#### Scenario: Only earlier edits (`earlier_edits_are_listed_when_nothing_else_is_unsent`)
- **WHEN** a draft page's only unsent text is an earlier edit, you close the tab, the page becomes a plan, and you open it and submit
- **THEN** the edit is listed before the Submit, and gone once it is saved

#### Scenario: Saved just before (`submit_saved_before_a_type_change_keeps_no_text`)
- **WHEN** the service saves your Submit, and the page changes type before the reply arrives, in a tab left open and in one reloaded before the reply
- **THEN** nothing is listed once the reply is in, or once the reloaded page is drawn

### Requirement: A Submit Caught by a Type Change
When the service refuses a Submit, as `stale_version` or `page_rewriting`, and the page now has another type than the one it was sent on, the page SHALL say it wasn't saved because the page changed to another type first, and, when kept text is listed, that what you typed is kept above. It SHALL NOT ask you to review marked changes. This SHALL hold for a view opened after the Submit too.

#### Scenario: Caught (`submit_caught_by_a_type_change_keeps_the_text`)
- **WHEN** you press Submit with a note, and the page changes type before the service gets it
- **THEN** nothing is stored, the page says so, and the note is listed

#### Scenario: Caught by the rewrite before it (`submit_caught_by_a_rewrite_into_another_type_says_so`)
- **WHEN** you press Submit, the service refuses it because the page is being rewritten, and the new version, of another type, is drawn before the refusal arrives, in the same view and in one you came back to
- **THEN** the page says it changed to another type first, and nothing about marked changes

#### Scenario: Changed and back (`submit_caught_by_a_change_and_back_says_so`)
- **WHEN** you press Submit on an options page, the open tab draws it as a plan and then as an options page again, and the refusal then arrives, in the same view and in one you came back to
- **THEN** the page says it changed to another type first

### Requirement: Clicking Kept Text Copies It
Clicking a kept text SHALL copy the whole of it, exactly as typed. The pointer over it SHALL show that, with a tooltip that says so, and a copy icon button beside it, always in view, SHALL do the same by keyboard and touch. After a copy the icon SHALL show a check for 2 seconds, and "Copied", or "Copy failed", SHALL be announced politely. Dragging across part of a text SHALL select it and copy nothing; a plain click SHALL copy, whatever is selected.

#### Scenario: Click to copy (`clicking_kept_text_copies_it`)
- **WHEN** you click a kept text of two lines, press its icon from the keyboard, drag across one word of it, and then click it with that word still selected
- **THEN** the first two and the last each put the whole text on the clipboard and say Copied, and the drag selects the word and leaves the clipboard alone

### Requirement: How Long Kept Text Lasts
Kept text SHALL last across reloads, further versions and type changes until an answer sent with it listed is saved, you press Dismiss, or the page is closed or gone. After a Submit or Dismiss in one tab, another open tab MAY list it until reloaded. The same text for the same thing SHALL be listed once, whichever tab kept it. No tab SHALL write over or clear stored work of another type before its text is stored; with no room to store it, that work SHALL stay.

#### Scenario: Cleared (`kept_text_goes_on_submit_dismiss_and_close`)
- **WHEN** kept text is listed and you reload, then submit; or press Dismiss; or the agent closes the page, a report included
- **THEN** it is there after the reload, and gone after each of the others, from local storage too

#### Scenario: Two tabs (`two_tabs_keep_typed_text_once`)
- **WHEN** a page is open in two tabs, you type a note in one, and the page changes type
- **THEN** the note is listed once in each, after a reload too

#### Scenario: Storage is full (`full_storage_loses_no_typed_text`)
- **WHEN** a page with your typed note changes type, and the browser has no room to store kept text until later
- **THEN** the note is listed, the stored work it came from stays, and once there is room the note is stored as kept text

#### Scenario: The other tab has gone (`closed_tabs_typed_text_survives_a_pick_here`)
- **WHEN** you type a note in one tab and close it, the page changes type in another open tab, and you pick something there and reload; and when the note was typed after the other tab drew the change
- **THEN** the note is listed

### Requirement: An Open Page Says Its Type Changed
When a page you have open changes type, a line SHALL say from which type to which (the latest change, if several), announced politely, with a Got It button. Until you press it or change the form, Submit SHALL be off and say why; either SHALL take the line away, but not a pick in the full-size mock-up view, which hides the page. Nothing SHALL move focus or scroll until you press Got It, which SHALL move focus to the form's first control, or the page's heading if it has no form.

#### Scenario: Submit waits (`submit_waits_after_a_type_change`)
- **WHEN** an open options page becomes a blocks page whose only input is a toggle with a default, and you click where Submit is
- **THEN** nothing is sent, the line and the reason show, and after Got It Submit is on and sends the default

#### Scenario: Changing the form is enough (`changing_the_form_ends_the_type_notice`)
- **WHEN** an open options page becomes a decisions page and you pick a choice
- **THEN** the line is gone and Submit is on

#### Scenario: Picked in the full-size view (`pick_in_the_full_size_view_keeps_the_type_line`)
- **WHEN** you have a plan's mock-up open in the full-size view, the page becomes an options page with the same question, and you press Pick This and then Close
- **THEN** the pick is there, the line shows and Submit is off, until you press Got It

#### Scenario: Accessible (`type_notice_and_kept_text_pass_axe`)
- **WHEN** axe runs on a page with the line and kept text, in light, dark and a 320 px window
- **THEN** it finds nothing, and nothing scrolls sideways

### Requirement: The Old Type's Saved Line Goes
When an open page changes type, the line saying that an earlier answer was saved SHALL go. The answer SHALL stay listed. A line saying that an answer was not saved SHALL stay, without asking you to review marked changes.

#### Scenario: Saved, then another type (`old_saved_line_goes_with_the_old_type`)
- **WHEN** you submit an options page, and it gets a new version as options, then one as a plan
- **THEN** "Your answer was saved." stays through the first and is gone after the second, with the answer still listed

#### Scenario: Saved as a new version came (`late_saved_line_goes_with_the_old_type`)
- **WHEN** an answer to version 1 is saved as version 2 of the same type arrives, and version 3 is of another type
- **THEN** the line naming both versions goes with version 3

#### Scenario: Refused, then another type (`refused_answer_still_says_so_after_a_type_change`)
- **WHEN** an answer is refused because a new version of the same type came first, or because the agent was rewriting the page, closed since or not, and then the page becomes another type
- **THEN** the page says your answer wasn't saved because the page changed type, and the line shown before is gone; words about an unfinished form go without a line in their place

#### Scenario: Refused for another reason, answered since, or long past (`refused_answer_still_says_so_after_a_type_change`)
- **WHEN** an answer is refused as too large; or is refused for a newer version, of the same type or another, that you then answer in another tab; or is refused for a rewrite whose version of the same type then comes; and then the page becomes another type
- **THEN** the first still says it wasn't saved, with its own reason, and the other two say nothing about a refused answer

### Requirement: No Type Line on a Page Newly Shown
A page opened or reloaded after its type changed SHALL show no type line and SHALL NOT hold Submit for it; nor SHALL another page shown next in the same tab, or a page published again under a deleted page's id.

#### Scenario: Fresh page (`no_type_notice_on_a_fresh_page`)
- **WHEN** you reload a page that has changed type, open it for the first time, or go from it to a page of another type
- **THEN** there is no line and Submit is on as usual

### Requirement: Answers From Another Type
An answer made on another type than the page's SHALL list what it sent by its own type's rules, with items named from the version it answered while that is kept, and by their ids after.

#### Scenario: Answer from another type (`answer_row_from_another_type_says_what_was_sent`)
- **WHEN** you answer an options page and it becomes a decisions page, and later a version 12 leaves version 1 pruned and you reload
- **THEN** the row lists the question and option names at first, and their ids after the reload, never blank

### Requirement: Comments Stay Through a Type Change
Comments SHALL stay on the page through a type change, by the rules of "Comments Carry Across Versions" and "Outdated Comments": in place where their item and words are still there, else Outdated. A report's comments SHALL be Outdated while the page is another type. A comment being written SHALL keep its text and still be sent.

#### Scenario: From a report and back (`report_comments_wait_through_a_type_change`)
- **WHEN** a commented report becomes a plan, then a report with the same words
- **THEN** the comment is listed as Outdated on the plan, with no highlight left on the page, and is back on its words after

#### Scenario: Half-written (`half_written_comment_survives_a_type_change`)
- **WHEN** you are writing a comment on an option and the page becomes a decisions page
- **THEN** your text is still in the box, and Send stores it on the version it was made on
