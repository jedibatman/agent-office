# Tasks: Add Listening Display

Work each group test-first: write the failing tests, see them fail, implement, see them pass, then commit (never signed). Each test is named in a spec scenario or below. See `design.md` for the constraints and interfaces.

Branch review tier: **T2** (a wire field, and an event sent outside a commit). Four reviewers.

## 0. Baseline

Review tier: T0 (no code).

- [x] 0.1 Fetch; if `origin/main` has moved past `ec545267`, merge it with one merge commit. Record what landed, and any branch touching the same files, under Ordering and Overlap in `design.md`. Test: `openspec validate add-listening-display --strict` passes
- [x] 0.2 Run the Acceptance commands on the untouched branch and record counts and any existing failure under Baseline in `design.md`. The e2e run needs Playwright's Chromium; ask the owner before downloading it. In `docs/roadmap.md`, mark the row in progress. Test: `sh scripts/docs/check-links.sh` passes

## 1. Service

Review tier: T2 (a wire field and an event).

- [ ] 1.1 `crates/ao-core/src/events.rs`: `ListeningChanged` and `EventBus::listening_changed` (D6), with the module comment ("Every committed change") allowing for it. `crates/ao-core/src/store.rs`: `snapshot`'s comment says why this event may land between its reads and does no harm. Tests in `crates/ao-core/tests/events.rs`: new `listening_changed_takes_the_next_seq` (sent between two publishes, it takes the `seq` between theirs), and `envelope_wire_format_is_snake_case` covers the new event
- [ ] 1.2 `crates/ao-core/src/model.rs` and `sessions.rs`: `OwnerStatus.not_listening_since_ms`, always `None` from the store. Test: the owner statuses built in `crates/ao-core/tests/sessions.rs` gain the field, and `owner_status_applies_stale_rule_and_reports_open_run` and `owner_status_reports_open_label_from_rule` pass
- [ ] 1.3 `crates/agent-office/src/service/waiters.rs`: the time since when, `fill`, and the event on the first join and last drop, sent after the lock is released. `service/mod.rs` makes it with the time at which it builds `AppState`, and `service/agent_api.rs` passes the bus to `join`. Tests: `not_listening_since_is_last_drop_or_start` in `waiters.rs`, where `counts_each_guard_and_removes_the_key_at_zero` becomes `counts_each_guard`; `first_and_last_wait_send_listening_changed` in `crates/agent-office/tests/service.rs`. These pass unchanged: `waiting_counts_events_subscriber_with_session`, `waiting_drops_when_subscriber_disconnects` and `waiting_is_zero_after_service_restart` in `service.rs`, and `waiting_counts_again_after_wait_reconnects` in `crates/agent-office/tests/cli.rs`
- [ ] 1.4 `crates/agent-office/src/service/browser_api.rs`: `list_pages`, `get_page` and `page_previews` call `Waiters::fill` after their store call, and the comments on the first two, which say everything matches one position, except this field. Tests in `crates/agent-office/tests/browser_api.rs`: `api_owner_reads_carry_not_listening_since`, `read_after_listening_event_shows_the_change` (each read finishes before the test changes the wait again); the owner keys asserted in `api_pages_includes_owner_sessions`, `api_page_includes_owner` and `api_page_previews_has_no_answers_tokens_or_folders` gain `not_listening_since_ms`
- [ ] 1.5 `crates/agent-office/src/service/runner.rs`: `names_session` returns none for the event. Tests: `listening_event_wakes_no_run_check` in `runner.rs`; `wait_ignores_listening_events` in `crates/agent-office/tests/cli.rs`. The two tests there that read the feed while a wait connects, `wait_ignores_session_and_pin_events` and `wait_ignores_reply_events`, skip `listening_changed` by its type wherever it falls

## 2. Browser

Review tier: T1.

- [ ] 2.1 `web/src/types.ts` gets the field and the event, and `web/src/agent/indicator.ts` the fourth state, `LISTENING_GRACE_MS` and its wake-up in `nextChangeAt`. Tests in `web/src/agent/indicator.test.ts`: `only_an_idle_session_reads_not_listening`, `ten_seconds_count_from_the_last_hook_too`, `clock_wakes_when_the_ten_seconds_end`; `next_change_at_is_earliest_stale_moment` gains owners with no wait. The owner fixtures gain the field in `web/src/live.test.ts`, `data/pageStore.test.ts`, `list/model.test.ts`, `find/match.test.ts`, `preview/PagePreview.test.ts`, `answer/staged.test.ts` and `blocks/BlocksPage.test.ts`
- [ ] 2.2 `web/src/live.ts` (the list and the page) and `web/src/data/pageStore.ts` read again on the event. Tests: `listening_changed_rereads_views_of_that_session` in `web/src/live.test.ts`, `store_rereads_watched_entries_on_listening_changed` in `web/src/data/pageStore.test.ts`
- [ ] 2.3 `web/src/icons/map.ts` gets `not-listening`; new `web/src/agent/AgentMark.vue` is used by `web/src/agent/AgentDot.vue` and `web/src/preview/CardDetails.vue`; `AgentDot.vue` gets `closed`, passed by `web/src/list/PageRow.vue` and `web/src/list/PageTile.vue` (D7); `web/src/app.css` draws the icon in `ink`, centred where the dot was. Tests: `every_mapped_icon_exists` in `web/src/icons/Icon.test.ts` lists the name; new `agent_mark_draws_a_dot_or_the_icon` in `web/src/agent/AgentMark.test.ts`; new `closed_hides_only_not_listening` in `web/src/agent/AgentDot.test.ts` (each of the four states, with and without `closed`)
- [ ] 2.4 `web/e2e/harness.ts` gets `listen`. Tests in `web/e2e/agent.spec.ts`, with Playwright's clock installed at the real time: `idle_session_without_a_wait_shows_unplugged` (also: the row's height and the places of its cells are the same as with the dot, and focus on the row's title stays), `indicator_follows_the_wait_live` (the service's clock is real, so it waits 11 real seconds after the last hook before opening the page, connects and ends the wait, lets the page read again, then fast-forwards 5 s and 6 s more; its own time limit is 60 s, since a closed stream can take 15 s to notice), `closed_pages_keep_the_dot_in_lists`, `restart_with_a_wait_running_stays_idle` (with the real `agent-office wait`)
- [ ] 2.5 Existing tests that expect plain "Idle", or measure the dot, hold a wait with `listen`, so a slow run can't change what they see: `agent_indicator_follows_turn_live` and `page_header_shows_made_by_line` in `web/e2e/agent.spec.ts`, `header_opens_the_session`, `header_has_no_control_without_a_link` and `agent_html_in_fields_renders_as_text` in `web/e2e/pages.spec.ts` (the last allows no SVG but the header buttons' icons; its selector stays as strict), `card_shows_row_fields_and_undelivered_line` and `card_opens_the_session` in `web/e2e/grid.spec.ts`. Test: they pass
- [ ] 2.6 Test in `web/e2e/a11y.spec.ts`: `not_listening_is_accessible` (axe finds nothing on a page, the list, the cards and an open page card in the new state, in light and dark). In `web/e2e/layout.spec.ts`, `list_rows_stack_in_narrow_windows` and `narrowest_window_card_footer_fits` also cover the new tooltip at 320 px, on a row and on a card: `listEachState` and `expectTipsFit` take the owner's state and the tooltip's text, since today they force a run and expect "Running unattended"

## 3. Docs

Review tier: T1.

- [ ] 3.1 `docs/architecture/runtime.md`: the event in the list under The Bus, that it alone follows no commit, who acts on it, and the time kept beside the count under Agents. `docs/architecture/concepts.md`: the Wait promise says the Owner UI shows an idle session with none, and rule 3 and the Change Feed's description allow for a change that is never stored. `docs/architecture/flows.md`: one line in the main flow on what the owner sees when no wait is connected. `docs/architecture/bindings/agent-host/claude-code.md`: the Wake row says the page, and lists for open pages, show an idle session with no wait
- [ ] 3.2 `DESIGN.md`: the state's words and names under Voice, the made-by line, the agent cell, the tiles, the page card, and the icon under Icons with the sentence on which agent marks aren't icons. `docs/guide.md`: the list's agent column and the Agent Indicator entry, with what "not listening" means, that lists mark open pages only while a closed page still says it when you point at its title in List, open it, or see it in the finder's preview, that answers are kept, that asking the session anything, or asking any desktop session to reconnect your sessions (link that section), brings it back, the 10 seconds, and that Unattended Reopen may still reach a closed session
- [ ] 3.3 Test for the group: `sh scripts/docs/check-links.sh` and `pnpm --dir web design:lint` pass

## 4. Acceptance

- [ ] 4.1 Run and record in `design.md`:
  - `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
  - `pnpm --dir web typecheck`, `pnpm --dir web test`, `pnpm --dir web build`, then `cargo build`
  - `pnpm --dir web e2e`, `pnpm --dir web design:lint`
  - `sh scripts/docs/check-links.sh`
  - `openspec validate add-listening-display --strict`

After the merge, on the installed release (tracked in the roadmap, not here): answer a page of an idle desktop session and time the gap between its wait ending and its turn starting; stop a session's wait and watch the icon come and go; look at the list after a service restart, at a moment the owner picks; and clear a session that has a wait running, then see what its old pages say.
