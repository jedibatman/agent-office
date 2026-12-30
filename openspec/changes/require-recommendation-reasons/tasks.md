# Tasks: Require a Reason for Every Recommendation

## 1. Store and Service (T1)

- [ ] 1.1 `shapes.rs`: `why` on `QuestionOption`; `check_recommendations`, called by `publish` in `pages.rs` after `parse_data`; tests in `crates/ao-core/tests/pages.rs`
- [ ] 1.2 `error.rs` and `agent_api.rs`: `missing_why`, 422, with its fixed sentence; error tests
- [ ] 1.3 `comment_items.rs`: the option's `why` part; `comment_items.json`
- [ ] 1.4 A stored version without reasons is still answered and commented on; test in `crates/ao-core/tests/answers.rs`

## 2. Browser UI (T1)

- [ ] 2.1 `shapes.ts`, `defaults.ts`, `OptionCard.vue`, `items.ts`: the reason on the card and as a comment part; unit and browser tests

## 3. Skill and Docs (T1)

- [ ] 3.1 `SKILL.md`: the field, what a reason holds, the refusal, an ask's `reason`; tests in `plugin_files.rs`
- [ ] 3.2 Examples: a full reason on every recommended option
- [ ] 3.3 `DESIGN.md`, `docs/guide.md`, `docs/architecture/flows.md`; roadmap row and decision index at archive

## 4. Acceptance

- [ ] 4.1 `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `pnpm --dir web typecheck`, `test`, `e2e`, `design:lint`, `sh scripts/release/test.sh`, `openspec validate --all --strict`, `sh scripts/docs/check-links.sh`
- [ ] 4.2 By eye on a throwaway service: a card with a reason on an options and a blocks page, light, dark and narrow; the refusal as an agent sees it
