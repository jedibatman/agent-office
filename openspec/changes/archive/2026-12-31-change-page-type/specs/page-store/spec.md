# page-store Delta

## REMOVED Requirements

### Requirement: A Page Keeps Its Type
**Reason**: The next round of a conversation often needs another kind of page, and a new address strands the owner's link, comments and answers.
**Migration**: "A Page's Type Can Change", "Types That Never Change" and "Only the Owner Changes a Type" replace it. A refused change now fails with `TypeChangeRefused` instead of `InvalidData{path:"type"}`.

## MODIFIED Requirements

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

## ADDED Requirements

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
