# Tasks: Separate Yes-or-No Cards From Real Choices

Every step is test first. Groups run in order, the Rust tests pass after group 1, and the web and browser tests after group 2, since they draw the fixtures group 1 changes.

## 1. Store and Service (T1)

- [x] 1.1 `crates/ao-core/src/shapes.rs`: `ifRejected`, `choices` as strings or objects, `confirmOnly`, `recommend`; the buttons an ask has (D9), used by `check_decisions`; tests in `crates/ao-core/tests/pages.rs` and `answers.rs`
- [x] 1.2 `shapes.rs`, `pages.rs`: the publish-only checks of D2 to D7, called beside `check_whys`; choices join `check_whys`; `publish` turns a parse error under `asks[i].choices` or `drafts[i].recommend` into `unclear_choice` (D11), and a choice is read by a string-or-object visitor that keeps the field in the path; tests in `pages.rs`
- [x] 1.3 `error.rs`, `crates/agent-office/src/service/agent_api.rs`: `unclear_choice`, 422, its two sentences; tests in `db.rs`, `service.rs`, `cli.rs`
- [x] 1.4 `comment_items.rs`, `fixtures/comment_items.json`: the ask's `ifRejected` and `choices` parts (D13), and their row in the comment table of `SKILL.md`, which a Rust test reads
- [x] 1.5 A decisions page and a draft page stored before the change still take a Submit (Defer included) and comments; test in `answers.rs`
- [x] 1.6 Fixtures and tests that publish the old asks move to the new ones: `decisions.json`, `draft.json`, those in `crates/`, and the decisions and draft examples in `plugin/skills/agent-office/examples/`

## 2. Browser UI (T1)

- [x] 2.1 `web/src/pages/shapes.ts`, `defaults.ts`: the new fields and the buttons of each kind; unit tests in `defaults.test.ts`, one of them pinning the hash of an older ask and an older draft as literals taken from the code before this change
- [x] 2.2 `Decisions.vue`, `OptionCard.vue`, `app.css`: both cards, the mark inside the button, the choices' words marked for comments; browser tests in `web/e2e/pages.spec.ts`, a case in `web/src/comment/marks.test.ts`
- [x] 2.3 `Draft.vue`: the mark on Approve or Skip, and the label over `why`; browser test in `web/e2e/drafts.spec.ts`, the draft without `recommend` through `page.route`, as in 2.6
- [x] 2.4 `web/src/comment/items.ts`: the new parts, against the shared cases
- [x] 2.5 `web/src/answer/`: unit tests that staging, carrying over, the payload and the Submitted tag work for both cards, and that an older ask's unsent pick survives the update
- [x] 2.6 A page from before the change draws as before; browser test in `pages.spec.ts`, with `page.route` serving the older data and its Defer answer, since a publish refuses it now (`answer.spec.ts` intercepts page reads the same way)
- [x] 2.7 Browser tests that publish the old asks move to the new ones; `a11y.spec.ts` covers both cards

## 3. Skill and Docs (T1)

- [x] 3.1 `plugin/skills/agent-office/SKILL.md`: the types table, the decisions and draft patterns, the refusal; tests in `crates/agent-office/tests/plugin_files.rs`
- [x] 3.2 `examples/decisions.data.json` shows both kinds of card and `examples/draft.data.json` a draft to skip; both published by a test
- [x] 3.3 `DESIGN.md`, `docs/guide.md`, `docs/architecture/flows.md`
- [x] 3.4 `docs/roadmap.md`: the entries of `keep-skill-current` and `require-recommendation-reasons` say their hands-on checks passed on 0.3.0 on 12/30/2026
- [x] 3.5 At archive: the roadmap entry and the decision index

## 4. Acceptance

- [x] 4.1 `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm --dir web typecheck`, `test`, `e2e`, `design:lint`, `sh scripts/release/test.sh`, `openspec validate --all --strict`, `sh scripts/docs/check-links.sh` (593 of 596 browser tests pass; the other three need the pinned Chromium 1255, which this Mac lacks)
- [x] 4.2 By eye on a throwaway service: both cards, a page mixing them, a draft page with Skip marked, and a page stored before the change, in light, dark and a narrow window; the refusal as an agent sees it
