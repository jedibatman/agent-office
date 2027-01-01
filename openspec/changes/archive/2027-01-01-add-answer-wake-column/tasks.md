Review tier: T3 (a schema migration).

## 1. Add the Column

- [x] 1.1 `crates/ao-core/tests/db.rs`: `migration_0015_adds_the_wake_mark` opens a version-14 database with answers in every status; `open_creates_schema_v1` lists the column; the other tests expect version 15.
- [x] 1.2 `crates/ao-core/src/migrations/0015_answer_wakes.sql` and its entry in `crates/ao-core/src/db.rs`.

## 2. Docs

- [x] 2.1 `docs/architecture/storage.md`, `docs/operations.md` (No Downgrade), `docs/releases/0.4.0.md` (Good to Know), `docs/roadmap.md`.

## 3. Acceptance

- [x] 3.1 `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `sh scripts/docs/check-links.sh` and `openspec validate --all --strict` pass.
- [x] 3.2 `service check` on one throwaway home with an older build, this branch's, the Codex branch's and this branch's again: the schema goes to 15 with this branch and stays there, and this branch still opens what the Codex build left.
