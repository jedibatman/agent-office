# browser-ui Specification

## Purpose

What you see and do in the browser: pairing, the page list and Waiting on You, the six page types and reports drawn from agent data without running any of it, staging and submitting answers tied to the version on screen, live updates, messages and comments, and each answer's delivery status.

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
The UI SHALL draw options, decisions, plan, draft, checks and work pages from M1's data and state shapes, laid out as the owner's it-pages kit lays them out, applying the defaults M1 stores unapplied: `other` true, `allowNote` true, `choices` Approve, Reject and Defer, `doneDays` 14 and `staleHours` 48. Every page SHALL show its title, `item` link, `summary`, `expires` as "Answer by m/d/yyyy", `status` and `result`.

#### Scenario: Each type draws (`each_page_type_renders_from_fixture`)
- **WHEN** each of the adapted M1 fixtures is published and opened
- **THEN** its questions, asks, sections, drafts, steps or rows are on screen, with the defaults applied

### Requirement: Agent Text Is Never Markup
The UI SHALL insert agent strings as text nodes only. No code in the UI SHALL use `v-html`, `innerHTML`, `outerHTML`, `insertAdjacentHTML` or `document.write`; only DOMPurify parses HTML.

#### Scenario: Script in data stays text (`agent_html_in_fields_renders_as_text`)
- **WHEN** a page's title, summary and an option name hold `<img src=x onerror=alert(1)>` and `<script>alert(1)</script>`
- **THEN** that text is visible as typed, no element is created from it, and no dialog, console error or CSP violation appears

#### Scenario: No HTML sinks in the source (`web_src_has_no_html_sinks`)
- **WHEN** the UI source is scanned
- **THEN** none of the listed sinks, `eval(` or `new Function` appears

### Requirement: Markdown Fields Drawn as Elements
The Markdown fields (`summary`, `questions[].why`, `options[].summary`, `sections[].body`, `asks[].change`, `asks[].reason`, `asks[].risk`, `drafts[].why`, `drafts[].text` when drawn as Markdown, `steps.*.detail`, `items.*.next` and `result.text`) SHALL be parsed with `marked`'s lexer and built into elements by the UI. A raw HTML token SHALL be shown as literal text, and a Markdown image SHALL be shown as a link.

#### Scenario: Raw HTML in Markdown (`raw_html_token_renders_as_text`)
- **WHEN** a summary holds `<b>bold</b>` and `![x](https://example.com/x.png)`
- **THEN** the tags show as literal text and the image shows as a link, with no `b` or `img` element

### Requirement: Link Scheme Rule in the UI
A link in page data or Markdown SHALL be drawn only if its scheme is http, https or mailto, and SHALL open in a new tab with `noopener noreferrer`; any other link SHALL be drawn as plain text.

#### Scenario: Unsafe Markdown link (`markdown_javascript_link_is_plain_text`)
- **WHEN** a summary holds `[click](javascript:alert(1))`
- **THEN** "click" shows as plain text with no link

### Requirement: Staging and One Submit
On options, decisions, plan and draft pages, choices SHALL be staged locally and sent together by one Submit as an `Answer` with the M1 payload for that type, the version on screen and a ULID client id. Before sending, the UI SHALL check what M1 checks (required questions answered, Other text present) and the kit's own rules, which M1 does not check (a note on Request Changes and on a Change verdict, no Approve over a draft's limit), and say what is missing.

#### Scenario: Answer each type (`answers_each_question_type_end_to_end`)
- **WHEN** you answer an options, a decisions, a plan and a draft page in the browser
- **THEN** `agent-office take` prints one person-made answer per page with exactly the payload chosen and the version shown

#### Scenario: Missing answer (`submit_names_the_missing_question`)
- **WHEN** you press Submit with a required question unanswered
- **THEN** nothing is sent and the UI names that question

### Requirement: Carry-Over on a New Version
When a new version of the open page arrives, the UI SHALL show it at once, carry each staged choice to the item with the same id if that item and the chosen option or choice still exist and the item's content is unchanged, and mark every item that is new or whose content changed. A pick on an item whose content changed SHALL be cleared, so you pick again against the text on screen (plan page, 12/3/2026).

#### Scenario: Picks survive a new version (`staged_choices_carry_over_and_changes_are_highlighted`)
- **WHEN** you stage picks on two questions and the agent publishes a version that rewords one of them and adds a third
- **THEN** the pick on the unchanged question stays chosen, the pick on the reworded question is cleared, and the reworded and the new question are marked

### Requirement: A Plan Approval Covers Its Header
On a plan page, the header (the title, the `item` link and the `summary`) SHALL count as an item: a new version that changes it SHALL mark the header Changed and clear a staged plan verdict, as a changed section or question does. Other page types' headers SHALL count as no item, since no pick there covers the whole page.

#### Scenario: Summary-only change (`plan_summary_change_clears_staged_approve`)
- **WHEN** you stage Approve Plan and the agent publishes a version that changes only the summary
- **THEN** the header shows Changed and Approve Plan is no longer selected

### Requirement: Changed Draft Text Is Never Approved Unseen
When a new version changes a draft's agent text, that draft's verdict SHALL be cleared, whether or not you had edited it. An edited text SHALL carry over only if the agent text is unchanged; otherwise your edit is offered as "Your edit to the previous version", with a Restore button.

#### Scenario: Agent changed the draft (`changed_draft_edit_goes_to_earlier_edits`)
- **WHEN** you edit and approve a draft, and the agent publishes a version that changes that draft's text
- **THEN** the draft shows the new agent text with no verdict, and your edit is offered to restore

### Requirement: Submit Waits for the Current Version
Submit SHALL be disabled while the version shown is older than the newest version the UI knows of, from the page read or any later event, and SHALL be enabled again once the newer version is drawn. It SHALL also be disabled while an answer for the page is being sent or waiting to be retried. While the event stream is down, Submit SHALL stay enabled and the service's stale check is the guard.

#### Scenario: Disabled until current (`submit_disabled_until_version_shown_is_current`)
- **WHEN** a `page_changed` event for a newer version arrives and the page read for it is held back
- **THEN** Submit is disabled until the newer version is drawn

### Requirement: Race Banner and Stale Reload
If a newer version arrives while a submit is in flight, the UI SHALL show a short banner saying which version the answer was for. If the service refuses an `Answer` as `stale_version`, the UI SHALL read the page again, keep every staged choice (carried over as above), and show a banner asking you to review the changes and submit again.

#### Scenario: Race banner (`race_banner_names_saved_version`)
- **WHEN** you press Submit, the agent publishes version 2 while the request is held, and the service saved the answer for version 1 before the publish
- **THEN** the banner says the answer was saved for version 1 and version 2 has arrived

#### Scenario: Stale refusal keeps choices (`stale_refusal_reloads_and_keeps_staged_choices`)
- **WHEN** you press Submit and the agent publishes version 2 before the answer is saved
- **THEN** the service refuses it, the UI shows version 2 with your picks still staged and the banner, and nothing was stored

### Requirement: Unsent Submissions Are Retried
A submit, message or comment that fails with a network error or a 5xx SHALL stay in an in-memory outbox and be retried with the same client id, after 1 s doubling to 30 s and at once when the event stream reconnects, until the service answers with a success or a 4xx. The UI SHALL show "Not sent yet" on it meanwhile. A 4xx SHALL end the retries and show the error code.

#### Scenario: Retry after an outage (`outbox_retries_with_same_client_id`)
- **WHEN** you submit while the service is stopped, and the service is started again
- **THEN** Submit stays disabled while the answer waits, and the answer is stored once, with the client id it was first sent with

### Requirement: One Answer From Several Tabs
An answer's client id SHALL be kept with the staged work in local storage until its reply, so that a submit of the same staged work for the same version from another tab sends the same client id and the service stores one answer. A tab showing the page SHALL show another tab's answer on its way for the version shown, and say "Submitted in another tab", without disabling Submit or the choices, since that tab may close before its reply.

#### Scenario: Two tabs, one answer (`two_tabs_store_one_answer`)
- **WHEN** the page is open in two tabs, you submit in one while answers can't get through, and a third tab opened meanwhile submits the same staged work
- **THEN** the second tab shows that work and "Submitted in another tab", the third and then the second send the same client id, and one answer is stored

### Requirement: Staged Choices Kept Until Sent
Staged picks, notes and edited draft text SHALL be kept in the browser's local storage under `ao:staged:<page id>` with the version they were made on and the page's creation time, restored on load with the carry-over rule only when the creation time matches the page shown, and removed once the answer is accepted or the page is closed or gone. A stored record with no creation time (written before this change) SHALL be treated as matching.

#### Scenario: Reload keeps staged work (`reload_keeps_staged_choices_and_draft_edits`)
- **WHEN** you stage picks and edit a draft's text, then reload the tab
- **THEN** the picks and the edited text are back, and after a successful Submit they are gone from local storage

#### Scenario: Staged work from a deleted page is not restored (`staged_work_from_deleted_page_is_dropped_on_recreated_page`)
- **WHEN** staged work for a page is in local storage from a tab that was closed, the page is deleted and the same id is published again with the same content, and you open it
- **THEN** nothing is restored, and the stored record is replaced

### Requirement: Closed Pages
A page whose state has `closed: true` SHALL show its `result` and disable its choices and Submit; the message box stays usable.

#### Scenario: Closed page is read-only (`closed_page_shows_result_and_disables_choices`, `closed_page_disables_submit`)
- **WHEN** the agent patches `closed: true` and a `result` onto an open page
- **THEN** the result appears live and Submit and the choices are disabled

### Requirement: Answer Status on the Page
Each page SHALL list its answers, messages and comments with when they were made, whether a person made them, and their status: Held, Delivering (Claimed), Taken, or Set Aside with its reason, updated live.

#### Scenario: Status follows delivery (`answer_status_goes_held_then_taken`)
- **WHEN** you submit an answer and an agent then runs `agent-office take`
- **THEN** the answer shows Held, then Taken, without a reload

### Requirement: Message Box on Every Page
Every page SHALL have a box that sends a `Message` answer `{text}` of at most 4,000 characters, for the version on screen, with a ULID client id.

#### Scenario: Send a message (`message_box_sends_message_answer`)
- **WHEN** you type a message on a checks page and send it
- **THEN** `take` prints a person-made `message` with that text

### Requirement: Waiting on You
The UI SHALL show a Waiting on You view at `/waiting`, listing the pages in `waiting` from `GET /api/pages` with links to them, and a count in the header on every screen, both updated live.

#### Scenario: Answering removes it (`waiting_on_you_updates_live`)
- **WHEN** two question pages are waiting and you answer one
- **THEN** the view and the count drop to one without a reload

### Requirement: Reports Are Sanitised Into a Shadow Root
The UI SHALL sanitise `report_html` with DOMPurify, using the allow-list below, returning a DOM fragment (never re-serialised HTML), and insert it into a shadow root with its own report stylesheet. Scripts, event handlers, forms, frames, SVG, MathML, `style`, `link`, `meta`, `base`, style attributes and id, name and class attributes SHALL be removed.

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
Selecting text in a report SHALL offer a Comment button. The UI SHALL read the selection with `Selection.getComposedRanges`, and send a `Comment` with `{text}` and the anchor `{start, end, quote}`: the selected text, at most 500 characters as M1 counts them, and its offsets in UTF-16 code units into the report's text as drawn. Comments on the version shown SHALL be marked in the report with the CSS Custom Highlight API, without changing its DOM.

#### Scenario: Comment on a selection (`comment_on_selected_report_text`)
- **WHEN** you select a sentence in a report, write a comment and send it
- **THEN** `take` prints a person-made `comment` whose anchor quote is that sentence, and the sentence is highlighted

### Requirement: Page Load Time
On an idle Mac, opening a page SHALL take under 200 ms at the 95th percentile, from navigation start until the page's content is drawn, over 20 loads.

#### Scenario: Load time (`page_load_p95_under_200ms`)
- **WHEN** the Playwright test opens a plan page 20 times
- **THEN** the 95th percentile is under 200 ms

### Requirement: Delete Control and Confirm Step
Every page view SHALL have a Delete control in its header. Choosing it SHALL open a focused confirm step that says the delete can't be undone and gives the number of answers, messages and comments not yet delivered (Held), which will be discarded. On a work page it SHALL also say that other sessions write rows there. While any answer of the page is Claimed, it SHALL say one is being delivered and keep Delete disabled.

#### Scenario: Work page warning (`delete_work_page_confirm_names_shared_rows`)
- **WHEN** you choose Delete on a work page
- **THEN** the confirm step says other sessions write rows on this page

#### Scenario: Delivery in progress (`delete_disabled_while_answer_claimed`)
- **WHEN** you choose Delete on a page with a Claimed answer, and the answer is then acked
- **THEN** Delete is disabled with the "being delivered" line, and becomes enabled once the page shows the answer taken

### Requirement: Sending a Delete
Confirming SHALL send `DELETE /api/pages/{id}` with the Held count the confirm step shows. On success the UI SHALL clear the page's staged work and go to the page list. On `answers_pending` it SHALL read the page again and show the confirm step with the new counts.

#### Scenario: Delete from the page (`delete_page_from_header_with_confirm`)
- **WHEN** you open a page with one Held message, choose Delete and confirm
- **THEN** the confirm step said it can't be undone and named one undelivered item, the UI goes to the page list, and the page is not listed in this or any other open tab

#### Scenario: Count changed while confirming (`delete_confirm_refreshes_when_new_answer_arrives`)
- **WHEN** the confirm step shows no Held answers and a message is then submitted over the socket, and, in a second round on a fresh page, the store is held with `/test-hooks/hold-store` for a few seconds, a message is submitted over the socket (not awaited), and then you confirm
- **THEN** in the first round the confirm step updates to one undelivered item; in the second, when the hold ends, the message is stored first, the delete is refused, the page is read again, and the confirm step shows one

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

### Requirement: Settings View
The UI SHALL have a Settings view at `/settings`, linked from the header, with the unattended switch. Turning it on SHALL show "Confirm in the dialog on your Mac" until the reply, then the result; turning it off SHALL need no confirm.

#### Scenario: Turn on and off (`settings_view_turns_unattended_on_and_off`)
- **WHEN** you press Turn On with a fake dialog that confirms, then Turn Off
- **THEN** the view reads on, then off, and a second tab's Settings view follows live

#### Scenario: Declined (`settings_view_shows_not_turned_on`)
- **WHEN** you press Turn On with a fake dialog that cancels
- **THEN** the view reads "Not turned on" and the setting is off

### Requirement: Unattended Mark on the Page
A page whose current version requested unattended reopen SHALL show "Unattended reopen requested" in its header, with "(off in Settings)" linking to `/settings` while the setting is off.

#### Scenario: Mark and hint (`page_shows_unattended_mark_and_off_hint`)
- **WHEN** a requested page is opened with the setting off, then the setting is turned on in another tab
- **THEN** the mark shows with the hint, then without it, with no reload

### Requirement: Run Banner and Stop
While the page's owner session has an open run, the page SHALL show "Running unattended since <time>" and a Stop button. Stop SHALL ask for confirmation ("Stop this run? The answers it started with, and any still waiting for this session, are set aside.") and then show "Stopped. <n> answers set aside." ("answer" when <n> is 1). Once a Stop lands, that run's banner SHALL not show again, after a reload or in another tab too. The banner SHALL appear and disappear live.

#### Scenario: Stop from the page (`run_banner_stop_ends_run`)
- **WHEN** a fake `claude` run is open for the page's session and you press Stop, then Stop Run
- **THEN** the result line shows, the banner disappears, and the run's answers show as set aside
