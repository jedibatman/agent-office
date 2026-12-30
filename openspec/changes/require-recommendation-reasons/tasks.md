# Tasks: Require a Reason for Every Recommendation

## 1. Store and Service (T1)

- [x] 1.1 `shapes.rs`: `why` on `QuestionOption`; `check_whys`, called by `publish` in `pages.rs` after `parse_data`; tests in `crates/ao-core/tests/pages.rs`
- [x] 1.2 `error.rs` and `agent_api.rs`: `missing_why` and `stray_why`, 422, each with its fixed sentence; error tests
- [x] 1.3 `comment_items.rs`: the option's `why` part; `comment_items.json`
- [x] 1.4 A stored version without reasons is still answered and commented on; test in `crates/ao-core/tests/answers.rs`

## 2. Browser UI (T1)

- [x] 2.1 `shapes.ts`, `defaults.ts`, `OptionCard.vue`, `items.ts`: the reason on the card and as a comment part; unit and browser tests
- [x] 2.2 Existing fixtures and browser tests that recommend get a reason: `options`, `plan`, `draft`, `blocks` and `comment_items` in `crates/ao-core/tests/fixtures/`, and `blocks`, `a11y` and `item-comments` in `web/e2e/`

## 3. Skill and Docs (T1)

- [x] 3.1 `SKILL.md`: the field, what a reason holds, the refusal, an ask's `reason`; tests in `plugin_files.rs`
- [x] 3.2 Examples: a full reason on every recommended option, `cache-choice` and `nav-layout` in `SKILL.md` included, and on every proposed change; `cache-choice` published by a test
- [ ] 3.3 `DESIGN.md`, `docs/guide.md`, `docs/architecture/flows.md`; roadmap row and decision index at archive

## 4. Acceptance

- [x] 4.1 `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm --dir web typecheck`, `test`, `e2e`, `design:lint`, `sh scripts/release/test.sh`, `openspec validate --all --strict`, `sh scripts/docs/check-links.sh`
- [x] 4.2 By eye on a throwaway service: a card with a reason on an options page (light, dark, narrow) and a blocks page (light, dark); the refusal as an agent sees it
