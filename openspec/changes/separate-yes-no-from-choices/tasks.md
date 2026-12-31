# Tasks: Separate Yes-or-No Cards From Real Choices

Every step is test first. Groups run in order.

## 1. Store and Service (T1)

- [ ] 1.1 `crates/ao-core/src/shapes.rs`: `ifRejected`, `choices` as strings or objects, `confirmOnly`, `recommend`; the buttons an ask has (D9), used by `check_decisions`; tests in `crates/ao-core/tests/pages.rs` and `answers.rs`
- [ ] 1.2 `shapes.rs`, `pages.rs`: the publish-only checks of D2 to D7, called beside `check_whys`; choices join `check_whys`; tests in `pages.rs`
- [ ] 1.3 `error.rs`, `crates/agent-office/src/service/agent_api.rs`: `unclear_choice`, 422, its two sentences; tests in `db.rs`, `service.rs`, `cli.rs`
- [ ] 1.4 `comment_items.rs`, `fixtures/comment_items.json`: the ask's `ifRejected` and `choices` parts
- [ ] 1.5 A decisions page and a draft page stored before the change still take a Submit (Defer included) and comments; test in `answers.rs`
- [ ] 1.6 Fixtures and tests that publish the old asks move to the new ones: `decisions.json`, `draft.json`, and those in `crates/`

## 2. Browser UI (T1)

- [ ] 2.1 `web/src/pages/shapes.ts`, `defaults.ts`: the new fields and the buttons of each kind; unit tests in `defaults.test.ts`
- [ ] 2.2 `Decisions.vue`, `app.css`: both cards, the mark inside the button; browser tests in `web/e2e/pages.spec.ts`
- [ ] 2.3 `Draft.vue`: the mark on Approve or Skip, and the label over `why`; browser test in `web/e2e/drafts.spec.ts`
- [ ] 2.4 `web/src/answer/`: `payloads.ts`, `submitted.ts`, `carry.ts` compare names; unit tests
- [ ] 2.5 `web/src/comment/items.ts`: the new parts, against the shared cases
- [ ] 2.6 A page stored before the change draws as before; browser test in `pages.spec.ts`
- [ ] 2.7 Browser tests that publish the old asks move to the new ones; `a11y.spec.ts` covers both cards

## 3. Skill and Docs (T1)

- [ ] 3.1 `plugin/skills/agent-office/SKILL.md`: the types table, the decisions and draft patterns, the comment parts, the refusal; tests in `crates/agent-office/tests/plugin_files.rs`
- [ ] 3.2 `examples/decisions.data.json` with both kinds of card, `examples/draft.data.json` with `recommend`; both published by a test
- [ ] 3.3 `DESIGN.md`, `docs/guide.md`, `docs/architecture/flows.md`
- [ ] 3.4 `docs/roadmap.md`: the entries of `keep-skill-current` and `require-recommendation-reasons` say their hands-on checks passed on 0.3.0 on 12/30/2026
- [ ] 3.5 At archive: the roadmap entry and the decision index

## 4. Acceptance

- [ ] 4.1 `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm --dir web typecheck`, `test`, `e2e`, `design:lint`, `sh scripts/release/test.sh`, `openspec validate --all --strict`, `sh scripts/docs/check-links.sh`
- [ ] 4.2 By eye on a throwaway service: both cards, a page mixing them, a draft page with Skip marked, and a page stored before the change, in light, dark and a narrow window; the refusal as an agent sees it
