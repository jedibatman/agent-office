# Spec Delta: Page Store

## MODIFIED Requirements

### Requirement: Page Listing
The store SHALL list every page as a summary: id, type, title, owning session, current version, state revision, whether it is closed, when it was created, when it last changed (`updated_ms`), when it was pinned (`pinned_ms`, null when not pinned), and how many of its answers are Held and how many Claimed.

#### Scenario: Every page is listed (`pages_lists_every_page`)
- **WHEN** three pages of different types have been published
- **THEN** the listing returns all three with their current versions

#### Scenario: Summary carries change time, pin and counts (`page_summary_has_change_time_pin_and_counts`)
- **WHEN** a page is published, patched and pinned, and has one Held and one Claimed answer
- **THEN** its summary's `updated_ms` equals the patch time its page view reports, and it has a `pinned_ms`, `held: 1` and `claimed: 1`, while another page's summary has `pinned_ms: null`, `held: 0` and `claimed: 0`

## ADDED Requirements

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
