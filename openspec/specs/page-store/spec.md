# page-store Specification

## Purpose

Holds the pages agents publish: numbered versions of the agent's data, small live state that changes without a new version, per-type shapes adapted from the it-pages skill, hard limits so bad data is refused whole, and deletion that keeps a deleted id's version count.

## Requirements

### Requirement: Page Identity and Types
A page SHALL have an id matching `[a-z0-9-]{1,64}`, a type (options, decisions, plan, draft, checks, work or report), a title of at most 200 characters, an owning session and a current version number. The service SHALL own the type, title and version; they are not part of the published data.

#### Scenario: Title over 200 characters (`rejects_title_over_200_chars`)
- **WHEN** an agent publishes a page whose title is longer than 200 characters
- **THEN** the publish is refused and nothing is written

#### Scenario: Unknown page type is refused at the CLI (`invalid_type_exits_2_with_choices`)
- **WHEN** an agent runs `agent-office publish` with a type that is not one of the seven
- **THEN** the command exits 2 and lists the valid choices

### Requirement: Session Ids and Folders
A session id SHALL be 1 to 128 characters of `[A-Za-z0-9_-]`, not starting with `-`; publish, claim and the held count SHALL refuse any other with `InvalidData{path:"session"}`. A publish SHALL carry an absolute `folder` and `config_dir`, or be refused with `InvalidData{path}` naming the field.

#### Scenario: Bad session id (`rejects_bad_session_id`)
- **WHEN** an agent publishes with a session id that is empty, longer than 128 characters, starts with `-`, or holds anything but `A-Z`, `a-z`, `0-9`, `_` and `-`
- **THEN** the publish is refused with `InvalidData{path:"session"}` and nothing is written; ids such as `session-a` and UUIDs are accepted

#### Scenario: Relative folder (`rejects_relative_or_empty_folder`)
- **WHEN** an agent publishes with a relative or empty `folder` or `config_dir`
- **THEN** the publish is refused with `InvalidData{path:"folder"}` or `InvalidData{path:"config_dir"}` and nothing is written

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

### Requirement: A Page Keeps Its Type
Republishing an existing page under a different type SHALL fail with `InvalidData{path:"type"}` and change nothing.

#### Scenario: Republish under another type (`republish_with_different_type_is_refused`)
- **WHEN** an agent republishes an options page as a checks page
- **THEN** the publish fails with `InvalidData{path:"type"}` and the page is still an options page at version 1

### Requirement: Seeded State and Republish Rules
Initial state SHALL seed a page's state only when the page is created. For options, decisions, plan, draft and report pages, a new version SHALL clear `status`, `result` and `closed` in the same transaction. For checks and work pages, publishing SHALL never touch state.

#### Scenario: Republishing a work page keeps state (`republish_work_page_keeps_state`)
- **WHEN** a work page with live items is published again
- **THEN** its state is unchanged

#### Scenario: Republishing reopens a closed question page (`republish_reopens_closed_question_page`)
- **WHEN** a closed options page with a result and status is published again
- **THEN** `closed`, `result` and `status` are cleared, so the new round is open, and the state revision goes up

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
Every type SHALL accept the optional common fields `summary` (light Markdown), `item {name, url}`, `expires` (YYYY-MM-DD) and `submitLabel`. Data SHALL be stored as published; defaults (`other` true, `allowNote` true, decision `choices` Approve, Reject, Defer, `doneDays` 14, `staleHours` 48) SHALL be applied in validation, not written into the stored data.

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
State SHALL match its type: options, decisions, plan and draft hold `status`, `result`, `closed`, `updated`; checks holds `status`, `updated`, `order[]` and `steps` (state pending, running, pass, fail or skipped); work holds `items` keyed rows; report holds `status`, `closed`. `result` is `{heading, text, rows[{name, url?, outcome, note?}]}`.

#### Scenario: Check step with an unknown state (`rejects_check_step_with_unknown_state`)
- **WHEN** a checks page's state sets a step's state to a value outside pending, running, pass, fail or skipped
- **THEN** the publish or patch fails with `InvalidData` naming the path

### Requirement: Link Schemes on URL Fields
Any `url` or `pageUrl` field, in version data or in state, SHALL have the scheme http, https or mailto; otherwise the write SHALL fail with `InvalidData{path}` naming the field. How links and Markdown in `summary` are rendered belongs to M2.

#### Scenario: Disallowed scheme (`rejects_url_with_disallowed_scheme`)
- **WHEN** an agent publishes a decisions page whose ask has `url` set to a `javascript:` link
- **THEN** the publish fails with `InvalidData` whose path names that `url` field, and nothing is written

### Requirement: Page Listing
The store SHALL list every page as a summary: id, type, title, owning session, current version, state revision, whether it is closed, when it was created, when it last changed (`updated_ms`), when it was pinned (`pinned_ms`, null when not pinned), and how many of its answers are Held and how many Claimed.

#### Scenario: Every page is listed (`pages_lists_every_page`)
- **WHEN** three pages of different types have been published
- **THEN** the listing returns all three with their current versions

#### Scenario: Summary carries change time, pin and counts (`page_summary_has_change_time_pin_and_counts`)
- **WHEN** a page is published, patched and pinned, and has one Held and one Claimed answer
- **THEN** its summary's `updated_ms` equals the patch time its page view reports, and it has a `pinned_ms`, `held: 1` and `claimed: 1`, while another page's summary has `pinned_ms: null`, `held: 0` and `claimed: 0`

### Requirement: Page Deletion
Deleting a page SHALL remove, in one transaction, its page row, every stored version, its state and every answer of the page whatever its status, and SHALL record the id with its last version number in a deleted-page record. A failed delete SHALL change nothing. Unattended runs in `runs` SHALL be kept. A delete of an id with no page SHALL fail with `NotFound`.

#### Scenario: Everything goes together (`delete_removes_page_versions_state_and_answers`)
- **WHEN** a page with three versions, patched state and Taken and SetAside answers, whose session has a closed run recorded, is deleted by its owning session
- **THEN** the page, its versions, its state and its answers are gone, the run row is unchanged, the page no longer appears in the page list or in Waiting on You, and a read of the page fails with `NotFound`

#### Scenario: Unknown page (`delete_unknown_page_is_not_found`)
- **WHEN** a session deletes an id that has no page
- **THEN** it fails with `NotFound` and nothing is written

#### Scenario: Refusal writes nothing (`refused_delete_changes_nothing`)
- **WHEN** a delete is refused for any reason
- **THEN** the page, its versions, its state, its answers and the deleted-page records are unchanged and no event is sent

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
A publish SHALL update its session's `folder` and `config_dir` only while the session has never reported a hook; once a hook has reported, only hooks SHALL change them.

#### Scenario: Publish from a subfolder (`publish_does_not_move_hook_recorded_folder`)
- **WHEN** a session's hook recorded folder `/p` and it then publishes from `/p/sub`
- **THEN** its folder is still `/p`

#### Scenario: Publish-only session (`publish_sets_folder_before_any_hook`)
- **WHEN** a session that never sent a hook publishes from `/q` and then from `/q/sub`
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
