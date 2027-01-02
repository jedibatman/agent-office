# browser-ui Specification

## Purpose

What you see and do in the browser: pairing, the page list and Waiting on You, the eight page types (options, decisions, plan, draft, checks, work, report and blocks) drawn from agent data without running any of it, staging and submitting answers tied to the version on screen, live updates, messages and comments, and each answer's delivery status.

## Requirements

### Requirement: Pairing in the Browser
On load the UI SHALL read a `#pair=<code>` fragment, remove the fragment from the address bar with `history.replaceState` before any request, then post the code to `POST /api/pair`. Any 401 from the API SHALL show a "Not paired" screen telling you to run `agent-office open`; it SHALL show no page data.

#### Scenario: Pair from a link (`pairs_from_fragment_and_wipes_it`)
- **WHEN** the browser opens `/#pair=<valid code>`
- **THEN** the page list shows, and `location.hash` is empty

#### Scenario: Not paired (`unpaired_browser_sees_pairing_notice`)
- **WHEN** a browser with no cookie opens `/pages/<id>`
- **THEN** it sees the "Not paired" screen naming `agent-office open`, and no title or data of that page

### Requirement: Live Catch-Up
The UI SHALL open `GET /api/events` first, then read `GET /api/pages` (and the open page), and apply only events whose `seq` is higher than that read's own. On a `Resync`, a changed `boot`, or a reconnect, it SHALL read again. It SHALL read the event stream with `fetch` so every request carries `X-Agent-Office: 1`, reconnect after a drop with a backoff from 250 ms doubling to 5 s, stop on a 401 or 403 and show "Not paired", and never poll on a timer.

#### Scenario: Many tabs stay live (`eight_tabs_all_update_live`)
- **WHEN** eight tabs of the UI are open and an agent publishes a page
- **THEN** every tab shows it without a reload, and each tab's own requests still complete

#### Scenario: New page appears without reload (`new_page_appears_live`)
- **WHEN** the page list is open and an agent publishes a new page
- **THEN** it appears in the list without a reload

#### Scenario: Restart catches up (`service_restart_catches_up`)
- **WHEN** the service restarts while a page is open, and the agent publishes version 2 after it is back
- **THEN** the UI reconnects, sees the new `boot`, and shows version 2

### Requirement: One Event Stream per Browser
Only one tab SHALL hold `GET /api/events` at a time: the tab holding the Web Lock `ao-events` opens the stream and re-sends each envelope, and its open and down states, to the other tabs over the `BroadcastChannel` `ao-events`. When that tab closes, another takes the lock, opens the stream, and every tab reads again. This keeps the browser under its limit of six HTTP/1.1 connections per host.

#### Scenario: Leader hands over (`closing_leader_tab_hands_stream_over`)
- **WHEN** the tab holding the stream is closed while two others stay open, and an agent then publishes
- **THEN** one remaining tab opens the stream and both show the new page

### Requirement: Page Types Drawn From Their Shapes
The UI SHALL draw options, decisions, plan, draft, checks, work and blocks pages from their data and state shapes, laid out as the owner's it-pages kit lays them out, applying the defaults the store keeps unapplied: `other` true, `allowNote` true, an ask's buttons (Decision Cards Say What Each Button Does), `doneDays` 14, `staleHours` 48 and the block defaults. Every page SHALL show its title, `item` link, `summary`, `expires` as "Answer by m/d/yyyy", `status` and `result`.

#### Scenario: Each type draws (`each_page_type_renders_from_fixture`)
- **WHEN** each of the adapted fixtures, `blocks.json` included, is published and opened
- **THEN** its questions, asks, sections, drafts, steps, rows or blocks are on screen, with the defaults applied

### Requirement: Agent Text Is Never Markup
The UI SHALL insert agent strings as text nodes only. No code in the UI SHALL use `v-html`, `innerHTML`, `outerHTML`, `insertAdjacentHTML` or `document.write`; only DOMPurify parses HTML.

#### Scenario: Script in data stays text (`agent_html_in_fields_renders_as_text`)
- **WHEN** a page's title, summary and an option name hold `<img src=x onerror=alert(1)>` and `<script>alert(1)</script>`
- **THEN** that text is visible as typed, no element is created from it, and no dialog, console error or CSP violation appears

#### Scenario: No HTML sinks in the source (`web_src_has_no_html_sinks`)
- **WHEN** the UI source is scanned
- **THEN** none of the listed sinks, `eval(` or `new Function` appears

### Requirement: Markdown Fields Drawn as Elements
The Markdown fields (`summary`, `questions[].why`, `options[].summary`, `options[].why`, `sections[].body`, an ask's `change`, `reason`, `ifRejected`, `risk` and choices' `effect` and `why`, `drafts[].why`, `drafts[].text` when drawn as Markdown, `steps.*.detail`, `items.*.next`, `result.text` and an agent reply's `text`) SHALL be parsed with `marked`'s lexer and built into elements by the UI. A raw HTML token SHALL be shown as literal text, and a Markdown image SHALL be shown as a link.

#### Scenario: Raw HTML in Markdown (`raw_html_token_renders_as_text`)
- **WHEN** a summary holds `<b>bold</b>` and `![x](https://example.com/x.png)`
- **THEN** the tags show as literal text and the image shows as a link, with no `b` or `img` element

### Requirement: Link Scheme Rule in the UI
A link in page data or Markdown SHALL be drawn only if its scheme is http, https or mailto, and SHALL open in a new tab with `noopener noreferrer`; any other link SHALL be drawn as plain text.

#### Scenario: Unsafe Markdown link (`markdown_javascript_link_is_plain_text`)
- **WHEN** a summary holds `[click](javascript:alert(1))`
- **THEN** "click" shows as plain text with no link

### Requirement: Staging and One Submit
On options, decisions, plan, draft and blocks pages, choices SHALL be staged locally and sent together by one Submit as an `Answer` with that type's payload, the version on screen and a ULID client id. Before sending, the UI SHALL check what the service checks (required items answered, Other text present, block values in bounds) and the kit's own rules (a note on Request Changes and on a Change verdict, no Approve over a draft's limit), and say what is missing.

#### Scenario: Answer each type (`answers_each_question_type_end_to_end`)
- **WHEN** you answer an options, a decisions, a plan and a draft page in the browser
- **THEN** `agent-office take` prints one person-made answer per page with exactly the payload chosen and the version shown

#### Scenario: Missing answer (`submit_names_the_missing_question`)
- **WHEN** you press Submit with a required question unanswered
- **THEN** nothing is sent and the UI names that question

### Requirement: Carry-Over on a New Version
When a new version of the open page arrives, of the same type, the UI SHALL show it at once, carry each staged choice to the item with the same id if that item and the chosen option or choice still exist and the item's content is unchanged, and mark every item that is new or whose content changed. A pick on an item whose content changed SHALL be cleared, so you pick again against the text on screen (plan page, 12/3/2026).

#### Scenario: Picks survive a new version (`staged_choices_carry_over_and_changes_are_highlighted`)
- **WHEN** you stage picks on two questions and the agent publishes a version that rewords one of them and adds a third
- **THEN** the pick on the unchanged question stays chosen, the pick on the reworded question is cleared, and the reworded and the new question are marked

### Requirement: A Plan Approval Covers Its Header
On a plan page, the header (the title, the `item` link and the `summary`) SHALL count as an item: a new version that changes it SHALL mark the header Changed and clear a staged plan verdict, as a changed section or question does. Other page types' headers SHALL count as no item, since no pick there covers the whole page.

#### Scenario: Summary-only change (`plan_summary_change_clears_staged_approve`)
- **WHEN** you stage Approve Plan and the agent publishes a version that changes only the summary
- **THEN** the header shows Changed and Approve Plan is no longer selected

### Requirement: Changed Draft Text Is Never Approved Unseen
When a new version changes a draft's agent text, that draft's verdict SHALL be cleared, whether or not you had edited it. An edited text SHALL carry over only if the agent text is unchanged; otherwise your edit is kept and offered back (Earlier Edits Are Kept).

#### Scenario: Agent changed the draft (`changed_draft_edit_goes_to_earlier_edits`)
- **WHEN** you edit and approve a draft, and the agent publishes a version that changes that draft's text
- **THEN** the draft shows the new agent text with no verdict, and your edit is offered to restore

### Requirement: Submit Waits for the Current Version
Submit SHALL be disabled while the version shown is older than the newest version the UI knows of, from the page read or any later event, and SHALL be enabled again once the newer version is drawn, or, if that has another type, as "An Open Page Says Its Type Changed" says. It SHALL also be disabled while an answer for the page is being sent or waiting to be retried. While the event stream is down, Submit SHALL stay enabled and the service's stale check is the guard.

#### Scenario: Disabled until current (`submit_disabled_until_version_shown_is_current`)
- **WHEN** a `page_changed` event for a newer version arrives and the page read for it is held back
- **THEN** Submit is disabled until the newer version is drawn

### Requirement: Race Banner and Stale Reload
If a newer version arrives while a submit is in flight, the UI SHALL show a short banner saying which version the answer was for. If the service refuses an `Answer` as `stale_version`, the UI SHALL read the page again, keep every staged choice (carried over as above), and show a banner asking you to review the changes and submit again; if the page has changed type, "A Submit Caught by a Type Change" applies instead.

#### Scenario: Race banner (`race_banner_names_saved_version`)
- **WHEN** you press Submit, the agent publishes version 2 while the request is held, and the service saved the answer for version 1 before the publish
- **THEN** the banner says the answer was saved for version 1 and version 2 has arrived

#### Scenario: Stale refusal keeps choices (`stale_refusal_reloads_and_keeps_staged_choices`)
- **WHEN** you press Submit and the agent publishes version 2 before the answer is saved
- **THEN** the service refuses it, the UI shows version 2 with your picks still staged and the banner, and nothing was stored

### Requirement: Unsent Submissions Are Retried
A submit, message or comment that fails with a network error or a 5xx SHALL stay in an in-memory outbox and be retried with the same client id, after 1 s doubling to 30 s and at once when the event stream reconnects, until the service answers with a success or a 4xx. The UI SHALL show "Not sent yet" on a submit or message meanwhile, and Not Delivered on a comment. A 4xx SHALL end the retries and show the error code, or words in its place for `stale_version` and `page_rewriting`.

#### Scenario: Retry after an outage (`outbox_retries_with_same_client_id`)
- **WHEN** you submit while the service is stopped, and the service is started again
- **THEN** Submit stays disabled while the answer waits, and the answer is stored once, with the client id it was first sent with

### Requirement: One Answer From Several Tabs
An answer's client id SHALL be kept with the staged work in local storage until its reply, so that a submit of the same staged work for the same version from another tab sends the same client id and the service stores one answer. A tab showing the page SHALL show another tab's answer on its way for the version shown, and say "Submitted in another tab", without disabling Submit or the choices, since that tab may close before its reply.

#### Scenario: Two tabs, one answer (`two_tabs_store_one_answer`)
- **WHEN** the page is open in two tabs, you submit in one while answers can't get through, and a third tab opened meanwhile submits the same staged work
- **THEN** the second tab shows that work and "Submitted in another tab", the third and then the second send the same client id, and one answer is stored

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

### Requirement: Closed Pages
A page whose state has `closed: true` SHALL show its `result` and disable its choices and Submit; the message box stays usable. Your latest answer to the version on screen SHALL stay shown, greyed, with its Submitted tags, without the Read Only tag or Change Answer.

#### Scenario: Closed page is read-only (`closed_page_shows_result_and_disables_choices`, `closed_page_disables_submit`)
- **WHEN** the agent patches `closed: true` and a `result` onto an open page
- **THEN** the result appears live and Submit and the choices are disabled

#### Scenario: Closed page keeps your answer (`closed_page_shows_your_submitted_answer`)
- **WHEN** you submit and the agent then closes the page with a `result`
- **THEN** the form shows your picks greyed with Submitted tags, and no Read Only tag or Change Answer

### Requirement: Answer Status on the Page
Each page SHALL list its answers and messages with when they were made, whether a person made them, and their status: Held, Delivering (Claimed), Taken, or Set Aside with its reason, updated live. Comments SHALL show the states of "Comment States" in the Comments index instead. Each answer of kind `answer` SHALL also list what it sent, one plain-text line per item named from the version shown (ids for items it lacks) or by "Answers From Another Type", each line at most 200 characters.

#### Scenario: Status follows delivery (`answer_status_goes_held_then_taken`)
- **WHEN** you submit an answer and an agent then runs `agent-office take`
- **THEN** the answer shows Held, then Taken, without a reload

#### Scenario: Answer rows say what was sent (`answer_row_lists_what_was_sent`)
- **WHEN** you submit an options page with a pick, an Other text and a note
- **THEN** its row lists the question and option names, the Other text and the note

### Requirement: Message Box on Every Page
Every page SHALL have a box that sends a `Message` answer `{text}` of at most 4,000 characters, for the version on screen, with a ULID client id. While a Replying To chip is set it SHALL send `{text, thread}` instead (see Reply Control and Chip).

#### Scenario: Send a message (`message_box_sends_message_answer`)
- **WHEN** you type a message on a checks page and send it
- **THEN** `take` prints a person-made `message` with that text

### Requirement: Waiting on You
The UI SHALL show a Waiting on You view at `/waiting`, listing the pages in `waiting` from `GET /api/pages` with links to them, and a count in the header on every screen, both updated live.

#### Scenario: Answering removes it (`waiting_on_you_updates_live`)
- **WHEN** two question pages are waiting and you answer one
- **THEN** the view and the count drop to one without a reload

### Requirement: Reports Are Sanitised Into a Shadow Root
The UI SHALL sanitise `report_html` with DOMPurify, using the allow-list below, returning a DOM fragment (never re-serialised HTML), and insert it into a shadow root with its own report stylesheet. From agent markup, scripts, event handlers, forms, frames, SVG, MathML, `style`, `link`, `meta`, `base`, style attributes and id, name and class attributes SHALL be removed. Chart hosts, code hosts, and the charts, code views and diff views the UI draws into them after sanitising are not agent markup.

#### Scenario: Hostile report runs nothing (`report_with_script_onerror_and_javascript_link_runs_nothing`)
- **WHEN** a report holds `<script>`, `<img src=x onerror=…>`, `<a href="javascript:…">`, `<svg onload=…>`, `<form>`, `<iframe>`, `<style>` and a relative link
- **THEN** no script runs, no dialog opens, no CSP violation is reported, and none of those elements or the relative link is in the shadow root

### Requirement: Report Sanitiser Allow-List
DOMPurify SHALL allow only the tags `p br hr h1–h6 ul ol li blockquote pre code em strong b i u s del ins sub sup a table thead tbody tfoot tr th td caption dl dt dd details summary kbd mark small span div img` and the attributes `href title alt colspan rowspan start`, with data and ARIA attributes off.

#### Scenario: Attributes dropped (`drops_style_id_name_class_attributes`)
- **WHEN** a report's elements carry `style`, `id`, `name`, `class`, `data-x` and `src` attributes
- **THEN** none of them is in the sanitised fragment

### Requirement: Report Links and Images
In a report, only absolute, external http, https and mailto links SHALL be kept, opening in a new tab with `noopener noreferrer`; other links lose their `href`. A link to the site's own origin or to a loopback host is not external. Images SHALL be replaced by their alt text, so no remote image loads.

#### Scenario: Links and images (`keeps_only_absolute_http_https_mailto_links_with_noopener`, `replaces_images_with_alt_text`)
- **WHEN** a report holds an external https link, a relative link, a `javascript:` link, a link to `http://127.0.0.1:<port>/api/pair` and an `<img alt="chart">`
- **THEN** only the external https link keeps its `href`, with `target="_blank"` and `rel="noopener noreferrer"`, and the image is the text "chart"

### Requirement: Comments on Reports
Finishing a selection in a report SHALL offer a Comment control, which opens a compose box. The UI SHALL read the selection with `Selection.getComposedRanges` and send a `Comment` with `{text}` and the anchor `{start, end, quote}`: the selected text, at most 500 characters as M1 counts them, and its offsets in UTF-16 code units into the report's text as drawn. Comments on the version shown SHALL be marked with the CSS Custom Highlight API, leaving the report's DOM unchanged.

#### Scenario: Comment on a selection (`comment_on_selected_report_text`)
- **WHEN** you select a sentence in a report with the mouse, press Comment, write a comment and press Send
- **THEN** `take` prints a person-made `comment` whose anchor quote is that sentence and whose offsets select it in the report's text, and the sentence is highlighted

### Requirement: Page Load Time
On an idle Mac, opening a page SHALL take under 200 ms at the 95th percentile, from navigation start until the page's content is drawn, over 20 loads.

#### Scenario: Load time (`page_load_p95_under_200ms`)
- **WHEN** the Playwright test opens a plan page 20 times
- **THEN** the 95th percentile is under 200 ms

### Requirement: Delete Control and Confirm Step
Every page view SHALL have a Delete control in its header. Choosing it SHALL open a modal confirm dialog that says the delete can't be undone and gives the number of answers, messages and comments not yet delivered (Held), which will be discarded. On a work page it SHALL also say that other sessions write rows there. While any answer of the page is Claimed, it SHALL say one is being delivered and keep Delete disabled.

#### Scenario: Work page warning (`delete_work_page_confirm_names_shared_rows`)
- **WHEN** you choose Delete on a work page
- **THEN** the confirm dialog says other sessions write rows on this page

#### Scenario: Delivery in progress (`delete_disabled_while_answer_claimed`)
- **WHEN** you choose Delete on a page with a Claimed answer, and the answer is then acked
- **THEN** Delete is disabled with the "being delivered" line, and becomes enabled once the page shows the answer taken

### Requirement: Sending a Delete
Confirming SHALL send `DELETE /api/pages/{id}` with the Held count the confirm step shows. On success the UI SHALL clear the page's staged work and earlier edits and go to the page list. The list it goes to SHALL NOT show the deleted page at any moment, whether or not the listing has been read again since the delete; a page published again under the same id SHALL be listed. On `answers_pending` it SHALL read the page again and show the confirm step with the new counts.

#### Scenario: Delete from the page (`delete_page_from_header_with_confirm`)
- **WHEN** you open a page with one Held message, choose Delete and confirm
- **THEN** the confirm step said it can't be undone and named one undelivered item, the UI goes to the page list, and the page is not listed in this or any other open tab

#### Scenario: Count changed while confirming (`delete_confirm_refreshes_when_new_answer_arrives`)
- **WHEN** the confirm step shows no Held answers and a message is then submitted over the socket, and, in a second round on a fresh page, the store is held with `/test-hooks/hold-store` for a few seconds, a message is submitted over the socket (not awaited), and then you confirm
- **THEN** in the first round the confirm step updates to one undelivered item; in the second, when the hold ends, the message is stored first, the delete is refused, the page is read again, and the confirm step shows one

#### Scenario: Listing read late after a delete (`deleted_page_is_gone_from_the_list_you_land_on`)
- **WHEN** you delete a page from its header, the next listing read is held back, and the pointer, left where the confirm button was, rests on a row of the list you land on
- **THEN** the page is not listed before the read arrives, and after it no change is counted as waiting; and a page then published under the same id is counted as waiting, and listed once the pointer leaves

### Requirement: Deleted Page in an Open Tab
A tab showing a page SHALL treat `page_deleted` for that page as a change: it SHALL read the page again and, on `not_found`, show "This page was deleted, or never existed." with a link to the page list, show no page data, clear the page's staged work from local storage and from memory, and stop retrying unsent submits for it. If the same id is published again while the tab is open, the tab SHALL show the new page with nothing staged. The page list and Waiting on You SHALL drop the page live.

#### Scenario: Agent deletes while you look (`open_tab_shows_deleted_notice`)
- **WHEN** a page is open with staged picks in one tab and listed in another, and its session deletes it
- **THEN** the first tab shows the deleted notice with a link to the list, `ao:staged:<id>` is gone from local storage, and the second tab's list no longer shows the page, all without a reload

#### Scenario: Re-created while the tab is open (`open_tab_does_not_carry_staged_work_onto_recreated_page`)
- **WHEN** a page is open with staged picks, its session deletes it, and the same id is published again with the same content
- **THEN** the tab shows the new version with nothing picked, and `ao:staged:<id>` holds no picks

#### Scenario: Unsent submit stops (`unsent_submit_for_deleted_page_is_dropped`)
- **WHEN** an answer waits in the outbox because its submit request is being aborted by the test, the page is deleted over the socket, and the requests are let through again
- **THEN** the retry gets `not_found` and settles without another retry, and the tab shows the deleted notice

### Requirement: Unattended Mark on the Page
A page whose current version requested unattended reopen SHALL show "Unattended reopen requested" in its header, with "(off in Settings)" linking to `/settings` while the setting is off.

#### Scenario: Mark and hint (`page_shows_unattended_mark_and_off_hint`)
- **WHEN** a requested page is opened with the setting off, then the setting is turned on in another tab
- **THEN** the mark shows with the hint, then without it, with no reload

### Requirement: Run Banner and Stop
While the page's owner session has an open run, the page SHALL show "Running unattended since <time>" and a Stop button. Stop SHALL ask for confirmation in a modal dialog ("Stop this run? The answers it started with, and any still waiting for this session, are set aside.") and then show "Stopped. <n> answers set aside." ("answer" when <n> is 1). Once a Stop lands, that run's banner SHALL not show again, after a reload or in another tab too. The banner SHALL appear and disappear live.

#### Scenario: Stop from the page (`run_banner_stop_ends_run`)
- **WHEN** a fake `claude` run is open for the page's session and you press Stop, then Stop Run
- **THEN** the result line shows, the banner disappears, and the run's answers show as set aside

#### Scenario: Modal stop (`stop_confirm_is_modal`)
- **WHEN** you press Stop
- **THEN** the confirmation is a modal dialog with a backdrop and focus on Cancel

### Requirement: Nothing an Agent Does Moves the Screen
No event, toast, indicator, list change, store read or page card update SHALL change the route, move keyboard focus, scroll the view, or open a dialog, finder or page card. Only the person's own input MAY do those things. Two exceptions: the update bar MAY move the scroll by its own height, so that nothing moves in the window; and when the page you are on is deleted, closed or marked as being rewritten, its notice or disabled controls apply, with focus left where the browser leaves it.

#### Scenario: Live changes while typing (`live_changes_never_move_focus_or_route`)
- **WHEN** you are typing in a page's message box, and meanwhile another session publishes a page that starts waiting, this page's session changes its turn, another page is pinned in a second tab, and a third page is deleted
- **THEN** the URL, the focused element, the caret position and the scroll position are unchanged, and the typed text is intact

#### Scenario: No event opens a dialog or card (`no_event_opens_a_dialog`)
- **WHEN** the list is open and another session publishes a waiting page, a page is deleted, and one is pinned in a second tab
- **THEN** no dialog, finder or page card opens and focus is unchanged

### Requirement: Page List Rows
Each row in the page list and in Waiting on You SHALL show the page's type as a named icon, its title as a link, the owner's label, Waiting when it is in `waiting`, else Closed, else Rewriting, the agent indicator as a named icon, its age from `updated_ms`, one Pin toggle whose pressed state says whether the page is pinned, and a Delete icon button, the buttons always visible and named with the page's title. Long titles SHALL be cut short on screen and given in full to assistive technology.

#### Scenario: Row content (`list_row_shows_state_owner_and_age`)
- **WHEN** a waiting options page from a session in folder `/u/repos/alpha` changed 5 minutes ago, and a closed plan page, are listed
- **THEN** the first row shows Waiting, `alpha` and "5 min ago", and the second shows Closed

#### Scenario: Ages (`age_text_steps_from_just_now_to_date`)
- **WHEN** ages of 30 s, 5 min, 3 h, 2 days and 20 days are formatted
- **THEN** they read "just now", "5 min ago", "3 h ago", "2 d ago" and the date as m/d/yyyy

#### Scenario: One pin toggle (`pin_is_one_toggle_with_pressed_state`)
- **WHEN** you press a row's Pin
- **THEN** its `aria-pressed` goes from false to true and no separate Pinned badge is shown

#### Scenario: Named icons (`icon_cells_have_names_and_tooltips`)
- **WHEN** a plan page whose agent is working is listed and you rest the pointer on its type and agent cells
- **THEN** they are named "Plan page" and "Agent working" and each shows its tooltip

#### Scenario: Being rewritten (`rewriting_page_is_tagged_and_not_waiting`)
- **WHEN** the agent sets `rewriting: true` on a waiting page while the list is open and nothing holds it
- **THEN** without a reload the page leaves the Waiting on You section and its count, and its row, card, finder result and page card say Rewriting; the Open filter lists it, and Waiting and Closed don't

### Requirement: Search, Sort and Filter
The page list SHALL have a search box, a filter (All, Waiting, Open, Closed) and a sort (Recently Changed, which is the default, Newest, Oldest, A to Z), kept in the URL query as `q`, `show` and `sort` so they survive reload and the back button. Search SHALL match a page when every word typed appears in its title, id or owner label, ignoring case and accents. Pinned pages SHALL come first in every sort and filter. With no match, the list SHALL say so and offer to clear the search.

#### Scenario: Matching (`match_needs_every_word_ignoring_case_and_accents`)
- **WHEN** "Café plan" is matched against a page titled "Plan: cafe menu", one titled "Plan" and one whose label is "cafe-tools" titled "Plan"
- **THEN** the first and third match and the second doesn't

#### Scenario: URL keeps them (`list_filter_sort_and_search_follow_url`)
- **WHEN** you pick Closed and A to Z and search "plan", reload, then go back
- **THEN** after the reload the same pages show in the same order with the controls set, and back shows Closed with Recently Changed and no search

#### Scenario: Pinned first (`pinned_pages_sort_first`)
- **WHEN** a pinned page is the oldest and the sort is Newest
- **THEN** it is the first row

#### Scenario: No match (`search_with_no_match_offers_clear`)
- **WHEN** you search for a word no page has
- **THEN** the list says no pages match and Clear Search brings every page back

### Requirement: Command-K Finder
Command-K or Ctrl-K SHALL open a finder dialog from any screen, with focus in its search field. It SHALL list matching pages (with the search rule above), Waiting pages first, then by last change, at most 50, each with its type icon, owner label and age. Up and Down SHALL move the highlight, Enter SHALL open the highlighted page, and Escape SHALL close the finder and return focus to where it was.

#### Scenario: Open a page from the keyboard (`finder_opens_page_from_keyboard`)
- **WHEN** you press Control-K, type part of a title, press Down and Enter
- **THEN** the second matching page opens

#### Scenario: Escape (`finder_escape_returns_focus`)
- **WHEN** focus is on a draft's text box, you open the finder and press Escape
- **THEN** the finder is gone and focus is back on that text box with its text unchanged

### Requirement: Finder Highlight Follows the Page
While the finder is open, live changes SHALL keep the highlight on the same page by id, and SHALL NOT reorder the results while the pointer is over them; if the highlighted page goes away, the highlight SHALL move to the first row.

#### Scenario: Highlight survives live changes (`finder_keeps_highlight_when_list_changes`)
- **WHEN** the finder highlights a page, the pointer rests over the results, and an agent publishes a new waiting page that sorts above it
- **THEN** the highlight stays on the same page and the results' order doesn't change while the pointer stays

### Requirement: Pin From the List
A row's Pin toggle SHALL send `PUT /api/pages/{id}/pin`, and every open tab SHALL follow the change live. The toggle SHALL keep the name "Pin <title>" and say whether the page is pinned by its pressed state.

#### Scenario: Pin in one tab (`pin_from_row_moves_page_first_in_every_tab`)
- **WHEN** you pin the third row in one tab while a second tab shows the list
- **THEN** in both tabs that page is first and its Pin toggle is pressed, without a reload

### Requirement: Delete From the List
A row's Delete button SHALL open the same modal confirm dialog as the page header, for that page, with its counts following live, and on success SHALL stay on the list and put focus on the list view's main heading.

#### Scenario: Delete a row (`delete_from_row_uses_confirm_step_and_stays_on_list`)
- **WHEN** you press Delete on a row whose page has one Held message and confirm
- **THEN** the confirm dialog named one undelivered item, the page is gone from the list in every tab, and the URL is still the list

### Requirement: Clear Closed Pages
The page list SHALL have a Clear Closed Pages button, enabled while any closed, unpinned page is listed. It SHALL open a modal confirm dialog listing by title the pages it will delete (closed, unpinned, with no Held or Claimed answers) and, separately and linked, the closed, unpinned pages it will keep because an answer hasn't reached their session. Both lists SHALL stay as they were when the dialog opened.

#### Scenario: Only safe pages go (`clear_closed_removes_only_closed_unpinned_delivered_pages`)
- **WHEN** the list holds a closed page, a closed pinned page, a closed page with a Held answer, and an open page, and you clear closed pages and confirm
- **THEN** the confirm dialog listed only the first and named the third as kept, and afterwards only the first is gone

### Requirement: Sending a Clear
Confirming a clear SHALL delete the pages listed, one request each with `held_shown: 0`, except any that the latest listing shows reopened, republished or pinned since the step opened, which SHALL be kept. It SHALL then say how many were deleted and name any that were kept or refused, with the reason. A page already gone SHALL count as deleted.

#### Scenario: A new answer refuses one (`clear_closed_reports_page_refused_after_new_answer`)
- **WHEN** the confirm step lists two closed pages and a message is submitted to one of them over the socket before you confirm
- **THEN** the other is deleted, the result names the first as not deleted because an answer hasn't reached its session, and it is still listed

#### Scenario: The step holds still and keeps changed pages (`clear_closed_list_holds_and_keeps_changed_pages`)
- **WHEN** the confirm step lists two closed pages, then an agent republishes one of them and closes a third page, and you confirm
- **THEN** the step still listed the same two pages, only the unchanged one is deleted, and the result names the republished one as not deleted because it changed after the step opened

### Requirement: The List Holds Still Under the Pointer
While the pointer or keyboard focus is inside a page list shown as a table (on the list view or in Waiting on You), changes from listing reads SHALL NOT add, remove or reorder its rows. The UI SHALL update shown rows in place, grey out rows whose page was deleted so that they can't be used (inert once focus is outside them, so focus never moves), and show inside the list, in space kept for it, how many changes are waiting with a Show Now button.

#### Scenario: Order held (`list_holds_order_while_pointer_inside`)
- **WHEN** the pointer rests on the second row and an agent publishes a new page
- **THEN** the rows don't move and "1 change waiting" shows, and moving the pointer out of the list puts the new page at the top

#### Scenario: Deleted row greyed (`deleted_row_greys_in_place_while_held`)
- **WHEN** the pointer rests on the list and another row's page is deleted
- **THEN** that row stays in place, greyed and not clickable, until the pointer leaves

#### Scenario: Focus stays on a deleted row (`deleted_row_keeps_keyboard_focus_while_held`)
- **WHEN** keyboard focus is on a row's Pin button, the pointer is outside the list, and an agent deletes that row's page
- **THEN** focus stays on that button, the row stays in place greyed, its buttons do nothing, and once focus moves on the row is inert and the list still holds

### Requirement: What Releases the Hold
Search, filter and sort changes SHALL apply at once. In the List layout, leaving the list with pointer and focus, pressing Show Now, or the first listing that shows a pin or delete you made from that list SHALL apply every waiting change; the Cards layout follows What Releases the Grid. If focus was inside the list, it SHALL stay on the same control of the same row when that page is still listed, else go to the list; otherwise the release SHALL NOT touch focus.

#### Scenario: Own actions apply (`own_pin_and_search_apply_while_held`)
- **WHEN** the pointer rests on the list, an agent publishes a new page, and you pin the third row
- **THEN** the pinned page moves first, the new page appears, focus is on that row's Unpin, and typing in the search box filters the rows at once; and when you then type in the search box with the pointer back on the list, moving the pointer away keeps focus in the search box

### Requirement: Toast When a Page Starts Waiting
When a page enters `waiting` in a listing read that follows an earlier one in the same tab, the UI SHALL show a toast naming it, with Open and Dismiss, at the bottom right of the window, in a polite live region. It SHALL NOT toast for pages already waiting at the tab's first read, nor for the page the tab shows.

#### Scenario: Toast without moving focus (`toast_appears_when_page_starts_waiting_without_moving_focus`)
- **WHEN** you are typing in a message box on page A and an agent publishes question page B
- **THEN** a toast names B, focus stays in the message box, and pressing the toast's Open goes to B

#### Scenario: No toast for these (`no_toast_for_open_page_or_pages_waiting_at_load`)
- **WHEN** a tab loads while page C is waiting, and then the page the tab shows is republished and starts waiting
- **THEN** no toast shows for either

### Requirement: Toast Lifetime
A toast SHALL hide after 10 seconds, with the countdown paused while the pointer or focus is on it, and SHALL go away when its page stops waiting, except that a toast the pointer or focus is on SHALL stay until both have left. At most three toasts SHALL show; a fourth SHALL replace the oldest toast that neither the pointer nor focus is on, and while every other toast is held the newer one SHALL show over the limit until a hold ends.

#### Scenario: Timer (`toast_timer_hides_after_ten_seconds_and_pauses_on_hover`)
- **WHEN** a toast shows, the pointer rests on it from 5 s to 20 s, then leaves
- **THEN** it is still shown at 20 s and hides 5 s after the pointer left

#### Scenario: Cap (`at_most_three_toasts`)
- **WHEN** four pages start waiting within a second
- **THEN** three toasts show, for the three newest by `updated_ms` and then id

### Requirement: Agent Indicator
The page header and each list row SHALL show its session's live state: Running Unattended while a run is open, else Working while its turn is busy, else Idle or not listening. The mark SHALL be a dot, or the unplugged icon when not listening. The header SHALL add words; a row's mark SHALL be named "Agent working", "Running unattended", "Agent idle" or a not-listening name, also its tooltip. A busy turn SHALL end 30 minutes after `last_hook_ms` with no event, by one shared timer, never polling.

#### Scenario: Follows the turn (`agent_indicator_follows_turn_live`)
- **WHEN** a page is open and listed in a second tab, and its session sends the signals `prompt` and then `stop_idle`
- **THEN** both tabs show Working and then Idle, without a reload (the header by its word, the row by its agent cell's name)

#### Scenario: Stale busy turn (`busy_turn_reads_idle_after_30_minutes_without_event`)
- **WHEN** the indicator is shown for a busy turn whose last hook was 29 minutes ago, its session has a wait connected, and 2 minutes pass with no event
- **THEN** it reads Working and then Idle

### Requirement: Made-By Line and Message Button
The page header SHALL show a line with the owner's label, the agent indicator and the page's age ("changed 4 min ago"), and a Message button that scrolls to the page's message box and focuses it.

#### Scenario: Made-by line (`page_header_shows_made_by_line`)
- **WHEN** a page from a session in folder `/u/repos/alpha`, patched a minute ago, is opened
- **THEN** the header shows `alpha`, the indicator and "changed 1 min ago"

#### Scenario: Message button (`message_button_focuses_message_box`)
- **WHEN** you press Message on a long plan page
- **THEN** the message box is in view and focused

### Requirement: Try Again on Read Errors
When a page can't be read for any reason but `not_found`, the page view SHALL show the error code and a Try Again button that reads the page again.

#### Scenario: Try again (`read_error_shows_try_again_that_reads_again`)
- **WHEN** the browser clock is frozen, the page read fails with a 500 that the test injects, the view shows the error and Try Again, and the test then lets reads through and presses Try Again
- **THEN** a read is sent by the press and the page shows, though the tracker's own retry timer never fired

### Requirement: Accessibility Check
The end-to-end suite SHALL check the page list table with rows, its loading skeleton, the card grid with cards and its loading skeleton, a page view, the finder with its preview pane, each modal confirm dialog, an open page card with its preview, a tooltip and a toast with axe, in light and in dark, and fail on any finding of serious or critical impact. Every control SHALL be reachable and usable from the keyboard with a visible focus mark, and icon-only controls and cells SHALL have names.

#### Scenario: Axe (`a11y_no_serious_violations_light_and_dark`)
- **WHEN** each of those screens is checked in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Keyboard (`row_actions_and_finder_work_from_keyboard`)
- **WHEN** you Tab to a row's title and wait, press Escape, Tab to its Pin, press Enter, Tab to its Delete, press Enter and then Escape
- **THEN** the page card opened and closed with focus back on the title, the page is pinned, the confirm dialog opened and closed, focus is back on Delete, and every focused control showed a focus mark

#### Scenario: Cards from the keyboard (`card_grid_works_from_keyboard`)
- **WHEN** in the Cards layout you Tab from the Layout control to the first card's title, then Pin, then Delete, press Enter, then Escape, then Tab on
- **THEN** focus went title, Pin, Delete, the confirm dialog opened and closed with focus back on Delete, the next Tab reached the second card's title, no page card opened, and every focused control showed a focus mark

### Requirement: List Table Layout
In the List layout the page list and Waiting on You SHALL be tables with a heading row (Page, Repo, State, Agent, Age) and one shared column template, so every field sits in the same column on every row whatever its length, in a window 48 rem or wider (narrower: The Page List Fits Narrow Windows). There, rows SHALL be one line high. At every width, every second row SHALL be striped and Waiting rows SHALL carry an edge in the waiting colour.

#### Scenario: Fixed columns (`list_is_a_table_with_fixed_columns`)
- **WHEN** three rows with titles of 5, 40 and 120 characters and repos of different lengths are listed
- **THEN** the list is a table with the five headings, and each column starts at the same position on every row

#### Scenario: Stripes and edge (`rows_are_striped_and_waiting_rows_have_an_edge`)
- **WHEN** the list shows a waiting row and a closed row
- **THEN** the second row has the stripe background and the waiting row has the waiting-colour edge

### Requirement: Finder Preview Pane
Beside its results, the finder SHALL show the highlighted page's card once the highlight has rested 120 ms, so holding an arrow key does not read every page it passes.

#### Scenario: Preview pane (`finder_shows_preview_of_highlight`)
- **WHEN** the finder is open and you hold Down across 10 rows, then rest
- **THEN** the pane shows the highlighted page's card, and at most 2 preview requests were sent

### Requirement: Modal Confirm Dialogs
Every confirm step (page Delete, row Delete, Clear Closed, Stop) SHALL be a modal dialog with a backdrop: the rest of the page inert, focus on Cancel when it opens, Tab kept inside, Escape and Cancel closing it, a click on the backdrop doing nothing, and on close focus returned to the control that opened it, or, after a successful row delete, to that list view's main heading; a finished clear keeps focusing its result. A confirm dialog SHALL open only from the person's own click or key press.

#### Scenario: Modal with backdrop (`delete_confirm_is_modal_with_backdrop`)
- **WHEN** you press Delete in a page header
- **THEN** a modal dialog with a backdrop opens with focus on Cancel and the page behind it inert

#### Scenario: Stop stays open when the run ends (`stop_confirm_says_when_the_run_ends_under_it`)
- **WHEN** the Stop dialog is open and the run ends by itself
- **THEN** the dialog stays open, says the run has already ended, offers only Close, and focus moves to the page's heading only after you close it

#### Scenario: Delete stays open when the page is replaced (`delete_confirm_says_when_the_page_is_replaced`)
- **WHEN** the page Delete dialog is open and the page is republished under the same id
- **THEN** the dialog stays open, says the page was replaced, offers only Close, and does not move focus

#### Scenario: Focus kept and returned (`confirm_traps_focus_and_returns_it`)
- **WHEN** you Tab past the dialog's last control, then press Escape
- **THEN** focus wraps to its first control, and after Escape it is back on the Delete that opened it

#### Scenario: Backdrop does nothing (`backdrop_click_keeps_confirm_open`)
- **WHEN** you click the backdrop of an open confirm dialog
- **THEN** it stays open

### Requirement: Page Card Opens Only From the Person
A page card SHALL open beside a row only when the pointer rests 500 ms on the row (not on its buttons), when its title keeps keyboard focus for 500 ms, or when the person clicks its type, state or agent cell, which keeps the card open until closed. At most one card SHALL be open.

#### Scenario: Rest opens it (`card_opens_after_rest_on_row_and_closes_on_leave`)
- **WHEN** the pointer rests on a row for 500 ms
- **THEN** the card opens beside it

#### Scenario: Focus and Escape (`card_opens_on_title_focus_and_escape_returns_focus`)
- **WHEN** a row's title has focus for 500 ms and you press Escape
- **THEN** the card opened and closed and focus is on the title

#### Scenario: Click keeps it (`click_on_type_icon_pins_card_until_closed`)
- **WHEN** you click a row's type icon and move the pointer away
- **THEN** the card stays open until you press Escape or its close button

### Requirement: Page Card Closes
An open page card SHALL close when the pointer has left the row and the card for 250 ms (unless kept open by a click), when focus leaves both, on Escape (returning focus to the title link when focus was in the card), on a click outside, and when the list scrolls.

#### Scenario: Leave closes it (`card_opens_after_rest_on_row_and_closes_on_leave`)
- **WHEN** a card opened by rest is open and the pointer leaves the row and the card
- **THEN** the card closes 250 ms later

### Requirement: Page Card Content
A page card SHALL show the page's type, title, state, owner label, agent state and last activity, age, undelivered answers, whether it is pinned, and a live preview. Its content SHALL follow live changes; if the page is deleted it SHALL say so.

#### Scenario: What it says (`card_shows_state_owner_agent_and_undelivered`)
- **WHEN** a waiting page with two Held answers, owned by a working session labelled `alpha`, opens its card
- **THEN** the card shows Waiting, `alpha`, the working state with its last hook, and "2 answers not yet delivered"

#### Scenario: Live and deleted (`card_says_deleted_when_page_goes`)
- **WHEN** the card is open and the page's agent deletes the page
- **THEN** the card says "This page was deleted" and focus did not move

### Requirement: Live Preview
A page card SHALL show the page drawn by the same components as the page view, at half size, inside a frame that is inert and hidden from assistive technology, with no answers and no staging. While the preview loads the frame SHALL show a skeleton; if the read fails it SHALL say "Preview unavailable".

#### Scenario: Inert drawing (`card_preview_draws_the_page_inert_and_hidden`)
- **WHEN** an options page's card opens
- **THEN** the preview frame holds the page's question text, is `inert` and `aria-hidden`, and nothing in it is in the tab order

### Requirement: Previews Stay Apart From the Page
Element ids inside a preview SHALL never repeat an id on the page behind it. Reports SHALL be drawn through the report sanitiser into their own shadow root, without touching the document's comment highlights, the outbox or selection handling.

#### Scenario: No duplicate ids (`no_duplicate_ids_with_preview_over_page`)
- **WHEN** the finder shows the preview of an options page over the page view of another options page
- **THEN** no element id appears twice in the document

#### Scenario: Reports stay sanitised (`report_preview_is_sanitised`)
- **WHEN** a report holding `<script>`, an `onerror` image and a `javascript:` link is previewed
- **THEN** nothing runs and the link is not followed

#### Scenario: Open report keeps its highlights (`report_preview_keeps_open_report_highlights`)
- **WHEN** a report with a comment is open and the finder pane previews another report
- **THEN** the open report's comment highlight ranges are unchanged

### Requirement: Shared Page Store
Previews SHALL read through one page store provided to components. It SHALL batch the ids asked for within 16 ms (or 50 ids) into one `POST /api/page-previews`, fetch each id at most once at a time, re-read watched entries when a newer event names their page or owner session, when the stream reopens or a `resync` arrives, drop stale unwatched entries, keep unwatched entries at most 60 s, hold at most 100 entries but never drop a watched one, and retry network errors after 1 s doubling to 5 s.

#### Scenario: Previews use the batch route (`previews_read_only_through_the_batch_route`)
- **WHEN** a page card and the finder pane each show a preview
- **THEN** the reads went to `POST /api/page-previews` and none to `GET /api/pages/{id}`

#### Scenario: Resync (`store_rereads_watched_and_drops_unwatched_on_resync`)
- **WHEN** a `resync` event arrives while two entries are watched and one is not
- **THEN** one request re-reads the two and the unwatched entry is dropped

#### Scenario: Batching (`store_batches_ids_asked_within_one_window`)
- **WHEN** three components watch three ids within 16 ms
- **THEN** one request carries all three

#### Scenario: Catch-up (`store_rereads_watched_entries_on_relevant_events_only`)
- **WHEN** events arrive for a watched page, an unwatched page, and an older `seq` of the watched page
- **THEN** only the watched page is read again, once

### Requirement: Loading States
Until its data arrives, each view SHALL show a skeleton of its layout instead of a word: the list its heading row and six striped skeleton rows (stacked below 48 rem, with the heading row out of sight; in Cards, six skeleton cards) with a "Loading pages" status for assistive technology, the page view its header and three card blocks, the finder five rows, the page card its preview frame, and Settings one line.

#### Scenario: List skeleton (`list_shows_skeleton_until_first_listing`)
- **WHEN** the first listing is delayed
- **THEN** skeleton rows and the "Loading pages" status show, then the real rows replace them

### Requirement: Layout Switch
The page list and Waiting on You SHALL each have a Layout control, a group of two toggle buttons named "List" and "Cards" whose pressed state shows the layout in use, at the right end of the toolbar. The choice SHALL be kept in this browser and used by both views and by every later visit; with no choice kept, the layout SHALL be List. Switching SHALL keep the search, filter and sort, leave focus on the button pressed, and not scroll the view.

#### Scenario: Switch and remember (`layout_switch_shows_cards_and_is_remembered`)
- **WHEN** you press Cards on the page list, reload, open Waiting on You, and open the list in a new tab of the same browser
- **THEN** each shows the card grid with Cards pressed, and the search, filter and sort you had are unchanged

#### Scenario: First visit (`layout_defaults_to_list_on_first_visit`)
- **WHEN** a browser with no kept choice opens the page list
- **THEN** it shows the table with List pressed

#### Scenario: Unknown value (`layout_reads_unknown_value_as_list`)
- **WHEN** the kept value is anything other than `cards`
- **THEN** the layout is List

### Requirement: Card Grid
In the Cards layout each section SHALL be a list of cards, three across in the 64 rem column. Each card SHALL show the page's live preview, its title as a link, a line with its owner label and age, and a line with its type and agent as named icons, Waiting, Closed or Rewriting, and always-visible Pin and Delete buttons named with the page's title, each field in a fixed position. A card SHALL say how many answers are undelivered when there are any.

#### Scenario: Card content (`card_shows_row_fields_and_undelivered_line`)
- **WHEN** a waiting options page from a session in folder `/u/repos/alpha` with two Held answers, changed 5 minutes ago, is shown as a card
- **THEN** the card shows its preview, its title, the "Options page" icon, `alpha`, Waiting, the agent icon, "5 min ago", Pin and Delete named with its title, and "2 answers not yet delivered"

#### Scenario: Three across (`card_grid_is_three_across_with_aligned_fields`)
- **WHEN** six pages are shown as cards in a 1280 px wide window
- **THEN** the cards sit three to a row, the owner label shows whole on each, and each card's state, agent, Pin and Delete start at the same offset from the card's left edge

#### Scenario: Loading (`card_grid_shows_skeleton_until_first_listing`)
- **WHEN** the Cards layout is chosen and the first listing is slow
- **THEN** skeleton cards and the "Loading pages" status show, then the cards

### Requirement: Card Actions
A card's Pin, Delete and the Delete confirm step SHALL work as they do from a row, a click on its preview or title SHALL open the page, and no page card SHALL open over the grid.

#### Scenario: Pin and Delete (`card_pin_and_delete_work_like_rows`)
- **WHEN** you press a card's Pin, then its Delete and confirm
- **THEN** the card's Pin is pressed and the page moves first, the confirm dialog was modal with focus on Cancel, and after the delete the card is gone and focus is on the view's heading

#### Scenario: Preview opens the page (`card_click_on_preview_opens_page`)
- **WHEN** you click a card's preview
- **THEN** the page view of that page opens

#### Scenario: No page card (`no_page_card_opens_in_the_grid`)
- **WHEN** the pointer rests on a card for 1 s, its title keeps focus for 1 s, and you click its type icon
- **THEN** no page card opens

### Requirement: Card Previews Live and Drawn Near the Screen
In the Cards layout the UI SHALL keep the preview data of every page the grid shows current with live changes, and SHALL draw a card's preview only while the card is within one screen of the visible part of the window; a card further away SHALL show a still placeholder and draw its preview, from current data, when it comes near. Previews SHALL be read only through the batch preview route, many pages per request.

#### Scenario: Batched reads (`grid_reads_every_listed_preview_in_batches`)
- **WHEN** sixty pages are listed and you switch to Cards
- **THEN** the UI reads their previews in at most two `POST /api/page-previews` requests and sends no `GET /api/pages/{id}`

#### Scenario: Window (`grid_draws_previews_only_near_the_screen`)
- **WHEN** sixty pages are shown as cards in a 1280 × 800 window scrolled to the top
- **THEN** cards more than one screen below the window show the placeholder and no preview, and scrolling to them draws their previews with no new request

#### Scenario: Live off screen (`offscreen_preview_data_stays_live`)
- **WHEN** the grid is sorted Newest and an agent changes a page whose card is far below the window, and you then scroll to it
- **THEN** its preview shows the change at once, read once when the change came and not again on scroll

#### Scenario: List lets go (`switching_to_list_releases_every_preview_watch`)
- **WHEN** you switch from Cards to List and an agent then changes a listed page
- **THEN** no `POST /api/page-previews` request is made for it

### Requirement: Card Grid Holds Only While Keyboard Focus Is Inside
In Cards a listing read SHALL apply to the grid at once unless keyboard focus (shown as from the keyboard) is inside it or a confirm opened from it is open; the pointer and a mouse click's focus SHALL NOT hold it. While held, the grid SHALL hold as the table does: no card appears, vanishes or moves, and a deleted page's card greys in place. Applying a listing SHALL NOT scroll the view or open anything, and SHALL move focus only to put back focus it dropped (same control, else the grid).

#### Scenario: Pointer does not hold (`grid_applies_changes_under_a_still_pointer`)
- **WHEN** the pointer rests on the second card, focus is outside the grid, and an agent publishes a new page
- **THEN** the new page's card appears first, the others slide one place on, no "change waiting" shows, focus is unchanged and the UI made no scroll call

#### Scenario: Click focus does not hold (`grid_click_focus_does_not_hold`)
- **WHEN** you click a card's Pin with the mouse, then an agent publishes a new page
- **THEN** the new page's card appears first with no "change waiting"

#### Scenario: Keyboard focus holds (`grid_holds_while_focus_inside`)
- **WHEN** keyboard focus is on a card's Pin and an agent publishes a new page and deletes another shown page, then you press Show Now
- **THEN** until Show Now no card moves, the deleted page's card is greyed in place, and "2 changes waiting" shows; after it the new card is first, the greyed one is gone, and focus is on the grid

#### Scenario: Click focus survives (`click_focus_survives_a_card_moving_or_leaving`)
- **WHEN** you click a card's Pin with the mouse, then an agent publishes a page that moves that card, then deletes that card's page
- **THEN** after the move focus is on that Pin, after the delete it is on the grid, and never on the page body

#### Scenario: Focus stays on a gone card (`card_gone_page_greys_and_keeps_focus`)
- **WHEN** keyboard focus is on a card's Pin and an agent deletes that card's page
- **THEN** focus stays on that button, the card stays in place greyed, and its buttons do nothing

#### Scenario: Nothing opens or takes focus (`grid_changes_never_open_or_focus`)
- **WHEN** focus is in the search box, the pointer is on the grid, and an agent publishes a page, another is deleted and a third is pinned in a second tab
- **THEN** no dialog, finder, page card or tooltip opens, focus and caret stay in the search box, and the UI made no scroll call

### Requirement: What Releases the Grid
In the Cards layout, keyboard focus leaving the grid, the confirm dialog closing, pressing Show Now, or the first listing that shows a pin or delete made from the grid SHALL apply every waiting change, with focus on the same control of the same card when that page is still shown, else on the grid. A card on its way out SHALL never receive focus or a click.

#### Scenario: Leaving card is out of reach (`leaving_card_never_takes_focus`)
- **WHEN** the filter is Open, keyboard focus is on a card's Pin, its page is closed by its agent, and you press that Pin
- **THEN** the card leaves the grid and focus is on the grid, never on the leaving card or the page body

### Requirement: Card Grid Changes Slide
When a listing changes the card grid, cards that change place SHALL slide there, new cards fade in and removed cards fade out, and a section that appears or goes SHALL fade while the sections below it slide, with no jump. A pointer click on a card that is moving or arrived, or stopped less than 300 ms before, SHALL do nothing; keyboard activation SHALL never be blocked. A tooltip SHALL NOT open from a card sliding under a still pointer.

#### Scenario: Slide, not jump (`grid_moves_slide_and_stop_under_reduced_motion`)
- **WHEN** an agent's change moves a card while focus is outside the grid, first with normal motion and then with reduced motion emulated
- **THEN** with normal motion the moving card runs a 200 ms transform transition or animation, and with reduced motion it reaches its new place with neither

#### Scenario: Click guard (`click_on_a_card_that_just_moved_does_nothing`)
- **WHEN** a card slides under the pointer and you click its title 100 ms after it stopped, then its Pin 100 ms after, then its title 400 ms after; and the same with reduced motion emulated
- **THEN** the first two clicks do nothing in both cases and the last opens the page

#### Scenario: Sections slide (`waiting_section_comes_and_goes_without_a_jump`)
- **WHEN** the first page starts waiting, and later the last waiting page stops waiting, with focus outside the grid
- **THEN** each time the All Pages section runs a transform animation to its new place, and the Waiting on You section fades in and then out

#### Scenario: No tooltip from motion (`tooltip_never_opens_from_a_card_sliding_under_the_pointer`)
- **WHEN** the pointer rests still where a card's agent dot slides in under it
- **THEN** no tooltip opens until the pointer moves

### Requirement: Submitted Answer Stays on the Form
On options, decisions, plan, draft and blocks pages, while you aren't changing your answer, the form SHALL show your latest person-made answer to the version on screen, read back from the saved answer, so it shows after Submit, after a reload and on a closed page. Each pick it holds (an option, a decision choice, a verdict, a block value) SHALL carry a Submitted tag, which stays on that pick while you change your answer. Answers made by agents SHALL NOT be shown on the form.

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
The read-only state SHALL end when the state gains a `result` or `closed: true`, when a newer version is shown, when the answer is set aside, when another tab submits different work, or when you press Change Answer. A second answer on a version whose state already has a `result` is not locked. On an open page you have answered, Change Answer SHALL stay in the page, marked unavailable with its reason, whenever the form isn't locked or the page is being rewritten, so no agent drops its focus.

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
The read-only form SHALL offer a Change Answer button that unlocks it at once, starting from your submitted picks, and moves focus to the first choice or text box in sight. A button that shows content, clears or resets SHALL NOT take it. With every one folded away, focus SHALL go to the first group's toggle, before the page's note.

#### Scenario: Change Answer unlocks early (`change_answer_unlocks_the_form`)
- **WHEN** the form is locked and you press Change Answer
- **THEN** the choices are enabled with your picks still chosen and focus is on the first choice, Submit stays off until you change one, and after a change the Submitted tag stays on the pick you sent; pressing Change Answer while it is unavailable does nothing

#### Scenario: Folded questions take focus (`change_answer_takes_the_group_when_every_input_is_folded`)
- **WHEN** a block page opens with a code block, its only input is in a folded group, the page's note is on, and you press Change Answer
- **THEN** focus is on that group's toggle, not the code block's Copy or the note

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

### Requirement: Charts in Reports
In a Markdown report, the UI SHALL draw each chart block in place of its code block as a figure: the title as caption, an SVG plot with one y axis, nice ticks (covering any finite range, however thin), axis titles with units and gridlines. Charts SHALL be drawn by the UI after sanitising, with no `<style>` element or HTML sink, and no style attribute in the markup a chart first draws; a run-time position SHALL be set only through CSSOM. HTML-format reports SHALL draw chart markup as code.

#### Scenario: Chart blocks drawn (`report_draws_chart_blocks`)
- **WHEN** a Markdown report with a two-series line chart, a bar chart and a single-series scatter chart is opened
- **THEN** three figures are drawn where the blocks were, each with its title, no chart JSON text is shown, and no CSP violation is reported

#### Scenario: HTML report keeps code (`html_report_draws_chart_markup_as_code`)
- **WHEN** an HTML report holding `<pre><code class="language-chart">{…}</code></pre>` is opened
- **THEN** it shows the text as code and draws no chart

#### Scenario: Nice ticks (`nice_ticks_cover_the_data`)
- **WHEN** ticks are made for data from 0.0123 to 2.31 on a linear axis and from 0.01 to 300 on a log axis
- **THEN** the linear ticks step by 1, 2 or 5 × 10ⁿ and cover the data, and the log ticks are powers of ten from 0.01 to 1,000

#### Scenario: Thin ranges (`nice_ticks_handle_edges`)
- **WHEN** ticks are made from 0.3 to 0.30000000000000004, between two nanosecond timestamps 256 apart, at 1.7e308 or 5e-324 alone, and over a millisecond of nanosecond timestamps
- **THEN** they return at once, finite, covering the range with a non-zero width, and the millisecond keeps steps inside it

### Requirement: Chart Marks and Identity
Series SHALL take `--ao-series-1` onward in order. A chart with two or more series SHALL have a legend, and a line chart with 1–4 series SHALL label each line at its end without overlap. Lines SHALL break at `null`; bars SHALL group by category from a zero baseline; scatter points SHALL be 8 px marks.

#### Scenario: Legend and end labels (`chart_has_legend_and_end_labels`)
- **WHEN** a two-series line chart, a bar chart and a single-series scatter chart are drawn
- **THEN** the line chart has a legend naming both series and two end labels that don't overlap, its series use `--ao-series-1` and `--ao-series-2`, a `null` in its second series breaks that line into two pieces, a bar chart's bars start at the zero baseline, and the scatter chart has no legend and 8 px points

### Requirement: Thinning Long Lines
A line series with more than twice as many points as the plot is wide SHALL be drawn thinned, keeping each pixel column's first, lowest, highest and last point and the series' own first and last point, with gaps kept. Points past an explicit bound, and log-axis values at or below zero, SHALL never be a column's extreme. Hover and the table SHALL use every point.

#### Scenario: Thinning keeps extremes (`thin_line_keeps_extremes_and_ends`)
- **WHEN** a 20,000-point series with one spike and one dip is thinned for a 500 px plot
- **THEN** at most 2,000 non-null points remain, the spike, the dip, the first and the last point are among them, and a `null` gap stays a gap

#### Scenario: Off-plot points (`thin_line_skips_points_off_the_plot_and_off_a_log_axis`)
- **WHEN** a long line has its highest and lowest values past explicit x bounds, and values at or below zero on a log axis
- **THEN** the edge columns and the log column keep their own lowest and highest drawable points

### Requirement: Chart Points From Live State
For each chart block, the UI SHALL draw `state.charts[<id>].series` when that key exists, else the block's own `series`, else "Waiting for data". A state change SHALL redraw only the charts, without changing the report text, the selection, comment highlights, focus or scroll position; focus in a chart's table that the change hides SHALL move to that chart's Show Table toggle.

#### Scenario: Live redraw (`chart_redraws_from_state_patch_without_touching_report`)
- **WHEN** a report with a comment highlight and a chart is open, text is selected outside the chart, and an agent patches `charts.<id>.series` with more points
- **THEN** the chart draws the new points, the selection and highlight ranges are unchanged, focus and scroll position are unchanged, and the report text nodes outside the chart are the same nodes

#### Scenario: Focus survives losing the plot (`chart_state_change_keeps_focus`)
- **WHEN** focus is on a chart's Show Table toggle and a patch removes its series, then sends series it can't draw; then the table is opened and focused and a patch removes the series again
- **THEN** the toggle stays, marked `aria-disabled`, and keeps focus, pressing it does nothing; and focus leaves the hidden table for the toggle without scrolling

#### Scenario: Waiting and state wins (`chart_waits_then_state_replaces_inline_series`)
- **WHEN** a chart block has no series and its report's state has none, then state gains series for it; and another block has inline series and state gains series for its id
- **THEN** the first shows "Waiting for data", then the state series; the second shows the state series instead of its own

#### Scenario: Type problems drawn, not thrown (`chart_type_problems_show_a_message`)
- **WHEN** state gives a scatter chart 5 series, a line chart string `x` values, and a log-scale chart a zero
- **THEN** the scatter chart draws 3 series and says 2 more aren't drawn, the line chart says it can't be drawn and why, and the log chart says 1 point at or below zero isn't shown

### Requirement: Chart Read-Out
In a report view, a real pointer move over a line or bar chart SHALL show a vertical guide at the nearest x and a read-out naming the x value and each series' value there; within 24 px of a scatter point it SHALL ring the point and show its series, x and y.

#### Scenario: Hover read-out (`chart_hover_reads_out_nearest_values`)
- **WHEN** the pointer moves over a two-series line chart at an x position, then over a scatter point
- **THEN** the first read-out names that x and both series' values, and the second names the point's series, x and y

### Requirement: Chart Table and Name
Each chart in a report view SHALL have a Show Table toggle, described by the chart's title and, for a readable spec, kept in place (marked unavailable) while there is no plot, revealing a table of every point (one row per x position, one column per series), and an SVG with `role="img"` and an accessible name summarising its type, title, series, points and ranges.

#### Scenario: Table every point (`chart_table_lists_every_point`)
- **WHEN** Show Table is pressed on a line chart drawn thinned from 5,000 points
- **THEN** a table with 5,000 data rows and a column per series appears, the button reads Hide Table with `aria-expanded="true"`, and pressing it again folds the table

#### Scenario: Accessible name (`chart_svg_has_summary_name`)
- **WHEN** a line chart titled "Training Loss" with two series is drawn
- **THEN** its SVG has `role="img"` and an accessible name starting "Line chart, Training Loss: 2 series"

#### Scenario: Chart table from the keyboard (`chart_table_works_from_keyboard`)
- **WHEN** in a report you Tab to a chart's Show Table button and press Enter, then Space
- **THEN** the table opened and folded, focus stayed on the button, and it showed a focus mark

#### Scenario: Axe on charts (`a11y_report_charts_light_and_dark`)
- **WHEN** a report with a line, a bar and a scatter chart, one table open, is checked with axe in light and in dark
- **THEN** axe reports no serious or critical violations

### Requirement: Chart Blocks Marked While Sanitising
For a Markdown report only, while sanitising, a `pre` whose child `code` has exactly the class `language-chart` SHALL be marked, and after sanitising each marked `pre` SHALL be replaced by an empty chart host whose spec text `chartSpecText(host)` returns. Nothing else from agent markup SHALL reach a chart host, and no marker attribute SHALL remain in the fragment.

#### Scenario: Only chart blocks are marked (`sanitiser_marks_only_markdown_chart_blocks`)
- **WHEN** `<pre><code class="language-chart">{…}</code></pre>`, a `language-json` block, a `language-chart x` block and a `language-chart` code outside a `pre` are sanitised with charts on, and the first again with charts off
- **THEN** with charts on only the first becomes an empty chart host and `chartSpecText` returns its text; with charts off nothing is marked; no `class` and no marker attribute remain, and a forged `title="ao-chart"` or `data-ao-chart` makes no host

### Requirement: Comment Offsets Skip Charts
Comment anchor offsets SHALL not count text inside a chart host, a chart's open table SHALL be selectable for copying, a selection that starts or ends inside a chart SHALL offer no Comment control, and a comment highlight SHALL not paint anything inside a chart host.

#### Scenario: Offsets skip charts (`anchor_offsets_skip_chart_text`)
- **WHEN** a report has a paragraph, a chart with tick labels and an open table, then another paragraph, and the second paragraph's first word is anchored
- **THEN** its `start` equals the length of the first paragraph's text alone, and `rangeOf` of that anchor selects the same word after the chart redraws

#### Scenario: No comment on a chart (`selection_in_chart_offers_no_comment`)
- **WHEN** a chart's table is open and a selection ends inside it
- **THEN** the table can be selected, and no Comment control is offered

#### Scenario: Highlight skips charts (`comment_across_chart_leaves_chart_unhighlighted`)
- **WHEN** a comment quotes text before and after a chart with its table open
- **THEN** the chart looks the same with the comment highlight as without it

### Requirement: Charts in Previews
A page card's or card tile's preview of a report SHALL draw its charts from the preview's state, still: no read-out, no table toggle, no listeners, inside the inert, hidden frame.

#### Scenario: Preview draws charts still (`report_preview_draws_charts_still`)
- **WHEN** the finder previews a report with a chart whose state has series
- **THEN** the preview shows the chart's plot, has no Show Table button, and moving the pointer over it shows no read-out

### Requirement: Block Pages Drawn From Their Blocks
The UI SHALL draw a blocks page's `blocks` in order with its own components: `text` and `callout` bodies, every `help` and every option `summary` and `why` through the existing Markdown renderer; `table` and `rows` cells as plain text, numbers right-aligned; `group` as a titled box, closed at first when `folded`. Element ids SHALL be built from a page-scoped prefix and the block's position, never from an agent id alone. No block SHALL carry a `style` attribute.

#### Scenario: Every block draws (`block_page_draws_every_block_type`)
- **WHEN** the skill's block example and a page with one of each block type are opened
- **THEN** each block is on screen in order, with labels, help, the slider's value, unit and ends, the recommended mark, a folded group closed, and no `style` attribute anywhere in the page body

#### Scenario: Agent text stays text (`block_text_is_never_markup`)
- **WHEN** a label, a table cell, a row cell and a callout body hold `<img src=x onerror=alert(1)>`
- **THEN** the label and cells show it as text, the callout's Markdown shows it as text, and nothing runs

### Requirement: Block Input Controls
`choice` and `multi` SHALL draw as the options page's option cards, recommended options marked and none picked at first; `field` as a text box or text area; `number` as a number box or a slider showing its value and unit, with `min` and `max` at its ends; `date` as a date box; `toggle` as a switch; `rows` as a table with a pick per row and, when `note` is on, a note box per row. Each input SHALL have a visible label, its `help` beneath, and `aria-describedby`, `aria-required` and `aria-invalid`.

#### Scenario: Controls are labelled (`block_inputs_are_labelled_and_described`)
- **WHEN** a page with one input of each type is opened and checked with axe in light and dark
- **THEN** every control is named by its label and described by its help, required ones are marked, and axe reports no violations

### Requirement: Show-If in the Browser
The UI SHALL show a block only while it is visible by the shared show-if rule, worked out from the staged values (defaults included) as they change. A value staged for an input that becomes hidden SHALL stay staged, come back when the input shows again, and never be sent; a hidden input's default SHALL never be sent.

#### Scenario: Fields follow answers (`show_if_reveals_and_hides_inputs`)
- **WHEN** you turn on a toggle that reveals a slider, move the slider, turn the toggle off, submit, and then turn it on again in a new round
- **THEN** the slider appears and disappears with the toggle, the answer `take` prints has no value for it, and the slider shows its moved value again when revealed before Submit

#### Scenario: Shared cases (`show_if_matches_shared_cases`)
- **WHEN** the Vitest test runs every case in `crates/ao-core/tests/fixtures/show_if_cases.json`
- **THEN** the browser's visible inputs equal each case's expected set

### Requirement: Block Page Submit
On a blocks page, Submit SHALL send `{values, other?, note?}` holding only visible inputs that have a value. Pressing Submit with a visible required input unanswered, or a value out of its type or bounds, SHALL send nothing, name the first such input in reading order by its label, and scroll it into view; each refused value SHALL show its message under the control. A folded group holding unanswered required inputs SHALL say how many in its header.

#### Scenario: Answer a block page (`answers_block_page_end_to_end`)
- **WHEN** you pick a choice, two multi options, type a field, set a number, a date and a toggle, and pick per row with one row note, then submit
- **THEN** `agent-office take` prints one person-made answer with exactly those `values`, the version shown, and no key for anything left blank

#### Scenario: Missing or bad input named (`block_submit_names_first_problem`)
- **WHEN** you press Submit with a required field inside a folded group left blank and a number above its `max` earlier on the page
- **THEN** nothing is sent, the number is named and scrolled to, its message shows under it, and the folded group's header says 1 unanswered

### Requirement: Block Values Kept and Carried
Staged block work SHALL be kept in local storage as JSON values per input (`Staged.inputs`, keyed `i:<id>`), with Other text and notes, and restored on reload with each value's type intact. A stored value of a shape no input takes SHALL be dropped from the record, never the whole record.

#### Scenario: Reload keeps block values (`reload_keeps_block_values`)
- **WHEN** you stage a multi, a number, a toggle and a rows value with a note, then reload
- **THEN** every value is back, typed as staged

### Requirement: Block Carry-Over
On a new version, and for the pre-fill from your last answer, a staged block value SHALL carry when its input is still there with the same definition (`showIf` included) and the value is still valid for it; a `rows` value carries whole or not at all. A new or changed content block SHALL clear the values of inputs after it in its group, nested groups included; a removed one clears those that followed it there. A group's own change clears nothing. Cleared and new inputs start at their `default`.

#### Scenario: Changed content clears what follows (`changed_content_clears_following_inputs`)
- **WHEN** you stage values on inputs before and after a table in one group, and one in another group, and the agent publishes a version that changes the table
- **THEN** the value before the table and the one in the other group stay, the one after the table is cleared and back at its default, and the table is marked Changed

#### Scenario: Carry rule cases (`carry_blocks_follows_the_rule`)
- **WHEN** the Vitest carry tests move staged work across versions that change an input's bounds, its `showIf`, a group's title, remove a content block, add an input and drop a row from a `rows` block
- **THEN** each value is kept or cleared, and each item marked, as the block rule says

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

### Requirement: Block Previews
Card and finder previews of a blocks page SHALL draw the same block components inert: controls disabled, no listeners, defaults shown, no staging.

#### Scenario: Inert preview (`block_preview_draws_inert`)
- **WHEN** a blocks page's card opens over another blocks page
- **THEN** the preview shows its labels and table, nothing in it is in the tab order, no element id appears twice, and the page behind keeps its staged values

### Requirement: Sent Copies Matched by Client Id
Staged work for the version shown, kept in local storage with an answer's client id, SHALL count as sent, and be cleared, once the page lists an answer with that client id, whatever its status. A set-aside answer with the same payload under another client id SHALL NOT clear it; work equal to your standing answer is still removed, as "Staged Choices Kept Until Sent" says. Work restored from an earlier version still follows the carry-over rules.

#### Scenario: A resend survives a reload (`set_aside_resend_survives_a_reload`)
- **WHEN** your answer is set aside, you submit the same picks again, and you reload before that send reaches the service
- **THEN** the form shows the picks unlocked with Submit on, local storage still holds them with the resend's client id, and pressing Submit sends that client id and stores one new answer

#### Scenario: A resend survives another tab (`set_aside_resend_survives_another_tab`)
- **WHEN** your answer is set aside, the page is open in a second tab, you submit the same picks again in the first while that send is held, the second tab reads the page again, and then the first tab closes
- **THEN** the second tab still shows the picks as submitted in another tab with the record kept in storage, and its Submit sends the resend's client id and stores one new answer

### Requirement: Threads in Answers and Messages
Answers and Messages SHALL draw each message thread as one group: the first message, then the agent's replies and your reply-backs in the order made (yours first at the same millisecond). An agent reply SHALL be marked as the agent's, show when it was made, show no status, and draw its text as Markdown by "Markdown Fields Drawn as Elements". A reply-back shows as a message, with its status, inside its thread only. Comments and their threads SHALL NOT be rows here.

#### Scenario: Reply under its message (`reply_shows_under_its_message`)
- **WHEN** you send two messages and the agent replies to the first
- **THEN** without a reload the reply shows under the first message, marked as the agent's with no status, and the second message stays a row of its own

#### Scenario: Reply under a report comment (`reply_on_report_comment_shows_under_it`)
- **WHEN** you comment on a report and the agent replies to the comment
- **THEN** the reply shows under the comment in its thread card, below the quote line, and neither the comment nor the reply is a row in the message list

#### Scenario: Reply Markdown is safe (`reply_markdown_raw_html_renders_as_text`)
- **WHEN** the agent replies with a code span, a list, `<b>bold</b>`, `![x](https://example.com/x.png)` and `[x](javascript:alert(1))`
- **THEN** the code span and list are drawn as elements, the tags show as literal text, the image shows as a link, and the `javascript:` link shows as plain text `x` with no link, with no `b` or `img` element and no `javascript:` href

#### Scenario: Grouping rules (`threads_group_replies_under_their_message`)
- **WHEN** answers and replies are grouped, with a reply-back, a reply aimed at that reply-back, an agent-made message, and a reply-back whose thread is missing from the list
- **THEN** each thread lists its entries in time order with yours first on a tie, the agent-made message and the orphan reply-back stand as rows of their own, and Submits are never threads

#### Scenario: Comment threads are kept apart (`comment_threads_leave_the_message_rows`)
- **WHEN** answers and replies are split for the list, with a comment, a comment with a reply and a reply-back, and a message with a reply
- **THEN** the comment and the comment's thread, reply-back included, go to the comments, and the message thread and nothing else stays in the message rows

### Requirement: Reply Control and Chip
Each message thread SHALL offer a Reply button. Pressing it SHALL set a Replying To chip above the message box, quoting the first 80 characters of the thread's first message, scroll the box into view and focus it. The chip's Clear button SHALL remove it and return focus to the box. While the chip is set, the send button reads Send Reply and sends the message tied to that thread; once handed to the outbox the chip clears.

#### Scenario: Reply-back reaches the agent (`reply_back_through_chip_reaches_agent_with_thread`)
- **WHEN** the agent has replied to your message, you press Reply on that thread, type and press Send Reply
- **THEN** the box shows the chip quoting your message while you type, the chip is gone after sending, the reply-back shows inside the thread, and `take` prints a person-made message whose `data.thread` is your first message's id

#### Scenario: Cleared chip (`cleared_chip_sends_an_unthreaded_message`)
- **WHEN** you press Reply on a thread, press Clear, and send a message
- **THEN** focus is back in the box after Clear, the button reads Send Message, and the message is sent without `thread` and shows as a row of its own

### Requirement: Reply Pill
When a reply arrives after the tab's first read of the page and is not in view, a pill at the bottom edge of the window SHALL say the agent replied, with a Show button, apart from the toasts. A reply that is in view when it arrives, and replies already there at the first read, SHALL raise no pill. With more than one thread waiting, the pill SHALL say how many. While a compose box holds the bottom sheet, the pill SHALL have no Show, since nothing can open behind it.

#### Scenario: The pill leaves controls uncovered (`send_stays_clear_of_the_pill_when_narrow`, `pill_and_toast_never_overlap_when_narrow`)
- **WHEN** the pill shows in a 375 or 500 px wide window, scrolled to the bottom, with a toast showing
- **THEN** the pill covers neither Send Message nor the toast

#### Scenario: Pill without moving the screen (`reply_out_of_view_shows_pill_without_moving_screen`)
- **WHEN** you are typing in the message box at the bottom of a long page and the agent replies to a message scrolled out of view
- **THEN** the pill says the agent replied, what's on screen doesn't move (the message box keeps its place in the window), and focus, caret and typed text are unchanged

#### Scenario: Reply in view (`reply_in_view_shows_no_pill`)
- **WHEN** the agent replies to a message whose thread is on screen
- **THEN** no pill shows

#### Scenario: No Show behind a compose box (`no_show_behind_a_compose_box`)
- **WHEN** a 375 px wide window has a compose box open in the bottom sheet and the agent replies to a message, and then to a comment
- **THEN** each time the pill says so with no Show, nothing scrolls and the reply stays unread, and Show is there once the box closes

#### Scenario: The window narrows (`narrowing_with_a_compose_box_keeps_focus_in_the_pill`)
- **WHEN** a compose box is open, focus is on the pill's Show, and the window goes from 1000 to 375 px wide
- **THEN** Show goes, focus is on Hide (with no Hide, on the thread), and the box keeps its text

#### Scenario: Which replies raise it (`new_replies_out_of_view_raise_the_pill`)
- **WHEN** the reply notes are given a first read with replies, then a read with a new reply in a thread out of view, then one with new replies in two more threads, one of them in view
- **THEN** the first read raises nothing, the second raises the pill for one thread, and the third for two, oldest first

### Requirement: Replies Are Announced
Every arrival of new replies after the tab's first read, in view or not, SHALL be announced once ("The agent replied") in one polite status outside the page's main region, with no scroll or focus change. The pill's own words SHALL be hidden from screen readers, so a count going down announces nothing.

#### Scenario: Announced once (`each_arrival_is_announced_once`)
- **WHEN** the reply notes settle new replies in view and out of view, then a read with nothing new, and Show
- **THEN** each settle of new replies counts one arrival, and nothing else does

#### Scenario: A reply in view is heard (`reply_in_view_shows_no_pill`)
- **WHEN** the agent replies to a message whose thread is on screen
- **THEN** the hidden status says "The agent replied" while no pill shows

### Requirement: What Clears the Pill
Show SHALL scroll the oldest waiting reply into view (at least half, or its end if taller than the window) and focus its thread (for a comment, see "Comment Threads and the Reply Pill"). A thread stops waiting once a new reply in it comes into view or its Show is pressed; the pill SHALL go once none is waiting and no Ask awaits. If it goes while focus is in it, focus SHALL move to that thread, without scrolling. Only your own input SHALL scroll or move focus.

#### Scenario: Show (`show_scrolls_to_thread_and_focuses_it`)
- **WHEN** the pill shows for a reply out of view and you press Show
- **THEN** the thread is in view, focus is on the thread, and the pill is gone

#### Scenario: A tall thread (`show_brings_the_waiting_reply_into_view_in_a_tall_thread`)
- **WHEN** a reply waits at the end of a thread taller than the window and you press Show
- **THEN** at least half the waiting reply is in view and focus is on its thread

#### Scenario: Focus on Hide (`ask_pill_gives_focus_to_the_thread_when_it_goes`)
- **WHEN** focus is on the waiting pill's Hide and the agent sets the Ask aside, and, on another Ask, you press Hide from the keyboard
- **THEN** each time the pill goes, focus is on that Ask's list row, and nothing scrolls

#### Scenario: Scrolling there yourself (`pill_goes_when_thread_scrolled_into_view`)
- **WHEN** the pill shows and you scroll until the reply is in view
- **THEN** the pill goes away without being pressed, and focus is where you left it

### Requirement: Thread Controls Are Accessible
The end-to-end suite SHALL check a page with a thread, the Replying To chip and the reply pill with axe, in light and in dark, and fail on any serious or critical finding. Reply, Clear and Show SHALL be reachable and usable from the keyboard with a visible focus mark, each message thread's Reply SHALL be named for its thread ("Reply: " and its quote), and the chip SHALL describe the message box. A comment thread's Reply is named "Reply" inside its labelled card.

#### Scenario: Axe (`a11y_threads_light_and_dark`)
- **WHEN** a page with a thread, a set chip and a showing pill is checked in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Keyboard (`thread_controls_work_from_keyboard`)
- **WHEN** you Tab to a thread's Reply and press Enter, Shift+Tab to Clear and press Enter, then, with the pill showing, Tab to Show and press Enter
- **THEN** focus went to the message box with the chip naming it, back to the box after Clear, then to the thread, and every focused control showed a focus mark

### Requirement: Enter Sends From the Message Box
In a page's message box, Enter with no modifier SHALL do what the send button does and SHALL never add a line break. Enter with Shift, Cmd, Ctrl or Option SHALL add a line break at the caret and send nothing. Enter while an input method is composing SHALL be left to the input method. A hint beside the counter SHALL say Enter sends and Shift or Cmd with Enter adds a new line, and SHALL describe the text box.

#### Scenario: Enter sends (`enter_sends_the_message`)
- **WHEN** you type a message and press Enter, then press Enter in the empty box
- **THEN** the message is sent once, with no line break in its text, and the box is empty with no line break in it

#### Scenario: Enter with a modifier adds a line (`modified_enter_adds_a_new_line`)
- **WHEN** you type "one", press Shift+Enter, type "two", press Meta+Enter (Control+Enter in the test's other run), type "three", press Shift with that modifier and Enter, then Undo, then press Enter
- **THEN** nothing is sent until the last Enter, the Shift press added a line that Undo took back, and the message sent reads "one", "two" and "three" on three lines

#### Scenario: Enter sends a reply (`enter_sends_a_reply_with_the_chip`)
- **WHEN** a Replying To chip is set and you type and press Enter
- **THEN** the message is sent with that thread and the chip clears

#### Scenario: The hint names the keys (`message_hint_names_the_keys`)
- **WHEN** a page is open
- **THEN** the hint beside the counter names Enter to send and Shift or Cmd with Enter for a new line, and the text box is described by it

### Requirement: Settings View Shows Unattended Read-Only
The UI SHALL have a Settings view at `/settings`, linked from the header, showing the unattended setting read-only: "On since <date>" or "Off", then "Change it from the Agent Office menu in the menu bar.", with no switch. It SHALL follow the setting live.

#### Scenario: Read-only (`settings_view_shows_unattended_read_only`)
- **WHEN** Settings is opened with the setting off, and the setting is then turned on through the route with a fake dialog that confirms
- **THEN** the view reads "Off" with the menu bar hint and no switch, then "On since" a date, without a reload

#### Scenario: Rereads on refocus (`settings_view_rereads_on_refocus`)
- **WHEN** the setting changes while the tab is hidden and the tab is shown again
- **THEN** the view shows the new value

### Requirement: Page Column Widens on Large Windows
The main column SHALL be at most 64 rem wide inside its side padding in a window narrower than 1,440 px, 80 rem from 1,440 px, and 100 rem from 1,920 px, on the page list, Waiting on You and the page view. Settings, the finder, page previews, dialogs and toasts SHALL keep their own widths.

#### Scenario: Two steps (`column_widens_at_large_windows`)
- **WHEN** a page view and then the page list are shown in windows 1,280, 1,440, 1,600 and 1,920 px wide
- **THEN** the main column is 64, 80, 80 and 100 rem wide inside its padding

#### Scenario: Laptop layout unchanged (`laptop_layout_unchanged`)
- **WHEN** options, plan, report, block, decisions, draft and Work Status pages and the page list are shown at 1,280 px
- **THEN** the column, the summary, cards, message box, plan text and code, report text, table and chart, block text, table and note, decision cards and note boxes, draft cards, text, code and editor, the Work Status board and the list table are as wide as on `main` before this change

### Requirement: Text Keeps Its Width in a Wide Column
Text SHALL be at most 64 rem wide at every column width, and never narrower than in a 1,280 px window: summaries, Markdown paragraphs, lists, blockquotes and headings (in reports too), plan sections, the titles and text of question and option cards, the text of draft cards and decision asks, notes, replies and messages, status lines, text and callout blocks, block inputs, and the text in the boxes you type in. The text limit applies to text, not to the boxes it sits in (Boxes Span the Column).

#### Scenario: Text keeps its width (`text_keeps_its_width_in_a_wide_column`)
- **WHEN** options (with a message sent), plan, report, block, decisions and draft pages are shown at 1,280 px and then at 1,440, 1,600 and 1,920 px
- **THEN** each summary, question title, option name and summary, the text area of the note and message boxes, answer text, plan paragraph and heading, report paragraph, list, blockquote and heading, text block, callout text, block input text, decision text and the text area of its note box, and draft heading, paragraph and the text area of its editor is at most 64 rem wide and no narrower than at 1,280 px

#### Scenario: Status lines keep their width (`status_lines_keep_their_width`)
- **WHEN** an answer waits for the agent in windows 1,440, 1,600 and 1,920 px wide, and then Clear Closed Pages runs on the page list at 1,920 px
- **THEN** the read-only line sits below Submit with its text at most 64 rem wide, and the Clear Closed result line is at most 64 rem wide

### Requirement: Tables and Code Use the Whole Column
Tables, code, result rows and the Work Status board SHALL take the whole width of the box they sit in, however wide the column; a Markdown table SHALL be as wide as its cells need, up to that width.

#### Scenario: Tables and code use the column (`tables_and_code_use_the_whole_column`)
- **WHEN** report, plan, block and draft pages with tables and code, a report with a log folded in `details`, a closed page with result rows and a Work Status page are shown at 1,920 px
- **THEN** report tables, code and the folded log, plan and draft code, block tables, rows tables, result rows and the Work Status board are wider than 64 rem and fill their box, and wide Markdown tables in a plan and a draft are wider than 64 rem

### Requirement: Charts Stop at 64 rem
A chart in a report SHALL be at most 64 rem wide, and its plot SHALL be drawn at the width the chart is given.

#### Scenario: Chart width (`charts_stop_at_64rem`)
- **WHEN** a report with a chart is shown at 1,440, 1,600 and 1,920 px
- **THEN** the chart is at most 64 rem wide and its plot is drawn at the chart's width

### Requirement: Card Grid Widens With the Column
The page list's table SHALL be as wide as the column, and the card grid SHALL hold as many cards across as fit at 19 rem or wider, or one as wide as the column where the column is narrower than that: three in the 64 rem column, four in the 80 rem column and five in the 100 rem column.

#### Scenario: Wider columns (`page_list_uses_the_whole_column`)
- **WHEN** six pages are listed in windows 1,280, 1,440, 1,600 and 1,920 px wide, as the table and then as cards
- **THEN** the table is as wide as the column, and the cards sit three, four, four and five to a row, each at least 19 rem wide

### Requirement: Code and Diff Blocks Drawn
On a blocks page, a `code` block SHALL draw as a code view in its `language`, with line numbers and its `title` above it, and a `diff` block as a diff view with its `title` above it. Both SHALL take `showIf`, change marks and carry-over as other content blocks do.

#### Scenario: Code and diff blocks draw (`block_page_draws_code_and_diff_blocks`)
- **WHEN** a blocks page holds a `code` block in Rust with a title and a `diff` block of two files, inside a group, with an input after them
- **THEN** the code shows its title, numbered lines and colours; the diff shows both files; and the input after them answers as usual

#### Scenario: A changed code block clears what follows (`changed_code_block_clears_following_inputs`)
- **WHEN** you stage a value on an input after a code block, and the agent publishes a version that changes the code block's `source`
- **THEN** that value is cleared and back at its default, and the code block is marked Changed

### Requirement: Syntax Colouring
Code in a language the UI knows SHALL be coloured with GitHub's light theme in light mode and its dark theme in dark mode, following the app's mode. Code SHALL first draw plain and take its colours once the highlighter is ready, with no change to its text or layout. An unknown language, or none, SHALL draw uncoloured and never as an error.

#### Scenario: Coloured in both modes (`code_is_coloured_in_light_and_dark`)
- **WHEN** a page whose summary holds a ` ```rust ` fence is opened in light mode, then in dark mode
- **THEN** its keyword `fn` and its string literal take different colours from each other and from plain text, and both colours change with the mode

#### Scenario: Unknown or no language (`unknown_or_missing_language_stays_uncoloured`)
- **WHEN** code is highlighted as `cobol-85`, and as no language
- **THEN** each comes back uncoloured, with no error

### Requirement: Colouring Limits
Code over 64 KiB (65,536 bytes as UTF-8) or over 2,000 lines SHALL draw uncoloured. A line over 1,000 characters SHALL draw uncoloured while the lines around it are coloured. A diff's limits SHALL apply to its whole patch.

#### Scenario: Large code stays plain (`large_code_stays_uncoloured`)
- **WHEN** TypeScript of 65,537 bytes, and TypeScript of 2,001 short lines, are highlighted
- **THEN** each comes back uncoloured

#### Scenario: One long line (`long_lines_stay_uncoloured`)
- **WHEN** three lines of TypeScript, the middle one 1,001 characters, are highlighted
- **THEN** the first and last lines are coloured and the middle one is not

### Requirement: Starting Languages
The UI SHALL know TypeScript, JavaScript, Rust, Python, Go, Java, C#, JSON, YAML, TOML, Bash, SQL, CSS, HTML, Markdown and diff, by name and common alias, matched without regard to case, and by file extension for diffs.

#### Scenario: Names and aliases (`every_starting_language_resolves`)
- **WHEN** each of `typescript`, `ts`, `javascript`, `js`, `rust`, `rs`, `python`, `py`, `go`, `golang`, `java`, `csharp`, `cs`, `c#`, `json`, `yaml`, `yml`, `toml`, `bash`, `sh`, `shell`, `zsh`, `sql`, `css`, `html`, `markdown`, `md`, `diff` and `patch` is resolved, and `TS`
- **THEN** each resolves to its language

#### Scenario: Extensions (`file_paths_resolve_by_extension`)
- **WHEN** `src/a.ts`, `web/b.tsx`, `c.mjs`, `lib.rs`, `x.py`, `main.go`, `A.java`, `B.cs`, `d.json`, `e.yml`, `Cargo.toml`, `run.sh`, `q.sql`, `s.css`, `i.html`, `README.md`, `Makefile` and `noext` are resolved
- **THEN** each known extension resolves to its language, and `Makefile` and `noext` resolve to none

### Requirement: Colours Never Written as Markup
Token colours SHALL reach the page only through classes whose rules live in one constructed stylesheet built by the UI, adopted by the document and by each report's shadow root. No code view, diff view or token SHALL carry a `style` attribute, and no colour SHALL be written into markup.

#### Scenario: Classes, not styles (`code_view_has_no_style_attribute`)
- **WHEN** a coloured code view of every starting language is drawn
- **THEN** no element in it has a `style` attribute, and each coloured token's class has a rule in the shared stylesheet

#### Scenario: One shared sheet (`colour_classes_are_shared_through_one_sheet`)
- **WHEN** two code views use the same colours
- **THEN** they use the same classes, and the stylesheet holds one rule per distinct colour pair and font style

### Requirement: Code View Rows
A code view SHALL draw each line as its own row, the rows' text and line breaks joining to exactly the code's text. A `code` block's view SHALL number its lines; a fence's view SHALL NOT. Line numbers SHALL be drawn by CSS, so they are not page text: they can't be selected, copied or counted.

#### Scenario: Text kept exactly (`code_rows_keep_the_source_text_exactly`)
- **WHEN** code with a tab, a trailing space, a blank line, a final line break, and code without one, are drawn
- **THEN** each row is one line, and the text of the view's rows joined is exactly the code

#### Scenario: Numbers are not text (`line_numbers_are_not_text`)
- **WHEN** a three-line `code` block is drawn
- **THEN** its rows show 1, 2 and 3, and the view's text content holds no digit that isn't in the code

### Requirement: Show All
A code view of more than 20 lines SHALL show its first 20, then a "Show all N lines" toggle that reveals the rest and becomes "Show first 20 lines". Folded lines SHALL stay in the DOM, hidden until found where the browser supports it, so find in page can reveal them, and plainly hidden where it doesn't.

#### Scenario: Fold and reveal (`long_code_folds_behind_show_all`)
- **WHEN** a page whose summary holds a 45-line fence is opened, and its code view's Show All is pressed, then pressed again
- **THEN** 20 lines show with "Show all 45 lines", then all 45 with the toggle reading "Show first 20 lines" and `aria-expanded="true"`, then 20 again, and all 45 rows are in the DOM throughout

#### Scenario: Find reveals (`find_in_page_reveals_a_folded_line`)
- **WHEN** a page is opened at a URL whose `#:~:text=` fragment names a word found only on line 30 of a folded 45-line fence in its summary
- **THEN** the code view unfolds, line 30 is shown, and the toggle reads "Show first 20 lines"

### Requirement: Copy
Each code view and each diff file SHALL have a Copy button. A code view's Copy SHALL write its code; a diff file's Copy SHALL write that file's part of the patch exactly as given, headers included. After a copy the button SHALL read "Copied" for 2 seconds, announced politely.

#### Scenario: Copy code (`copy_puts_the_source_on_the_clipboard`)
- **WHEN** Copy is pressed on a folded 45-line code block
- **THEN** the clipboard holds all 45 lines exactly as published, and the button reads "Copied"

#### Scenario: Copy a diff file (`copy_puts_the_file_patch_on_the_clipboard`)
- **WHEN** Copy is pressed on the second file of a three-file diff
- **THEN** the clipboard holds that file's part of the patch, from its `diff --git` line to the line before the third file's, exactly as published

### Requirement: Code in Markdown Fields
In every Markdown field the UI draws, a fenced code block SHALL be drawn as a code view in the language its info string's first word names, coloured, with Copy and Show All and no line numbers. A fence whose first word is `diff` or `patch` SHALL draw the diff view.

#### Scenario: A fence is coloured (`markdown_fence_draws_a_coloured_code_view`)
- **WHEN** a plan's summary holds a ` ```ts ` fence and a fence with no language
- **THEN** the first draws as a coloured code view with Copy and no line numbers, and the second as an uncoloured one

#### Scenario: A diff fence (`markdown_diff_fence_draws_the_diff_view`)
- **WHEN** an agent reply holds a ` ```diff ` fence of a two-file `git diff`
- **THEN** it draws as the diff view, file by file

### Requirement: Code Fences in Markdown Reports
In a Markdown report, each fenced code block other than a chart SHALL be drawn in place as a code view, or for `diff` and `patch` as a diff view, by the UI after sanitising. Code in HTML reports SHALL stay as sanitised, uncoloured.

#### Scenario: Report fences (`report_fence_is_coloured_without_csp_violation`)
- **WHEN** a Markdown report holding a ` ```python ` fence, a ` ```diff ` fence and a chart is opened
- **THEN** the Python is a coloured code view, the diff a diff view, the chart a chart, and no CSP violation is reported

#### Scenario: HTML reports (`html_report_code_stays_uncoloured`)
- **WHEN** an HTML report holding `<pre><code class="language-rust">fn main() {}</code></pre>` is opened
- **THEN** it shows the text as plain code, uncoloured, with no Copy button

### Requirement: Code Fences Marked While Sanitising
For a Markdown report only, while sanitising, a `pre` whose child `code` has exactly one class `language-<word>`, other than `language-chart`, SHALL be marked with its language and text, and after sanitising each marked `pre` SHALL be replaced by an empty code host. A `pre` with no class SHALL be marked with no language. Nothing else from agent markup SHALL reach a code host, and no marker attribute SHALL remain.

#### Scenario: Only fences are marked (`sanitiser_marks_markdown_code_fences_with_their_language`)
- **WHEN** `<pre><code class="language-rust">…</code></pre>`, `<pre><code>…</code></pre>`, a `language-chart` block, a `language-rust x` block and a `language-rust` code outside a `pre` are sanitised with Markdown on, and the first again with Markdown off
- **THEN** with Markdown on the first becomes a code host with language `rust` and its text, the second one with no language, the chart a chart host, and the other two stay as sanitised; with Markdown off nothing is marked; no `class` and no marker attribute remain, and a forged `data-ao-code` makes no host

### Requirement: Comment Anchors Over Code
Comment anchor offsets and quotes SHALL count only the code's own text, which SHALL be exactly the fence's text as drawn before code views existed. Line numbers, file headers, Copy, Show All, Split, collapse toggles, "unchanged lines" markers and Split's second copy of context lines SHALL be left out. A selection that starts or ends in them SHALL offer no Comment control. A comment highlight that touches folded lines or a collapsed file SHALL open that view or file.

#### Scenario: Offsets skip the view's parts (`anchor_offsets_skip_code_view_parts`)
- **WHEN** a report has a paragraph, a 45-line fence drawn as a folded code view, then another paragraph, and the second paragraph's first word is anchored
- **THEN** its `start` equals the length of the first paragraph's text plus the fence's text, and `rangeOf` of that anchor selects the same word

#### Scenario: An old anchor still lands (`comment_anchor_on_report_code_keeps_its_offsets`)
- **WHEN** a comment made with offsets and a quote computed over a report's plain fence text, as it was drawn before code views existed, is shown on that report
- **THEN** the text at its offsets equals its quote, and the highlight covers exactly that text

#### Scenario: A diff keeps offsets (`diff_in_report_keeps_comment_offsets`)
- **WHEN** a comment anchored on an added line of a report's ` ```diff ` fence, by its offsets over the plain fence text, is shown, and the file is switched to Split and back
- **THEN** the highlight covers exactly that text each time

#### Scenario: No comment on controls (`selection_in_code_controls_offers_no_comment`)
- **WHEN** a selection in a report ends on a code view's Copy button, or starts on a diff's "unchanged lines" marker
- **THEN** no Comment control is offered

#### Scenario: Highlights skip the view's parts (`comment_highlight_skips_code_view_parts`)
- **WHEN** `web/src/comment/highlight.css` is read
- **THEN** `[data-ao-ui]` and its descendants set `::highlight(ao-comment)` and `::highlight(ao-comment-pinned)` `background-color: transparent`, as chart hosts do

#### Scenario: A comment opens folded code (`comment_on_folded_code_unfolds_its_view`)
- **WHEN** a report whose comments sit on line 30 of a folded 45-line fence and on a line of the sixth file of a seven-file ` ```diff ` fence is opened
- **THEN** the code view shows all its lines with its toggle reading "Show first 20 lines", the sixth file is open, and each highlight covers its quoted text

### Requirement: Report Waits for Colour
A report holding code SHALL draw it plain at once and emit `filled`, which paints comment highlights, only after its code is coloured, or after 3 seconds, or once the highlighter has failed, whichever is first. A report with no code SHALL emit `filled` as before. A newer fill SHALL cancel an older one's wait. If any of its code is coloured after `filled`, the report SHALL repaint its highlights over the new text, keeping any selection in progress.

#### Scenario: Highlights after colour (`comment_highlight_lands_after_code_is_coloured`)
- **WHEN** a report with a comment on its fence is opened while the highlighter is held back, and the highlighter is then let through
- **THEN** no highlight shows while the code is plain, and once it is coloured the highlight covers the quoted text

#### Scenario: Late colour repaints (`late_colour_repaints_comment_highlights`)
- **WHEN** a report with a comment on its fence is opened while the highlighter is held back for more than 3 seconds, and the highlighter is then let through
- **THEN** after 3 seconds the highlight covers the quoted text in plain code, and once the code is coloured the highlight still covers exactly that text

#### Scenario: Late colour keeps a selection (`late_colour_keeps_a_selection_in_progress`)
- **WHEN** a paragraph of a report is selected and the Comment control shows while its code is plain, and the code is then coloured
- **THEN** the Comment control still shows, at the same place, for the same quote

### Requirement: Diff View
A diff view SHALL draw a parsed patch file by file: a header with the file's path (old and new for a rename), its added and removed counts, Copy, Split and a collapse toggle; then each hunk's header line and rows. Each row SHALL begin with its mark, the patch line's own first character (`+`, `-` or a space), kept as page text; its old and new line numbers SHALL be drawn by CSS. Gaps between hunks SHALL show as "N unchanged lines" markers, which can't be opened.

#### Scenario: File by file (`diff_draws_file_by_file`)
- **WHEN** a diff of two files, the first with two hunks 18 lines apart and the second a rename with one hunk, is opened
- **THEN** two file headers show their paths and counts, the rename shows both names, added and removed rows begin with their `+` and `-` marks as text and carry their tints, and a marker between the first file's hunks reads "18 unchanged lines"

### Requirement: Patch Parsing
The UI SHALL parse patch text as `git diff` prints it, or as `diff -u` does: file headers, extended headers (modes, renames, copies, index, binary), hunks whose line counts match their headers, and "No newline at end of file" markers. Text before the first file SHALL show as plain text above it. A patch that doesn't parse SHALL draw as a code view in the `diff` language.

#### Scenario: Git output parses (`parses_git_diff_file_by_file`)
- **WHEN** a three-file `git diff` with an added file, a deleted file and a modified file is parsed
- **THEN** it gives three files with their paths, statuses, hunks and lines in order

#### Scenario: Counts must match (`hunk_counts_must_match_or_the_patch_does_not_parse`)
- **WHEN** a hunk header says `@@ -1,3 +1,4 @@` and three lines follow
- **THEN** the patch does not parse

#### Scenario: A non-patch draws as code (`unparseable_patch_shows_as_code`)
- **WHEN** a diff block's `patch` is a fragment of `+` and `-` lines with no headers
- **THEN** it draws as a code view coloured as `diff`, with Copy, and no error

### Requirement: Diff Colouring
Each diff file SHALL be coloured in the language its path's extension names. Within each hunk the old side (context and removed lines) and the new side (context and added lines) SHALL each be coloured as one run, so strings and comments that span lines colour correctly. A file whose language is unknown SHALL draw uncoloured, still marked.

#### Scenario: Whole runs (`diff_sides_are_coloured_as_whole_runs`)
- **WHEN** a TypeScript hunk adds a line inside a block comment opened on an earlier context line, and removes a line inside a template string opened on an earlier removed line
- **THEN** the added line is coloured as a comment and the removed line as a string

### Requirement: Diff Split
Each diff file SHALL show unified at first, with a Split toggle that draws it side by side: old on the left, new on the right, removed and added lines paired in order within each run of changes, and context on both sides. Split SHALL NOT change the order of the patch's text in the DOM.

#### Scenario: Side by side (`split_toggle_shows_old_and_new_side_by_side`)
- **WHEN** Split is pressed on a file whose hunk removes two lines and adds three
- **THEN** the button is pressed (`aria-pressed="true"`), the two removed lines sit left of the first two added lines, the third added line has an empty left side, context shows on both sides, and the other files stay unified

#### Scenario: Order kept (`diff_view_dom_order_is_the_patch_order`)
- **WHEN** a diff view is drawn unified, then Split, with the anchor walker's text read each time
- **THEN** both readings equal the patch text exactly

### Requirement: Diff File Folding
In a diff of more than five files, the files after the fifth SHALL start collapsed to their headers. Every file's collapse toggle SHALL open and close it. A file SHALL fold after its 20th line of code, counting context, removed and added lines, then show "Show all N lines". A fold inside a run of changes that holds both removed and added lines SHALL fall at the same pair on both sides.

#### Scenario: Many files (`files_after_the_fifth_start_collapsed`)
- **WHEN** a seven-file diff is opened, and the sixth file's toggle is pressed
- **THEN** files one to five are open and six and seven show only their headers, with toggles `aria-expanded="false"`; then the sixth opens

#### Scenario: A new file folds (`new_file_of_300_lines_folds_at_line_20`)
- **WHEN** a diff that adds a 300-line file is opened
- **THEN** its first 20 added lines show, then "Show all 300 lines", and all 300 rows are in the DOM

#### Scenario: A mixed run folds evenly (`mixed_run_folds_at_the_same_pair_on_both_sides`)
- **WHEN** a file's first hunk has 10 context lines, then a run that removes 30 lines and adds 30, and is shown unified and then in Split
- **THEN** the first 5 removed and first 5 added lines show and the rest of both sides fold, a "25 more removed lines" marker stands after the fifth removed line, and in Split the 5 pairs stay level

#### Scenario: A short side shows whole (`mixed_run_fold_shows_a_short_side_whole`)
- **WHEN** a file's first hunk has 10 context lines, then a run that removes 2 lines and adds 30
- **THEN** both removed lines and the first 5 added lines show, the rest folds, and no "more removed" marker shows

### Requirement: Code and Diff Accessibility
Code and diff views SHALL pass axe with no serious or critical finding in light and dark, coloured and folded. Added and removed lines SHALL be told apart by their marks, not by colour alone. Every control SHALL work from the keyboard with a visible focus mark. Axe checks SHALL run after the highlighter has settled.

#### Scenario: Axe on code (`a11y_code_view_light_and_dark`)
- **WHEN** a page with coloured code views, one folded and one open, is checked with axe in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Axe on diffs (`a11y_diff_view_light_and_dark`)
- **WHEN** a seven-file diff with one file in Split and one collapsed is checked with axe in light and in dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Code from the keyboard (`code_controls_work_from_keyboard`)
- **WHEN** you Tab to a folded code view's Show All and press Enter, then to its Copy and press Space
- **THEN** the view unfolds, the clipboard holds the code, focus stays on each button, and each shows a focus mark

#### Scenario: Diffs from the keyboard (`diff_controls_work_from_keyboard`)
- **WHEN** you Tab through a diff file's collapse toggle, Split and Copy, pressing each
- **THEN** each acts, keeps focus and shows a focus mark

### Requirement: Code and Diffs Use the Whole Column
Code views and diff views, Split included, SHALL take the whole width of the box they sit in, however wide the page column, while the text around them keeps its width.

#### Scenario: Split at a wide window (`split_uses_the_whole_column`)
- **WHEN** a plan page whose section holds a ` ```diff ` fence, switched to Split, is shown in a 1,920 px window
- **THEN** the diff view is wider than 64 rem and fills its box, and the old and new sides are each half its width, within 1 px

### Requirement: Code in Previews
Card and finder previews SHALL draw code and diff views still: coloured when the highlighter is ready, folded, with no control in the tab order and no listeners.

#### Scenario: Report preview (`report_preview_draws_code_still`)
- **WHEN** the finder previews a Markdown report with a fence
- **THEN** the preview shows the code coloured and folded, and nothing in it is in the tab order

#### Scenario: Block preview (`block_preview_draws_code_still`)
- **WHEN** a blocks page with a code and a diff block is previewed in its card
- **THEN** both draw, nothing in them is in the tab order, and no element id appears twice

### Requirement: Boxes Span the Column
On every page view, every box SHALL be as wide as the box it sits in, however wide the column: question and option cards, notes, the plan's verdict, Answers and Messages, the message box, callouts, block inputs, banners, draft cards and decision asks, with their headings, controls and the boxes you type in. A Markdown rule SHALL span its box from its left edge. A draft's Edit Text button SHALL sit on the draft's title row, at the card's right edge.

#### Scenario: Boxes span the column (`boxes_span_the_column`)
- **WHEN** options (with a message sent), plan, report, block, decisions and draft pages are shown at 1,440, 1,600 and 1,920 px
- **THEN** each question card, option card, note box, verdict, Answers and Messages section, message box, callout, block input, draft card with its tools and editor, and decision ask with its note box fills its parent box within 1 px

#### Scenario: Edit Text on the title row (`edit_text_sits_on_the_title_row`)
- **WHEN** an editable Markdown draft is shown at 1,280 and 1,920 px
- **THEN** its Edit Text button sits within the draft's title row, with its right edge at the card's content edge within 1 px

#### Scenario: A rule spans its box (`markdown_rule_spans_its_box`)
- **WHEN** a draft whose text holds a `---` rule is shown at 1,920 px
- **THEN** the rule is as wide as its Markdown box within 1 px and starts at its left edge

### Requirement: Comment Control at the Selection's End
A Comment control SHALL appear only once a selection of agent text is finished (pointer up, a key up with Shift up leaving a selection, or a quiet touch selection), never while the pointer is held down. It SHALL sit just after the end of the selection's last line box, whichever way it was made, on Elevation 3, or left of that point and below the line where it would leave the window. It SHALL hold one icon button, Comment, with a tooltip. Pressing it SHALL keep the selection.

#### Scenario: Nothing mid-drag (`comment_control_waits_for_the_selection_to_finish`)
- **WHEN** you press the mouse at a sentence's start in a report, drag to its end in steps, checking at each step, and then release
- **THEN** no Comment control is in the page at any step while the button is held, and after the release one shows

#### Scenario: Placed at the end (`comment_control_sits_at_the_selection_end`)
- **WHEN** you select a phrase that wraps onto a second line, once dragging forwards and once backwards
- **THEN** both times the control's left edge is within 8 px right of the end of the selection's last line box, its top within that line box's height, and it covers no selected text

#### Scenario: Keyboard selections (`comment_control_follows_a_keyboard_selection`)
- **WHEN** a selection in the report is extended with Shift and the arrow keys, in caret browsing
- **THEN** the control shows once Shift is released, at the selection's end

### Requirement: Comment Control and Compose Box Follow a Resize
When the window is resized, the Comment control SHALL move to the selection's new end, and an open compose box under its quote's new end while its version is the one shown.

#### Scenario: Follows a resize (`comment_control_and_box_follow_a_resize`)
- **WHEN** the control shows for a phrase mid-paragraph and the window is narrowed so the phrase moves; then Comment is pressed and the window widened again
- **THEN** the control sits at the phrase's new end, and then the compose box under it

### Requirement: Touch Selections Finish When Quiet
A selection made or changed by touch, for which the browser sends no pointer up (a long press ends in pointer cancel, and dragging a selection handle sends no pointer events), SHALL count as finished once the selection has not changed for 400 ms while no mouse or pen button is down. Until then no Comment control SHALL show.

#### Scenario: Quiet finishes a touch selection (`touch_selection_finishes_when_quiet`)
- **WHEN** in a 375 px wide touch window, after a tap, a selection in the report is grown by script in four steps 100 ms apart
- **THEN** no Comment control shows between the steps, and one shows 400 ms after the last step, below the selection's last line

### Requirement: When the Comment Control Is Offered
A selection that is collapsed, only white space, not starting and ending in commentable text ("Comment on Any Page"), or starting or ending in a chart host or a code view's part SHALL offer no Comment control. Text at its ends that isn't drawn, such as folded code, SHALL be left out. A selection over 500 characters SHALL show "Comments can quote at most 500 characters." in its place. The control SHALL go when the selection is cleared or changed, and on Escape.

#### Scenario: Too long (`long_selection_says_the_quote_limit`)
- **WHEN** you select 520 characters of a report
- **THEN** "Comments can quote at most 500 characters." shows at the selection's end, the polite status says it too, and no Comment button is offered

#### Scenario: Before hidden text (`triple_click_quotes_only_text_that_shows`)
- **WHEN** you triple-click the last line shown of folded code, the last line of a diff's file, and one with a collapsed file after it, on a block page and in a report
- **THEN** each comment quotes that line alone, and nothing folded opens

#### Scenario: Gone with the selection (`comment_control_goes_with_the_selection`)
- **WHEN** the control shows and you click elsewhere in the page, and when it shows again and you press Escape
- **THEN** each time the control is gone

#### Scenario: Outside the report (`selection_outside_the_report_offers_no_comment`)
- **WHEN** you select the page title, and a stretch of white space between two paragraphs of the report
- **THEN** no control is offered either time

### Requirement: Compose Box in Place
Pressing Comment SHALL open a compact compose box in place of the control, anchored under the selection's end on Elevation 3 and kept inside the window, with focus in its text box. It SHALL hold the quote on one line, cut with "…" to fit, a text box named "Comment", a counter of the 4,000-character limit, Cancel and Send, and the hint "Enter to send, Shift with Enter for a new line", which describes the text box.

#### Scenario: Write and send in place (`compose_box_opens_in_place_and_enter_sends`)
- **WHEN** you select a sentence, press Comment, type "One", press Shift+Enter, type "two" and press Enter
- **THEN** the box sat under the selection's end showing the quote and the hint, focus was in its text box, one comment was sent whose text is "One" and "two" on two lines, and the box is gone

### Requirement: Compose Box Keys and Sending
In the compose, reply and message boxes, Enter SHALL send, unless held since before the box had focus; Enter with any modifier SHALL add a line break, and an input method's Enter SHALL be left to it. Send SHALL be disabled for blank text or over 4,000 characters. Sending SHALL hand the comment to the outbox, close the box and show its thread. Cancel and Escape SHALL close it unsent and return focus to where it was before Comment was pressed, or to the text when that was the control's own button.

#### Scenario: Cancel (`compose_box_cancel_and_escape_send_nothing`)
- **WHEN** you open the box, type, and press Cancel; then open it again, type, and press Escape; then select again, Tab to Comment, press Enter, type, and press Escape twice
- **THEN** nothing is sent any time and the box is gone; from the keyboard the first Escape brings back the selection and the control with focus on Comment, and the second closes the control

#### Scenario: Enter held down on Dismiss (`held_enter_on_dismiss_sends_no_message`)
- **WHEN** a message is half-written, and you press Enter on a refused comment's Dismiss and keep it held down
- **THEN** the comment is gone, focus is on the message box and the message is still there, unsent, until you press Enter again

#### Scenario: Enter held down on another icon (`held_enter_on_another_icon_sends_nothing`)
- **WHEN** a comment is half-written in the compose box, and you press Enter on another item's icon and keep it held down
- **THEN** the box is on that item with its text, and nothing is sent until you press Enter again

#### Scenario: Enter held down on Reply (`held_enter_on_reply_sends_no_kept_reply`)
- **WHEN** a thread has a kept, half-written reply, and you press Enter on Reply in its hover card and keep it held down
- **THEN** the thread is pinned with the reply in its box, and nothing is sent until you press Enter again

### Requirement: Keyboard Comment Returns to the Text
After Comment is pressed from the keyboard, closing the box with focus still in it and nothing newer selected in the report SHALL return to the text: Cancel and Escape SHALL bring back the selection and the control as "Cancel Brings the Selection Back" says, with focus on Comment; Sending, or a moved quote, SHALL leave a collapsed selection at the quote's end, with focus in the sheet if the thread opens there. Otherwise the selection, the control and focus SHALL be left alone.

#### Scenario: Caret after a keyboard send (`keyboard_comment_leaves_the_caret_at_the_quote_end`)
- **WHEN** you select a sentence, Tab to Comment, press Enter, type, and press Enter
- **THEN** the comment is sent, no control shows, and the selection is collapsed at the quote's end

#### Scenario: A newer selection stays (`keyboard_comment_leaves_a_newer_selection`)
- **WHEN** you Tab to Comment, press Enter and type; then select other text in the report with the mouse, and press Escape
- **THEN** the box is gone, and the new selection, its control and focus are as they were

#### Scenario: Limits (`compose_box_refuses_blank_and_overlong_text`)
- **WHEN** the box holds only spaces, then 4,001 characters
- **THEN** Send is disabled both times, Enter sends nothing, and the counter is marked over the limit the second time

### Requirement: Escape Closes One Surface at a Time
Each Escape not already handled (`defaultPrevented`) SHALL close one comment surface: the one focus is in, else, unless focus is in another text box, dialog or popover, the first open of the hover card, the compose box, a card's reply box, the pinned card, then the Comment control. Focus SHALL then return as Focus When a Comment Surface Closes says.

#### Scenario: One per press (`escape_closes_one_surface_at_a_time`)
- **WHEN** a card is pinned with its reply box open, a new selection shows the Comment control, and focus is on the page body, and you press Escape three times
- **THEN** the first press closes the reply box, the second the pinned card, the third the Comment control, and nothing is sent

#### Scenario: Other dialogs keep their Escape (`escape_leaves_other_dialogs_alone`)
- **WHEN** a card is pinned and you open the page's delete dialog from the keyboard and press Escape
- **THEN** the delete dialog closes and the pinned card stays

### Requirement: Focus When a Comment Surface Closes
Closing the compose box SHALL return focus to where it was before Comment was pressed, or to the text, as Keyboard Comment Returns to the Text says, and always to its item's icon when that opened it, unless its sent thread opens in the sheet, which takes focus. Closing a reply box SHALL return it to its card's Reply, and closing a pinned card to its marker when focus was in the card. A click outside that closes either SHALL leave focus where the click puts it.

#### Scenario: Focus back from the compose box (`compose_box_cancel_and_escape_send_nothing`)
- **WHEN** Escape closes a compose box opened while focus was on Message, and then one opened from Comment's own button
- **THEN** focus is back on Message the first time, and on Comment, with the selection back, the second

### Requirement: Compose Box Keeps Its Place
An open compose box SHALL keep its place beside what it was opened on ("Open Comment Surfaces Move With the Page") and its text across new versions, recolouring and live changes, and SHALL send against the version, offsets and quote it was started with. Comment pressed on a newer selection while it is open SHALL start it again there, keeping its text.

#### Scenario: A new version meanwhile (`compose_box_survives_a_new_version`)
- **WHEN** you are typing in the box and the agent publishes a new version that no longer holds the quote, and you then press Enter
- **THEN** the box kept its place and text, and the comment is sent with the version and anchor it was started on

#### Scenario: Selecting again keeps the text (`comment_on_a_newer_selection_keeps_the_draft_text`)
- **WHEN** you type in the box, select other text in the report and press its Comment, then press Enter
- **THEN** the box shows the new quote with your text, focused, and the comment is sent with that text on the new quote

### Requirement: Agents Open No Comment Surface
No event, agent reply or new version SHALL open a thread card, bottom sheet, Comment control or compose box, move one that is open except with the page ("Open Comment Surfaces Move With the Page"), close a pinned card or a compose box, or move focus or scroll, by the rule in "Nothing an Agent Does Moves the Screen".

#### Scenario: A reply opens no thread (`agent_reply_opens_no_thread_card`)
- **WHEN** you are typing in a report's compose box, a thread card is pinned for another comment, and the agent replies to a third comment and then publishes a new version of the report
- **THEN** no other card or sheet opens, the compose box and the pinned card keep their place and text, and focus, caret and scroll position are unchanged

### Requirement: Comment Highlight States
A comment that sits on words of the version shown SHALL be highlighted in `highlight` with `ink` text. The pointer over it SHALL draw a 2 px `waiting` ring around its line boxes; while its card is pinned it SHALL also be underlined in `ink`, so hover and pinned read apart. A comment awaiting the agent SHALL carry a clock marker at its end in `waiting`, and one with an unseen reply an accent dot in `primary`. A comment the outbox gave up on SHALL not be highlighted.

#### Scenario: States drawn (`comment_highlights_show_their_states`)
- **WHEN** a report holds a comment Not Delivered, one Taken, one Replied, and one whose reply arrives while the page is open and out of view
- **THEN** the first two carry a clock marker, the third none, the fourth an accent dot, and all four are in the `ao-comment` highlight

#### Scenario: Hover and pinned differ (`hover_rings_and_pinned_underlines`)
- **WHEN** the pointer rests on one highlight while another's card is pinned
- **THEN** the first shows the ring and is not in `ao-comment-pinned`, the second shows the ring and is in `ao-comment-pinned`, and `highlight.css` underlines `::highlight(ao-comment-pinned)` in `ink`

### Requirement: Comment Layer Beside the Report
Markers, rings, the Comment control, the compose box and thread cards SHALL be drawn outside the report's shadow root, so they change neither its DOM nor its text. Markers and rings SHALL follow the text when the report's layout changes (resize, folds, Split, a new fill, recolouring, a chart redrawn from live state, a font that loads late, a banner arriving above it), without moving the page.

#### Scenario: Report DOM untouched (`comment_layer_leaves_the_report_dom_alone`)
- **WHEN** a Markdown report with no code and three comments is drawn, each card is opened and pinned in turn, and one is replied to
- **THEN** a mutation observer on the report's shadow root records no change, and the anchor walker's text is unchanged

#### Scenario: Markers follow the text (`markers_follow_the_text_on_resize`)
- **WHEN** the window is narrowed so a highlighted phrase rewraps, a folded code view holding another highlight is opened, and a live state patch redraws a chart above a third highlight with more rows in its open table, changing its height
- **THEN** each marker stays within 4 px of the end of its highlight's last line box, and the page's scroll position is unchanged

#### Scenario: A banner arrives (`markers_follow_a_banner_that_arrives`)
- **WHEN** a checks page's summary and a step hold comments, and the page starts an unattended run, whose banner shows above them
- **THEN** each marker and ring stays on its text within 1 px

#### Scenario: Rings follow a late font (`rings_follow_a_late_font`)
- **WHEN** a pinned comment's text grows, as a late web font would make it, with the report's height held so nothing is resized, and the document's fonts report `loadingdone`
- **THEN** the ring lies on the text's new line box within 1 px

### Requirement: Rings and Markers Stay on the Comment's Text
Rings SHALL cover only text the anchor counts, never a chart host or a code view's parts. Rings and markers over a code view that scrolls sideways SHALL be clipped to that view, and a marker whose highlight's end is scrolled out of the view SHALL be hidden until it is back. The layer SHALL draw nothing outside the page's column. A marker that draws nothing SHALL let the pointer through, and no marker SHALL cover the middle of the next character, except one kept down at the layer's top edge.

#### Scenario: Clipped to a scrolled code view (`markers_clip_to_a_scrolled_code_view`)
- **WHEN** a comment sits on the end of a long line in a code view that scrolls sideways, and the view is scrolled to its start and then to its end
- **THEN** at the start no ring box lies outside the view's box and the marker is hidden; at the end the marker shows within 4 px of the highlight's end

#### Scenario: A press beside a highlight selects (`selection_from_just_after_a_highlight_finishes`)
- **WHEN** you drag from the middle of the first letter after a highlight, once with its marker idle and once with its card pinned
- **THEN** both times the text is selected and the Comment control shows

#### Scenario: No ring over a chart (`ring_skips_a_chart_host`)
- **WHEN** the pointer rests on a comment that quotes text before and after a chart
- **THEN** no ring box intersects the chart host's box

### Requirement: Overlapping Comments
Where highlights overlap, a hover card SHALL list every thread under the pointer, each with its own pin button, and a click SHALL pin the one whose quote is shortest. Markers whose places fall within 12 px of each other SHALL be set side by side, so none covers another.

#### Scenario: Two threads on the same words (`overlapping_highlights_list_every_thread`)
- **WHEN** two comments quote the same sentence and the pointer rests on it
- **THEN** the hover card lists both threads, each with "Pin thread", and the two markers don't overlap

### Requirement: Thread Card on Hover
Resting the pointer on a highlight, or keyboard focus on its marker, SHALL show its thread in a floating preview card on Elevation 3: "On" and the quote on one line, your comment, the agent's replies (marked Agent, drawn as Markdown) and your reply-backs in the order made, Reply as "Reply in the Thread Card at Once" says, and a pin button named "Pin thread". It SHALL sit below the highlight's last line, or above its first when there is more room there, never over the highlight.

#### Scenario: Hover shows the thread (`hovering_a_highlight_shows_its_thread`)
- **WHEN** the pointer rests on a replied comment's highlight, moves onto the card, then leaves both
- **THEN** after the rest the card shows the quote line, the comment, the agent's reply and Reply, without covering the highlight; it stays while the pointer is on it, and is gone 250 ms after the pointer leaves

### Requirement: Comment Surfaces for Screen Readers
A marker SHALL carry `aria-expanded`, true while its card is pinned, and `aria-controls` naming its card while one is open. A hover card SHALL be a preview with no dialog role; a pinned card and the sheet SHALL be labelled non-modal dialogs. One polite status SHALL say "Comment available" when the Comment control appears and "Comment sent" when a comment or a card reply is handed to the outbox.

#### Scenario: What is announced (`comment_surfaces_tell_screen_readers`)
- **WHEN** a selection is finished, a comment is sent, a marker is focused, and its card is pinned
- **THEN** the status said "Comment available" then "Comment sent", the hover card had no `dialog` role, and once pinned the card is a `dialog` and the marker has `aria-expanded="true"` and `aria-controls` naming the card

### Requirement: Hover Card Timing
A hover card SHALL open after 300 ms of rest that began with a real pointer move over the highlight, or at once on keyboard focus of the marker. It SHALL stay while the pointer is on the highlight or the card, and close 250 ms after the pointer has left both, on Escape, or when focus leaves the marker and the card. One hover card SHALL show at a time.

#### Scenario: No card from a passing pointer (`passing_pointer_opens_no_card`)
- **WHEN** the pointer crosses a highlight without stopping, and a highlight slides under a still pointer as the page rewraps
- **THEN** no card opens either time

### Requirement: Pinned Thread Card
A single click on a highlight without dragging, not on a link or button, a card's pin button, or Enter or Space on its marker SHALL pin its thread: at 56 rem and wider in a card docked at the column's right edge, level with the highlight's first line or below the highlight if it would cover it, else in the sheet. A card SHALL be placed on open and resize, and scroll with the page. Pinning from the keyboard, or into the sheet, SHALL move focus into it; a click leaves focus where it was.

#### Scenario: Click pins (`clicking_a_highlight_pins_its_card`)
- **WHEN** you click a highlight, scroll the page, press Escape, then click the highlight twice, a second apart
- **THEN** the card is docked at the column's right edge level with the highlight, focus stayed where it was, and the card moves with the highlight as the page scrolls; Escape closes it; the first click pins it again and the second closes it

#### Scenario: Double clicks and links pin nothing (`double_click_or_link_in_a_highlight_pins_nothing`)
- **WHEN** you double-click a word in a highlight, and click a link inside another highlight
- **THEN** the word is selected and no card is pinned, and the link's click is not prevented and no card is pinned

#### Scenario: Placed in page coordinates (`comment_popovers_scroll_with_the_page`)
- **WHEN** the page is scrolled 600 px down before you open a compose box and, separately, pin a card, and is then scrolled 200 px further
- **THEN** each sits at its anchor within 2 px both times

### Requirement: Closing a Pinned Card
A pinned card SHALL stay until its close button, its highlight or its marker's Enter is pressed again, Escape closes it, you click outside it ("A Click Outside Closes a Thread"), or another thread is pinned. Closing it from the keyboard SHALL return focus to the marker, or to the comment's index row when a new version has left its quote unfound and the marker is gone. It SHALL NOT close or move when the agent replies or publishes, except with the page, or upward when held by its bottom edge.

#### Scenario: Pin from the keyboard (`marker_enter_pins_and_returns_focus`)
- **WHEN** you Tab to a highlight's marker, press Enter, then press Escape
- **THEN** the card is pinned with focus inside it, then closed with focus back on the marker

#### Scenario: A pinned card stays put (`pinned_card_stays_through_a_reply`)
- **WHEN** a thread card is pinned and the agent replies in it
- **THEN** the reply shows in the card, the card's top is where it was, and focus and scroll are unchanged

#### Scenario: Its quote gone (`closing_a_card_whose_quote_went_returns_to_its_row`)
- **WHEN** a card is pinned from its marker, the agent publishes a version without its quote, and you press Escape in the card
- **THEN** the card stayed open through the new version, and on Escape it closes with focus on the comment's index row

### Requirement: Comment States
A comment thread's state SHALL follow its newest entry. An agent reply makes it Replied. Otherwise it takes your newest entry's state: Not Delivered while sending, waiting to retry, held or claimed; Taken; Set Aside with its reason; or Not Sent with the refusal's code and Dismiss once the outbox gives up. A thread awaits the agent while Not Delivered or Taken. A refused reply-back SHALL leave the highlight, marker and wait; while it waits it says "Reply Not Sent (code), waiting for the agent".

#### Scenario: A refused reply-back (`refused_card_reply_can_be_dismissed`)
- **WHEN** the agent has replied to your comment, and your reply in its card is refused with `version_gone`
- **THEN** the reply says "Not Sent (version_gone)" with Dismiss, the comment keeps its highlight, underline and marker, and Dismiss removes the reply

#### Scenario: Refused while the agent has the comment (`refused_reply_leaves_the_ask_waiting`)
- **WHEN** the agent has taken your Ask and your reply in its card is refused with `version_gone`
- **THEN** the marker's name and the row say "Reply Not Sent (version_gone), waiting for the agent" with the clock, the pill still waits, and in windows 1280, 600, 375 and 320 px wide nothing in the row is cut or leaves it

#### Scenario: States from entries (`comment_states_follow_the_newest_entry`)
- **WHEN** comment threads are built from a comment in the outbox, one held, one claimed, one taken, one set aside with a reason, one refused with `version_gone`, one with an agent reply, and one with an agent reply and then your held reply-back
- **THEN** their states are Not Delivered, Not Delivered, Not Delivered, Taken, Set Aside with the reason, Not Sent (version_gone), Replied, and Not Delivered, and those awaiting the agent are the first, second, third, fourth and last

### Requirement: Comments Index
When a page has comments, Answers and Messages SHALL begin with a list headed "Comments" and the count, then the message rows under "Messages". Each comment SHALL be one row: its quote and its text, one line each, its state in words with its icon (the accent dot when a reply is unseen), and Show, which scrolls the highlight into view and pins its card with focus inside. Comments still in the outbox SHALL be listed too. Without comments the section SHALL be drawn as before.

#### Scenario: Index rows (`comments_index_lists_every_comment`)
- **WHEN** a report has two comments on the version shown, one replied and one taken, one comment on version 1, and a message
- **THEN** the section shows "Comments (3)" with each row's quote, text and state, and under "Messages" the message alone; a comment on an options page is listed the same way

#### Scenario: Show (`index_show_pins_the_thread_at_its_highlight`)
- **WHEN** you scroll to the index and press Show on a comment whose highlight is out of view
- **THEN** the highlight is in view, its card is pinned, and focus is in the card

#### Scenario: A refused comment (`refused_comment_shows_in_the_index_until_dismissed`)
- **WHEN** a comment is refused with `version_gone`
- **THEN** no highlight is painted for it, its index row says "Not Sent (version_gone)" with Dismiss, and pressing Dismiss removes the row

### Requirement: Comments Index Order
Comments that sit on the version shown SHALL be listed in the order of their places on the page (a report's body where it stands), a whole item's before its words', then the others, newest version first and oldest first within a version.

#### Scenario: Order (`comments_index_follows_the_report_then_older_versions`)
- **WHEN** a report shown at version 3 has comments made in the order: on its last paragraph, on version 1, on its first paragraph, on version 2, and the older two quote words that are gone
- **THEN** the index lists the first paragraph's, the last paragraph's, version 2's, then version 1's

#### Scenario: In a report and around it (`comments_in_a_report_and_around_it_show_together`)
- **WHEN** a report's body is commented on, then its summary, and a version is published that keeps both quotes
- **THEN** both are highlighted with their markers, and the index lists the summary's first

### Requirement: Comment Threads and the Reply Pill
For a reply in a comment thread (an Ask's: see "Ask Pill"), "in view" in "Reply Pill" SHALL mean the comment's index row is in view, by its last sighting even if already watched, or the reply is in sight in its open card. Show SHALL scroll the highlight into view and pin its card with focus inside, scrolled to the reply, or, with no highlight, open the card at its index row; focus left on Show when the pill goes SHALL move to that row. It SHALL stop waiting once its index row comes into view.

#### Scenario: A comment reply out of view (`comment_reply_out_of_view_raises_the_pill`)
- **WHEN** the report is scrolled so neither the Comments index nor any thread card is on screen, and the agent replies to a comment; then, on another comment, the agent replies while that comment's card is pinned but off screen; then you scroll both index rows into view; then the agent replies to a third comment while the index is in view
- **THEN** the first reply raises the pill, the second makes it name 2 threads, the pill goes when the rows come into view with focus where it was, and the third raises no pill

#### Scenario: Show on a comment thread (`show_pins_the_comment_thread_at_its_highlight`)
- **WHEN** the pill shows for a reply to a report comment out of view and you press Show
- **THEN** the comment's highlight is in view, its card is pinned with the reply in it and focus inside it, and the pill is gone

#### Scenario: Open but out of sight (`reply_in_a_card_scrolled_away_raises_the_pill`, `sight_of_a_reply_in_an_open_card`)
- **WHEN** a sent thread is open, you scroll until neither it nor its index row is on screen, and the agent replies
- **THEN** the pill says so, and goes once you scroll the reply back into sight

#### Scenario: A long thread (`show_scrolls_to_the_reply_in_a_long_thread`)
- **WHEN** a reply waits at the end of a comment thread longer than its card and you press Show
- **THEN** the reply is in sight in the card and the pill is gone

### Requirement: Narrow Windows Use a Bottom Sheet
Under 56 rem wide, pinning SHALL open the thread in a bottom sheet across the window, on Elevation 3, at most 70% of its height, scrolling inside, with focus in it, a close button, closing on Escape. Under 40 rem, hovering SHALL open no card, a tap on a highlight SHALL open the sheet unless a compose box with text in it does, Comment SHALL open the compose box in the sheet, and the Comment control SHALL sit below the selection's last line. The page SHALL NOT stop the system's selection menu.

#### Scenario: Tap opens the sheet (`narrow_tap_opens_the_thread_sheet`)
- **WHEN** in a 375 px wide window you tap a replied comment's highlight, then close the sheet, select a sentence and press Comment
- **THEN** the thread showed in a sheet at the bottom edge with Reply, the sheet closed, and the compose box opened in the sheet

#### Scenario: The compose box keeps the sheet (`narrow_tap_leaves_the_compose_box_in_the_sheet`)
- **WHEN** in a 375 px wide window the compose box is open in the sheet, and you tap a highlight, then press Cancel
- **THEN** no thread was pinned, the box kept its text, and the sheet closed with the box

#### Scenario: Pinning in a medium window (`medium_window_pins_into_the_sheet`)
- **WHEN** in an 800 px (50 rem) wide window you rest the pointer on a highlight, then click it
- **THEN** a hover card showed beside the highlight, and the click opened the thread in the bottom sheet, not docked

#### Scenario: System menu left alone (`narrow_selection_leaves_the_system_menu_alone`)
- **WHEN** in a 375 px wide touch window a selection is made as in `touch_selection_finishes_when_quiet`
- **THEN** no `contextmenu` or `selectstart` default is prevented by the page, and the Comment control sits below the selection's last line

### Requirement: Comment Controls Pass Axe
The end-to-end suite SHALL check a report with the Comment control showing, the compose box open, a hover card, a pinned card with its reply box open and the Comments index, and at 375 px the bottom sheet, with axe in light and in dark, and fail on any serious or critical finding.

#### Scenario: Axe (`a11y_comments_light_and_dark`)
- **WHEN** each of those states is checked in light and in dark
- **THEN** axe reports no serious or critical violations

### Requirement: Comment Controls From the Keyboard
A comment SHALL be started from a selection, which keyboard users make with the browser's caret browsing, or from an item's icon; Tab from a selection SHALL reach Comment before any marker. Every marker SHALL be a button named "Comment: " with its quote and state. The Comment control, compose box, cards, index and sheet SHALL be usable from the keyboard with a visible focus mark; the compose box, cards and sheet SHALL be labelled; and states SHALL be told by words and icons, not colour alone.

#### Scenario: Comment first (`keyboard_comment_reaches_comment_past_markers`)
- **WHEN** a report has three comments, and you select text after them and press Tab
- **THEN** focus is on Comment

#### Scenario: Keyboard (`comment_threads_work_from_keyboard`)
- **WHEN** you Tab from the report to its first marker, see its hover card, press Enter, Tab to Reply and press Enter, press Escape twice, then Tab on to the index and press Show on its second row
- **THEN** the card pinned with focus inside, the reply box opened, the first Escape closed the reply box and the second the card with focus back on the marker, Show pinned the second thread with focus in its card, and every focused control showed a focus mark

### Requirement: Comment Surfaces Across Widths
When the window crosses 56 or 40 rem, an open compose box or pinned card SHALL move between its place and the sheet with its text and caret, and focus that was in it SHALL follow it; focus that was elsewhere SHALL stay there.

#### Scenario: Text and focus kept (`comment_surfaces_keep_text_and_focus_across_widths`)
- **WHEN** a half-written reply in a pinned card, and later a half-written comment, cross 56 and 40 rem and back, and the box crosses 40 rem again with focus on the page
- **THEN** each keeps its text, and its focus and caret each time, and the last time focus stays on the page

### Requirement: The Sheet Keeps the Page Clear
While the bottom sheet shows, the reply pill and the toasts SHALL sit above it, and the page SHALL keep room at its foot and as scroll padding, so a control you focus or scroll to stops above it.

#### Scenario: Clear of the sheet (`sheet_keeps_the_pill_toasts_and_focus_clear`)
- **WHEN** in a 375 px wide window a thread is pinned in the sheet, a reply raises the pill, a toast shows, you Tab round the page, and you scroll to its end
- **THEN** the pill, the toast, every control focused outside the sheet, and Send Message sit above the sheet

### Requirement: A Half-Written Reply Is Kept
A card's reply box with text in it SHALL keep that text when its card closes (a click outside it or on its highlight, a double-click there, or the compose box taking the sheet) and show it again, without taking focus, when the thread is next pinned.

#### Scenario: Through clicks on the highlight (`pinned_reply_survives_clicks_on_its_highlight`)
- **WHEN** you type in a pinned card's reply box, double-click and then triple-click a word in its highlight, then click the highlight to close the card and again to pin it, in a browser that counts clicks at the press and in one that doesn't
- **THEN** the card stays pinned through the double- and triple-click with the reply, and pinned again it holds the reply with focus where it was

#### Scenario: Through the compose box in the sheet (`comment_on_a_newer_selection_keeps_the_draft_text`)
- **WHEN** in a 375 px wide window you type a reply in a thread's sheet, select text, press Comment, press Cancel, and pin the thread again
- **THEN** its reply box holds the reply

### Requirement: Open the Page's Session
The UI SHALL offer a control that opens the page's session wherever the owner status has an `open_label`: at the end of the header's made-by line, as an icon and the label, and before Pin in every page list and Waiting on You row and every card, as an icon button named with the label and the page's title, with the label as its tooltip. Where `open_label` is null it SHALL NOT be drawn, and Pin and Delete SHALL stay where they are.

#### Scenario: From the page (`header_opens_the_session`)
- **WHEN** you press Open in Claude in the header of a page whose session has a desktop id
- **THEN** the service's opener is given that session's link once, the route and scroll position are unchanged, and focus is on the control

#### Scenario: From a row (`row_opens_the_session`)
- **WHEN** you press the open button of a row in the page list, and of one in Waiting on You
- **THEN** each opens that row's session, the page doesn't open, and no page card opens

#### Scenario: From a card (`card_opens_the_session`)
- **WHEN** you press the open button of a card
- **THEN** that card's session opens and the page doesn't

#### Scenario: Terminal session (`header_has_no_control_without_a_link`)
- **WHEN** a page's session has no desktop id
- **THEN** its header has no Open in Claude control and the made-by line ends with the page's age

#### Scenario: Columns hold (`rows_keep_columns_without_a_link`)
- **WHEN** a row with the control and a row without it are listed
- **THEN** Pin, Delete and every other column start at the same position in both, and the empty place holds nothing that can be focused

#### Scenario: Appears live (`control_appears_when_the_session_reports`)
- **WHEN** a page is open and its session's next signal carries its first desktop id
- **THEN** the control appears without a reload, and focus and scroll position are unchanged

### Requirement: A Focused Open Control Stays
One exception to a control not being drawn without a label: when the page's session stops having a link, because a session without one took the page over, or a listed page is deleted while the list is held, a control that has focus SHALL stay where it is, marked unavailable and doing nothing, until focus leaves it. The window losing focus SHALL NOT count as focus leaving.

#### Scenario: Another session takes the page over (`taken_over_page_keeps_focus_on_its_control`, `taken_over_row_keeps_focus_on_its_open_button`, `taken_over_card_keeps_focus_on_its_open_button`, `taken_over_card_that_moves_keeps_a_clicks_focus`)
- **WHEN** the control has focus, on a page, in a row or in a card, and a session without a desktop id publishes the page
- **THEN** the control keeps focus and is marked unavailable, pressing it opens nothing, and once focus leaves it is no longer drawn

#### Scenario: Deleted row (`deleted_row_keeps_focus_on_its_open_button`)
- **WHEN** a row's open button has focus and its page, the session's only one, is deleted
- **THEN** the button keeps focus and is marked unavailable, and pressing it opens nothing

### Requirement: Opening a Session Reports Failure
When opening fails the UI SHALL say "Not opened" with the error code, beside the header's control or in the row's or card's problem line, announced to assistive technology, until the next press. A press while one is on its way SHALL do nothing. The control SHALL keep focus throughout. Success SHALL show no message.

#### Scenario: Failure shown (`header_says_when_opening_fails`)
- **WHEN** the opener fails, and you then press again and it works
- **THEN** the header says "Not opened (open_failed)" after the first press and nothing after the second, and focus stays on the control

#### Scenario: Double press (`ignores_a_second_press_while_opening`)
- **WHEN** the control is pressed twice before the first reply
- **THEN** one request is sent

### Requirement: Open Control Fits and Is Accessible
The card footer SHALL hold the type, state, agent and three buttons without overflow or overlap at 19 rem and at the narrowest card a 320 px window shows, and the control SHALL pass the accessibility check in light and dark.

#### Scenario: Narrowest card (`narrowest_card_footer_fits_three_buttons`)
- **WHEN** a waiting page with the control is shown in a 19 rem card
- **THEN** no footer control overflows the card or overlaps another

#### Scenario: Axe and keyboard (`open_in_claude_is_accessible`)
- **WHEN** a page, the list and the cards show the control, in light and dark
- **THEN** axe finds nothing, and Tab reaches the control before Pin

### Requirement: Mock-Up Thumbnails on Cards
An option card (options, plan and draft questions, block `choice` and `multi` inputs) and a decisions-page ask card whose item has `images` SHALL show one frame, its cover or else its first, as a thumbnail under the card's heading line, scaled to fit its box with its shape kept, and, when there are several frames, how many. Items without `images` SHALL look as they do today, and cards SHALL keep their stacked layout.

#### Scenario: Thumbnails on every kind of card (`thumbnails_draw_on_options_asks_and_block_inputs`)
- **WHEN** an options page, a plan page, a decisions page and a blocks page with `choice` and `multi` inputs are opened, each with images on some items and no cover marked
- **THEN** each item with images shows its first frame drawn on a canvas, items without images show none, an item with three frames says so, and the cards are still one above the other

### Requirement: The Thumbnail Is the Enlarge Button
The thumbnail SHALL be a button named for the item ("Enlarge mock-up of <name>") and described by the `alt` of the frame it shows. Pressing it SHALL open the full-size view on that item and SHALL NOT pick the option.

#### Scenario: The thumbnail opens, not picks (`thumbnail_click_opens_the_view_without_picking`)
- **WHEN** you click an unpicked option's thumbnail, close the view, then click the same card's text
- **THEN** the first click opens the full-size view and leaves the option unpicked, and the second picks it

### Requirement: Changed Mock-Ups Mark Their Item
A new version that changes which pictures an item's `images` hold, or a frame's `alt` or `label`, SHALL mark that item changed, as any other change to the item does.

#### Scenario: Changed images mark the option (`changed_mockup_marks_its_option_changed`)
- **WHEN** a new version of an options page swaps one option's image for another and leaves the rest
- **THEN** that option's question carries the Changed mark and no other does

### Requirement: Image Blocks Drawn
A blocks page SHALL draw an `image` block as its first frame at the column's width (never wider than the image itself), with its `caption` as plain text under it, and a button per frame when there are several. The block's name SHALL be its `caption`, else its first frame's `alt`. The image SHALL be a button ("Enlarge mock-up of <name>") that opens the full-size view, headed by that name, with nothing to step to and no Pick This.

#### Scenario: Image block (`image_block_draws_with_caption_and_frames`)
- **WHEN** a blocks page with an image block of two labelled frames and a caption holding `<b>x</b>` is opened
- **THEN** the first frame draws, the caption shows `<b>x</b>` as text, the second frame's button shows the second frame, and the image, named "Enlarge mock-up of <b>x</b>", opens the full-size view headed `<b>x</b>` as text; a second image block with no caption takes its name from its first frame's `alt`

### Requirement: Full-Size Mock-Up View
The full-size view SHALL be a modal dialog opened only from the person's own click or key press. It SHALL show the item's name as its heading, the current frame scaled to fit the window (never above its own size), the frame's `alt` as a visible caption that names the image, a button per frame named by its `label` (pressed for the frame shown), and Close. Escape, Close and a click on the backdrop SHALL close it.

#### Scenario: Image fits the window (`full_size_view_fits_the_window`)
- **WHEN** a 4,000 by 1,000 image and a 200 by 100 image are opened in a 1,280 by 800 window
- **THEN** the first is drawn no wider than the dialog's content box with its shape kept, and the second at 200 by 100 CSS pixels

### Requirement: Stepping and Frames in the Full-Size View
When the item's question, ask list or block input has other items with images, the view SHALL show Previous and Next and the item's place ("2 of 3"). Left and Right SHALL step to the previous and next item that has images, in page order, without wrapping; keys 1 to 4 SHALL switch to that frame. Each step SHALL announce the item's name and place through a polite live region. On close, focus SHALL return to the thumbnail of the item shown last.

#### Scenario: Step and switch (`full_size_view_steps_options_and_switches_frames`)
- **WHEN** you open the second of three options with images (the first has two frames, a fourth option has none), press Left, press 2, press Right three times, then Escape
- **THEN** the view shows option two, then option one's first frame, then its second frame with that frame's button pressed and its `alt` as the caption, then option two, then option three, and stays on three (the option with no images is skipped), the view's polite live region reads the name and place of each item stepped to, and after Escape the view is closed with focus on option three's thumbnail

### Requirement: Agents Never Move the Full-Size View
Nothing an agent does SHALL open, close or step the view, or move focus. A new version while it is open SHALL leave it on the same item id, redrawn, when that item still has images; otherwise the view SHALL stay open, say the mock-up was removed in a new version, and offer only Close.

#### Scenario: A new version under the view (`full_size_view_follows_a_new_version`)
- **WHEN** the view is open on option `b`, the agent publishes a version that changes `b`'s image, and then one that removes `b`'s images
- **THEN** the view stays on `b` showing the new image, then says the mock-up was removed in a new version and offers only Close, and focus never moves until you close it

### Requirement: Pick This in the Full-Size View
When the item is an option whose control is enabled (not closed, not read-only while the agent works, not a preview), the view SHALL show Pick This. For a single pick it SHALL select the option, as clicking its card would; in a `multi` input it SHALL toggle the option within the input's limits. Its name SHALL stay Pick This, with `aria-pressed="true"` while the option is picked. The view SHALL stay open. With the control disabled, or for an ask or an image block, there SHALL be no Pick This.

#### Scenario: Pick from the view (`pick_this_selects_the_option_from_the_view`)
- **WHEN** on an open options page you open option two's view, press Pick This, step to option three, close the view, and send
- **THEN** after Pick This the button still reads Pick This with `aria-pressed="true"` and option two's radio is checked behind the dialog, option three's view offers Pick This unpressed, and the answer sent names option two

#### Scenario: Not while the page can't be answered (`pick_this_hidden_when_not_answerable`)
- **WHEN** the view is opened on a closed options page, on a page read-only while the agent works, on a decisions-page ask and on an image block
- **THEN** none of them shows Pick This, and stepping still works

### Requirement: Images Fetched With the API Header
The UI SHALL fetch an image's bytes from Page Image Route with the `X-Agent-Office: 1` header and same-origin credentials, decode them in the page and draw them on a canvas: a thumbnail decoded at its drawn size, the full-size view at the size it shows, sharp at the screen's pixel ratio. Bytes SHALL be fetched once per page view and kept in memory only, except as Replaced Images Are Let Go says, and decoded images SHALL be released when their view goes.

#### Scenario: One fetch per image (`each_image_is_fetched_once_per_page_view`)
- **WHEN** an options page whose three options share one image is opened and one of them is opened full size
- **THEN** the image's route is requested once, with the header

### Requirement: Replaced Images Are Let Go
When a new version of the page arrives, the UI SHALL let go of the bytes of every image that version doesn't use. An image a later version brings back SHALL be fetched again.

#### Scenario: A replaced image is let go (`replaced_image_is_let_go_and_fetched_again_if_it_returns`)
- **WHEN** the full-size view is open on an option's image, a new version drops that image, and the next version brings it back
- **THEN** the view says it was removed, then draws it again from a second fetch, and the image every version kept is fetched once

### Requirement: Decodes Run One at a Time
Every decode in a page view, for a thumbnail, an image block or the full-size view, SHALL run one at a time: the next SHALL start only after the current one has made its drawn bitmap and released the full-size one. A decode for the full-size view SHALL run next, ahead of any thumbnail decode still waiting.

#### Scenario: One decode at a time (`decodes_run_one_at_a_time`)
- **WHEN** three thumbnail decodes are queued against a stubbed `createImageBitmap` that resolves only when told, and then a full-size view decode is queued
- **THEN** the second full decode doesn't start until the first has resized and closed its full bitmap, and the view's decode runs right after the one running, before the two thumbnails still waiting

### Requirement: Missing or Failed Images
A 404 from Page Image Route SHALL draw "Mock-up no longer kept" with the `alt` as text, and the enlarge button disabled. Any other failure SHALL draw "Mock-up didn't load" with Try Again, which fetches once more. When a new version of the page arrives, an image that answered 404 SHALL be fetched again; one that failed another way SHALL wait for Try Again.

#### Scenario: Missing and failing images (`missing_or_failing_image_says_so`)
- **WHEN** an image's route answers 404 and another's answers 500 once and then 200
- **THEN** the first shows "Mock-up no longer kept" with its `alt` and a disabled enlarge button, and the second shows "Mock-up didn't load" until Try Again draws it

#### Scenario: A new version looks again (`missing_image_is_looked_for_again_on_a_new_version`)
- **WHEN** one image answers 404 and another 500, and then a new version uses both and their routes answer 200
- **THEN** the first is drawn with its enlarge button enabled, and the second still offers Try Again

### Requirement: Mock-Ups in Previews
Page cards, grid tiles and finder previews SHALL never fetch or decode an image: where a thumbnail or image block would be, they SHALL draw an image icon and the word "Mock-up", inert like the rest of the preview.

#### Scenario: Previews never load images (`previews_never_load_mockups`)
- **WHEN** an options page with images and a blocks page with an image block are shown in the page list, their page cards are opened, the Cards layout is shown and the finder previews each
- **THEN** each shows the image icon where the thumbnails or the image block would be, and no request is made to any image route

### Requirement: Mock-Up Interface Text Marked
These SHALL carry `data-ao-ui`, so a later comment anchor skips them: the thumbnail's hidden `alt` copy, the frame count, the frame buttons, Previous, Next, Pick This, Close, the place ("n of m"), the live region, the status texts "Mock-up no longer kept", "Mock-up didn't load" and "This mock-up was removed in a new version.", Try Again, and the preview's "Mock-up".

#### Scenario: Interface text marked (`mockup_interface_text_is_marked`)
- **WHEN** an options page is opened with one image drawn, one answering 404 and one failing, its full-size view is opened and stepped, the page is previewed in the finder, and a blocks page with a captioned image block is opened
- **THEN** every one of those elements present carries `data-ao-ui`, and the agent's `alt` shown as the view's caption and an image block's caption do not

### Requirement: Mock-Up Accessibility
Each drawn image SHALL be a canvas with `role="img"` named by its `alt`, except inside a thumbnail button, where the button carries the name and the `alt` describes it. Every control SHALL work from the keyboard with a visible focus mark, and axe SHALL find nothing serious or critical, in light and in dark.

#### Scenario: Axe over mock-ups (`a11y_mockups_light_and_dark`)
- **WHEN** an options page with thumbnails, a blocks page with an image block with a caption and one without, and the open full-size view with Pick This are checked in light and dark
- **THEN** axe reports no serious or critical violations

#### Scenario: Keyboard path (`mockup_view_works_from_keyboard`)
- **WHEN** you Tab to a thumbnail, press Enter, press Right, Tab to Pick This, press Space, then press Escape
- **THEN** the view opened, stepped, picked the option, closed with focus on the thumbnail of the option shown last, every focused control showed a focus mark, and each element of Mock-Up Interface Text Marked's list that the path reached carries `data-ao-ui`

### Requirement: The Top Bar Fits Narrow Windows

From 320 px wide up, the top bar SHALL fit the window: the document SHALL NOT be wider than the viewport. Below 45 rem each nav link SHALL show its icon only, the Waiting count SHALL stay, each link SHALL keep its accessible name, and a tooltip SHALL show its label on pointer rest or keyboard focus. Below 29 rem the brand SHALL show its mark only. At 49 rem and wider the bar SHALL show every word on one line.

#### Scenario: No sideways scroll at phone widths

- **WHEN** the page list or Waiting on You (as List or as Cards), a page view or Settings is open, with the live connection down, at 320, 375 or 414 px wide
- **THEN** the document's `scrollWidth` is at most its `clientWidth`, every nav link, the brand and the Reconnecting icon lie inside the window, the icon is visible, and the nav's links are named All Pages, Waiting on You (n) and Settings (`top_bar_fits_narrow_windows`)

#### Scenario: Icon-only links tell their label

- **WHEN** the window is 375 px wide and a nav link takes keyboard focus
- **THEN** its label shows in a tooltip, and the Waiting count is visible without one (`icon_only_nav_shows_its_label`)

#### Scenario: Wide windows keep the labels

- **WHEN** the window is 1,280 px wide, or 784 px wide with the live connection down
- **THEN** every nav link and the brand show their words on one line (`top_bar_keeps_its_labels_when_they_fit`)

#### Scenario: The bar gives way in order

- **WHEN** the live connection is down and the window narrows past 784, 720 and 464 px
- **THEN** the status turns into its icon first, then the nav's labels hide, then the brand's words (`top_bar_gives_way_in_order`)

#### Scenario: Accessible when narrow

- **WHEN** the page list is shown at 375 and 320 px, in light and dark, with the live connection down
- **THEN** axe finds nothing, and the focus ring inside the bar has at least 3:1 contrast (`narrow_top_bar_is_accessible`)

### Requirement: A Narrow Top Bar Keeps the Status

Below 49 rem the Reconnecting status SHALL show as an icon that takes keyboard focus and shows its words in a tooltip inside the window, while the words stay in a `role="status"` element for screen readers. At 49 rem and wider the status SHALL show its words and take no focus.

#### Scenario: Reconnecting at 320 px

- **WHEN** the live connection is down and the window is 320 px wide
- **THEN** the status icon is inside the window and visible, the status element reads "Reconnecting…", and focusing or resting on the icon shows the words in a tooltip that lies inside the window, with no sideways scroll (`narrow_top_bar_keeps_the_status`)

### Requirement: The Page Header Stacks in Narrow Windows

Below 40 rem wide, a page's header SHALL put the title on its own line, with Message and Delete under it at the right, so the title wraps between words. At 40 rem and wider, the title, Message and Delete SHALL share one row.

#### Scenario: A short title doesn't break mid-word

- **WHEN** a page titled "Comment Popover Check" is open at 375 px wide
- **THEN** the title is the full width of the column, no word in it is split across lines, and Message and Delete sit below it at the right (`page_header_stacks_in_narrow_windows`)

### Requirement: The Page List Fits Narrow Windows

Below 48 rem wide, each row of the page list and Waiting on You SHALL stack with no field dropped: type icon and title with age and state at the right, then agent, repo and buttons. A title SHALL take up to two lines, then an ellipsis, and a failed action's message SHALL sit under it. Tooltips SHALL lie inside the window. The heading row SHALL be hidden from sight but still name the columns, and loading rows SHALL take the same shape.

#### Scenario: Titles can be read on a phone

- **WHEN** pages with short and long titles are listed at 320 and 375 px wide
- **THEN** a short title shows whole, a long one takes two lines and ends in an ellipsis, the repo `agent-office` shows whole, no fields overlap, each tooltip lies inside the window, and the table still has its five column names (`list_rows_stack_in_narrow_windows`)

#### Scenario: A failed action keeps the title

- **WHEN** opening a page's session fails from its row at 320 px wide
- **THEN** "Not opened" with its code shows under the title, which keeps its width (`list_rows_stack_in_narrow_windows`)

#### Scenario: One line from 48 rem

- **WHEN** the window is 768 px wide or wider
- **THEN** each row is one line under a visible heading row (`list_rows_stack_in_narrow_windows`)

### Requirement: Cards Fit Narrow Windows

A card SHALL never be wider than the column, and down to a 320 px window its footer SHALL fit inside it with each field in a fixed position.

#### Scenario: A card on the narrowest window

- **WHEN** a waiting page with the open control, a closed page and an open one are shown as cards at 320 px wide
- **THEN** each card is as wide as the column, no footer control passes its padding or overlaps another, and each field starts at the same offset on all three (`narrowest_window_card_footer_fits`)

### Requirement: Comment on Any Page
On every page type a finished selection in the agent's text of an item SHALL offer the comment control, and send a comment whose anchor names the item, the part, the offsets in the part's text and the quote. The items and parts are the service's (answers, "Comment Items and Parts"). A selection across parts SHALL be cut to its first part. Labels, tags, counters, controls, the page's title, the status line, Work Status rows, agent replies, pictures and your own text SHALL offer nothing.

#### Scenario: Every type (`comment_on_selected_words_on_every_page_type`)
- **WHEN** you select words in an option's con, a decision's risk, a plan section's body, a draft's text, a block's table cell, a checks step's detail and a report's summary, one of them by a triple-click, and comment on each
- **THEN** `take` prints each comment with its item, part and quote, and the words are highlighted

#### Scenario: The same items as the service (`items_match_the_shared_cases`)
- **WHEN** the Vitest test lists the items of every page in `comment_items.json`
- **THEN** each has the fixture's items, names and parts, and no others

#### Scenario: Across two parts (`selection_across_parts_is_cut_to_the_first`)
- **WHEN** you drag from an option's summary into its cons
- **THEN** the control shows at the end of the summary's text, and the comment quotes the summary alone

#### Scenario: Text that isn't the agent's (`unmarked_text_offers_no_comment`)
- **WHEN** you select the "Pros" label, a Submitted tag, a draft's counter, a row's Pick labels, a note you typed and the status line
- **THEN** no control is offered for any

### Requirement: Item Icons
Every item SHALL carry one icon button inside its top right corner, named "Comment on" with the item's name, with a tooltip. It SHALL show while the pointer is over the item, and no item inside it, or focus is on it, and always where the main pointer can't hover. Showing it SHALL move nothing. No words, link or highlight SHALL ever lie under it. Pressing it SHALL open the compose box under it with the item's name as the quote, and send an anchor with no part.

#### Scenario: Hover shows the innermost (`item_icons_show_for_the_innermost_item`)
- **WHEN** the pointer rests on a question's title, then on one of its options, then leaves
- **THEN** the question's icon shows, then only that option's, then none, and no element of the form moves

#### Scenario: Whole item (`comment_on_a_whole_item`)
- **WHEN** you press Comment on an option, type and press Enter
- **THEN** `take` prints a comment whose anchor names the option, quotes its name and has no part or offsets, and focus is back on the icon

#### Scenario: Touch (`item_icons_always_show_on_touch`)
- **WHEN** an options page is open in a window whose main pointer can't hover
- **THEN** every item's icon shows, at least 40 px square

#### Scenario: Nothing under them (`nothing_lies_under_the_item_icons`)
- **WHEN** at 1280, 600, 375 and 320 px, with a mouse and on touch, you click a link, and then a highlighted word, that ends the first line of a summary and of a text block, and a highlighted table header
- **THEN** each link opens, each highlight pins its thread, and no compose box opens

#### Scenario: One button (`one_comment_button_from_both_places`)
- **WHEN** you comment from a selection and from an item's icon
- **THEN** each place offers Comment and no Ask, the status says "Comment sent", and `take` prints both with no `ask`

### Requirement: Commenting Never Picks
Pressing an item's icon, or within 6 px of it, and clicking highlighted words SHALL never change a pick, words in an option's label included. Every other click on an option card SHALL pick it as before. A comment SHALL never stage, clear or submit anything, unlock a form or change Waiting on You, and icons and selections SHALL work on a read-only form and a closed page.

#### Scenario: Icons and the card (`item_icons_never_pick_the_option`)
- **WHEN** you press an option's Comment icon, then click 4 px beside it, then click the card's summary
- **THEN** the first opens the box and picks nothing, the second picks nothing, and the third picks the option

#### Scenario: Highlighted words (`clicking_a_highlight_in_an_option_never_picks`)
- **WHEN** an option's name and a word of its summary are commented on, and you click each, then the word beside it
- **THEN** each highlight's card is pinned with nothing picked, a double-click on the name picks nothing, and the last click picks the option

#### Scenario: A drag in a label (`selecting_words_in_a_label_never_picks`)
- **WHEN** you drag across an option's name and let go
- **THEN** the control shows and nothing is picked

#### Scenario: Locked and closed (`comments_work_on_locked_and_closed_pages`)
- **WHEN** you submit an options page and comment while it is read-only, and the agent then closes it and you comment again
- **THEN** both comments are sent, and the form's picks, tags and lock are unchanged

### Requirement: Comments Carry Across Versions
A comment from another version SHALL sit on the version shown when its item and part are there and its quote is at its offsets, or exactly once in that part, within one cell or row; a whole-item comment while its item is there; a report comment likewise over the report. Its card SHALL say "Made on version N". A plan section matches by heading (by index among equals); a block without an id by position and type, and as a whole by name too. Live text SHALL follow this on its own version too.

#### Scenario: Its words are still there (`comment_carries_to_a_version_that_keeps_its_words`)
- **WHEN** an option's con and its name are commented on, and the agent publishes a version that rewrites the option's summary and moves the option last
- **THEN** both comments show on their words in the new version, and each card says "Made on version 1"

#### Scenario: Found twice (`comment_with_an_ambiguous_quote_is_outdated`)
- **WHEN** a commented word is no longer at its offsets and is in its part twice in the new version
- **THEN** the comment is Outdated, and neither word is highlighted

#### Scenario: Across two cells (`carried_quote_never_joins_two_cells`)
- **WHEN** "12" was quoted from a table cell, and the next version has "1" and "2" in neighbouring cells and no "12"
- **THEN** the comment is Outdated; with a cell holding "12", wherever it now is, it is on that cell

#### Scenario: A block without an id (`whole_block_by_position_keeps_only_its_own_name`)
- **WHEN** a whole block without an id is commented on, and in the next version another block of its type has its position
- **THEN** the comment is Outdated, and stays placed when the block there has the name it quotes

#### Scenario: A report edited elsewhere (`report_comment_carries_past_an_edit`)
- **WHEN** a report's second paragraph is commented on and version 2 rewrites the first
- **THEN** the comment is highlighted on its paragraph

#### Scenario: Live text (`step_comment_is_outdated_when_the_step_is_rewritten`)
- **WHEN** a checks step's detail is commented on and a state patch rewrites it
- **THEN** without a reload the highlight goes and the comment is Outdated on that step

### Requirement: Outdated Comments
A comment that no longer sits on the version shown SHALL be Outdated, never highlighted, and listed with its old quote. While its item is drawn, the item's marker SHALL stand for it. If the item exists but isn't drawn, because a condition hides it or a draft shows your own text, the comment SHALL say "Not shown now" instead, and be back in place when the text is.

#### Scenario: On its item (`outdated_comment_marks_its_item`)
- **WHEN** a commented con is rewritten in version 2
- **THEN** the option carries one dashed marker, its card shows the old quote and "Made on version 1", and the list row says "Outdated"

#### Scenario: Item gone (`comment_on_a_removed_item_is_listed_only`)
- **WHEN** version 2 drops a commented option
- **THEN** no marker is drawn, and the list row says "Outdated"

#### Scenario: Hidden, not outdated (`hidden_item_comment_is_not_outdated`)
- **WHEN** a commented block is hidden by its condition, and then shown again
- **THEN** its row says "Not shown now", and then the highlight is back

### Requirement: Item Markers
An item with comments that have no highlight (on the whole item, or Outdated) SHALL carry one marker beside its icon, on its top edge or, in an item with no head, on its first line, drawn in the comment layer: a button named with the item, the count and the state, with the count shown from two up, and dashed when all of them are Outdated. Pressing it SHALL pin the first thread, whose card SHALL offer Previous and Next through the rest.

#### Scenario: Several on one item (`item_marker_steps_through_its_threads`)
- **WHEN** an option has a whole-item comment and an Outdated one, and you press its marker, then Next
- **THEN** one marker shows 2 and isn't dashed, the first thread is pinned, then the second, with focus in the card

### Requirement: Item Icons From the Keyboard
A question's or option input's icon and its options' icons SHALL share one Tab stop: Up and Down move between the question and its options, Home and End to the ends. Any other item's icon SHALL be one Tab stop. Closing a box opened from an icon SHALL return focus to it, except by a click outside. Focus on an icon SHALL follow its item, without scrolling, when the page changes. While the comment control shows and focus is in no control or box, Tab SHALL go to the control.

#### Scenario: One stop per question (`item_icons_take_one_tab_stop_per_question`)
- **WHEN** a page has two questions of three options, and you Tab through it, using the arrows in the first question's icons
- **THEN** each question's icons take one Tab stop, the arrows reach all four of the first question's buttons, and no radio changes

#### Scenario: Comment without a mouse (`whole_item_comment_works_from_keyboard`)
- **WHEN** you Tab to a question's icons, press Down to an option, press Enter, type and press Enter
- **THEN** the comment is sent on that option and focus is on its Comment icon

#### Scenario: A box whose item moved (`closing_a_box_finds_its_item_where_it_moved`)
- **WHEN** you open a box from a plan section's icon, a version puts a new section before it, and you press Escape; and the same with a block that has no id
- **THEN** focus is on the same icon of the item you opened it from, not of the one in its old place

#### Scenario: An item that moves (`focus_on_an_icon_stays_with_its_item`)
- **WHEN** focus is on an icon of a checks step, an option or a plan section, and a state patch or a version moves the item, then a version drops the option, and then its question
- **THEN** focus stays on the item's same icon with no scroll, then goes to the question's, and then to the page's heading

#### Scenario: From a selection in a form (`tab_from_a_form_selection_reaches_comment`)
- **WHEN** you select words in the first option of a page and press Tab
- **THEN** focus is on Comment, not on the next radio

### Requirement: Ask Pill
While your Ask on the page awaits the agent, the pill SHALL say "Waiting for the agent's answer", or "Waiting for N answers". Then it SHALL say "The agent answered", or "The agent answered in N threads", with Show (none while a compose box holds the sheet), until the answer is in sight in its card or Show is pressed; its list row doesn't count. Unseen replies SHALL come before waiting. Hide SHALL put it away in this tab until you ask again or a reply comes. No toast or notification SHALL come.

#### Scenario: From Ask to answer (`ask_pill_waits_then_shows_the_answer`)
- **WHEN** your Ask about an option is on the page, you keep typing in a note, and the agent replies
- **THEN** the pill waits, then says the agent answered without moving focus, caret or scroll, and Show pins the thread and clears it

#### Scenario: Which words (`ask_pill_states`)
- **WHEN** the pill is worked out for one awaiting Ask, two, an awaiting plain comment, one answered Ask with another awaiting, an answered Ask with a replied message, and a set-aside Ask
- **THEN** it says waiting, waiting for 2, nothing, answered, "The agent replied in 2 threads", and nothing

#### Scenario: Hide (`ask_pill_hides_until_something_new`)
- **WHEN** you press Hide while waiting, reload, press Hide again, and the agent replies
- **THEN** the pill goes, is back after the reload, goes again, and comes back with the answer

### Requirement: Drafts Open as Text
An editable draft SHALL be shown as text, drawn as Markdown where it is Markdown, with Edit Text, which opens the text box with focus in it, and Show Text (Show Rendered for Markdown) to go back. It SHALL show the current text, your edit included, and open in the box only when the form isn't read-only and holds an edit you haven't sent. While the text shown is your edit rather than the agent's, it SHALL offer no comment on its words.

#### Scenario: Text first (`draft_opens_as_text_with_edit_text`)
- **WHEN** you open a plain draft, press Edit Text, change a word, and reload
- **THEN** the draft opens as text, the box takes focus with the text in it, and after the reload the box is open with your change; a version published while that box has focus leaves it open with focus; and once submitted and reloaded, your text is shown as text

#### Scenario: Your words aren't the agent's (`edited_draft_text_offers_no_comment`)
- **WHEN** you edit a draft, press Show Text and select words in it
- **THEN** no control is offered, while the draft's own icon still is

### Requirement: Comments Stay Out of Previews
A preview SHALL draw no item icon, marker, highlight or comment control, and mark no item, whatever page type it shows.

#### Scenario: Preview of a commented page (`preview_draws_no_comment_controls`)
- **WHEN** the finder previews an options page that has comments, over an open page with a highlight
- **THEN** the preview has no `[data-ao-item]`, icon or marker, and the open page's highlights are unchanged

### Requirement: Comments on Paper
On paper the page SHALL show no item icon, comment control, compose box, thread card, bottom sheet or pill.

#### Scenario: Ways to start one (`comment_controls_do_not_print`)
- **WHEN** the comment control and an item's icon show, and the page is printed
- **THEN** neither is on paper

#### Scenario: Open over the page (`open_comment_surfaces_do_not_print`)
- **WHEN** a thread card, and then a compose box, is open, beside its text and in the bottom sheet at 375 px, and the page is printed
- **THEN** none of them is on paper, and each is still open after

### Requirement: Comments on Item Pages Are Accessible
The end-to-end suite SHALL check an options page and a block page with an item's icon focused, the compose box open for an item, an item marker, an Outdated one, a pinned card and the waiting and answered pill, and at 375 px the bottom sheet and the icons on touch, with axe in light and in dark, and fail on any serious or critical finding.

#### Scenario: Axe (`a11y_item_comments_light_and_dark`)
- **WHEN** each of those states is checked in light and in dark
- **THEN** axe reports no serious or critical violations

### Requirement: Reply in the Thread Card at Once
Once a comment you made is stored, its card SHALL offer Reply, which opens in the card a text box named "Reply" with the counter, the hint, Cancel and Send, focused, its keys as in the compose box. Sending SHALL hand a person-made message whose `data.thread` is the comment's id to the outbox, for the version shown. Cancel and Escape SHALL close the reply box, keep the card and return focus to Reply. Until then, and on a comment an agent made, the card SHALL show the state and no Reply.

#### Scenario: Reply from the card (`reply_from_the_thread_card_reaches_the_agent`)
- **WHEN** the agent has replied to your comment, you pin its card, press Reply, type and press Enter
- **THEN** the reply-back shows in the card with its state, not in the message list, and `take` prints a person-made message whose `data.thread` is the comment's id

#### Scenario: Reply at once (`thread_card_offers_reply_before_the_agent_replies`)
- **WHEN** you open the card of a comment whose send is held back, then let it through, press Reply and send a line before the agent has taken anything
- **THEN** the card has no Reply and then has one, and `take` prints the comment and then the message naming it as `thread`

#### Scenario: An agent's comment (`no_reply_on_an_agents_comment`)
- **WHEN** the card of a stored comment that an agent made is open
- **THEN** it has no Reply

### Requirement: Comments List Notes and Show
The index row of a comment made on another version SHALL say "Made on version N", and one that sits nowhere on the version shown SHALL say "Outdated" or "Not shown now" ("Outdated Comments"), beside its state. Show SHALL open a folded group its item is in, and code or a diff file closed over its words; for a comment with neither highlight nor marker it SHALL pin the thread beside the row at 56 rem and wider, else in the sheet. No row SHALL say "Outdated" before the page is drawn.

#### Scenario: Listed, not highlighted (`older_version_comment_is_listed_not_highlighted`)
- **WHEN** you comment on version 1 of a report and the agent publishes version 2 without the quoted text, and you press Show on its row
- **THEN** no highlight is painted for it, its row says "Made on version 1" and "Outdated", and its card opens pinned beside the row with its thread

#### Scenario: Not before the report is drawn (`index_says_outdated_only_once_the_page_is_drawn`)
- **WHEN** a report with code and a comment on its text is opened while its colours are held back, and then let through
- **THEN** no row says "Outdated" at any time, and once drawn the comment's row has no note

#### Scenario: Show in a folded group (`index_show_unfolds_the_group_of_a_comment`)
- **WHEN** a comment sits on text in a block page's folded group and you press Show on its row
- **THEN** the group opens, the words are in view and highlighted, and the card is pinned

#### Scenario: Show on closed code (`show_opens_closed_code_over_its_comment`)
- **WHEN** an Ask sits on a folded line of code and one in a collapsed diff file, both closed by hand, another comment is drawn, and you press Show on each row and then on the pill once it is answered
- **THEN** the code and the file stay closed until Show, which opens the one its comment is in, and the highlight and the card are both in the window

### Requirement: Idle, Not Listening
An idle session that has not been listening (`not_listening_since_ms`) for more than 10 seconds SHALL show an unplugged icon in the dot's place: in the header with the words "Idle, not listening", and alone in rows and cards, with the name and tooltip "Agent idle, not listening" (an undelivered answer changes these words). The 10 seconds SHALL count from the later of that time and `last_hook_ms`, and end by the shared timer. A working or unattended session SHALL never show it.

#### Scenario: Nothing listening (`idle_session_without_a_wait_shows_unplugged`)
- **WHEN** an idle session has had no wait for 11 seconds, and its page, not closed, is open in one tab and listed in another as a row and as a card
- **THEN** the header shows the unplugged icon and "Idle, not listening", the row and the card show the icon named "Agent idle, not listening" with that tooltip, and the page card says "Idle, not listening"

#### Scenario: Follows the wait (`indicator_follows_the_wait_live`)
- **WHEN** a page reads "Idle, not listening", a wait for its session connects, and that wait then ends
- **THEN** without a reload it reads "Idle" as soon as the wait connects, still reads "Idle" 5 seconds after it ends, and reads "Idle, not listening" 11 seconds after

#### Scenario: Working and unattended sessions (`only_an_idle_session_reads_not_listening`)
- **WHEN** a session with no wait for an hour is shown with a busy turn, then with an open run, then with neither and its last hook an hour ago
- **THEN** it reads Working, Running Unattended, and Idle, Not Listening

#### Scenario: The end of a turn (`ten_seconds_count_from_the_last_hook_too`)
- **WHEN** a session whose last wait ended 20 minutes ago ends its turn, with no wait connected
- **THEN** it reads Idle for 10 seconds after that last hook and then Idle, Not Listening

#### Scenario: Service restart (`restart_with_a_wait_running_stays_idle`)
- **WHEN** the service restarts while `agent-office wait` runs for an idle session whose page is open
- **THEN** once `wait` has reconnected the page reads "Idle", and still does 11 seconds later

#### Scenario: A session the service wakes (`session_the_service_wakes_reads_idle_while_open`)
- **WHEN** the page of an idle Codex session with no wait is opened while the session is open, and again 11 seconds after it closed
- **THEN** it reads "Idle", and then "Idle, not listening"

### Requirement: Undelivered Answers Add a Warning
Where a session shows as not listening and the page holds an answer, message or comment not yet delivered to it, the icon SHALL carry a yellow warning triangle on its corner, with the words "Not listening, answer not delivered" in the header and page card, and the name and tooltip "Agent not listening, answer not delivered" in rows and cards. The icon SHALL sit at the same point with and without the warning. A working or unattended session SHALL never show the warning.

#### Scenario: An answer gets stuck and is delivered (`undelivered_answer_adds_a_warning`)
- **WHEN** an idle session with no wait for 11 seconds owns two open pages, the owner answers one, and the session then takes the answer
- **THEN** without a reload that page's row, card, page card and header show the icon with the warning and its words until the answer is taken, the other page's never do, and both rows' icons sit at the same horizontal place throughout

#### Scenario: Only a session that isn't listening (`page_indicator_changes_only_not_listening`)
- **WHEN** each state of a session is shown for a page with and without an undelivered answer, closed and not
- **THEN** only not listening changes: to the warning with an undelivered answer, else to idle in the lists for a closed page

### Requirement: Closed Pages Keep the Dot in Lists
As the one exception to "Agent Indicator", in the row and the card of a closed page with nothing undelivered a session that isn't listening SHALL show the plain idle dot, named "Agent idle". The closed page's header and page card SHALL still say "Idle, not listening", and Working and Running Unattended SHALL show as for any page.

#### Scenario: Closed pages and an open one (`closed_pages_keep_the_dot_in_lists`)
- **WHEN** an idle session with no wait for 11 seconds owns an open page, a closed one and a closed one with an undelivered message, and the list, the cards, the first closed page's page card and that page itself are viewed
- **THEN** the open page's row and card show the unplugged icon, the first closed page's show the dot named "Agent idle" while its page card and header say "Idle, not listening", and the second closed page's row and card show the icon with the warning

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

### Requirement: How Long Earlier Edits Last
Earlier edits SHALL be kept in local storage under `ao:earlier:<page id>` with the page's creation time, and loaded only when it matches. A saved Submit SHALL remove those that were on offer when it was pressed; one set aside while that answer was on its way, or only on offer in another tab, SHALL stay. A reply for a deleted page SHALL leave the edits of a page published under its id since. All SHALL be removed when the page is closed or gone. Change Answer SHALL remove none.

#### Scenario: Submit (`submit_clears_the_earlier_edits_it_showed`)
- **WHEN** you submit with an earlier edit on offer
- **THEN** once the answer is saved the tabs are gone, local storage holds no earlier edit, and neither a reload nor Change Answer brings it back

#### Scenario: Rewritten before the reply (`sent_edit_rewritten_before_the_reply_is_listed`)
- **WHEN** you submit an edit with an earlier one on offer, the service saves it, and the agent rewrites the draft before the reply arrives
- **THEN** once the reply is in, the edit you sent is listed and the earlier one is not

#### Scenario: Reload while sending (`reload_mid_send_clears_earlier_edits`, `reload_after_the_rewrite_clears_earlier_edits`)
- **WHEN** you submit with an earlier edit on offer, and reload after the service saved the answer but before its reply came
- **THEN** no earlier edit is listed or stored, and the same when the agent rewrote the draft before the reload, drawn or not

#### Scenario: Submit in another tab (`submit_in_another_tab_keeps_this_tabs_earlier_edits`)
- **WHEN** one tab lists an earlier edit, and you submit the page in another tab that doesn't list it
- **THEN** the first tab still lists it, and does after a reload

#### Scenario: Closed or deleted page (`closed_page_drops_earlier_edits`, `deleted_page_drops_earlier_edits`)
- **WHEN** the agent closes or deletes the page, or you delete it, while an earlier edit is on offer
- **THEN** the tabs are gone and local storage holds no earlier edit

### Requirement: Earlier Edits Tab
A draft with earlier edits SHALL show two tabs, Draft and Earlier Edits with their number, and open on Draft; a draft with none SHALL show none. While there are earlier edits, only you and Restore SHALL change which tab is open. Earlier Edits SHALL list them newest version first, each by "Your edit to version N" and its first line, with its text and, on an editable draft, Restore once opened. On a read-only form Restore SHALL be disabled (`reload_mid_send_clears_earlier_edits`).

#### Scenario: The tab (`earlier_edits_open_in_a_tab`, `earlier_edits_tab_from_the_keyboard`)
- **WHEN** you open Earlier Edits, by pointer or with the arrow keys, open an edit, and a new version arrives
- **THEN** the tab and the edit you opened stay open

### Requirement: No Verdict Behind the List
The draft's text, its verdict and its note SHALL be on the Draft tab only, so a text the list hides can't be approved.

#### Scenario: Rewritten behind the list (`earlier_edits_open_in_a_tab`)
- **WHEN** the agent rewrites a draft while its Earlier Edits tab is open
- **THEN** no verdict can be picked until you go back to Draft, which shows the new text

### Requirement: Focus Stays With the Draft
When the tabs go, or Restore is pressed, focus that was among them SHALL go to the draft's text box, or to Edit Text when the box isn't open, without scrolling.

#### Scenario: Closed while reading the list (`closed_page_drops_earlier_edits`)
- **WHEN** focus is on an earlier edit and the agent closes the page
- **THEN** focus is on that draft's Edit Text

### Requirement: Restore Swaps the Texts
Restore SHALL put the earlier edit in the draft as an edit of the current agent text, take it off the list and go to the Draft tab. Text of yours that it replaces SHALL become an earlier edit.

#### Scenario: Restore over new typing (`restore_keeps_what_you_typed_since`)
- **WHEN** you type a second edit and restore the first
- **THEN** the draft holds the first, and the second is listed

### Requirement: Edited Tag on a Draft
While a draft's text is your edit rather than the agent's text, its card SHALL show an outlined tag reading "Edited" right after its target tag, whether the draft is shown as text or in its box or its Earlier Edits tab is open, and whether or not the edit was sent. A draft whose text is the agent's SHALL show none, earlier edits or not.

#### Scenario: Edit, reset and restore (`edited_tag_shows_while_the_text_is_yours`)
- **WHEN** you type in a draft, show it as text, reload, and reset it to the agent's text; then edit it again, the agent rewrites it, you type once more, open Earlier Edits, restore the edit, and submit
- **THEN** the tag is there from the first key, through the reload, until the reset; it goes with the rewrite, is back beside the Changed mark while you type, with the list open and on the restore, and stays on the read-only form

### Requirement: Asks Already Made
A comment stored with `ask: true` SHALL carry an Ask tag in its card and its row in the list, whichever build made it. The page SHALL offer no way to make a new one.

#### Scenario: From before (`earlier_asks_keep_their_tag_and_pill`)
- **WHEN** a page holds an Ask that a tab from before this change sent
- **THEN** its card and its row show the Ask tag, and the pill waits for its answer

### Requirement: A Thread's Top Line Stays in View
While a thread scrolls inside its card or the bottom sheet, its top line SHALL stay at the top, over the entries: "On" and the quote, Previous and Next, and the pin or close button. In a hover card with several threads, each line SHALL stay while its own thread shows. A whole quote SHALL scroll inside past 160 px, sooner in a short window. A control focused in the card SHALL be clear of the line, and an answer SHALL count as in sight only by what shows below it.

#### Scenario: A long thread (`long_thread_keeps_its_top_line_in_view`)
- **WHEN** a thread longer than its card is scrolled to its end, docked and then in the sheet at 375 px, and its long quote is then shown whole
- **THEN** each time the quote and the close button are in view, no entry shows beside, above or through them, and pressing the button closes the thread

#### Scenario: Focus under it (`focus_in_a_long_thread_stays_clear_of_its_top_line`)
- **WHEN** a long thread with links in its replies is scrolled to its end, with its quote cut and then whole, and you press Shift+Tab until focus leaves the entries
- **THEN** every link that takes focus shows whole below the line

#### Scenario: A long answer (`long_answer_under_a_whole_quote_counts_as_read`)
- **WHEN** in a 600 px high window an Ask with a long quote, shown whole, has an answer longer than its card, and you scroll into the answer
- **THEN** the pill goes

#### Scenario: A sliver of one (`sliver_of_an_answer_in_a_hover_card_stays_unread`)
- **WHEN** a hover card opens on two answered Asks, and only the first lines of the second's long answer show at its foot
- **THEN** the pill stays until you scroll into that answer

#### Scenario: A short window (`whole_quote_leaves_room_in_a_short_window`)
- **WHEN** a long quote is shown whole in windows 1,280 by 340 px and 320 by 256 px
- **THEN** at least a third of the card or sheet is left below it

#### Scenario: Two threads (`hover_card_keeps_each_threads_line`)
- **WHEN** a hover card lists two long threads, and you scroll to the middle of each
- **THEN** that thread's quote and pin button are at the card's top, and the pin pins that thread

### Requirement: A Click Outside Closes a Thread
A primary click or tap that begins and ends outside the comment surfaces, moving at most 4 px, SHALL close the pinned card, docked or in the sheet, and SHALL still do what it does on the page. It SHALL move no focus. A drag, a Shift-click, a press that began in a comment surface, a press from the keyboard, and one on the reply pill or in a dialog, or a popover other than the top bar's, SHALL NOT count, and a click on a highlight SHALL do only what highlights do.

#### Scenario: Outside (`click_outside_closes_a_pinned_thread`)
- **WHEN** a thread is pinned with a half-written reply, and you click an option beside it, then pin it again and click the page's margin, then pin it again and click a toast
- **THEN** each time the card closes, the option is picked by the first click, focus isn't on the marker, and pinned again the card holds the reply

#### Scenario: Not a click (`click_outside_keeps_what_is_not_a_click`)
- **WHEN** a thread is pinned and you drag over words beside it, drag from inside the card to the page, press a button on the page with Enter, and open and close the finder with a click in it
- **THEN** the card is still open after each

#### Scenario: What the click opens (`click_outside_leaves_what_it_opens`)
- **WHEN** a thread is pinned and you press an item's icon, then with a thread pinned press another's Show in the list, then the same one's Show, then click another's highlight
- **THEN** the first closes the thread and leaves its new box open, and each of the others leaves the thread it names pinned

#### Scenario: The sheet (`click_outside_closes_the_sheet`)
- **WHEN** in a 375 px wide touch window a thread is open in the sheet and you tap the page above it
- **THEN** the sheet closes

### Requirement: A Click Outside Closes a Blank Box
While its text is blank, an open compose box SHALL close on any click that counts in "A Click Outside Closes a Thread", on a highlight too, moving no focus. With text in it, it SHALL stay.

#### Scenario: The box you write in (`click_outside_keeps_a_box_with_text`)
- **WHEN** you open a compose box and click the page's margin, then open it again, type, and click there
- **THEN** the first box closes, with focus not on the icon, and the second stays with its text

#### Scenario: A blank box and a highlight (`blank_box_gives_way_to_a_highlight`)
- **WHEN** a blank compose box is open and you click a highlight in a 1,280 px wide window, and tap one in a 375 px wide touch window
- **THEN** each time the box closes and the highlight's thread is pinned

#### Scenario: The page moves as it closes (`blank_box_tap_on_a_highlight_never_picks`)
- **WHEN** in a 430 px wide touch window a blank box is open, the page is scrolled to its end, and you tap highlighted words in an option
- **THEN** the page scrolls back as the sheet goes, the words' thread is pinned and nothing is picked

### Requirement: Thread Card Width
A hover card and a docked pinned card SHALL be 26 rem wide, 44 rem in a window of 90 rem or wider and 52 rem from 120 rem, and never wider than the window.

#### Scenario: Wider in a wide window (`thread_card_widens_with_the_window`)
- **WHEN** a thread's hover card shows and is then pinned in windows 1,000, 1,440 and 1,920 px wide
- **THEN** both cards are 416, 704 and 832 px wide

### Requirement: A Sent Comment Shows Its Thread
Sending a comment SHALL close its box and pin its thread at once, docked or in the sheet as "Pinned Thread Card" says. The card SHALL stay through the comment being stored, its reply and new versions, and close as any pinned card does. With no highlight or marker to hang from, it SHALL open where the box was and keep that place on resize. Docked, it SHALL take no focus. A refused comment's card SHALL stay, with Not Sent and Dismiss. Enter held down to send SHALL open no other box.

#### Scenario: The reply arrives in it (`sending_a_comment_shows_its_thread`)
- **WHEN** you select a sentence, send a comment on it with the mouse, and the agent takes it and replies
- **THEN** the thread is pinned as soon as the comment is sent, stays open as it goes from Not Delivered to Taken, and shows the reply with nothing pressed; a click on the page then closes it

#### Scenario: A whole item (`first_whole_item_comment_shows_its_thread`)
- **WHEN** you send a page's first comment from an option's icon, with the keyboard
- **THEN** its thread is pinned beside the option, over neither its marker nor its icon, and focus is on the icon

#### Scenario: Enter held down (`held_enter_opens_no_second_box`)
- **WHEN** you send a comment from an option's icon and keep Enter held down
- **THEN** its thread is open, focus is on the icon and no compose box opens, until you press Enter again

#### Scenario: Enter held down in a reply (`held_enter_opens_no_second_reply_box`)
- **WHEN** you send a reply from a card's reply box and keep Enter held down
- **THEN** the reply is sent once, focus is on Reply and no reply box opens, until you press Enter again; held inside the box, Space and Shift with Enter write as before

#### Scenario: Enter held down on Close (`held_enter_on_close_keeps_the_thread_closed`)
- **WHEN** you press Enter on an open thread's close button and keep it held down
- **THEN** the thread is closed, focus is on its marker and the thread stays closed, until you press Enter again

#### Scenario: Its words gone (`sent_thread_opens_where_the_box_was_when_its_words_go`)
- **WHEN** the agent publishes a version without the quote while you type, and you then send
- **THEN** the thread opens within the window where the box was, nothing scrolls, and it is still in the window after a resize

#### Scenario: Refused (`refused_comment_keeps_its_thread_open`)
- **WHEN** a comment you send is refused, in windows 1280 and 375 px wide, and you press Dismiss
- **THEN** its card stays open and says Not Sent until then, and afterwards it is gone, focus is on the message box and nothing scrolled

#### Scenario: In the sheet (`narrow_send_shows_the_thread_in_the_sheet`)
- **WHEN** you send a comment in windows 800 and 375 px wide
- **THEN** its thread is in the bottom sheet with focus in it, and closing it puts focus on the comment's marker

#### Scenario: Another straight after (`second_comment_replaces_the_sent_thread`)
- **WHEN** with a sent thread open you drag over other words, press Comment and send
- **THEN** the second thread is open in place of the first

### Requirement: A Sent Thread Fits the Window
A docked card opened by Send SHALL be wholly inside the window below the top bar, and stay so on a resize unless scrolled out of sight. With its usual top above that, it SHALL be held by its top; with under 60% of the window's height below that top, by its bottom edge, a reply growing it upward. Neither it nor its growth SHALL cover its words that show, its marker or its item's icon: it SHALL go above or below them, where there is more room, no taller than that, unless both have under 96 px.

#### Scenario: Near the bottom (`sent_thread_near_the_bottom_opens_inside_the_window`)
- **WHEN** you comment on words at the bottom edge of a 1280 px wide window, and the agent sends a reply of several lines; and again on words halfway down it
- **THEN** before and after the reply the whole card, the reply included, is inside the window and covers none of the words, and nothing scrolled

#### Scenario: Words scrolled away (`sent_thread_opens_inside_the_window_when_its_words_scrolled_away`)
- **WHEN** you select words, press Comment and type, scroll the words off the top of the window, and send; and again with them scrolled off the bottom
- **THEN** each time the whole card is inside the window, before and after a reply of several lines, and sending scrolled nothing

#### Scenario: A resize after scrolling on (`resize_leaves_a_sent_thread_scrolled_away`)
- **WHEN** you send a comment, scroll until its card is out of sight, and resize the window; and again after a version took its words
- **THEN** the card stays out of sight, at its words, or where it was once they are gone

#### Scenario: A resize that rewraps the page (`resize_that_rewraps_the_page_keeps_a_sent_thread_in_sight`)
- **WHEN** a sent card is in sight low in the window, far down a long report, and a wider window makes the text above take fewer lines, so the browser moves the scroll
- **THEN** the whole card is still inside the window

#### Scenario: A reply that grows it (`reply_never_grows_a_sent_thread_over_its_words`)
- **WHEN** you comment on several short paragraphs and a long line under them, and the agent sends a reply of several lines
- **THEN** the card covers none of those words and is inside the window

#### Scenario: No room beside the words (`sent_thread_covers_words_that_fill_the_window`)
- **WHEN** you comment on words that leave under 96 px above and below them in a low window, and send
- **THEN** the card is over them at the window's bottom edge, wholly inside it

#### Scenario: A double-click elsewhere (`double_click_elsewhere_leaves_a_sent_thread_scrolled_away`)
- **WHEN** a sent card is scrolled out of sight, you double-click a word in another highlight, and you then resize the window
- **THEN** the sent thread is still the open one, in the same place on the page, and stays out of sight

### Requirement: A Reply Box Opens in View
Reply SHALL scroll the docked card or the sheet, and never the page, until the reply's text box shows under the quote's line, as much of it as there is room for.

#### Scenario: A low card (`reply_opens_in_view_in_a_squeezed_sent_thread`)
- **WHEN** in windows 420 and 330 px high a sent card is squeezed beside a quote of several lines, and you press Reply
- **THEN** the text box has focus and shows whole, or fills the card under the quote's line, and the page hasn't scrolled

#### Scenario: A long thread in the sheet (`reply_opens_in_view_in_a_long_sheet`)
- **WHEN** in windows 800 and 375 px wide a thread longer than its sheet is open, and you press Reply
- **THEN** the text box has focus, it and Send show, and the page hasn't scrolled

### Requirement: A Page Being Rewritten Is Locked
While a page's state has `rewriting: true` and not `closed`, the page SHALL show a Rewriting tag and, above its form, a banner saying the agent is rewriting it, with the `status` in it as the reason rather than in the header. A question page's choices and Submit SHALL be disabled, Change Answer unavailable with its reason, and the banner, a polite status, SHALL say the version can't be submitted. Comments and the message box SHALL work. A closed page SHALL show as closed.

#### Scenario: Locked (`page_being_rewritten_locks_and_says_why`)
- **WHEN** the agent patches `rewriting: true` and a `status` onto an open plan page, and later publishes the next version
- **THEN** the tag, the banner with the reason (in a `status` role) and the disabled form show without a reload, a comment and a message still send, and the new version shows with the form open and no banner

#### Scenario: After a Submit (`rewrite_after_a_submit_holds_change_answer`)
- **WHEN** you submit Request Changes, focus Change Answer, and the agent sets `rewriting: true`
- **THEN** Change Answer keeps focus, says it is not available, and does nothing when pressed

#### Scenario: An open draft box (`lock_leaves_an_open_draft_box_in_place`)
- **WHEN** you are typing in a draft's box as the agent sets `rewriting: true`, and it then sets `null`, or publishes a new version
- **THEN** the box stays open with your text, disabled while the page is locked, nothing below it moves, focus goes to no button, further keys do nothing, and afterwards you can type in it again

#### Scenario: Lines about submitting (`lock_hides_lines_about_submitting`)
- **WHEN** a version picked from your earlier answer, or one that asks you to review its changes and submit again, starts being rewritten, and the agent then drops the rewrite
- **THEN** the line asking you to check or review before you submit is hidden while the page is locked, and is back afterwards

#### Scenario: An unfinished form (`lock_hides_what_a_block_page_still_needs`)
- **WHEN** a Submit finds inputs missing on a block page, the agent sets `rewriting: true`, and then `null`
- **THEN** the line by Submit and the message on each input are hidden while the page is locked, and are back afterwards with nothing scrolled and focus where it was; a refusal from the service, such as `too_large`, stays throughout

#### Scenario: Text boxes (`locked_text_boxes_look_locked`)
- **WHEN** a question page of any type is locked
- **THEN** each text box in its form, an open draft box included, is greyed like its choices, and the message box is not

#### Scenario: A report (`report_being_rewritten_says_so`)
- **WHEN** the agent sets `rewriting: true` on a report
- **THEN** the tag and the banner show, without the words about submitting

#### Scenario: Closed too (`closed_wins_over_rewriting`)
- **WHEN** a page has both `closed: true` and `rewriting: true`
- **THEN** it shows Closed, on the page and in the list, and no banner

#### Scenario: Axe (`a11y_rewriting_light_and_dark`)
- **WHEN** a page being rewritten and its row are checked with axe in light and in dark
- **THEN** there are no serious or critical violations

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

### Requirement: Option Cards Show the Reason
A recommended option's card SHALL show its `why` as Markdown under the label "Why I Recommend This", after the summary and before pros, cons and cost, wherever the card is drawn: options, plan and draft pages, `choice` and `multi` inputs, and previews. A card with no `why` SHALL show no label. The `why` SHALL be a part of the option that comments can anchor to.

#### Scenario: Reason on the card (`recommended_option_shows_its_why`)
- **WHEN** an options page, a plan page and a blocks page each recommend an option with a `why` holding bold text
- **THEN** each recommended card shows the label and the text with its bold drawn, between the summary and the pros, and the other cards show no label

#### Scenario: Comment on the reason (`items_match_the_shared_cases`, `comment_items_match_the_shared_cases`)
- **WHEN** the shared fixture's option with a `why` is read by the store and by the UI
- **THEN** both give it a `why` part with the same text

### Requirement: Open Comment Surfaces Move With the Page
When the page changes around an open docked thread card or compose box, it SHALL move as far as what it is on moves: its words, else its item, else the index row it is docked to. Where that has not moved, neither SHALL it. A hover card and the Comment control SHALL stay at their words. Focus, the caret and what is written SHALL be left alone, and the UI SHALL NOT scroll the page for it.

#### Scenario: Beside its words (`open_thread_moves_with_its_words`)
- **WHEN** a thread is pinned by a click on its highlight and a new version makes the drafts above a little shorter
- **THEN** the card is as far from its words as before

#### Scenario: Hover card and control (`comment_control_and_hover_card_move_with_their_words`)
- **WHEN** the Comment control is open on selected words, or a hover card on a highlight, and a new version makes the drafts above a little shorter
- **THEN** it is still open, as far from its words as before

### Requirement: Open Comment Surfaces Stay in the Window
A docked thread card or compose box that was in the window SHALL be wholly inside it after the page has changed around it, unless it stands where it did in the window. A card SHALL be fitted as a sent thread is ("A Sent Thread Fits the Window"). One you had scrolled away from SHALL NOT be brought back.

#### Scenario: Its words go (`open_thread_stays_in_sight_when_its_words_go`)
- **WHEN** a thread you sent is open on words of the last of three drafts, and the agent publishes a version with other words there and much shorter drafts above, then replies
- **THEN** the card is wholly inside the window after the new version, and after the reply, which shows in it

#### Scenario: Its words stay (`open_thread_stays_in_sight_when_the_page_above_shrinks`, `open_thread_stays_in_sight_when_the_page_above_grows`)
- **WHEN** a new version keeps the words, and the drafts above them get much shorter, or much longer
- **THEN** the card is wholly inside the window

#### Scenario: Docked by a wider window (`thread_docked_by_a_wider_window_moves_with_the_page`)
- **WHEN** a thread is open in the bottom sheet, the window widens in one step so that it docks, and a new version makes the drafts above much shorter
- **THEN** the card is wholly inside the window

#### Scenario: A page cut far shorter (`open_thread_holds_no_blank_page_open`, `open_compose_box_holds_no_blank_page_open`)
- **WHEN** a thread or the compose box is open many windows down the page, in a browser that keeps no scroll anchor, and a new version leaves the page a few windows long
- **THEN** the page is scrolled no further than its own end, and the card or box is wholly inside the window

#### Scenario: Scrolled away (`thread_scrolled_away_stays_away_through_a_new_version`)
- **WHEN** you send a comment, scroll back to the top of the page until its card is out of sight, and a new version changes its words and the drafts above
- **THEN** the card is still out of sight, as far from its draft as before, and the page has not scrolled

#### Scenario: Still writing (`compose_box_stays_in_sight_when_the_page_moves`)
- **WHEN** you are writing in the compose box and a new version takes the words it quotes and makes the drafts above much shorter
- **THEN** the box is wholly inside the window with its text, and the next key lands at the caret

### Requirement: Rendered View of a Markdown Diff
In a diff view, a file whose path ends in `.md` or `.markdown`, in any case, and that has hunks SHALL have a Rendered toggle beside Split, disabled in a preview. Pressed, it SHALL draw the file's hunks as formatted Markdown in place of its rows; pressed again, the rows SHALL return. Each file SHALL start as its rows and toggle on its own. Gaps between hunks SHALL keep their "N unchanged lines" markers.

#### Scenario: Only Markdown files (`rendered_button_only_on_markdown_files`)
- **WHEN** a diff changes `docs/a.md`, `B.MARKDOWN` and `web/app.ts`, and renames `c.md` without changes
- **THEN** the first two files have a Rendered button and the other two don't

#### Scenario: On and off (`rendered_toggle_shows_the_marked_document`)
- **WHEN** Rendered is pressed on a file that changes a sentence, a list and a table, and pressed again
- **THEN** the button reads `aria-pressed="true"` and a heading, a list and a table show with their changes marked, while other files stay as they were; then the rows show again

#### Scenario: Accessible (`a11y_rendered_diff_light_and_dark`)
- **WHEN** a file shown Rendered, unified and in Split, is checked with axe in light and in dark
- **THEN** axe reports no serious or critical violations

### Requirement: Rendered Leaves the Patch Alone
While a file is shown Rendered, its rows SHALL stay in the page, hidden, so that the patch's text and its comment offsets don't change, and Copy SHALL still write the file's patch. Rendered SHALL draw elements only from Markdown tokens, never from markup in the patch.

#### Scenario: The patch is untouched (`rendered_keeps_the_patch_text`)
- **WHEN** a file is switched to Rendered, with and without Split
- **THEN** the text the anchor walker reads equals the patch exactly each time

#### Scenario: No agent markup (`rendered_draws_no_agent_markup`)
- **WHEN** a file adds `<img src=x onerror=alert(1)>`, a `javascript:` link and an image
- **THEN** the tag shows as text, the link as its text, the image as a link, and no `img` or `script` is drawn

### Requirement: Changes Marked in Rendered
Rendered SHALL show one document, with removed text in `del` and added text in `ins`, told apart without colour. A changed code fence SHALL be marked line by line. A word whose formatting or link address changed SHALL count as changed, whether or not we open that address.

#### Scenario: Words (`rendered_words_are_marked`)
- **WHEN** `Lasts **30 days**, then ends.` becomes `Lasts **14 days**, then ends.`
- **THEN** one paragraph is drawn, with only `30` removed and `14` added, both in bold

#### Scenario: Formatting and links (`rendered_formatting_changes_are_marked`)
- **WHEN** a word becomes bold, and a link keeps its text but changes its address
- **THEN** both are marked as removed and added

#### Scenario: The author's strikethrough (`rendered_strikethrough_is_not_a_removal`)
- **WHEN** an unchanged line holds `~~old~~`
- **THEN** it is drawn in `s`, not `del`

#### Scenario: Code (`rendered_code_merges_by_line`)
- **WHEN** one line of a five-line fence changes
- **THEN** one code block is drawn, with that line removed and added and the other four unmarked

### Requirement: Blocks Paired in Rendered
A paragraph, heading, list item or table row that keeps at least half its old words SHALL be drawn once, with only its changed words marked, unless the heading's level, the list's kind or the table's columns changed; any other changed block SHALL be drawn as the removed one, then the added one.

#### Scenario: Lists and tables (`rendered_lists_and_tables_pair_their_parts`)
- **WHEN** a list gains an item and changes another, and a table changes a cell and gains a row
- **THEN** one list and one table are drawn, with only those parts marked

### Requirement: Whole Files in Rendered
A new or deleted file SHALL be drawn without marks, under a note saying which it is. A file whose changes don't show when rendered SHALL say "No visible changes when rendered", and one that only numbers a list or aligns a table anew SHALL say "Only list numbers or table alignment changed". Front matter at the start of a file SHALL be drawn as a code block.

#### Scenario: A new file (`rendered_new_file_draws_clean`)
- **WHEN** an added Markdown file is shown Rendered
- **THEN** it is drawn with no `ins`, under the note "New file"

#### Scenario: Nothing visible (`rendered_says_when_nothing_shows`)
- **WHEN** a paragraph is only wrapped at different places
- **THEN** it is drawn unmarked, and the file says "No visible changes when rendered"

#### Scenario: Front matter (`rendered_front_matter_is_code`)
- **WHEN** a file starts with `---`, two fields and `---`, and one field changes
- **THEN** those lines are one code block with that line marked, and no rule or heading is drawn for them

### Requirement: Rendered in Split
With Split pressed, Rendered SHALL draw the old document on the left and the new one on the right, with matching blocks level. The old side's copy of an unchanged block SHALL NOT be read out, selected or reached by Tab.

#### Scenario: Split (`rendered_split_shows_both_documents`)
- **WHEN** Split is pressed on a file shown Rendered
- **THEN** the old document shows on the left and the new one on the right, each changed pair starts at the same height, and Tab reaches a link in an unchanged paragraph once

### Requirement: Comments in Rendered
Words selected in Rendered SHALL take a comment as words in the diff do, anchored to the patch's text they came from, with its file, side and line, and quoting that text as written. A selection holding any text of the new version SHALL quote the new version; one holding only removed text SHALL quote the old.

#### Scenario: Lands on the patch (`comment_in_rendered_lands_on_the_patch`)
- **WHEN** `14 days` is selected in a changed sentence of a diff block shown Rendered, and a comment is sent
- **THEN** its quote is `14 days`, and its `code` names the file, side `new` and the sentence's line

#### Scenario: Quotes across formatting (`rendered_selection_quotes_the_new_version`)
- **WHEN** a selection runs from the word before a removed and an added word to the word after them, across bold text
- **THEN** the quote is the new line's own text between those words, asterisks included

#### Scenario: Removed words (`rendered_removed_words_quote_the_old_line`)
- **WHEN** only the struck-through `30` is selected
- **THEN** the quote is `30`, on side `old` and the removed line's number

#### Scenario: In a report (`rendered_works_in_a_report`)
- **WHEN** words are selected in a report's ` ```diff ` fence shown Rendered, and a comment is sent
- **THEN** its offsets over the report's text hold its quote, and it is highlighted in Rendered and in the diff

### Requirement: Comments Show in Both Views
A comment on a diff file SHALL be highlighted in whichever view the file shows, on its own words only. One whose words aren't drawn in Rendered SHALL have no highlight there and stay in the Comments index, and opening it SHALL return its file to the diff. No other comment, late colouring or new version that leaves the diff in place SHALL turn Rendered off.

#### Scenario: Both views (`comment_shows_in_both_views`)
- **WHEN** a comment made in the diff is on the page and its file is switched to Rendered and back
- **THEN** the same words are highlighted each time, and the thread opens from either highlight

#### Scenario: Words that aren't drawn (`opening_a_comment_without_words_returns_to_the_diff`)
- **WHEN** a comment sits on a table's `|---|---|` line, its file is switched to Rendered, and the comment is opened from the Comments index
- **THEN** the file stays Rendered until then, and opening it shows the diff with the line highlighted

#### Scenario: Its own words (`rendered_ranges_skip_the_other_version`)
- **WHEN** a comment on a whole added line is shown in Rendered, where a removed word stands between two of its words
- **THEN** its highlight covers the line's words and not the removed one

#### Scenario: An old line's unchanged words (`rendered_ranges_find_unchanged_words_of_the_old_line`)
- **WHEN** a comment sits on a word of a removed line that the new line keeps
- **THEN** that word is highlighted in Rendered

#### Scenario: A new version (`new_version_keeps_rendered_on`)
- **WHEN** a file with a comment on its `|---|---|` line is shown Rendered on a block page and the page gets a new version with the same diff
- **THEN** the file stays Rendered

#### Scenario: Cancel keeps the selection (`cancel_in_rendered_keeps_the_selection`)
- **WHEN** words are selected in Rendered, Comment is pressed from the keyboard, and the box is cancelled
- **THEN** the same words are selected in Rendered

### Requirement: Comments When a File Changes View
Showing the file another way (Rendered on or off, or Split in Rendered) SHALL open the fold of a comment that was highlighted before the switch; a fold closed by hand SHALL stay closed until then. Words selected but not commented on SHALL lose their Comment control when the switch replaces them.

#### Scenario: Code past the fold (`switching_views_opens_the_fold_of_a_comment_on_code`)
- **WHEN** a comment made in Rendered is on line 31 of a new code fence, and Split or Rendered is pressed
- **THEN** the line shows with its highlight and marker after each switch, and stays folded after Show First is pressed

#### Scenario: A selection in a view that goes (`switching_views_closes_the_comment_control`)
- **WHEN** words are selected in Rendered, and Split or Rendered is pressed
- **THEN** the Comment control goes

#### Scenario: Back past the fold (`leaving_rendered_opens_the_fold_of_a_comment`)
- **WHEN** a comment made in Rendered is on line 60 of a file whose diff folds after line 20, and Rendered is pressed again
- **THEN** the diff shows that line, highlighted

### Requirement: A Tab Notices a New Web App
Each time the event stream opens or reopens, every open tab SHALL read the app shell the service serves now and compare the scripts and style sheets it names with those the tab itself was loaded with. When they differ the tab is out of date, and SHALL stay so until it reloads or a later check finds them the same.

#### Scenario: Another web app is served after a restart (`tab_notices_a_new_web_app`)
- **WHEN** two tabs of one browser are open, and the service restarts serving a shell with another script
- **THEN** both tabs show the update bar with no refresh

#### Scenario: The same web app after a restart (`restart_with_the_same_web_app_shows_no_bar`)
- **WHEN** the service restarts serving the same shell
- **THEN** the tab reconnects, shows no update bar and isn't reloaded

#### Scenario: Only the style sheet changed (`a_new_style_sheet_alone_counts`)
- **WHEN** the shell read names the same script and another style sheet
- **THEN** the tab is out of date

### Requirement: Only a Different Web App Counts
A shell that names no script or style sheet of the app, or can't be read, SHALL NOT make a tab out of date. A reply that isn't a success counts as one that can't be read. One that can't be read SHALL be asked for again after 1 s, doubling to 5 s.

#### Scenario: Nothing to compare (`a_shell_without_assets_is_ignored`)
- **WHEN** the shell read, or the tab's own page, names no script or style sheet of the app
- **THEN** the tab isn't out of date

#### Scenario: The shell can't be read (`a_failed_shell_read_is_tried_again`)
- **WHEN** reading the shell fails once and then works, and it names another script
- **THEN** the tab is out of date after the second read

### Requirement: The Top Bar Stays in View
The top bar SHALL stay at the top of the window on every screen, however far the page is scrolled. It SHALL be drawn above everything on the page, open comment cards, compose boxes and page previews included, whichever opened last, once focus is out of the bar. Only a dialog you opened over the whole page MAY cover it. At the top of a page it SHALL cover nothing, and printed it SHALL come once, on the first page. Dragging a selection onto it SHALL NOT change where the selection starts.

#### Scenario: A long page (`top_bar_stays_in_view_as_you_scroll`)
- **WHEN** a long page, the page list and Settings are each scrolled to the end in a window 320, 375 and 1,000 px wide
- **THEN** the top bar is at the top of the window, whole, and its links work

#### Scenario: Over a comment card (`top_bar_shows_over_open_cards`)
- **WHEN** a comment thread, a compose box or a page preview opens, and the page is scrolled until it would reach the top of the window
- **THEN** it passes behind the top bar, and every control in the bar can be pressed

#### Scenario: A dialog (`top_bar_returns_after_a_dialog`)
- **WHEN** a dialog over the whole page is opened, a comment card or preview having opened before it, and is closed or goes with a screen change
- **THEN** the dialog's own buttons work while it is open, and after it the top bar is above everything again

#### Scenario: Focus in the bar (`top_bar_keeps_focus_when_a_card_opens`)
- **WHEN** focus is on a link in the top bar and a page preview opens under the pointer
- **THEN** focus stays on the link, and once focus leaves the bar it is drawn over the preview

#### Scenario: Clicking it with a thread open (`click_on_the_top_bar_closes_a_thread`)
- **WHEN** a thread is pinned and you click an empty part of the top bar
- **THEN** the thread closes, as for a click anywhere else outside it

#### Scenario: Selecting up to it (`selecting_up_to_the_top_bar_keeps_the_selection`)
- **WHEN** you drag a selection up a scrolled report, or a scrolled page of questions, and let go over the top bar
- **THEN** the selection starts near where the drag ended, and the Comment control shows

### Requirement: Nothing Is Left Behind the Top Bar
What the UI scrolls to, a control you move focus to with the keyboard, and a comment card, compose box, page preview or bottom sheet as it opens SHALL be clear of the top bar, and of the update bar while it shows. A reply behind them SHALL NOT count as in view.

#### Scenario: Moving by keyboard (`focus_stops_below_the_top_bar`)
- **WHEN** you Shift+Tab from the end of a long page to its start
- **THEN** every control that takes focus is wholly below the top bar and the update bar

#### Scenario: Scrolled to (`what_is_scrolled_to_stops_below_the_top_bar`)
- **WHEN** you press Message, Show on the reply pill, an index row's Show, and Submit with a required input unanswered
- **THEN** what each brings into view is wholly below the top bar and the update bar

#### Scenario: Cards (`cards_open_below_the_top_bar`)
- **WHEN** a thread, a compose box and a page preview open for something near the top of the window, and a thread opens in the bottom sheet of a window 320 by 400 px
- **THEN** each has its top edge below the top bar and the update bar

#### Scenario: A reply behind the bar (`reply_behind_the_top_bar_raises_the_pill`)
- **WHEN** a reply arrives in a row or a card that lies behind the top bar
- **THEN** the reply pill shows

#### Scenario: A low window (`text_boxes_stay_in_view_in_a_low_window`)
- **WHEN** you press Message, or Comment on selected words, in a window 320 by 256 px, and type
- **THEN** the text box is wholly in the window, below the top bar and the update bar

### Requirement: An Out-of-Date Tab Says So
An out-of-date tab SHALL show, attached under the top bar on every screen, an update bar that says "Agent Office was updated. Reload to use the new version." with a Reload button. In a window less than 400 px high it MAY leave out the second sentence. It SHALL stay in view with the top bar until the tab reloads, with nothing to dismiss it. It SHALL NOT take focus, and SHALL be announced once, politely. Reload SHALL load the same address again.

#### Scenario: It stays until you reload (`update_bar_stays_until_reload`)
- **WHEN** a tab in view goes out of date, 30 seconds pass, the page is scrolled to its end and an agent publishes a new version of it
- **THEN** the update bar is still in the window under the top bar, and pressing Reload loads the same address with the new web app and no update bar

#### Scenario: Focus and typing are left alone (`update_bar_leaves_focus_and_text`)
- **WHEN** the tab goes out of date while you type in the message box
- **THEN** focus, the caret and the text stay as they were, and the tab isn't reloaded

#### Scenario: Announced once (`update_bar_is_announced_once`)
- **WHEN** a tab goes out of date and you then open a comment thread
- **THEN** the update bar's words are put in a polite status once

### Requirement: The Update Bar Moves Nothing You Are Reading
As the update bar appears or grows at the top of a page, it SHALL push the page down rather than cover it, unless you are typing in the page. While you are, as far as the page can scroll, and on a scrolled page, what shows in the window SHALL stay where it is, an open comment card included, and the bar covers the strip just under the top bar until you scroll.

#### Scenario: At the top (`update_bar_pushes_the_page_down`)
- **WHEN** a tab that isn't scrolled goes out of date
- **THEN** the page's title is wholly below the update bar

#### Scenario: Scrolled (`update_bar_keeps_your_place`)
- **WHEN** a tab that is scrolled goes out of date with a thread pinned beside its words, and again with a compose box open under them, and again on a list with a page preview open
- **THEN** the words, the row, and the card, box or preview are where they were in the window

#### Scenario: Typing (`update_bar_keeps_the_box_you_type_in_still`)
- **WHEN** you type the first character in the message box of an out-of-date tab that isn't scrolled, in a window 375 px wide, and the warning takes another line
- **THEN** the message box is where it was in the window

### Requirement: The Update Bar Warns of Loss and Fits
Once anything was typed, or picked in the form, since the screen was opened, even if it was sent since, and while anything sent isn't stored yet, the update bar SHALL add "Text you typed and haven't sent may be lost.", which SHALL describe the Reload button too. A pick made with Pick This in the full-size view, which is kept, doesn't count. In a window 320 px wide the bar SHALL fit without sideways scrolling.

#### Scenario: Something typed (`update_bar_warns_about_typed_text`)
- **WHEN** you have typed in the message box of an out-of-date tab
- **THEN** the update bar adds "Text you typed and haven't sent may be lost.", and the Reload button is described by it

#### Scenario: Narrow window (`update_bar_fits_320`)
- **WHEN** the update bar shows with its warning in a window 320 px wide
- **THEN** its words and button are in view and the page doesn't scroll sideways

### Requirement: An Out-of-Date Tab Reloads on a Screen Change
When you go to another screen in an out-of-date tab, it SHALL reload by itself once the address has changed, unless something that outlasts the screen would be lost: an answer, message or comment still on its way or refused, Clear Closed Pages still deleting, or what the tab remembers of a page with an Ask of yours. A change to the search, filter or order of a list, and a link to the page already open, SHALL NOT count as going to another screen.

#### Scenario: Going to another screen (`out_of_date_tab_reloads_on_navigation`)
- **WHEN** you follow a link to a page in an out-of-date tab, then press Back
- **THEN** the page opens at its own address in the new web app, and Back returns to the screen you came from

#### Scenario: An answer on its way (`navigation_waits_for_the_outbox`)
- **WHEN** you go to another screen while an answer is still on its way
- **THEN** the tab isn't reloaded, the answer is sent, and the bar still shows

#### Scenario: Searching the page list (`searching_the_list_never_reloads`)
- **WHEN** you type in the page list's search box in an out-of-date tab
- **THEN** the tab isn't reloaded, and the box keeps your text and focus

#### Scenario: A link to the page already open (`link_to_the_open_page_never_reloads`)
- **WHEN** you have a half-written message in an out-of-date tab and follow a link to the page you are on
- **THEN** the tab isn't reloaded, and the message is still there

#### Scenario: Clear Closed Pages under way (`navigation_waits_for_clear_closed`)
- **WHEN** you go to another screen, and then to a third, while Clear Closed Pages is still deleting
- **THEN** the tab isn't reloaded, and every page chosen is deleted

### Requirement: The Old Web App Draws Nothing More
Once a tab has started to reload by itself, the web app being replaced SHALL draw no screen until the new one loads or, if you stop the reload, until you go to another screen, so that it can't use up what the new one should show.

#### Scenario: The new web app is slow to come (`old_app_draws_nothing_on_the_screen_it_reloads_for`)
- **WHEN** you go to a page with a changed question you had picked on, in an out-of-date tab, and the shell takes half a second to come
- **THEN** after the reload the question is marked Changed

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

### Requirement: When a Background Reload Is Judged
Whether a background tab can reload SHALL be judged when it goes out of date, when it goes to the background, and each time the stream reopens. A tab in view SHALL NOT reload by itself except on a screen change.

#### Scenario: A tab in view (`tab_in_view_is_not_reloaded`)
- **WHEN** a tab in view with nothing left in it goes out of date and you stay on its screen
- **THEN** it shows the bar and isn't reloaded

### Requirement: No Reload While the Service Is Away
A tab SHALL reload by itself only while its event stream is up, so an outage never swaps the app for the browser's error page.

#### Scenario: Service down (`no_reload_while_reconnecting`)
- **WHEN** an out-of-date tab shows Reconnecting…, and you go to another screen or put it in the background
- **THEN** it isn't reloaded while the service is away

### Requirement: No Reload Loop
A tab SHALL reload by itself at most once for the same new web app until it runs the one served, so a shell that never matches can't make it reload again and again; the bar still shows. With session storage unavailable it SHALL NOT reload by itself.

#### Scenario: Never a loop (`reloads_once_for_the_same_web_app`)
- **WHEN** a tab has reloaded by itself and the shell still names another script than the tab loaded
- **THEN** it isn't reloaded again by itself for that web app

#### Scenario: Back and forth (`a_reload_you_press_starts_the_count_again`)
- **WHEN** a tab reloads by itself for a new web app, the one before is served again and you press Reload, and the new one is then served once more
- **THEN** the tab can reload by itself for it again

### Requirement: A Deleted Page Is Left Alone
Once a tab has been told that its page doesn't exist, it SHALL ask for that page again only when an event is about that page, or the event stream opens again.

#### Scenario: Other pages change (`deleted_page_is_not_read_for_other_pages`)
- **WHEN** a tab's page was deleted, the service has restarted, the tab has read `not_found`, and another page is then published twice
- **THEN** the tab sends no request for its own page

#### Scenario: Published again (`deleted_page_comes_back_when_published_again`)
- **WHEN** the same tab's page is then published again under its id
- **THEN** the tab reads it and shows it without a refresh

### Requirement: Decision Cards Say What Each Button Does
A yes-or-no ask (one with `ifRejected`) SHALL show, in order, `change` under "Change", `reason` under "Why I Recommend Approving", `ifRejected` under "If You Reject", `risk` under "Risk", and the buttons Approve and Reject, with a Recommended tag inside Approve. A recommendation SHALL NOT pick anything: a card starts unpicked unless your unsent work or last answer fills it. A page MAY hold both cards.

#### Scenario: Both cards (`decision_cards_say_what_each_button_does`)
- **WHEN** a decisions page with a yes-or-no ask and an ask with three named choices, one recommended, is opened
- **THEN** the first shows its three labels and two buttons, the tag in Approve and no Defer; the second shows each name with its effect, and the tag and reason on the recommended one only; and nothing is picked

### Requirement: Cards With Named Choices
An ask with named choices SHALL show `change` under "The Choice", then `risk`, then each choice as an option card: its name, its `effect`, and on the recommended one the Recommended tag and its `why` under "Why I Recommend This".

#### Scenario: Answering both (`both_kinds_of_decision_submit_the_button_picked`)
- **WHEN** you reject the first, pick a named choice on the second by clicking its card, and submit
- **THEN** the answer holds `Reject` and that choice's `name`, and both picks carry a Submitted tag

### Requirement: Recommended Tag on Every Option Card
On every option card, of an ask, a question or a `choice` or `multi` input, the Recommended tag SHALL describe the card's control, before Submitted. In a window narrower than 40rem, tags that don't fit beside the name SHALL go under it.

#### Scenario: Described (`block_answer_stays_on_the_form`)
- **WHEN** a submitted, recommended option of a block page is read by its accessible description
- **THEN** it is `Recommended Submitted`

#### Scenario: Narrow (`both_tags_leave_a_narrow_cards_name_whole`)
- **WHEN** a choice card and an options page whose picked option has both tags are opened at 375 and 320 px
- **THEN** the option's name stays on whole words

### Requirement: Decision Cards Without a Named Pick
An ask with string `choices`, or with neither `choices` nor `ifRejected`, SHALL show `reason` under "Reason" and plain buttons with no Recommended tag: its strings, or Approve, Reject and Defer.

#### Scenario: Older page (`decisions_from_before_draw_as_they_did`)
- **WHEN** a stored page with such asks, answered with Defer, is opened
- **THEN** it shows the old label and buttons, no Recommended tag, and Defer with its Submitted tag

#### Scenario: Unsent pick on an older page (`an_older_asks_unsent_pick_survives_the_update`)
- **WHEN** work staged on such an ask before the update is opened after it, on a new version whose ask is the same
- **THEN** the pick carries over and the ask isn't marked Changed

### Requirement: Drafts Mark the Recommended Verdict
A draft with `recommend` SHALL show a Recommended tag inside its Approve or Skip button and its `why` under "Why I Recommend Approving" or "Why I Recommend Skipping". One without SHALL show neither tag nor label.

#### Scenario: A draft to skip (`draft_marks_the_recommended_verdict`)
- **WHEN** a page with a draft to approve, a draft to skip and, in a stored version, one without `recommend` is opened
- **THEN** the tag is in Approve on the first, in Skip on the second and nowhere on the third, with the matching labels, and no verdict is picked

### Requirement: Comments on Decision Buttons' Text
An ask's `ifRejected`, and its named choices as one part `choices` (each one's name, effect and `why`, choice by choice), SHALL be parts that comments can anchor to, the same in the store and the UI.

#### Scenario: Shared cases (`items_match_the_shared_cases`, `comment_items_match_the_shared_cases`)
- **WHEN** the shared fixture's yes-or-no ask and ask with named choices are read by the store and by the UI
- **THEN** both give the first an `ifRejected` part and the second a `choices` part, and the UI's text is the fixture's

### Requirement: Cancel Brings the Selection Back
Cancel, and Escape with focus in the compose box, SHALL select the words again and show the control for them, however Comment was pressed, if the quote is where it was selected on the version shown and nothing newer is selected. With nothing else open, one more Escape SHALL close the control. Where focus goes back to a text box, the words SHALL stay unselected. After a click on Comment, focus SHALL be where it was before the click.

#### Scenario: After a click (`cancel_after_a_click_brings_the_selection_back`)
- **WHEN** you select a sentence, click Comment, type, and press Cancel or Escape, with focus on the page or on Message before the click
- **THEN** the sentence is selected and the control is back in its place, focus is where it was, and one more Escape closes the control; and after Send neither comes back

#### Scenario: Focus in a text box (`cancel_gives_a_text_box_its_focus_back_to_type_in`)
- **WHEN** focus is in the message box, with text in it, as you click Comment for selected words, and you press Cancel and type
- **THEN** what you type goes into the message box

### Requirement: Show Scrolls Sideways to the Words
Where a comment's words are in a table or code that scrolls sideways, Show SHALL scroll it until they show, or from their start when they are wider than it. It SHALL move nothing sideways when they show already, and SHALL never scroll the page itself sideways.

#### Scenario: Words past the edge (`show_scrolls_sideways_to_the_words`)
- **WHEN** a comment is on the end of a long line of code, and another on the last column of a wide table, and you press Show on each row
- **THEN** the code, then the table, has scrolled sideways until the words show, and the page itself hasn't
- **AND** a quote of several coloured pieces, of which only the first shows, is scrolled until all of it shows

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

### Requirement: Settings View Shows the Question Setting Read-Only
The Settings view SHALL show Keep Questions on Pages above Unattended reopen, read-only: "On" or "Off", what it does, and "Change it from the Agent Office menu in the menu bar.", with no switch. It SHALL follow the setting live, and leave the card out when the service doesn't name the setting.

#### Scenario: Read-only (`settings_view_shows_question_setting_read_only`)
- **WHEN** Settings is open with the setting off and it is then turned on through the route
- **THEN** the card reads "Off" with the menu bar hint and no switch, then "On", without a reload

#### Scenario: An older service (`settings_view_leaves_out_an_unknown_setting`)
- **WHEN** `GET /api/settings` answers with only `unattended`
- **THEN** the Unattended reopen card shows and this one doesn't

### Requirement: The View Opens on the First Frame
The full-size view SHALL show each item's first frame when it opens on it or steps to it, whichever frame its card shows. Frame buttons and keys 1 to 4 SHALL follow the order the agent listed.

#### Scenario: Opens on the first frame, not the cover (`card_shows_its_cover_and_the_view_opens_on_the_first_frame`)
- **WHEN** an option's and an ask's frames are Before and After with After as the cover, and you press each thumbnail, then 2
- **THEN** each card shows After, the view opens on Before with its button pressed, then shows After, and the buttons read Before, After

### Requirement: A Card Names Its Cover
When an item has several frames and one is the cover, its card SHALL, in place of the count, name the frame shown and its place in the list ("After, 2 of 2"), on one line inside the thumbnail's box, with a long label cut short and the place kept whole. These words SHALL carry `data-ao-ui`. With no cover the count SHALL read as before ("2 frames").

#### Scenario: Described as the cover (`thumbnail_is_described_by_its_cover`)
- **WHEN** a card's frames are Before and After with After as the cover
- **THEN** it reads "After, 2 of 2", and its button's description is After's `alt`, then those words

#### Scenario: Marked as interface text (`mockup_interface_text_is_marked`)
- **WHEN** a card with a cover is drawn
- **THEN** the cover's label and place, seen and read out, carry `data-ao-ui`

#### Scenario: A long label stays in the box (`long_cover_label_is_cut_short_in_the_thumbnail`)
- **WHEN** the cover's label is 40 wide letters, in a window 320 px wide
- **THEN** the words stay on one line inside the thumbnail's box, and "2 of 2" is whole

### Requirement: Frame Order and Cover Are No Change
A new version that changes only the order of an item's frames, or which one is the cover, SHALL NOT mark the item changed and SHALL clear nothing for it: unsent picks, a staged plan verdict and, for an `image` block, the values after it stay. Work kept in the browser from before this rule SHALL stay too, unless the version it is first restored on also has a new order.

#### Scenario: A new order or cover keeps your pick (`new_frame_order_or_cover_keeps_your_pick`)
- **WHEN** you pick an option whose frames are After and Before, and the agent publishes a version that lists them as Before and After with After as the cover
- **THEN** the pick stays, nothing is marked Changed, and the card reads "After, 2 of 2"

#### Scenario: Every kind of item (`frame_order_and_cover_are_no_change`)
- **WHEN** staged work moves to a version that changes only the order or the cover of frames on an option, an ask, a plan question or a block `choice` option, or the order in an `image` block, and then to one that also changes a frame's `alt`, `label` or `asset`
- **THEN** the first clears and marks nothing, and the second marks that item and clears as any change does

#### Scenario: Work from before the rule (`work_saved_before_frame_order_was_ignored_still_carries`)
- **WHEN** work staged before this rule on an item whose frames are Now and Later moves to a version that leaves the item as it was, or only marks Later as the cover, and work staged by an older tab on Before and After, with After the cover, moves to a version that leaves it as it was
- **THEN** every pick stays and no item is marked

#### Scenario: Restored, then a new order (`work_saved_before_frame_order_was_ignored_survives_a_later_order`)
- **WHEN** a page whose frames are Now and Later is opened with work in storage from before this rule, on the same version, and the agent then publishes them as Later and Now
- **THEN** the pick stays and nothing is marked Changed

#### Scenario: The pre-fill (`prefill_keeps_a_pick_across_a_new_frame_order`)
- **WHEN** you answered a version, and the next one changes only the order and cover of the picked question's frames
- **THEN** the new version shows your pick pre-filled
