# page-store Specification

## Purpose

Holds the pages agents publish: numbered versions of the agent's data, small live state that changes without a new version, per-type shapes adapted from the it-pages skill, hard limits so bad data is refused whole, and deletion that keeps a deleted id's version count.

## Requirements

### Requirement: Page Identity and Types
A page SHALL have an id matching `[a-z0-9-]{1,64}`, a type (options, decisions, plan, draft, checks, work, report or blocks), a title of at most 200 characters, an owning session and a current version number. The service SHALL own the type, title and version; they are not part of the published data.

#### Scenario: Title over 200 characters (`rejects_title_over_200_chars`)
- **WHEN** an agent publishes a page whose title is longer than 200 characters
- **THEN** the publish is refused and nothing is written

#### Scenario: Unknown page type is refused at the CLI (`invalid_type_exits_2_with_choices`)
- **WHEN** an agent runs `agent-office publish` with a type that is not one of the eight
- **THEN** the command exits 2 and lists the valid choices, `blocks` among them

### Requirement: Session Ids and Folders
A session id SHALL be 1 to 128 characters of `[A-Za-z0-9_-]`, not starting with `-`; publish, claim and the held count SHALL refuse any other with `InvalidData{path:"session"}`. The rule keeps an id safe as a single program argument and as a file name. A publish SHALL carry an absolute `folder` and `records_dir` (where the agent host keeps its records of the session), or be refused with `InvalidData{path}` naming the field.

#### Scenario: Bad session id (`rejects_bad_session_id`)
- **WHEN** an agent publishes with a session id that is empty, longer than 128 characters, starts with `-`, or holds anything but `A-Z`, `a-z`, `0-9`, `_` and `-`
- **THEN** the publish is refused with `InvalidData{path:"session"}` and nothing is written; ids such as `session-a` and UUIDs are accepted

#### Scenario: Relative folder (`rejects_relative_or_empty_folder`)
- **WHEN** an agent publishes with a relative or empty `folder` or `records_dir`
- **THEN** the publish is refused with `InvalidData{path:"folder"}` or `InvalidData{path:"records_dir"}` and nothing is written

### Requirement: Publishing Creates Numbered Versions
Publishing a new page id SHALL create version 1, or, for an id with a deleted-page record, the version after the recorded one. Publishing again under the same id SHALL create the next version. The store SHALL keep the last 10 versions of each page and prune older ones.

#### Scenario: New page (`publish_new_page_is_version_1_with_seeded_state`)
- **WHEN** an agent publishes a page id that does not exist and was never deleted, with optional initial state
- **THEN** the page is at version 1, its state equals the seeded state, and the state revision is 1

#### Scenario: Only the last 10 versions are kept (`keeps_last_10_versions`)
- **WHEN** a page is published more than 10 times
- **THEN** only the 10 most recent versions remain

### Requirement: Create-Only Publishing
When an agent publishes with create-only, publishing a page id that already exists SHALL fail with `Exists` and change nothing.

#### Scenario: Create-only on an existing page (`create_only_on_existing_page_is_exists`)
- **WHEN** an agent publishes with create-only to a page id that already exists
- **THEN** the publish fails with `Exists` and the page is unchanged

### Requirement: Seeded State and Republish Rules
Initial state SHALL seed a page's state only when the page is created. For options, decisions, plan, draft and report pages, a new version SHALL clear `status`, `result`, `closed` and `rewriting` in the same transaction. A version of another type SHALL leave the state empty. For checks and work pages, publishing SHALL never touch state.

#### Scenario: Republishing a work page keeps state (`republish_work_page_keeps_state`)
- **WHEN** a work page with live items is published again
- **THEN** its state is unchanged

#### Scenario: Republishing reopens a closed question page (`republish_reopens_closed_question_page`)
- **WHEN** a closed options page with a result and status is published again
- **THEN** `closed`, `result` and `status` are cleared, so the new round is open, and the state revision goes up

#### Scenario: Republishing ends a rewrite (`republish_clears_rewriting`)
- **WHEN** an options page and a report with `rewriting: true` are each published again
- **THEN** neither has `rewriting` in its state

#### Scenario: A new type starts with empty state (`type_change_empties_the_state`)
- **WHEN** an options page with `updated` set becomes a report, the report's `charts` are patched in, and it becomes a decisions page
- **THEN** the state is empty after each change with its revision raised, and a patch of `status` and `closed` succeeds each time

### Requirement: Take-Over by Another Session
Publishing an existing page from a different session SHALL take the page over: the page's owning session changes, the reply names the previous session (`took_over_from`), and the page's held answers are repointed to the new session at once. Answers the previous session has already claimed SHALL stay its claims, with its ack still valid, until they are acked or their lease expires; an expired one returns to Held under the new session.

#### Scenario: Another session publishes (`publish_from_other_session_takes_over_and_repoints`)
- **WHEN** session B publishes a page that session A owns, with answers held and claimed for A
- **THEN** the page belongs to B, the reply names A as `took_over_from`, A's held answers for that page now belong to B, and A's claimed answers stay claimed under A's claim token

### Requirement: No Take-Over During the Owner's Run
While a page's owning session has an open run (no end time), a publish from a different session SHALL be refused with `RunOpen` and change nothing. The owner itself MAY still republish during its run (owner decision 12/3/2026).

#### Scenario: Take-over refused during the owner's run (`takeover_refused_while_owner_run_is_open`)
- **WHEN** session B publishes a page owned by session A while A has an open run
- **THEN** it fails with `RunOpen`, the page keeps its owner, version, title and data, and A's held answers stay A's; a republish by A during the run still succeeds

#### Scenario: Take-over after the run ends (`takeover_allowed_after_run_closes`)
- **WHEN** A's open run is closed and B then publishes the page
- **THEN** B takes the page over and A's held answers now belong to B

### Requirement: Per-Type Version Data Shapes
Published data SHALL match its type's shape, adapted from the it-pages skill: unknown fields rejected, ids non-empty and unique within their list, required fields present. A mismatch SHALL fail with `InvalidData` naming the path. The service drops it-pages' `pattern`, `title`, `version`, `action` and `content` fields.

#### Scenario: Every adapted it-pages example publishes (`publishes_every_adapted_it_pages_example`)
- **WHEN** each adapted fixture in `crates/ao-core/tests/fixtures/` is published under its type
- **THEN** every publish succeeds

#### Scenario: Duplicate option ids (`rejects_options_with_duplicate_ids`)
- **WHEN** an options page has two options with the same id in one list
- **THEN** the publish fails with `InvalidData`

#### Scenario: Missing required field names its path (`rejects_missing_required_field_names_path`)
- **WHEN** an options page's first question has no `options`
- **THEN** the publish fails with `InvalidData{path:"questions[0].options"}`

#### Scenario: Report needs a format (`report_requires_format`)
- **WHEN** a report page is published without `format` (markdown or html)
- **THEN** the publish fails with `InvalidData`

### Requirement: Common and Default Data Fields
Every type SHALL accept the optional common fields `summary` (light Markdown), `item {name, url}`, `expires` (YYYY-MM-DD) and `submitLabel`. Data SHALL be stored as published; defaults (`other` true, `allowNote` true, an ask's choices, Approve and Reject, or Approve, Reject and Defer on an ask with no `ifRejected`, `doneDays` 14, `staleHours` 48) SHALL be applied in validation, not written into the stored data.

#### Scenario: Defaults apply in validation, not storage (`defaults_are_applied_in_validation_not_stored`)
- **WHEN** an options page omits `allowNote` and a question omits `other`, and a work page omits `doneDays` and `staleHours`
- **THEN** the publish succeeds, validation treats those fields as their defaults, and the stored data reads back exactly as published

### Requirement: Size and Structure Limits
Page data and page state SHALL each be at most 512 KiB, with JSON depth at most 32 and at most 20,000 JSON nodes. Depth and node count SHALL be checked before typed parsing, and depth SHALL also be checked on raw JSON text before it is parsed at all. Data or state over a limit SHALL be refused with `TooLarge{what}`, where `what` is `bytes`, `depth` or `nodes`, and nothing SHALL be partly written.

#### Scenario: Data over 512 KiB (`rejects_data_over_512_kib_without_partial_write`)
- **WHEN** an agent publishes data larger than 512 KiB
- **THEN** the publish fails with `TooLarge{what:"bytes"}` and no page, version or state row is written

#### Scenario: Depth over 32 (`rejects_depth_over_32`)
- **WHEN** an agent publishes data nested deeper than 32 levels
- **THEN** the publish fails with `TooLarge{what:"depth"}` and nothing is written

#### Scenario: Depth in raw text (`text_depth_scan_skips_strings`)
- **WHEN** raw JSON text is nested past the limit, or holds brackets only inside strings
- **THEN** the first is refused with `TooLarge{what:"depth"}` before parsing, and the second passes

#### Scenario: State over 512 KiB (`rejects_state_over_512_kib`)
- **WHEN** an agent seeds or patches state so it would be larger than 512 KiB
- **THEN** the write fails with `TooLarge{what:"bytes"}` and the state is unchanged

#### Scenario: Too many nodes (`rejects_more_than_20000_nodes`)
- **WHEN** an agent publishes data with more than 20,000 JSON nodes
- **THEN** the publish fails with `TooLarge{what:"nodes"}` and nothing is written

### Requirement: Live State Patches
State SHALL change by JSON merge patch without a new version: `null` deletes a key and arrays are replaced whole. The revision SHALL start at 1; each patch, and each republish that clears state, SHALL bump it. A patch with an `if_revision` that is not current SHALL fail with `RevisionMismatch{current}`. A patch whose result breaks the type's state shape SHALL write nothing.

#### Scenario: Merge and bump (`patch_state_merges_and_bumps_revision`)
- **WHEN** an agent patches a page's state
- **THEN** the patch is merged and the revision goes up by one

#### Scenario: Stale revision (`patch_state_with_stale_if_revision_fails`)
- **WHEN** an agent patches with an `if_revision` older than the current revision
- **THEN** the patch fails with `RevisionMismatch{current}` and the state is unchanged

#### Scenario: Null deletes one work row (`null_in_patch_deletes_work_row_only`)
- **WHEN** an agent patches a work page with one item key set to `null`
- **THEN** that row is removed and the other rows stay

#### Scenario: Bad shape writes nothing (`patch_state_rejecting_bad_shape_writes_nothing`)
- **WHEN** a patch would leave the state not matching the type's state shape
- **THEN** the patch fails and neither the state nor its revision changes

### Requirement: Per-Type State Shapes
State SHALL match its type: options, decisions, plan and draft hold `status`, `result`, `closed`, `rewriting`, `updated`; checks holds `status`, `updated`, `order[]` and `steps` (state pending, running, pass, fail or skipped); work holds `items` keyed rows; report holds `status`, `closed`, `rewriting` and `charts` (Report Chart State). `rewriting` is `true`, `false` or `null`. `result` is `{heading, text, rows[{name, url?, outcome, note?}]}`.

#### Scenario: Check step with an unknown state (`rejects_check_step_with_unknown_state`)
- **WHEN** a checks page's state sets a step's state to a value outside pending, running, pass, fail or skipped
- **THEN** the publish or patch fails with `InvalidData` naming the path

#### Scenario: Which pages can be rewritten (`rewriting_is_state_on_question_pages_and_reports_only`)
- **WHEN** `rewriting: true` is patched onto one page of each type, and `rewriting: "yes"` onto an options page
- **THEN** every question page and the report take it, and the checks page, the work page and the text fail with `InvalidData` naming `rewriting`

### Requirement: Link Schemes on URL Fields
Any `url` or `pageUrl` field, in version data or in state, SHALL have the scheme http, https or mailto; otherwise the write SHALL fail with `InvalidData{path}` naming the field. How links and Markdown in `summary` are rendered belongs to M2.

#### Scenario: Disallowed scheme (`rejects_url_with_disallowed_scheme`)
- **WHEN** an agent publishes a decisions page whose ask has `url` set to a `javascript:` link
- **THEN** the publish fails with `InvalidData` whose path names that `url` field, and nothing is written

### Requirement: Page Listing
The store SHALL list every page as a summary: id, type, title, owning session, current version, state revision, whether it is closed, whether it is being rewritten, when it was created, when it last changed (`updated_ms`), when it was pinned (`pinned_ms`, null when not pinned), and how many of its answers are Held and how many Claimed.

#### Scenario: Every page is listed (`pages_lists_every_page`)
- **WHEN** three pages of different types have been published
- **THEN** the listing returns all three with their current versions

#### Scenario: Summary carries change time, pin and counts (`page_summary_has_change_time_pin_and_counts`)
- **WHEN** a page is published, patched and pinned, and has one Held and one Claimed answer
- **THEN** its summary's `updated_ms` equals the patch time its page view reports, and it has a `pinned_ms`, `held: 1` and `claimed: 1`, while another page's summary has `pinned_ms: null`, `held: 0` and `claimed: 0`

#### Scenario: Being rewritten (`page_summary_and_preview_say_rewriting`)
- **WHEN** one of two pages has `rewriting: true`
- **THEN** its summary and its preview say `rewriting: true`, and the other's say `false`

### Requirement: Page Deletion
Deleting a page SHALL remove, in one transaction, its page row, every stored version, its state, every reply on the page, every answer of the page whatever its status, every record of which image its versions use, and every image left unused (Image Retention), and SHALL record the id with its last version number in a deleted-page record. A failed delete SHALL change nothing. Unattended runs in `runs` SHALL be kept. A delete of an id with no page SHALL fail with `NotFound`.

#### Scenario: Everything goes together (`delete_removes_page_versions_state_and_answers`)
- **WHEN** a page with three versions, patched state and Taken and SetAside answers, whose session has a closed run recorded, is deleted by its owning session
- **THEN** the page, its versions, its state and its answers are gone, the run row is unchanged, the page no longer appears in the page list or in Waiting on You, and a read of the page fails with `NotFound`

#### Scenario: Unknown page (`delete_unknown_page_is_not_found`)
- **WHEN** a session deletes an id that has no page
- **THEN** it fails with `NotFound` and nothing is written

#### Scenario: Refusal writes nothing (`refused_delete_changes_nothing`)
- **WHEN** a delete is refused for any reason
- **THEN** the page, its versions, its state, its answers and the deleted-page records are unchanged and no event is sent

#### Scenario: Replies go with the page (`delete_removes_replies`)
- **WHEN** a page with a thread (a message, two replies and a reply-back) is deleted, and a page is then published again under the same id
- **THEN** the replies and the thread's answers are gone, the new page lists no replies, and a reply that reuses an old reply's client id on the new page is stored as new

#### Scenario: Images go with the page (`delete_removes_page_images_in_the_same_transaction`)
- **WHEN** page A uses images X and Y, page B uses Y, X is added again just before the delete, and A is deleted
- **THEN** in the same transaction X's bytes (re-added or not) and every record of A's image use are gone, Y is still stored and B still serves it, a delete refused for answers pending leaves X, Y and every use record unchanged, and `PRAGMA foreign_key_check` returns no rows after each step

### Requirement: Who May Delete
A session SHALL delete only a page it owns; a delete from any other session SHALL fail with `NotOwner`. A person deleting from the browser MAY delete any page. A session deleting a work page SHALL pass force, or the delete SHALL fail with `Protected`; a person deleting from the browser needs no force (owner decisions, 12/4/2026).

#### Scenario: Another session's page (`delete_by_other_session_is_not_owner`)
- **WHEN** session B deletes a page that session A owns
- **THEN** it fails with `NotOwner` and the page is unchanged

#### Scenario: Work page without force (`delete_work_page_needs_force`)
- **WHEN** the owning session deletes a work page without force, and then with force
- **THEN** the first fails with `Protected` and changes nothing, and the second deletes the page

#### Scenario: Person deletes any page (`person_delete_ignores_owner_and_work_protection`)
- **WHEN** a person deletes a work page owned by session A, without force
- **THEN** the page is deleted

### Requirement: Deleted Ids Keep Counting Versions
Publishing an id that has a deleted-page record SHALL create the page at the recorded last version plus one, not version 1, and SHALL remove the record in the same transaction (owner decision, 12/4/2026). Create-only publishing of such an id SHALL succeed, since no page exists.

#### Scenario: Republish after delete (`republish_after_delete_continues_numbering`)
- **WHEN** a page at version 4 is deleted and the same id is published again
- **THEN** the new page is at version 5 with only that version stored, its state is the newly seeded state at revision 1, it has no answers, and the deleted-page record is gone

#### Scenario: Create-only after delete (`create_only_after_delete_succeeds`)
- **WHEN** a deleted id is published with create-only
- **THEN** the publish succeeds at the next version number

#### Scenario: Old answers are refused on the new page (`answer_for_deleted_page_version_is_stale_after_republish`)
- **WHEN** a page at version 2 is deleted, the id is published again (version 3), and an `Answer` for version 2 is submitted
- **THEN** it fails with `StaleVersion{current: 3}`, and a `Message` for version 2 fails with `VersionGone`

### Requirement: The Unattended Request Belongs to One Version
Every publish SHALL set the page's unattended-requested version to the new version when the publish carries the request, and clear it otherwise, for new and existing pages alike. The page view SHALL report `unattended_requested: true` only while that version is the current one, and SHALL no longer carry `confirmed_version`.

#### Scenario: Request then none (`unattended_request_is_cleared_by_plain_republish`)
- **WHEN** a page is published at version 1 with the request and again at version 2 without it
- **THEN** its unattended-requested version is empty and the view reads `unattended_requested: false`

#### Scenario: Take-over without the request (`takeover_without_request_clears_it`)
- **WHEN** session B takes over a requested page by publishing without the request
- **THEN** the page reads `unattended_requested: false`

### Requirement: Publish Keeps a Hook-Recorded Folder
A publish SHALL update its session's `folder` and `records_dir` only while the session has never sent a lifecycle signal; once a signal has reported, only signals SHALL change them.

#### Scenario: Publish from a subfolder (`publish_does_not_move_hook_recorded_folder`)
- **WHEN** a session's signal recorded folder `/p` and it then publishes from `/p/sub`
- **THEN** its folder is still `/p`

#### Scenario: Publish-only session (`publish_sets_folder_before_any_hook`)
- **WHEN** a session that never sent a signal publishes from `/q` and then from `/q/sub`
- **THEN** its folder is `/q/sub`

### Requirement: Last Change Time
A page's `updated_ms` SHALL be set to the time of each publish of it (new page or new version) and of each state patch, and SHALL be reported in its page view and its summary. Answers and pins SHALL NOT change it.

#### Scenario: Publish and patch set it (`publish_and_patch_set_updated_ms`)
- **WHEN** a page is published, patched and republished, with at least 5 ms between calls, and the time is read just before and just after each call
- **THEN** after each call its page view and summary read the same `updated_ms`, within that call's two times, so it goes up each step

#### Scenario: Answers and pins leave it (`answers_and_pins_leave_updated_ms`)
- **WHEN** a published page is answered, its answer claimed and acked, and the page pinned and unpinned, at least 5 ms later
- **THEN** its `updated_ms` still reads the publish time

### Requirement: Pins
A person SHALL be able to pin and unpin a page. Pinning an unpinned page SHALL set `pinned_ms` to now; unpinning SHALL clear it; pinning a pinned page or unpinning an unpinned one SHALL change nothing and send no event. A pin SHALL survive republishing and take-over, and SHALL go with the page when it is deleted, so a re-created id starts unpinned. Pinning an id with no page SHALL fail with `NotFound`. Agents have no way to pin.

#### Scenario: Pin and unpin (`pin_sets_and_clears_pinned_ms`)
- **WHEN** a page is pinned, pinned again at least 5 ms later, then unpinned
- **THEN** `pinned_ms` reads the first pin's time after both pins and null after the unpin, and exactly two `PagePinned` events were sent

#### Scenario: Pin is kept (`pin_survives_republish_and_takeover`)
- **WHEN** a pinned page owned by session A is republished by A and then by session B
- **THEN** it is still pinned with the same `pinned_ms`

#### Scenario: Re-created page (`recreated_page_starts_unpinned`)
- **WHEN** a pinned page is deleted and the same id is published again
- **THEN** the new page is not pinned

#### Scenario: Unknown page (`pin_unknown_page_is_not_found`)
- **WHEN** an id with no page is pinned
- **THEN** it fails with `NotFound` and nothing is written

### Requirement: Chart Blocks in Markdown Reports
Publishing a report whose `format` is `markdown` SHALL check every fenced code block whose info string's first word is `chart`: its text SHALL be one JSON object matching the chart spec, with unknown fields refused and each number read as the nearest double, as a browser reads it. A failure SHALL be `InvalidData` with a path starting `body.charts[<i>]`, where `<i>` counts chart blocks in body order. HTML-format reports and other fenced blocks SHALL not be checked.

#### Scenario: Valid charts publish (`publishes_markdown_report_with_chart_blocks`)
- **WHEN** a Markdown report holds a line chart block with two series, a bar chart block with categories and a scatter chart block with no series
- **THEN** the publish succeeds and the body is stored as published

#### Scenario: Bad chart names its path (`rejects_chart_block_naming_its_path`)
- **WHEN** a Markdown report's second chart block has a first series whose `y` is the string `"1,2"`
- **THEN** the publish fails with `InvalidData{path:"body.charts[1].series[0].y"}` and nothing is written

#### Scenario: Not JSON (`rejects_chart_block_that_is_not_json`)
- **WHEN** a Markdown report's only chart block holds text that is not a JSON object
- **THEN** the publish fails with `InvalidData{path:"body.charts[0]"}`

#### Scenario: Numbers read as the browser reads them (`chart_numbers_parse_like_the_browser`)
- **WHEN** a line chart's `x` is `[0.5438068417439498, 0.5438068417439496957385246]`, or an axis has `min` 0.5438068417439497 and `max` 0.5438068417439496957385246
- **THEN** the publish fails at `body.charts[0].series[0].x[1]`, or at `body.charts[0].x.min`

#### Scenario: HTML reports and other blocks are not checked (`html_report_chart_markup_is_not_checked`)
- **WHEN** an HTML report holds `<pre><code class="language-chart">not json</code></pre>` and a fenced `chart` block that is not JSON, and a Markdown report holds a fenced `json` block that is not valid JSON
- **THEN** both publishes succeed

### Requirement: Chart Spec Fields
A chart spec SHALL hold `id` (1–64 of `[a-z0-9-]`, unique among the report's chart blocks), `type` (`line`, `bar` or `scatter`) and `title` (1–200 characters), and MAY hold `x` and `y` axes (`label` at most 80 characters, `unit` at most 24, `scale` `linear` or `log`, finite `min` below `max`; a bar chart's `x` takes only `label` and `unit`) and `series`.

#### Scenario: Spec fields checked (`rejects_bad_chart_spec_fields`)
- **WHEN** two chart blocks share an id, or a block has an upper-case id, type `pie`, an empty title, `y.min` above `y.max`, a bar chart with `x.scale`, or an unknown field
- **THEN** each publish fails with `InvalidData` naming the offending field's path

### Requirement: Chart Series Rules
A chart's `series` SHALL hold at most 8 series (3 for scatter), each `{name, x?, y}` with a name of 1–80 characters unique in the chart, `y` numbers or `null` with at most 50,000 points, and `x` the same length as `y`: numbers for line and scatter, strings of 1–80 characters for bar. A line's `x` SHALL never go down. A bar chart's series SHALL share one length and one `x`, with at most 100 categories.

#### Scenario: Series rules checked (`rejects_chart_series_breaking_type_rules`)
- **WHEN** a scatter block has 4 series, or a line block's `x` goes down, or a bar block's series differ in length, or a bar series' `x` is one number, or a series' `x` is shorter than its `y`
- **THEN** each publish fails with `InvalidData` naming the offending path

### Requirement: Report Chart State
A report's state MAY hold `charts`: an object keyed by chart id (1–64 of `[a-z0-9-]`), each value `{series}` with at most 8 series, names of 1–80 characters unique in the chart, `y` numbers or `null`, `x` all numbers or all strings (each 1–80 characters) of the same length as `y`, and at most 50,000 points per series. Errors SHALL name the path, such as `charts["loss"].series[0].x`. A new version that is still a report SHALL keep `charts`.

#### Scenario: Chart state patches (`report_chart_state_patches_and_replaces_series`)
- **WHEN** an agent patches a report's state with `{"charts": {"loss": {"series": [...]}}}` twice, the second time with a longer series
- **THEN** both patches succeed, the stored series is the second one whole, and the revision goes up by one each time

#### Scenario: Bad chart state names its path (`rejects_bad_chart_state_naming_its_path`)
- **WHEN** a patch sets `charts["loss"].series[0].x` to a list one shorter than its `y`, or `charts["loss"].series[0].y` to a string, or uses a chart key with an upper-case letter
- **THEN** the patch fails with `InvalidData` naming that path (bracketed, as `charts["loss"]`), and neither the state nor its revision changes

#### Scenario: Chart state survives a new version (`republish_report_keeps_chart_state`)
- **WHEN** a report with `charts` in its state and `closed: true` is published again
- **THEN** `closed` and `status` are cleared and `charts` is unchanged

### Requirement: Block Page Data
A `blocks` page's version data SHALL hold the common fields, `blocks` (1 or more blocks, drawn in order) and `allowNote` (default true). A block SHALL be an object with a `type` from the catalogue (Content Blocks, Input Blocks) and that type's fields; unknown fields SHALL be refused. Any block MAY have `id` and `showIf`. Failures SHALL be `InvalidData` naming the path through the tree, such as `blocks[3].blocks[0].options[2].id`.

#### Scenario: Every block type publishes (`publishes_block_page_with_every_block_type`)
- **WHEN** a blocks page holds one of each content and input type, a group holding a group, and a `showIf` on a later input
- **THEN** the publish succeeds and the data reads back exactly as published, with no defaults written into it

#### Scenario: Unknown block type or field (`rejects_unknown_block_type_naming_its_path`)
- **WHEN** a page's third block has type `chart`, or a `toggle` inside a group has an unknown field `colour`
- **THEN** each publish fails with `InvalidData` at `blocks[2].type` or `blocks[0].blocks[1].colour`, and nothing is written

### Requirement: Content Blocks
Content blocks SHALL be `text` (`body`, light Markdown), `callout` (`tone` `info`, `warning` or `risk`; `body`), `table` (`columns`, `rows`, `caption?`; each row as long as `columns`, cells strings, numbers or `null`), `code` (`language`, `source`, `title?`), `diff` (`patch`, `title?`), `image` (`images`, `caption?`; see Image Block Fields) and `group` (`title`, `blocks` 1 or more, `folded` default false).

#### Scenario: Bad content blocks (`rejects_bad_content_blocks`)
- **WHEN** a callout has tone `danger`, a table row is shorter than its columns, or a group holds no blocks
- **THEN** each publish fails with `InvalidData` naming the offending path

### Requirement: Input Blocks
Input blocks SHALL be `choice` (`options`, `other` default false), `multi` (`options`, `min` default 1, `max` default the option count), `field` (`multiline`, `maxLength` 1–4,000 default 4,000, `placeholder?`), `number` (`min?`, `max?`, `step?` above 0, `unit?`, `control` `box` or `slider`, `default?`), `date` (`min?`, `max?`, `default?`), `toggle` (`default?`) and `rows` (`columns`, `rows` of `{id, cells}`, `choices` 1–8 strings, `note` default false), options in the options page's shape.

#### Scenario: Input defaults stay unwritten (`block_defaults_apply_in_validation_not_storage`)
- **WHEN** a page omits `allowNote`, a multi's `min` and `max`, a field's `maxLength` and a number's `control`, and is answered with every option of the multi
- **THEN** the publish succeeds, the stored data reads back exactly as published, and the answer is accepted

### Requirement: Block Ids and Labels
Every input SHALL have `id`, `label` (1–200 characters), `help?` (light Markdown) and `optional` (default false). An input's `label`, a group's `title`, a `text` or `callout` block's `body`, an option's `name` and each `rows` choice SHALL hold more than white space. Ids SHALL match `^[a-z0-9_-]{1,64}$`; block ids SHALL be unique across the page, groups included, option ids within their input and row ids within their `rows` block.

#### Scenario: Ids checked (`rejects_bad_block_ids`)
- **WHEN** an input has no `id`, two blocks share an id (one inside a group), an id holds an upper-case letter, two options of one input share an id, or two rows of one `rows` block share an id
- **THEN** each publish fails with `InvalidData` naming the offending path

#### Scenario: Blank display text refused (`rejects_blank_block_display_text`)
- **WHEN** a label is a space, a group's title is empty or spaces, a text or callout body is blank, an option's name is blank, or a `rows` choice is a space
- **THEN** each publish fails with `InvalidData` naming that field, while text with spaces around its words publishes

### Requirement: Block Page Limits
A blocks page SHALL hold at most 300 blocks and 100 inputs, counted across groups, with groups nested at most 3 deep, at most 50 options per input, `table` at most 20 columns and 500 rows, and `rows` at most 20 columns and 200 rows. Text lengths SHALL count Unicode code points. Every number on the page SHALL be within ±1e15. The page's byte, depth and node limits still apply.

#### Scenario: Over a limit (`rejects_block_page_over_limits`)
- **WHEN** a page has 301 blocks, or 101 inputs, or a group 4 deep, or 51 options in an input, or a table row shorter than its columns, or a label of 201 code points, or a number of 2e15
- **THEN** each publish fails with `InvalidData` naming the path (the page's `blocks` for the counts) and nothing is written, while a label of 200 code points made of emoji publishes

### Requirement: Block Pages Publish Only When Answerable
Publishing SHALL refuse, with `InvalidData` and its path: `min` above `max` on `number` or `date`; a `multi` whose `min` is below 1 or above `max`, or whose `max` is above its option count; a `default` out of bounds, or for `number` off its step (`|(v − base)/step − round((v − base)/step)| ≤ 1e-9`, `base` being `min` or 0); a slider without `min` and `max`; duplicate `rows.choices`; a `default` inside a folded group; a date that is not a real calendar date.

#### Scenario: Unanswerable inputs refused (`rejects_unanswerable_block_inputs`)
- **WHEN** a page has a number with `min` 5 and `max` 1, a multi with `min` 3 over 2 options, a number default 2.5 on step 1 from `min` 0, a slider without `max`, a toggle default inside a folded group, or a date bound `2026-02-31`
- **THEN** each publish fails with `InvalidData` naming the offending field's path

#### Scenario: Steps and numbers compare as floats (`step_check_uses_float_tolerance`)
- **WHEN** a number has `min` 0.1, `step` 0.1 and `default` 0.3, and another has `min` 0, `max` 10.0 and `default` 10
- **THEN** both publish

### Requirement: Show-If at Publish
A block's `showIf` SHALL be one of `{input, equals}`, `{input, in}`, `{input, includes}` or `{input, answered}` on an input that comes earlier in reading order (a depth-first walk). The form SHALL fit the input: `equals` and `in` on `choice` (option ids), `number` (numbers), `date` (dates) and `toggle` (booleans); `includes` on `multi` (an option id); `answered` on every input. Anything else SHALL fail with `InvalidData` at `blocks[i].showIf` or a field inside it.

#### Scenario: Unknown or later input (`rejects_show_if_on_later_or_unknown_input`)
- **WHEN** a block's `showIf` names an input that comes after it, the block itself, or no input
- **THEN** the publish fails with `InvalidData{path:"blocks[<i>].showIf.input"}`

#### Scenario: Form that does not fit (`rejects_show_if_form_that_does_not_fit_input`)
- **WHEN** a `showIf` uses `equals` on a `multi`, `includes` on a `choice`, `equals` with an option id the choice lacks, `in` with a string on a number input, or `answered` with a string, or a test written as `null` (alone or beside another test)
- **THEN** each publish fails with `InvalidData` naming the path inside `showIf` (`showIf.equals` for an `equals` of `null`)

### Requirement: Block Page State
A blocks page's state SHALL take the question-page shape (`status`, `result`, `closed`, `rewriting`, `updated`), and a new version SHALL clear `status`, `result`, `closed` and `rewriting` in the same transaction, as for options pages.

#### Scenario: Question state (`block_page_takes_question_state_and_republish_clears_it`)
- **WHEN** a blocks page's state is patched with `result` and `closed: true`, and then with `steps`, and the page is published again
- **THEN** the first patch succeeds, the second fails with `InvalidData{path:"steps"}`, and the new version's state has no `status`, `result` or `closed`

### Requirement: Code and Diff Block Fields
A `code` block's `language` SHALL be 1–40 code points holding more than white space, and any value SHALL be accepted: a language the UI doesn't know is drawn uncoloured. A `code` block's `source` and a `diff` block's `patch` SHALL hold more than white space. A `title` SHALL be 1–200 code points holding more than white space. The service SHALL NOT parse a patch. Failures SHALL be `InvalidData` naming the field's path.

#### Scenario: Fields checked (`rejects_bad_code_and_diff_blocks`)
- **WHEN** a code block has no `language`, a `language` of 41 code points, a blank `source` or an unknown field `lines`, or a diff block has a blank `patch`, a blank `title` or a `language`
- **THEN** each publish fails with `InvalidData` at that field's path, such as `blocks[0].source`, and nothing is written

#### Scenario: Any language, any patch text (`code_and_diff_blocks_take_any_language_and_patch_text`)
- **WHEN** a code block has `language` `"cobol-85"` and a diff block's `patch` is text that is not a unified diff
- **THEN** the publish succeeds and the data reads back exactly as published

### Requirement: Code and Diff Block Limits
A `code` block's `source` and a `diff` block's `patch` SHALL each be at most 256 KiB (262,144 bytes as UTF-8) and at most 5,000 lines, counting a line per line break plus one, and not counting a break that ends the text. Over a limit SHALL fail with `InvalidData` naming the field. The page's byte, depth and node limits and the block count still apply.

#### Scenario: Over a limit (`rejects_code_and_diff_blocks_over_limits`)
- **WHEN** a code block's `source` is 262,145 bytes, or has 5,001 lines, or a diff block's `patch` has 5,001 lines
- **THEN** each publish fails with `InvalidData` at `blocks[0].source` or `blocks[0].patch`, and nothing is written

#### Scenario: At the limits (`code_block_at_its_limits_publishes`)
- **WHEN** a code block's `source` has exactly 5,000 lines ending in a line break, and another's is 262,144 bytes of multi-byte characters on one line
- **THEN** both publish

### Requirement: Images on Options and Asks
Every option (in options, plan and draft questions and in block `choice` and `multi` inputs) and every decisions-page ask SHALL accept an optional `images` list of 1 to 4 frames, checked as Image Frame Fields says. Data SHALL be stored as published, and answers SHALL still name options by id only.

#### Scenario: Images publish on every option kind and on asks (`publishes_images_on_options_asks_and_block_inputs`)
- **WHEN** an options page, a plan page, a draft page's question, a blocks page's `choice` and `multi` inputs and a decisions page's ask each carry one frame of an uploaded image, one option carries three labelled frames, and the blocks page also holds an `image` block inside a group
- **THEN** every publish succeeds and the data reads back exactly as published

### Requirement: Image Frame Fields
A frame SHALL be `{asset, alt, label?, cover?}`: `asset` 64 lowercase hexadecimal characters (an uploaded image's SHA-256); `alt` 1–500 code points; `label` 1–40 code points; both holding more than white space; `cover` a boolean. In a list of two or more frames every frame SHALL have a `label`, and the labels SHALL differ. An empty list, an unknown field or a bad value SHALL fail with `InvalidData` naming the path, such as `questions[0].options[1].images[0].alt`.

#### Scenario: Bad frames refused (`rejects_bad_image_frames`)
- **WHEN** an option has `images: []`, five frames, a frame without `alt`, a blank `alt`, an `alt` of 501 code points, an `asset` of 63 characters or with an upper-case letter, two frames with no `label`, two frames with the same `label`, a `label` of 41 code points, a `cover` of `"yes"`, `1` or `null`, or an unknown field `src`
- **THEN** each publish fails with `InvalidData` at that field's path and nothing is written

### Requirement: Image Block Fields
An `image` block SHALL hold `images` (1 to 4 frames, checked as Image Frame Fields says) and `caption?` (1–200 code points holding more than white space), with the usual `id` and `showIf`. No frame of it SHALL have `cover` `true`. It SHALL be a content block: no value, never required.

#### Scenario: Image block checked (`rejects_bad_image_blocks`)
- **WHEN** an image block has no `images`, a blank `caption`, a `caption` of 201 code points, or a second frame with `cover` `true`
- **THEN** each publish fails with `InvalidData` at that field's path, such as `blocks[0].images` or `blocks[0].images[1].cover`

### Requirement: Image References Exist at Publish
Every `asset` a publish names SHALL be an image the store holds at the moment of the publish, checked in the publish's own transaction. The first unknown one, in reading order, SHALL fail the publish with `InvalidData` naming its path, such as `asks[2].images[0].asset`, and nothing SHALL be written.

#### Scenario: Unknown image refused (`rejects_publish_naming_an_unknown_image`)
- **WHEN** an options page names an `asset` that was never uploaded, or one the prune or a page delete has removed
- **THEN** the publish fails with `InvalidData{path:"questions[0].options[0].images[0].asset"}` and no page, version, state or image-use row is written

### Requirement: Image Upload Checks
The store SHALL accept an image only when its first bytes are a PNG, JPEG or WebP signature, whatever name or type the sender gives, reading its width and height from its header. An image SHALL be at most 2 MiB (2,097,152 bytes) and 4,096 pixels a side. Another type, or a header that can't be read, SHALL fail with `InvalidData{path:"body"}`; too many bytes with `TooLarge{what:"asset"}`; a side over 4,096 with `TooLarge{what:"asset_pixels"}`. A refusal SHALL write nothing.

#### Scenario: Type by magic bytes (`asset_type_comes_from_magic_bytes`)
- **WHEN** a PNG, a baseline JPEG, a progressive JPEG and the three WebP kinds (lossy, lossless and extended) are added, and then a GIF, an SVG, a PDF, a text file and a PNG cut off inside its header
- **THEN** the first six are stored with `image/png`, `image/jpeg` and `image/webp` and their true width and height, and each of the rest fails with `InvalidData{path:"body"}`

#### Scenario: Size and sides (`asset_limits_are_2_mib_and_4096_px`)
- **WHEN** a PNG of exactly 2,097,152 bytes, one of 2,097,153 bytes, one 4,096 by 4,096 pixels and one 4,097 by 1 pixels are added
- **THEN** the first and third are stored, the second fails with `TooLarge{what:"asset"}`, the fourth with `TooLarge{what:"asset_pixels"}`, and nothing is written for either refusal

### Requirement: Images Stored Once by Content
An image SHALL be stored once, keyed by the SHA-256 of its bytes, whichever pages use it. Adding bytes the store already holds SHALL store nothing new, SHALL restart that image's 24-hour clock (Image Retention), and SHALL return the same id with `existing` true.

#### Scenario: Same bytes, one copy (`same_bytes_are_stored_once`)
- **WHEN** the same PNG is added twice and two pages use it
- **THEN** both adds return the same id, the second with `existing: true`, and the store holds one copy

### Requirement: Image Retention
An image SHALL be kept while any kept version of any page uses it. When a publish prunes versions, or a delete removes a page, every image those versions used that no kept version now uses SHALL be removed in that transaction, even one added again since. The hourly prune SHALL remove an image no kept version uses 24 hours after it was last added. A page SHALL never serve an image its kept versions don't use.

#### Scenario: Kept while a kept version uses it (`image_is_kept_while_a_kept_version_uses_it`)
- **WHEN** version 1 of a page uses image X and versions 2 to 10 don't, and then version 11 is published
- **THEN** X is stored through version 10, and the publish of version 11, which prunes version 1, removes X in its own transaction

#### Scenario: Shared images survive (`image_used_by_another_page_survives_a_prune`)
- **WHEN** image X is used by page A's version 1 and by page B, and A's version 1 is pruned
- **THEN** X is still stored and B still uses it

#### Scenario: Unused uploads go after 24 hours (`prune_removes_unused_uploads_after_24_hours`)
- **WHEN**, with times passed to `add_asset_at` and `prune_assets`, image X is added and never used, image Y is added and used, image Z is added 25 hours before the prune and again 1 hour before it, and, after all the adds, the prune runs 24 hours and 1 minute after X was added
- **THEN** a prune at 23 hours and 59 minutes after X's add removes nothing; the prune at 24 hours and 1 minute removes X and keeps Y and Z; and a prune of nothing removes nothing and writes nothing

### Requirement: Page Image Budget
The distinct images a page's kept versions use SHALL add up to at most 16 MiB (16,777,216 bytes), counted after the publish's own pruning. A publish over it SHALL fail with `TooLarge{what:"page_assets"}` and nothing SHALL be written.

#### Scenario: Budget counted across kept versions (`page_image_budget_counts_distinct_images_in_kept_versions`)
- **WHEN** a page's versions use eight different 2 MiB images in total, then a new version adds a ninth, and then another page publishes the same nine
- **THEN** the eighth image's publish succeeds at exactly 16 MiB, the ninth's fails with `TooLarge{what:"page_assets"}` and writes nothing, a version that reuses images already counted adds nothing, and the other page fails the same way while the first page is untouched

### Requirement: Recommended Options Say Why
An option (in options, plan and draft questions and in block `choice` and `multi` inputs, groups included) SHALL accept a `why` in light Markdown. A publish SHALL fail with `MissingWhy`, naming the path of the first one, when an option with `recommended` true has no `why` or one of only white space, and with `StrayWhy` at the `why` of an option that isn't recommended. Nothing SHALL be written then.

#### Scenario: Reasons publish on every option kind (`publishes_recommended_options_with_a_why`)
- **WHEN** an options, a plan and a draft page's question and a blocks page's `choice`, and `multi` inside a group, each recommend an option with a `why`
- **THEN** every publish succeeds and the data reads back exactly as published

#### Scenario: No reason (`rejects_a_recommendation_without_a_why`)
- **WHEN** each of those options has no `why`, or a blank one
- **THEN** each publish fails with `MissingWhy` at its path, such as `questions[0].options[1].why` or `blocks[0].blocks[1].options[0].why`, and no page or version is written

#### Scenario: Reason without a recommendation (`rejects_a_why_on_an_option_not_recommended`)
- **WHEN** an option with `recommended` false or left out has a `why`
- **THEN** the publish fails with `StrayWhy` at that `why`

### Requirement: Stored Pages Need No Reasons
The check for a `why` SHALL run at publish only. A version stored without one SHALL still be read, answered and commented on.

#### Scenario: Page from before the check (`page_without_whys_still_takes_answers_and_comments`)
- **WHEN** a stored options page recommends an option with no `why`, and gets a Submit and a comment on that option
- **THEN** both are held for its session

### Requirement: Yes-or-No Asks
On a page without `confirmOnly`, an ask without `choices` SHALL be a yes-or-no card with the buttons Approve and Reject. A publish SHALL fail with `UnclearChoice`, naming the path of the first fault, when such an ask's `reason` or `ifRejected` (both light Markdown) is missing or only white space. Nothing SHALL be written then.

#### Scenario: Yes-or-no card (`publishes_a_yes_or_no_ask`)
- **WHEN** an ask with `reason` and `ifRejected` and no `choices` is published
- **THEN** the publish succeeds and the data reads back exactly as published

#### Scenario: Missing text (`rejects_a_yes_or_no_ask_without_its_reasons`)
- **WHEN** an ask without `choices` has no `reason`, a blank one, no `ifRejected`, or a blank one
- **THEN** each publish fails with `UnclearChoice` at `asks[0].reason` or `asks[0].ifRejected`, and no page or version is written

### Requirement: Asks With Named Choices
An ask's `choices` MAY be 2 to 4 objects `{name, effect, recommended?, why?}`: `name` 1 to 80 characters, `effect` light Markdown, neither blank. A recommended choice SHALL need a `why`, and no other SHALL take one, as Recommended Options Say Why says for options. A page MAY hold these beside yes-or-no asks.

#### Scenario: Choice card (`publishes_an_ask_with_named_choices`)
- **WHEN** an ask with three named choices, one recommended with a `why`, and an ask with two and none recommended are published
- **THEN** the publish succeeds and the data reads back exactly as published

#### Scenario: Reasons on choices (`rejects_a_named_choice_whose_why_is_missing_or_stray`)
- **WHEN** a recommended choice has no `why`, and another ask's choice that isn't recommended has one
- **THEN** the publishes fail with `MissingWhy` at `asks[0].choices[0].why` and `StrayWhy` at its path

### Requirement: Unclear Named Choices Refused
A publish SHALL fail with `UnclearChoice` at its path when an ask has fewer than 2 or more than 4 named choices; when a `name` is over 80 characters; when `name` or `effect` is blank, or repeats another's in the ask, whatever the case and white space; when a `name` is Approve, Reject, Defer, Yes or No in any case, or ends in "(Recommended)"; when a second one is recommended; or when the ask also has `reason` or `ifRejected`.

#### Scenario: Unclear choices (`rejects_unclear_named_choices`)
- **WHEN** an ask has one choice, five, a blank `effect`, two equal names, two equal effects, a choice named `approve` or `Later (Recommended)`, two recommended choices, or a `reason` or `ifRejected` beside its choices
- **THEN** each publish fails with `UnclearChoice` at that path, such as `asks[0].choices[1].effect`, and nothing is written

#### Scenario: Not a mark (`takes_a_choice_named_after_recommended_settings`)
- **WHEN** a choice is named `Use the Recommended Settings`
- **THEN** the publish succeeds

### Requirement: Malformed Choices Explained
An ask's `choices` that aren't all strings or all objects of the named fields, or lack a required one, a draft's `recommend` that is any other value, `recommended` on an ask or a draft, and `confirmOnly` on an ask SHALL fail a publish with `UnclearChoice` at the path, not `InvalidData`.

#### Scenario: Malformed (`malformed_choices_and_picks_are_unclear`)
- **WHEN** an ask's `choices` mix a string and an object, or an object has no `effect` or an unknown `id`; a draft's `recommend` is `change` or `true`; `recommended` is on an ask or a draft; and `confirmOnly` is on an ask
- **THEN** each publish fails with `UnclearChoice` at its path, such as `asks[0].choices` for the mix and `asks[0].choices[1].id`, and nothing is written

### Requirement: Plain Choices Only to Confirm Facts
A decisions page MAY set `confirmOnly` to true. Each of its asks SHALL then have `choices` as 2 or more strings that differ in more than case and white space and aren't blank, none of them Approve, Reject or Defer in any case or ending in "(Recommended)", and no `ifRejected`. A publish SHALL fail with `UnclearChoice` at its path otherwise, and when an ask on any other page has `choices` as strings.

#### Scenario: Confirming facts (`publishes_plain_choices_on_a_confirm_only_page`)
- **WHEN** a page with `confirmOnly` has asks with the choices Looks Right, Question and Change Needed
- **THEN** the publish succeeds

#### Scenario: Plain choices elsewhere (`rejects_plain_choices_without_confirm_only`)
- **WHEN** a page without `confirmOnly` has an ask with string choices, and a page with it has an ask with no `choices`, with objects, or with the string Approve or `Ship (Recommended)`
- **THEN** each publish fails with `UnclearChoice` at that ask's `choices`, or at the string

### Requirement: Drafts Name the Recommended Verdict
A draft MAY have `recommend`, `approve` or `skip`. A publish SHALL fail with `UnclearChoice` at `drafts[i].recommend` when a page holds two or more drafts and one has none, and at `drafts[i].why` when a draft with `recommend` has no `why` or a blank one.

#### Scenario: Several drafts (`drafts_on_a_page_of_several_name_their_pick`)
- **WHEN** a page with two drafts recommends approving one and skipping the other, each with a `why`; then one leaves out `recommend`; then one leaves out its `why`
- **THEN** the first publishes, and the others fail with `UnclearChoice` at that field

#### Scenario: One draft (`a_single_draft_may_leave_out_its_pick`)
- **WHEN** a page with one draft has no `recommend`
- **THEN** the publish succeeds

### Requirement: Decisions Stored Before Named Choices
The checks on asks and drafts that fail with `UnclearChoice` SHALL run at publish only. A stored ask with neither `choices` nor `ifRejected` SHALL have the choices Approve, Reject and Defer, and one with string `choices` SHALL have those, on any page. Such versions SHALL still be read, answered and commented on.

#### Scenario: Page from before the change (`decisions_stored_before_named_choices_still_work`)
- **WHEN** a stored decisions page has an ask with no `choices` or `ifRejected` and one with string choices, and gets a Submit picking Defer and one of the strings, and a comment on an ask; and a stored page of two drafts with no `recommend` gets a Submit
- **THEN** all are held for their session

### Requirement: A Publish Names Its Host
A publish SHALL carry the publishing session's host beside its folder and records folder, and SHALL store all three under the same rule: only while the session has never sent a lifecycle signal (see `session-tracking`, Sessions Record Their Host).

#### Scenario: Folder and host move together (`publish_sets_host_with_the_folder`)
- **WHEN** a session that never sent a signal publishes from `/q` under `host-a` and then from `/r` under `host-b`
- **THEN** its folder is `/r` and its host `host-b`; after a signal from `host-a` in `/p`, a third publish from `/r` under `host-b` changes neither

### Requirement: A Page's Type Can Change
Publishing an existing options, decisions, plan, draft, report or blocks page as another of these six SHALL make its next version, of that type, under the same id, and the reply SHALL name the type it changed from. The page's type SHALL be its current version's. The version's data SHALL be checked as the new type.

#### Scenario: Every pair (`page_changes_between_every_pair_of_round_types`)
- **WHEN** the owning session publishes a page of each of the six types as each of the other five
- **THEN** each publish gives the next version, the page and the page list read as the new type, and the reply names the old one

#### Scenario: Same type (`same_type_reports_no_type_change`)
- **WHEN** the owning session publishes a page again as the type it has
- **THEN** the reply names no earlier type

#### Scenario: Data of the old type (`type_change_checks_data_as_the_new_type`)
- **WHEN** an options page is published as a plan with options data
- **THEN** it fails with `InvalidData` and the page is still an options page on its old version

### Requirement: Types That Never Change
A checks or work page SHALL keep its type, and no other page SHALL become one, since their rows are live state that a change would erase. Such a publish SHALL fail with `TypeChangeRefused` and change nothing.

#### Scenario: To and from live rows (`checks_and_work_pages_keep_their_type`)
- **WHEN** a work page with rows is published as options, and an options page as checks
- **THEN** both fail with `TypeChangeRefused`, and both pages keep their type, version and state

### Requirement: Only the Owner Changes a Type
A publish of another type from a session that doesn't own the page SHALL fail with `TypeChangeRefused` and change nothing. Once that session has taken the page over by publishing it in its own type, it MAY change the type.

#### Scenario: Another session (`other_session_cannot_change_a_type`)
- **WHEN** session B publishes session A's options page as a plan, then as options, then as a plan
- **THEN** the first fails and the page is still A's, the second takes it over, and the third changes its type

### Requirement: Versions Keep Their Type
Each version SHALL keep the type it was published as, and reading an earlier version SHALL give that type with its data. Versions stored before types could change SHALL have their page's type.

#### Scenario: Earlier version (`earlier_version_reads_with_its_own_type`)
- **WHEN** an options page has become a plan
- **THEN** version 1 reads as options with its data, and version 2 as a plan

#### Scenario: Stored before (`migration_0013_gives_versions_and_answers_their_pages_type`)
- **WHEN** a database of schema 12 with pages of every type, several versions and answers is opened
- **THEN** every version and answer has its page's type, and every other value is unchanged

### Requirement: Keep Questions on Pages Setting
The store SHALL keep one on or off setting, Keep Questions on Pages, off until the owner turns it on. Setting it to the state it is in SHALL change nothing and send no event.

#### Scenario: Off, on, on again (`ask_on_pages_setting_starts_off_and_changes_once`)
- **WHEN** a new database is opened and the setting is turned on twice
- **THEN** it reads off, then on, and one event is sent

### Requirement: One Cover per List
At most one frame of an option's or ask's `images` SHALL have `cover` `true`, which marks the frame its card shows. A second SHALL fail with `InvalidData` at its own path, such as `questions[0].options[1].images[2].cover`. `false` SHALL mean the same as leaving `cover` out, and a cover on an only frame SHALL be accepted.

#### Scenario: A cover publishes (`publishes_a_cover_on_options_and_asks`)
- **WHEN** an option of each kind and a decisions-page ask carry the frames Before and After with `cover` `true` on After, another has `cover` `false` on both, and another has one frame with `cover` `true`
- **THEN** every publish succeeds and the data reads back exactly as published

#### Scenario: Two covers refused (`rejects_a_second_cover`)
- **WHEN** an option's or ask's first and third frames both have `cover` `true`
- **THEN** the publish fails with `InvalidData` at the third frame's `cover` and nothing is written
