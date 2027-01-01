# Storage

This page covers how today's build stores the Page Store, the Answer Ledger (answers, and the agent's replies in their threads), the Session Registry, the images pages show, Owner Access, the unattended setting, Keep Questions on Pages, and the self-update setting and state, with the single writer and Change Feed positions that the [rules that hold everywhere](concepts.md#rules-that-hold-everywhere) depend on. All of it is portable, store engine included. Four session-table columns, `host`, `records_dir`, `path_env` and `host_ref`, hold values the agent host supplies, under neutral names ([Claude Code](bindings/agent-host/claude-code.md), [Codex](bindings/agent-host/codex.md)).

## Engine and Settings

The database is one SQLite file, `<home>/agent-office.sqlite`. `open` in [db.rs](../../crates/ao-core/src/db.rs) does the same thing every time it is opened:

- `busy_timeout` of 5,000 ms.
- `journal_mode = wal`, and it fails if SQLite can't switch to WAL.
- `foreign_keys = on`.
- A backup if a pending migration rebuilds a table (see below), then every pending migration.

Opening an up-to-date database changes nothing. `service check` runs the same open on a home, then SQLite's integrity and foreign key checks, and refuses while a service holds that home (`check` in [cli/service.rs](../../crates/agent-office/src/cli/service.rs)).

## The Store Thread

The `Store` owns the one connection ([store.rs](../../crates/ao-core/src/store.rs)). In the service it lives on a dedicated thread named `store`; every caller (socket routes, browser routes, timers, the runner, the notifier) sends it a closure over a channel and awaits the reply ([store_thread.rs](../../crates/agent-office/src/service/store_thread.rs)). Jobs run one at a time, in order. A job that panics loses its reply and rolls back; the thread keeps serving.

It works like a single cashier: there is never a second writer to race, so each check-then-write in the store sees exactly the state it changes.

Writes start with `write_tx`, which takes the write lock up front (`IMMEDIATE`). Events queued during the transaction go to the bus only if `commit` succeeds; dropping the transaction rolls back and sends nothing (`WriteTx` in [store.rs](../../crates/ao-core/src/store.rs)). Reads that pair data with a position (`snapshot`, `page`) take the position in the same store call, so no event that follows a commit can land between the two. `listening_changed` can, and does no harm: it changes nothing stored ([runtime.md](runtime.md#live-updates)).

## Tables

This shows the tables and how they relate. Solid lines are foreign keys; dotted lines are links the code keeps without a foreign key.

```mermaid
erDiagram
  pages ||--|{ page_versions : "keeps last 10"
  pages ||--|| page_state : "has"
  page_versions ||--o{ page_version_assets : "uses"
  assets ||--o{ page_version_assets : "used by"
  pages ||--o{ answers : "receives"
  pages ||--o{ replies : "holds"
  answers ||--o{ replies : "replied to (to_id)"
  answers ||--o{ replies : "starts thread (thread_id)"
  sessions ||..o{ pages : "owns by session_id"
  sessions ||..o{ runs : "reopened by"
  runs }o..o{ answers : "lists in answer_ids_json"
  pages {
    string id PK "a-z 0-9 dash, 1 to 64"
    string type "one of eight, the current version's"
    string title
    string session_id "owner"
    int current_version
    int created_ms
    int unattended_requested_version
    int last_stop_ms
    int pinned_ms
    int updated_ms
  }
  page_versions {
    string page_id PK, FK
    int version PK
    string data_json
    int created_ms
    string type "as published"
  }
  assets {
    string sha256 PK "of the bytes, lowercase hex"
    string media_type "image/png, image/jpeg, image/webp"
    int size "1 to 2,097,152"
    int width "1 to 4,096"
    int height "1 to 4,096"
    int uploaded_ms "last added"
    blob bytes
  }
  page_version_assets {
    string page_id PK, FK
    int version PK, FK
    string sha256 PK, FK
  }
  page_state {
    string page_id PK, FK
    string state_json
    int revision
  }
  answers {
    int seq PK "delivery order"
    string id "ULID, unique"
    string page_id FK
    int version "no FK to page_versions"
    string kind "answer, message, comment"
    string client_id "unique per page"
    string data_json
    string anchor_json
    int made_ms
    int made_by_person
    string status "held, claimed, taken, set_aside"
    string claim_token
    int lease_until_ms
    int taken_ms
    int set_aside_ms
    string set_aside_reason
    int on_requested
    string page_type "of the version it was made on"
    int woken_ms "the wake that covered it"
  }
  replies {
    int seq PK "stored order"
    string id "ULID, unique"
    string page_id FK
    string to_id FK "the answer replied to"
    string thread_id FK "the thread's first entry"
    string session_id "the session that wrote it"
    string client_id "unique per page"
    string text
    int made_ms
  }
  sessions {
    string id PK
    string folder
    string records_dir
    int first_seen_ms
    int last_seen_ms
    string turn "busy or idle"
    int last_hook_ms
    string path_env
    string host_ref
    string host
    int woken_ms
    int interrupted
    string outer_session
  }
  runs {
    string id PK
    string session_id
    int started_ms
    int ended_ms
    int exit_code
    string outcome
    string answer_ids_json
    int pid
    int stopped_ms
  }
  deleted_pages {
    string id PK
    int last_version
    int deleted_ms
  }
  browser_sessions {
    string token_hash PK "SHA-256"
    int created_ms
    int last_seen_ms
  }
  pair_codes {
    string code_hash PK "SHA-256"
    int expires_ms
    int used_ms
  }
  unattended_setting {
    int id PK "always 1"
    int is_on
    int on_ms
    int changed_ms
  }
  settings {
    string name PK
    int is_on
    int changed_ms
  }
  update_setting {
    int id PK "always 1"
    string mode "off, notify, auto"
    string channel "stable, prerelease or null"
    int changed_ms
  }
  update_state {
    int id PK "always 1"
    int last_check_ms
    string last_error_code
    string last_error_detail
    string latest_version
    string latest_tag
    string latest_url
    string notified_version
    string skipped_json
    string last_install_json
    string installing_json
  }
```

Every table is `STRICT`. Times are integer milliseconds UTC, JSON is stored as text, and an image's bytes are a blob.

What each table is for (definitions in [migrations/](../../crates/ao-core/src/migrations/)):

- **`pages`:** one row per live page. `type` is the type of the current version, set in the same write as `current_version`: a page can change type between any two of options, decisions, plan, draft, report and blocks, and only its owner can change it (`check_type_change` in [pages.rs](../../crates/ao-core/src/pages.rs)). A page belongs to a session through `session_id`, which has no foreign key; publishing writes or updates the `sessions` row in the same transaction. `unattended_requested_version` is the version that asked for unattended reopen, cleared by any publish that doesn't ask. `last_stop_ms` is when Stop last landed on the page.
- **`page_versions`:** the agent's data for each kept version, with the `type` it was published as. Anything that reads or checks an earlier version goes by this type, not the page's.
- **`assets`:** one row per image, keyed by the SHA-256 of its bytes, so the same bytes are stored once whichever pages use them. The type comes from the image's signature and the sides from its header, never from the sender; adding the same bytes again only moves `uploaded_ms` ([assets.rs](../../crates/ao-core/src/assets.rs)).
- **`page_version_assets`:** which kept version of a page uses which image. Its foreign keys to `page_versions (page_id, version)` and `assets (sha256)` don't cascade, so deleting a version or an image that a row still names fails instead.
- **`page_state`:** live state and its revision, one row per page. A version of another type empties it in the same transaction, since what is left could be a field the new type refuses.
- **`answers`:** every answer, message and comment. `seq` is delivery order. `version` deliberately has no foreign key, so pruning old versions never deletes answers. `page_type` is the type of that version, kept here because the answer can outlive it. A comment's `ask` is in `data_json`, and what it is on in `anchor_json`. `on_requested` records whether the answered version was current and asked for unattended reopen at that moment ([answers.rs](../../crates/ao-core/src/answers.rs)). `woken_ms` is the wake that covered the answer, NULL when none has: a held answer without it is due one. A claim that ends leaves it as it was, and a takeover of the page clears it (`begin_wake` in [sessions.rs](../../crates/ao-core/src/sessions.rs), `publish` in [pages.rs](../../crates/ao-core/src/pages.rs)). Only the wake loop ([waker.rs](../../crates/agent-office/src/service/waker.rs)) calls `begin_wake`. `claim_token` and the lease are set only while claimed; the token stays on a taken answer so only its claimer can ack again.
- **`replies`:** the agent's replies to a person's messages and comments. `to_id` is the answer replied to and `thread_id` the thread's first entry; they differ only when the reply answers a reply-back, a person's message whose `data` names its thread (`thread`, kept in `answers.data_json`, not a column). Both have foreign keys to `answers (id)`, so a prune or delete that would leave a reply pointing nowhere fails instead. Client ids are unique per page among replies. `session_id` is kept for dedupe and never read back out ([replies.rs](../../crates/ao-core/src/replies.rs)).
- **`sessions`:** what publishing and the agent host's lifecycle signals report. Once a signal has reported a folder, only signals move it ([pages.rs](../../crates/ao-core/src/pages.rs), [sessions.rs](../../crates/ao-core/src/sessions.rs)). `records_dir` and `path_env` come from the agent-host binding: the folder where the host keeps its session records (Claude Code's config dir, Codex's home) and the `PATH` its signals report, which a Headless Resume uses. The Liveness Check uses the folder too. A Wake by the service only checks that the folder is the usual one, and ignores the `PATH`. `host_ref` is the host's own reference for the session, opaque to the store and NULL until a signal carries one; a later signal without one leaves it as it was, unless it comes from another host, which clears it. The binding makes the link that opens the session from it ([Open a Session](flows.md#open-a-session)). `last_hook_ms` is the last signal's time; the column kept its old name. `host` is the id of the agent host the session runs in ([how it is chosen](runtime.md#a-sessions-host)); every row from before version 12 got `claude-code`. `interrupted` is whether its last turn was cut off: the signal `interrupt` sets it, and the next signal that sets the turn clears it. `outer_session` is another host's session that this one runs inside, by its last signal. Only `GET /inner-session` reads it, to settle which session a command runs in when it sees two hosts' ids. `woken_ms` is when the service last set out to wake the session. `begin_wake` writes it and `cancel_wake` puts the earlier value back. It says whether that wake is still out, and it is one of the three times an answer counts as stuck from ([the wake by the service](flows.md#the-wake-by-the-service)).
- **`runs`:** unattended runs. A partial unique index allows at most one open run per session.
- **`deleted_pages`:** the last version of each deleted id, so publishing it again carries on from there and nothing aimed at the old page lands on the new one.
- **`browser_sessions`** and **`pair_codes`:** only SHA-256 hashes, never the secrets ([browser.rs](../../crates/ao-core/src/browser.rs)).
- **`unattended_setting`:** one row, off until the owner turns it on ([settings.rs](../../crates/ao-core/src/settings.rs)).
- **`settings`:** one row per on or off setting, keyed by name. Today it holds only `ask_on_pages` (Keep Questions on Pages), off until the owner turns it on. Another such setting needs a migration that adds its row, not a table. Unattended reopen keeps its own table, since its `on_ms` decides which answers may start a run ([settings.rs](../../crates/ao-core/src/settings.rs)).
- **`update_setting`:** one row: the update `mode` (`notify` until changed; `auto` is stored only after the owner's Turn On in the confirm dialog) and the `channel`, NULL until picked, which then reads as the running build's kind ([updates.rs](../../crates/ao-core/src/updates.rs)).
- **`update_state`:** one row: when the last check ran and the error it met (a code and a one-line detail, never a URL query), the latest release found on the channel (version, tag and release page, which is built from the repo and the tag, never taken from the manifest), the version last announced (`notified_version`, so each gets one notice), the versions set aside after a failed preflight or a failed automatic install (`skipped_json`), the last install's `{from, to, outcome, ms}` and the install under way (`installing_json`, `{to, started_ms}`, cleared at every start). Each real change is one write that sends `update_changed`; a write that changes nothing sends nothing. A channel change clears the latest release in the same write ([updates.rs](../../crates/ao-core/src/updates.rs)).

## Migrations and the Rebuild Backup

The migrations are SQL files compiled into the binary and listed in `MIGRATIONS` in [db.rs](../../crates/ao-core/src/db.rs):

| File | Brings the Schema To |
|---|---|
| [0001_init.sql](../../crates/ao-core/src/migrations/0001_init.sql) | 1: every core table |
| [0002_session_turns.sql](../../crates/ao-core/src/migrations/0002_session_turns.sql) | 2: session turn and last hook time |
| [0003_deleted_pages.sql](../../crates/ao-core/src/migrations/0003_deleted_pages.sql) | 3: `deleted_pages` |
| [0004_unattended.sql](../../crates/ao-core/src/migrations/0004_unattended.sql) | 4: the unattended setting, session `PATH`, run pid and Stop time, `on_requested`; drops the unused per-version confirmation columns |
| [0005_list_fields.sql](../../crates/ao-core/src/migrations/0005_list_fields.sql) | 5: `pinned_ms` and `updated_ms` on pages |
| [0006_blocks_type.sql](../../crates/ao-core/src/migrations/0006_blocks_type.sql) | 6: rebuilds `pages` to add `blocks` to its type `CHECK` |
| [0007_records_dir.sql](../../crates/ao-core/src/migrations/0007_records_dir.sql) | 7: renames `sessions.config_dir` to `records_dir`, keeping every row |
| [0008_replies.sql](../../crates/ao-core/src/migrations/0008_replies.sql) | 8: `replies` and its two indexes; plain, so no rebuild and no backup |
| [0009_updates.sql](../../crates/ao-core/src/migrations/0009_updates.sql) | 9: `update_setting` and `update_state`, one row each; plain |
| [0010_host_ref.sql](../../crates/ao-core/src/migrations/0010_host_ref.sql) | 10: `sessions.host_ref`; plain |
| [0011_assets.sql](../../crates/ao-core/src/migrations/0011_assets.sql) | 11: `assets`, `page_version_assets` and its index by image; plain |
| [0012_session_host.sql](../../crates/ao-core/src/migrations/0012_session_host.sql) | 12: `sessions.host`, `woken_ms`, `interrupted` and `outer_session`; plain |
| [0013_version_types.sql](../../crates/ao-core/src/migrations/0013_version_types.sql) | 13: `page_versions.type` and `answers.page_type`, filled from `pages.type`; plain. No page had changed type before it, so the fill is right for every row |
| [0014_settings.sql](../../crates/ao-core/src/migrations/0014_settings.sql) | 14: `settings`, with the `ask_on_pages` row, off; plain |
| [0015_answer_wakes.sql](../../crates/ao-core/src/migrations/0015_answer_wakes.sql) | 15: `answers.woken_ms`; plain |

`migrate` runs all plain migrations together in one immediate transaction. A migration marked `rebuild` (only 0006 so far) runs alone after them, with foreign keys turned off around its transaction, and runs `PRAGMA foreign_key_check` before it commits; any dangling row rolls it back and the error says to rename the backup before trying again. Each transaction reads `user_version` again first, so two processes opening the same file never apply a migration twice (`migrate`, `rebuild`, `ForeignKeysOff` in [db.rs](../../crates/ao-core/src/db.rs)).

Before any pending rebuild on an existing database, `backup_before_rebuilds` writes a consistent copy with `VACUUM INTO` to a temporary file, syncs it, and hard-links it into place as `agent-office.sqlite.pre-v<N>`. A link never replaces a file, so an existing backup is kept and a crash leaves at most a temporary file.

A database whose `user_version` is higher than this build's is refused with "database schema is newer than this build" (`newer_schema` in [db.rs](../../crates/ao-core/src/db.rs)). There is no downgrade path; the way forward is a newer build. That is why the self-update start guard puts an older build back only while `user_version` is still the one that build left, which it reads read-only, without migrating (`read_user_version` in [db.rs](../../crates/ao-core/src/db.rs); [the start guard](flows.md#the-start-guard)).

## Schema Version and the Concurrent-Branch Hazard

`SCHEMA_VERSION` is `MIGRATIONS.len()`, 15 today, and migration `i` sets `user_version` to `i + 1` ([db.rs](../../crates/ao-core/src/db.rs)). The release smoke test checks the same thing from the outside: `service check` must report a schema equal to the number of `.sql` files ([release.yml](../../.github/workflows/release.yml)).

The version is a position in a list, not a name. Two branches that each append a migration both call theirs the next number, like two people taking the same ticket at a deli counter. A database migrated by one branch then looks up to date to the other, which never runs its own migration. A branch has to renumber when `main` takes its number first, as `add-self-update` did before landing as 9.

Until named migrations replace the count, a branch that adds a migration must check its number against `main` before merging. This is listed in [Known Gaps](README.md#known-gaps).

## Retention

| Table | Kept Until | Source |
|---|---|---|
| `pages`, `page_state` | The page is deleted | `delete_page` in [pages.rs](../../crates/ao-core/src/pages.rs) |
| `page_versions` | 10 newer versions exist (pruned on publish), or the page is deleted | `VERSIONS_KEPT` in [pages.rs](../../crates/ao-core/src/pages.rs) |
| `page_version_assets` | Its version is pruned or its page is deleted. Deleted before `page_versions`, in the same transaction | `remove_uses` in [assets.rs](../../crates/ao-core/src/assets.rs), called by `publish` and `delete_page` in [pages.rs](../../crates/ao-core/src/pages.rs) |
| `assets`, used | No kept version of any page uses it: the publish or delete that ends the last use removes it in its own transaction, even if it was added again since | `drop_unused` in [assets.rs](../../crates/ao-core/src/assets.rs) |
| `assets`, never used | 24 hours after `uploaded_ms`, which adding the same bytes again restarts | `UNUSED_ASSET_TTL_MS`, `prune_assets` in [assets.rs](../../crates/ao-core/src/assets.rs) |
| `answers`, held or claimed | Taken, set aside, or deleted with their page; never pruned | `prune` in [answers.rs](../../crates/ao-core/src/answers.rs) |
| `answers`, taken or set aside, except comments and thread entries (next two rows) | 7 days after `taken_ms` or `set_aside_ms`. A taken, person-made `answer` on the page's current version stays, because it keeps the page off Waiting on You; it goes 7 days after a newer version is published | `KEEP_FINISHED_MS`, `prune` in [answers.rs](../../crates/ao-core/src/answers.rs) |
| `answers`, comments | The page is deleted, whatever their status or age, whoever made them, replied to or not | `prune` in [answers.rs](../../crates/ao-core/src/answers.rs), `delete_page` in [pages.rs](../../crates/ao-core/src/pages.rs) |
| `answers`, messages in a thread | The page is deleted, whatever their status or age: a message that some reply names as its thread, and every reply-back message | `prune` in [answers.rs](../../crates/ao-core/src/answers.rs), `delete_page` in [pages.rs](../../crates/ao-core/src/pages.rs) |
| `replies` | The page is deleted; never pruned. Deleted before the page's answers, in the same transaction | `delete_page` in [pages.rs](../../crates/ao-core/src/pages.rs) |
| `runs` | Open runs: never pruned. Closed runs: 7 days after `ended_ms` | `KEEP_RUNS_MS`, `prune_runs` in [runs.rs](../../crates/ao-core/src/runs.rs) |
| `browser_sessions` | 30 days without use | `BROWSER_IDLE_MS`, `prune_browser` in [browser.rs](../../crates/ao-core/src/browser.rs) |
| `pair_codes` | Used, or past their 10-minute life | `PAIR_CODE_TTL_MS`, `prune_browser` in [browser.rs](../../crates/ao-core/src/browser.rs) |
| `sessions` | Never pruned | No delete anywhere in [sessions.rs](../../crates/ao-core/src/sessions.rs) |
| `deleted_pages` | Its id is published again; otherwise never | `publish` in [pages.rs](../../crates/ao-core/src/pages.rs) |
| `unattended_setting` | Always one row | [0004_unattended.sql](../../crates/ao-core/src/migrations/0004_unattended.sql) |
| `settings` | Always one row per setting, one today | [0014_settings.sql](../../crates/ao-core/src/migrations/0014_settings.sql) |
| `update_setting`, `update_state` | Always one row each. The set-aside versions are never pruned; the list grows by one for each release whose preflight or automatic install fails | [0009_updates.sql](../../crates/ao-core/src/migrations/0009_updates.sql) |

Comments and threads grow without bound on a page that is never deleted, above all the Work Status board. At 10 threads a day of 3 entries of about 1 KB each, that is about 30 KB a day, or 11 MB a year, in the store and in that page's read. The owner accepted this for threads on 12/10/2026, and on 12/23/2026 chose to keep every comment as long as its page; folding old threads would be a later change. It is listed in [Known Gaps](README.md#known-gaps).

The distinct images a page's kept versions use come to at most 16 MiB, counted after the publish has pruned old versions; a publish over that is refused with `too_large: page_assets` (`MAX_PAGE_ASSET_BYTES`, `check_image_budget` in [pages.rs](../../crates/ao-core/src/pages.rs)). Images no page uses yet have no total limit, only the 24 hours: the owner chose on 12/17/2026 never to refuse an agent's upload for what others left behind.

The prune runs hourly on the store thread; each of its four parts (answers, browser sessions and pairing codes, runs, unused images) runs even if another fails (`serve` in [service/mod.rs](../../crates/agent-office/src/service/mod.rs)). The rules are specified in the [page-store](../../openspec/specs/page-store/spec.md) and [answers](../../openspec/specs/answers/spec.md) specs.
