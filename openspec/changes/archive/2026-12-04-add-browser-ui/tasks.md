# Tasks: Add Browser UI (M2)

Work each group test-first: write the failing tests, run them and expect FAIL, implement, run them and expect PASS, then commit with the given message (never signed). Rust tests use a temporary home and port 0. Playwright tests start their own service through `web/e2e/harness.ts`. See `design.md` for interfaces and decisions. Groups run in order; each ends with its own tests passing.

UI commands, run from the repo root: `pnpm --dir web install --frozen-lockfile` once (and `pnpm --dir web exec playwright install chromium`), then `pnpm --dir web build` (writes `web/dist/`), `pnpm --dir web typecheck` (`vue-tsc`), `pnpm --dir web test` (Vitest), `pnpm --dir web e2e` (Playwright, Chromium, against `target/debug/agent-office` unless `AO_BIN` is set; run `pnpm --dir web build` and `cargo build` first). "The e2e steps" below means those three commands.

## 1. Pairing Store

Review tier: T3 (secrets: pairing codes and browser session tokens).

- [x] 1.1 Write the failing tests in `crates/ao-core/tests/browser.rs`: `hash_secret_is_sha256_hex`, `pair_code_redeems_once`, `expired_pair_code_is_refused`, `unknown_pair_code_is_not_found_and_writes_nothing`, `redeem_creates_session_with_hash_only`, `session_idle_30_days_is_invalid`, `session_use_updates_last_seen_at_most_once_a_minute` (asserts `Refreshed` then `Valid`), `prune_removes_idle_sessions_and_spent_codes`, `secret_hash_debug_hides_value`; run `cargo test -p ao-core --test browser` and expect FAIL
- [x] 1.2 Implement `crates/ao-core/src/browser.rs` per `design.md` D2 (add `sha2` to `crates/ao-core/Cargo.toml`; export from `lib.rs`); verify `cargo test -p ao-core --test browser` passes
- [x] 1.3 Write the failing test `comment_offsets_beyond_report_are_accepted` in `crates/ao-core/tests/answers.rs` (offsets past the report's text accepted; `start > end` refused); run it and expect PASS: M1 already checks only `start > end`, so this is a regression test that pins the `answers` spec delta
- [x] 1.4 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 1.5 Commit "Add pairing codes and browser sessions to the store"

## 2. Browser Access Layer

Review tier: T3 (authentication: cookie, pairing route, Host/Origin guard; the CSP).

- [x] 2.1 Write the failing tests in `crates/agent-office/tests/browser_api.rs` (spawns a service on a temp home with port 0; a helper sends TCP requests with `Host: 127.0.0.1:<port>`, `Origin` and `X-Agent-Office: 1` unless a test leaves them out): `pair_code_is_43_chars_and_stored_hashed`, `pair_codes_route_is_socket_only`, `pair_sets_httponly_strict_cookie_on_api_path`, `pair_with_unknown_code_is_401`, `pair_code_redeems_once_over_http`, `api_without_cookie_is_401`, `wrong_host_is_421`, `foreign_origin_is_403`, `api_without_custom_header_is_403`, `shell_carries_csp_and_security_headers`, `errors_and_api_carry_csp`, `deep_link_serves_index_html`, `unknown_asset_is_404`, `healthz_needs_no_cookie`, `pairing_logs_no_codes_or_tokens`, `session_idle_30_days_is_401` (sets the session's `last_seen_ms` 31 days back with the `rusqlite` dev-dependency before the request), `active_session_cookie_is_refreshed` (same technique, 61 s back), `prune_timer_runs_browser_prune` (uses `AGENT_OFFICE_SWEEP_MS`-style override `AGENT_OFFICE_PRUNE_MS`, read in every build, intended for tests); run `cargo test -p agent-office --test browser_api` and expect FAIL
- [x] 2.2 Update M1's tests for the guard and the shell: in `crates/agent-office/tests/common/mod.rs` make `tcp_request` send `Host: 127.0.0.1:<port>` (the socket helper keeps its own Host); in `crates/agent-office/tests/service.rs` change `port_zero_writes_actual_port` so `GET /pages` and `GET /ping` over TCP expect the shell (200, `text/html`) and `POST /healthz` and `POST /pages` expect the JSON 404 `not_found`, still with nothing in the log; run `cargo test -p agent-office --test service` and expect FAIL until 2.4
- [x] 2.3 Create `crates/agent-office/build.rs` per `design.md` D3 (Embedding) and add `include_dir` and `base64` to `crates/agent-office/Cargo.toml` (`sha2` as a dev-dependency: the service hashes through `ao_core::hash_secret`); verify `cargo build` passes with and without `web/dist/`, and `cargo build --release` without `web/dist/` fails with the message in D3
- [x] 2.4 Implement `crates/agent-office/src/service/browser_auth.rs` and `crates/agent-office/src/service/shell.rs`, and wire them in `crates/agent-office/src/service/{mod.rs,agent_api.rs}` per `design.md` D3 (layer order, `tcp_router(state, port)`, socket `POST /pair-codes`, the hourly `prune_browser` with the `AGENT_OFFICE_PRUNE_MS` override); verify `cargo test -p agent-office --test browser_api` passes and `cargo test -p agent-office --test service` still passes
- [x] 2.5 Run `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 2.6 Commit "Serve the app shell with pairing, guards and a strict CSP"

## 3. Browser API Routes

Review tier: T3 (authorization: browser submits are the only person-made answers, which M4 trusts to wake sessions; new HTTP routes).

- [x] 3.1 Add to `crates/agent-office/tests/browser_api.rs` the failing tests `unknown_api_route_is_404_after_auth`, `api_body_over_64_kib_is_413`, `api_pages_lists_summaries_and_waiting_in_one_read`, `api_page_includes_answers_without_tokens`, `api_page_renders_markdown_report`, `api_page_passes_html_report_unchanged`, `api_submit_is_person_made`, `api_submit_rejects_made_by_person_field`, `api_submit_to_old_version_is_409_stale_version`, `api_resubmit_same_client_id_returns_same_id`, `api_events_stream_delivers_page_changed`, `api_events_lagged_subscriber_gets_resync`, `api_events_without_cookie_is_401`, `api_refused_submit_logs_no_content`, in `crates/agent-office/tests/service.rs` `socket_submit_is_still_never_person_made_with_browser_routes`, and in `crates/ao-core/tests/answers.rs` `same_client_id_from_other_channel_is_client_id_reused` (dedupe also matches who made it; 12/3/2026); run `cargo test -p agent-office --test browser_api` and expect FAIL
- [x] 3.2 Implement `crates/agent-office/src/service/browser_api.rs` per `design.md` D4 (add `pulldown-cmark` with default features off and `html` on); share the SSE body with the socket's `/events` in `crates/agent-office/src/service/agent_api.rs`; verify `cargo test -p agent-office --test browser_api --test service` passes
- [x] 3.3 Run `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 3.4 Commit "Add the browser API: pages, answers and events"

## 4. Open Command

Review tier: T3 (secrets: the pairing code must stay out of every process's arguments).

- [x] 4.1 Write the failing tests in `crates/agent-office/tests/cli.rs`: `open_print_prints_pairing_url`, `open_print_without_page_uses_root`, `open_print_is_absent_in_release` (a `#[cfg(not(debug_assertions))]` test, run in the acceptance step with `cargo test --release`), `open_passes_url_on_stdin_not_argv` (sets `AGENT_OFFICE_TEST_OPENER` to a small script that writes its arguments and stdin to a temp file), `open_launcher_failure_exits_1`, `open_launcher_timeout_exits_1` (these five, apart from the release test, are `#[cfg(debug_assertions)]`, as M1's debug-only CLI tests are, so a release run never launches the real `osascript`), `open_bad_page_id_exits_2`, `open_exits_4_when_service_unreachable`, `open_needs_no_session`; run `cargo test -p agent-office --test cli` and expect FAIL
- [x] 4.2 Implement `crates/agent-office/src/cli/open.rs` and add `open` to `crates/agent-office/src/cli/mod.rs` per `design.md` D5; verify `cargo test -p agent-office --test cli` passes
- [x] 4.3 Run `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check`; expect PASS
- [x] 4.4 Commit "Add agent-office open"

## 5. Web Scaffold and Live Data

Review tier: T3 (reads the pairing code from the fragment and posts it; also new dependencies, the Vue build settings that keep the CSP intact, reconnect timing and catch-up).

- [x] 5.1 Create `web/package.json` (scripts `dev`, `build`, `"typecheck": "vue-tsc --noEmit"`, `"test": "vitest run"`, `e2e`), `web/tsconfig.json` (strict), `web/vite.config.ts` (`@vitejs/plugin-vue` with `template.compilerOptions.hoistStatic: false`, `build.outDir` `dist`, hashed assets under `assets/`, dev proxy for `/api`), `web/index.html` (one module script, one stylesheet, nothing inline), `web/playwright.config.ts` (Chromium, one worker), `packageManager: "pnpm@<installed version>"` and exact dependency versions in `web/package.json`, and `web/pnpm-lock.yaml` from `pnpm --dir web install` (no dependency install scripts allowed unless the build fails without one; an allowed one goes in `onlyBuiltDependencies` in `web/pnpm-workspace.yaml` and is recorded in `design.md` Settled; pnpm's "Ignored build scripts" warning for esbuild is expected and not a failure); verify `pnpm --dir web build` writes `web/dist/index.html` with no inline script or style
- [x] 5.2 Write the failing Vitest tests: `web/src/events.test.ts` `parses_id_and_data_frames`, `reports_down_and_reconnects_with_backoff`, `stops_and_reports_unpaired_on_401`, `open_then_drop_keeps_backing_off`, `aborts_the_response_when_a_frame_fails` (review, 12/3/2026); `web/src/share.test.ts` `only_lock_holder_opens_the_stream`, `followers_receive_broadcast_envelopes`, `new_leader_reopens_and_signals_reread`, `reopens_the_stream_after_pairing`, `pairing_in_another_tab_restarts_the_leader`, `paired_message_rereads_every_tab`, `joining_tab_hears_the_leaders_outage` (fake `navigator.locks` and `BroadcastChannel`); `web/src/live.test.ts` `applies_only_events_after_snapshot_seq`, `new_boot_triggers_reread`, `resync_triggers_reread`, `coalesces_rereads_to_one_in_flight`, `tracks_newest_version_from_events`, `retries_failed_reread_with_backoff`, `pairing_rereads_every_view`; `web/src/api.test.ts` `sends_custom_header_and_same_origin_credentials`, `maps_error_body_to_api_error`, `marks_unpaired_on_401`; `web/src/build.test.ts` `build_never_stringifies_static_templates`, `build_inlines_no_assets` (review, 12/3/2026); run `pnpm --dir web test` and expect FAIL
- [x] 5.3 Write `web/e2e/harness.ts` per `design.md` D6 and the failing Playwright tests in `web/e2e/live.spec.ts`: `pairs_from_fragment_and_wipes_it` (since review, 12/3/2026, also: the hash is already empty when the code is posted, and the code is in no request as sent, `history.state` or web storage), `unpaired_browser_sees_pairing_notice`, `new_page_appears_live`, `service_restart_catches_up`, `eight_tabs_all_update_live`, `closing_leader_tab_hands_stream_over`, `csp_header_is_exact_on_the_shell` (asserts the exact CSP string from the `browser-access` spec, with `trusted-types dompurify vue`, and that loading the app reports no `securitypolicyviolation`, Trusted Types included; also that one of the app's real `/assets/*.js` files is served with `Content-Type: text/javascript` and `Cache-Control: public, max-age=31536000, immutable`); run `pnpm --dir web build`, `cargo build`, then `pnpm --dir web e2e` and expect FAIL
- [x] 5.4 Implement `web/src/{types.ts,api.ts,events.ts,share.ts,live.ts,main.ts,router.ts,App.vue,app.css}` (including `shareEvents`) and `web/src/views/{PageList,Waiting,NotPaired,PageView}.vue` (PageView shows the title and raw type name only; group 6 fills it in) per `design.md` D6; verify `pnpm --dir web test`, `pnpm --dir web typecheck` and the e2e steps (`pnpm --dir web build`, `cargo build`, `pnpm --dir web e2e`) pass
- [x] 5.5 Commit "Add the web app shell with live data"

## 6. Page Types and Safe Rendering

Review tier: T3 (the boundary between agent data and the UI: design Anti-Goal "agent text runs as script").

- [x] 6.1 Write the failing Vitest tests: `web/src/text/links.test.ts` `allows_http_https_mailto_only`, `refuses_javascript_data_relative_and_leading_space`; `web/src/text/markdown.test.ts` (mounts `Markdown` with `@vue/test-utils`) `renders_lists_tables_code_and_links`, `raw_html_token_renders_as_text`, `image_renders_as_link`, `unsafe_link_renders_as_plain_text`; `web/src/pages/defaults.test.ts` `applies_it_pages_defaults`; and `web/src/no-html-sinks.test.ts` `web_src_has_no_html_sinks` (scans `web/src/**/*.{ts,vue}` for `v-html`, `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`, `eval(`, `new Function`, a `template:` option and `vue.esm-bundler`, allowing none; files matching `*.test.*` are skipped, since tests name the sinks); run `pnpm --dir web test` and expect FAIL
- [x] 6.2 Copy the M1 fixtures from `crates/ao-core/tests/fixtures/` into `web/e2e/fixtures/` (or read them in place) and write the failing Playwright tests in `web/e2e/pages.spec.ts`: `each_page_type_renders_from_fixture`, `agent_html_in_fields_renders_as_text` (listens for dialogs, console errors and `securitypolicyviolation` events, and asserts none), `markdown_javascript_link_is_plain_text`, `closed_page_shows_result_and_disables_choices`; run the e2e steps and expect FAIL
- [x] 6.3 Implement `web/src/text/{links.ts,Markdown.ts}` `web/src/answer/types.ts` (the `Staged` and `Marks` types only) and `web/src/pages/{PageHeader,QuestionCard,ResultBox,Options,Decisions,Plan,Draft,Checks,Work}.vue` per `design.md` D7 (read-only drawing and staging controls; Submit wiring comes in group 7); verify `pnpm --dir web test`, `pnpm --dir web typecheck` and the e2e steps pass
- [x] 6.4 Commit "Draw the six page types from their data"

## 7. Staging, Submit and Version Safety

Review tier: T2 (retry and timing code; the version-safety rules of design Answering step 4).

- [x] 7.1 Write the failing Vitest tests: `web/src/answer/carry.test.ts` `marks_new_and_changed_items`, `carries_picks_whose_ids_exist`, `drops_picks_whose_option_is_gone`, `clears_picks_on_changed_items`, `draft_edit_carries_only_if_agent_text_unchanged`, `changed_draft_text_clears_verdict_even_unedited`, `changed_draft_edit_goes_to_earlier_edits`, `drops_edit_when_draft_becomes_non_editable` (added in review); `web/src/answer/payloads.test.ts` one test per type `builds_options_payload`, `builds_decisions_payload`, `builds_plan_payload`, `builds_draft_payload`, plus `omits_note_when_allow_note_false`, `requires_other_text`, `other_answer_goes_only_in_other`, `requires_note_on_request_changes`, `requires_note_on_draft_change`, `refuses_approve_over_limit`, `allow_partial_needs_one_decision`, `ignores_edit_on_non_editable_draft` (added in review); `web/src/answer/outbox.test.ts` `retries_network_errors_with_same_client_id`, `stops_on_4xx`, `retries_at_once_on_reconnect`, `when_settled_gives_a_later_view_the_result` (added in review); `web/src/answer/staged.test.ts` `saves_and_restores_by_page`, `clears_on_success_closed_or_gone`; run `pnpm --dir web test` and expect FAIL
- [x] 7.2 Write the failing Playwright tests in `web/e2e/answer.spec.ts`: `answers_each_question_type_end_to_end` (answers options, decisions, plan and draft, then checks `agent-office take` output: kind, payload, version and `by_person` true), `submit_names_the_missing_question`, `closed_page_disables_submit`, `race_banner_names_saved_version`, `staged_choices_carry_over_and_changes_are_highlighted`, `submit_disabled_until_version_shown_is_current` (holds the page read with `page.route`), `stale_refusal_reloads_and_keeps_staged_choices` (holds the submit with `page.route` while the CLI publishes version 2), `outbox_retries_with_same_client_id` (stops and restarts the harness service with `restart(svc)`, tries to press Submit again while it waits, and checks one answer is stored), `reload_keeps_staged_choices_and_draft_edits`, `answer_sent_after_leaving_and_returning_is_handled_once` (added in review: outage, Submit, leave and come back in the app, service returns; the banner shows, staged work is cleared and one answer is stored); run the e2e steps and expect FAIL
- [x] 7.3 Implement `web/src/answer/{staged.ts,carry.ts,payloads.ts,outbox.ts}` and wire Submit, gating, the race banner and the stale reload into `web/src/views/PageView.vue` per `design.md` D8; verify `pnpm --dir web test`, `pnpm --dir web typecheck` and the e2e steps pass
- [x] 7.4 Commit "Stage, submit and guard answers by version"

## 8. Messages, Answer Status and Waiting on You

Review tier: T2 (new exported components over routes and rules from groups 3 and 7).

- [x] 8.1 Write the failing Vitest test `web/src/answer/status.test.ts` `status_words_per_answer_status` and the failing Playwright tests in `web/e2e/status.spec.ts`: `answer_status_goes_held_then_taken`, `message_box_sends_message_answer` (on a checks page), `message_over_4000_chars_is_blocked_in_ui`, `waiting_on_you_updates_live`; run them and expect FAIL
- [x] 8.2 Implement `web/src/answer/{AnswerList,MessageBox}.vue` and finish `web/src/views/Waiting.vue` and the header count per `design.md` D9; verify `pnpm --dir web test`, `pnpm --dir web typecheck` and the e2e steps pass
- [x] 8.3 Commit "Add messages, answer status and Waiting on You"

## 9. Reports and Comments

Review tier: T3 (the HTML sanitiser for agent-written reports).

- [x] 9.1 Write the failing Vitest tests (jsdom): `web/src/report/sanitize.test.ts` `strips_scripts_handlers_forms_frames_svg_math_style_link_meta_base`, `drops_style_id_name_class_attributes`, `keeps_only_absolute_http_https_mailto_links_with_noopener`, `drops_same_origin_and_loopback_links`, `replaces_images_with_alt_text`, `returns_fragment_not_string`; `web/src/report/anchor.test.ts` `offsets_count_utf16_units_over_text_nodes`, `range_of_round_trips_anchor_of`, `quote_limit_counts_scalar_values`, `locate_falls_back_to_nearest_quote`, `read_anchor_checks_shape`; run `pnpm --dir web test` and expect FAIL
- [x] 9.2 Write the failing Playwright tests in `web/e2e/report.spec.ts`: `report_with_script_onerror_and_javascript_link_runs_nothing` (dialogs, console errors, `securitypolicyviolation` events and a `window.__pwned` canary all absent, other than the blocked `<base>` (D10); none of the listed elements in the shadow root), `markdown_report_renders_table_in_shadow_root`, `report_styles_do_not_leak_to_site`, `comment_on_selected_report_text` (selects with the mouse, sends, checks `take` output and the highlight); run the e2e steps and expect FAIL
- [x] 9.3 Implement `web/src/report/{sanitize.ts,anchor.ts,ReportView.vue,report.css}` and route report pages to `ReportView` per `design.md` D10; verify `pnpm --dir web test`, `pnpm --dir web typecheck` and the e2e steps pass
- [x] 9.4 Commit "Add sanitised reports with comments"

## 10. M2 Acceptance and Docs

Review tier: T1 (a timing test and docs; the whole branch's review is T3, step 6 of the workflow).

- [x] 10.1 Write `web/e2e/perf.spec.ts` `page_load_p95_under_200ms`: publish a plan page from the fixture, open it 20 times from a fresh navigation, measure from `performance.timeOrigin` to the moment the plan's first section heading is visible, and assert the 95th percentile is under 200 ms; run it on an idle Mac and record the numbers here
  - **Result (12/3/2026).** Passed. The test pairs once, then opens the plan page in a new tab 20 times; an init script notes `performance.now()` when the `h2` "1. Gate the Ingress" is first in the DOM and visible (`checkVisibility`), and p95 is the nearest rank (19th of 20). Release binary (`AO_BIN=target/release/agent-office`, built after `pnpm --dir web build`): min 73.7 ms, median 76.1 ms, p95 81.0 ms, max 93.6 ms. Debug binary, for comparison: min 72.5 ms, median 75.7 ms, p95 79.1 ms, max 79.7 ms. Measured on the owner's Mac with other sessions open, so not proven idle.
- [x] 10.2 Update `README.md` (build: `pnpm --dir web install --frozen-lockfile`, `pnpm --dir web build`, `cargo build --release`; use: `agent-office service install`, then `agent-office open`) and the M2 row and M2 section of `docs/roadmap.md` (status, link to this change, and the owner's 12/3/2026 change from Preact to Vue with pnpm); no other roadmap section
- [x] 10.3 Run the full acceptance from a clean checkout of the branch and record the results here: `pnpm --dir web install --frozen-lockfile`, `pnpm --dir web build`, `pnpm --dir web typecheck`, `pnpm --dir web test`, `cargo build`, `pnpm --dir web e2e`, `cargo test --workspace`, `cargo test --release -p agent-office --test service --test cli`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `openspec validate add-browser-ui --strict`; all pass
  - **Result (12/3/2026).** All pass, run in a scratch worktree detached at 472aa23 (removed afterwards), in this order:

    | Command | Result |
    |---|---|
    | `pnpm --dir web install --frozen-lockfile --offline` | Pass (from the local pnpm store; lockfile up to date) |
    | `pnpm --dir web build` | Pass |
    | `pnpm --dir web typecheck` | Pass |
    | `pnpm --dir web test` | Pass: 19 files, 80 tests |
    | `cargo build` | Pass |
    | `pnpm --dir web e2e` | Pass: 30 tests (debug binary; load p95 78.0 ms) |
    | `cargo test --workspace` | Pass: 249 passed, 1 ignored (`claimer_process`, a helper process run by `concurrent_claimers_get_each_answer_once`) |
    | `cargo build --release` | Pass |
    | `cargo test --release -p agent-office --test service --test cli` | Pass: 63 passed, 1 ignored (the same helper); includes `open_print_is_absent_in_release` |
    | `AO_BIN=target/release/agent-office pnpm --dir web exec playwright test perf` | Pass: min 71.0 ms, median 72.4 ms, p95 74.2 ms, max 97.8 ms |
    | `cargo clippy --all-targets -- -D warnings` | Pass |
    | `cargo fmt --check` | Pass |
    | `openspec validate add-browser-ui --strict` | Pass |

    No test failed or needed a rerun.
- [x] 10.4 Manual check: `cargo build --release`, `target/release/agent-office service install`, `agent-office open`; verify Chrome opens paired with the address bar showing no `#pair=`, publish an options fixture, answer it in Chrome, and see it Taken after `agent-office take`; record the result here
  - Result (12/4/2026, owner-approved run, release build at 8fcda67): passed. `service install` copied the binary, wrote the LaunchAgent and started the service; `agent-office open` printed `{"opened":true}`, the service logged `browser paired`, and Chrome showed the page list at `127.0.0.1:4790` with no `#pair=` in the address bar. Publishing `m2-manual-check` (options) added it to the open tab's Waiting on You without a reload. Answering It Works in Chrome showed "Your answer was saved." with the answer Held; `agent-office take` returned it with `by_person: true`, and the page then showed it Taken.
- [x] 10.5 Commit "Record M2 acceptance"

## 11. Branch Review Fixes

Review tier: T2 (fixes from the branch review, 12/3/2026; each test fails before its fix).

- [x] 11.1 A plan's header gets a print, `p:summary` (its `title`, `item` and `summary`), so a header change marks it Changed and clears a staged plan verdict: `web/src/answer/{staged.ts,carry.ts}`, `web/src/pages/PageHeader.vue`; tests `carry.test.ts` `clears_picks_on_changed_items` (a summary-only change now clears the verdict; the note still carries), `plan_header_change_clears_verdict` and the Playwright test `plan_summary_change_clears_staged_approve` in `web/e2e/answer.spec.ts`
- [x] 11.2 The cookie check tries up to four well-shaped `ao_session` values, so a cookie set by another port on 127.0.0.1 can't shadow the real one: `crates/agent-office/src/service/browser_auth.rs`; tests `shadowing_cookie_does_not_lock_out` and `session_cookie_values_are_capped` in `crates/agent-office/tests/browser_api.rs`, `reads_up_to_four_session_cookies` in `browser_auth.rs`
- [x] 11.3 A read that fails with a 4xx still reads again for a relevant change buffered while it was in flight: `web/src/live.ts`; test `live.test.ts` `failed_read_keeps_buffered_change`
- [x] 11.4 Two tabs submitting the same staged work for the same version share one client id, kept in the staged record, and a tab sees another tab's pending answer through `storage` events: `web/src/answer/{staged.ts,types.ts}`, `web/src/views/PageView.vue`; tests `staged.test.ts` `second_tab_reuses_client_id`, `other_tab_pending_shows_through_storage` and the Playwright test `two_tabs_store_one_answer` in `web/e2e/answer.spec.ts`
- [x] 11.5 The sink scan exempts link drawers by path under `web/src` (`text/SafeLink.ts`, `text/Markdown.ts`), not by file name: `web/src/no-html-sinks.test.ts` `web_src_has_no_html_sinks` (its self-check refuses a same-named file elsewhere)
- [x] 11.6 Docs: `design.md` Risks gains the cookie shadowing and `made_by_person` lines, `README.md` says how to remove a paired browser by hand, and `proposal.md` names M1's dedupe change
- [x] 11.7 Another tab's answer on its way is only a note ("Submitted in another tab"), never a lock, since that tab may close before its reply; the note goes on a new version; work from a `storage` event is not written back: `web/src/views/PageView.vue`; tests `staged.test.ts` `silent_other_tab_does_not_lock_submit`, `other_tab_pending_shows_through_storage` (now also the racing clear) and the Playwright test `two_tabs_store_one_answer` (the open tab submits too)
- [x] 11.8 Work saved before the plan header had a print marks the header Changed, not New: `web/src/answer/carry.ts`; test `carry.test.ts` `plan_header_change_clears_verdict`
- [x] 11.9 The cap's boundary: four decoys before the valid cookie is refused: `crates/agent-office/tests/browser_api.rs` `session_cookie_values_are_capped`
- [x] 11.10 An edit made while another tab's answer is noted is this tab's own work: the note goes, and that tab's save keeps the edit on screen and in storage; the note reads "Submitted in another tab", true even once that tab has closed: `web/src/views/PageView.vue`; tests `staged.test.ts` `edit_during_other_tab_note_survives_its_save`, `other_tab_pending_shows_through_storage` and the Playwright test `two_tabs_store_one_answer`
- [x] 11.11 Only an edit made while another tab's answer is noted is written back after that tab's clear (the flag resets on a new version, this tab's own Submit, or any clear it has handled, so it keeps your edit once), so an untouched tab can't undo a clear made elsewhere: `web/src/views/PageView.vue`; tests `staged.test.ts` `clear_in_other_tab_is_not_undone` and `edit_during_other_tab_note_survives_its_save` (a second clear stands)

## Acceptance (Roadmap M2)

Each roadmap acceptance item and the test that proves it:

| Roadmap Item | Test |
|---|---|
| Playwright answers each type | `answers_each_question_type_end_to_end`, `message_box_sends_message_answer`, `comment_on_selected_report_text` |
| Live updates | `new_page_appears_live`, `service_restart_catches_up`, `answer_status_goes_held_then_taken`, `waiting_on_you_updates_live` |
| Carry-over across a version change | `staged_choices_carry_over_and_changes_are_highlighted` |
| Submit disabled until the version shown is current | `submit_disabled_until_version_shown_is_current` |
| A stale refusal reloads with staged choices kept | `stale_refusal_reloads_and_keeps_staged_choices` |
| A report with `<script>`, `onerror` or a `javascript:` link runs nothing | `report_with_script_onerror_and_javascript_link_runs_nothing` |
| The CSP header is asserted | `csp_header_is_exact_on_the_shell`, `shell_carries_csp_and_security_headers` |
| Page loads under 200 ms at p95 | `page_load_p95_under_200ms` |

## Workflow Follow-Up

- Archive this change on the branch after review (`openspec archive add-browser-ui --yes`); its deltas become the main specs.
