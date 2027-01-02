## Why

An update that doesn't start is undone by itself only while the database's schema hasn't moved ([When an Update Doesn't Start](../../../../docs/operations.md#when-an-update-doesnt-start)). Codex step 2 ([`add-codex-answers-and-waking`](../2027-01-02-add-codex-answers-and-waking/)) needs one more column: a mark on each answer for the wake that covered it. If that column arrived with Codex, a Codex version that doesn't start would leave Agent Office down until a fix is released.

So the column goes first, by itself and unused. 0.4.0 carries it, next to the schema changes it already has, and the version with Codex then changes no schema.

The owner chose this on 1/1/2027 over two others: releasing 0.4.0 as it was, with the column coming later in the Codex version, and putting everything in 0.4.0.

## What Changes

- Migration 0015 adds `answers.woken_ms`, a nullable integer, NULL in every row. Plain: no rebuild and no backup file. The schema version becomes 15.
- Nothing writes or reads the column yet, so nothing changes for the owner or for agents.
- The 0.4.0 release notes say why the column is there.

`add-codex-answers-and-waking` keeps the code that uses the column. Its plan on `main` still says that it needs no migration; the mark on each answer came later, on its own branch (D8 there), which isn't merged. When that branch takes in `main`, it has to:

- take this copy of migration 0015, its comment included;
- move `Answer Wake Mark Migration` in its `service-lifecycle` delta from ADDED to MODIFIED, or archiving it fails;
- say in its design that a failed start goes back to a version with this column, not to `serve-several-agent-hosts` or later, and that going back by hand can leave an old mark on an answer whose page then changes hands;
- move its text from `docs/releases/0.4.0.md` to the next version's notes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `service-lifecycle`: the schema version, and one requirement added, Answer Wake Mark Migration.

## Impact

- **Store:** `crates/ao-core/src/migrations/0015_answer_wakes.sql` and its entry in `crates/ao-core/src/db.rs`.
- **Tests:** `crates/ao-core/tests/db.rs`.
- **Docs:** `docs/architecture/storage.md`, `docs/operations.md`, `docs/releases/0.4.0.md`, `docs/roadmap.md`.
- **Going back:** a build from before this change refuses the database afterwards. That is already so for anyone coming from 0.3.0, whose schema is 11. Someone on a 0.3.1 prerelease at schema 14 loses the automatic way back for this one update.
- No change to the CLI, plugin, UI or protocol.
