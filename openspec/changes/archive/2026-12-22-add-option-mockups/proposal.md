# Proposal: Add Option Mock-Ups

## Why

When an agent asks the owner a UI or UX question, it renders a mock-up of each option, pastes the screenshots into chat, and publishes an options page that holds only words. The owner then has to match images in one window to option cards in another (owner, 12/17/2026). The mock-up should sit on the page, on the option it shows, and be big enough to judge.

This is the [roadmap](../../../../docs/roadmap.md)'s "Open-ended pages 3: visual mock-ups", reshaped by the owner on 12/17/2026: images now, agent HTML in a locked frame later.

**Goal:** an agent uploads image files once and points options, decisions-page asks and a new `image` block at them; the owner sees a thumbnail in each card, opens a full-size view that steps through the options and can pick from there, and nothing about the page's safety rules loosens.

## What Changes

- **Images attached to page items** (owner decision, 12/17/2026). One optional field, `images`, on every option (the shared option shape, so options pages, plan and draft questions, and block `choice` and `multi` inputs all get it) and on every decisions-page ask. A new `image` content block shows images on block pages. Each holds 1 to 4 frames, `{asset, alt, label?}`: `alt` is required, and `label` (such as Before or After) names a frame when there are several. Answers still carry option ids only.
- **Upload first, then reference.** A new socket route, `POST /assets`, takes the raw bytes of one PNG, JPEG or WebP file, checks its type by its magic bytes and its size and sides from its header, stores it once by its SHA-256, and returns that id. A new CLI command, `agent-office asset add FILE`, calls it. A publish that names an asset the store doesn't hold is refused with the field's path.
- **Limits:** 2 MiB and 4,096 px per side per image; 16 MiB per page across its kept versions; no cap on uploads no page uses yet, which the 24-hour prune clears (owner, 12/17/2026; D13).
- **Storage:** image bytes live in the SQLite database, in a new `assets` table, with a table of which kept version uses which image (migration 11). An image is kept while any kept version of any page uses it, goes with the page in the delete's own transaction, re-added or not (owner, 12/17/2026; D14), and an upload that no page uses goes 24 hours after its last upload, in the hourly prune. Backups of the database cover the images.
- **Serving:** a new browser route, `GET /api/pages/{id}/assets/{asset}`, serves an image only to a paired browser, only for an image one of that page's kept versions uses, with the type found at upload and `no-store`.
- **Drawing:** the page fetches the bytes with its API header and draws them on a canvas, so the CSP stays as it is. Group 1 first proves that under the real CSP in a real browser; if it fails, work stops for the owner's decision, with an object-URL image (which needs `blob:` in `img-src`) as the alternative put to them (owner, 12/17/2026; design, D7).
- **The card and the full-size view** (owner decision, 12/17/2026). Each option or ask with images shows its first frame as a thumbnail, which is a button. It opens a full-size view: Left and Right step through the question's options that have images, the frame buttons switch frames, and Pick This selects the option while the page is answerable. Cards keep their stacked layout. Page-list cards and previews show an image icon and never load an image.
- **The skill** teaches agents to render each option's mock-up, upload it, attach it with alt text (and frames for before and after), and never paste mock-ups into chat instead.
- **Later, on the roadmap:** agent HTML and CSS in a locked frame (sandboxed, no script, its own origin) as "Open-ended pages 5". A sanitised SVG and a wireframe block drawn by our code were passed over for now.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `page-store`: the `images` field on options and asks, the `image` content block, image references checked at publish, image storage, retention and the per-page limit, and page deletion taking the page's images with it.
- `agent-socket-api`: the `POST /assets` upload route and its refusals.
- `cli`: the `asset add` command.
- `browser-api`: the `GET /api/pages/{id}/assets/{asset}` route.
- `browser-access`: mock-ups draw under the strict CSP with no violation.
- `browser-ui`: thumbnails on options and asks, the image block, the full-size view with stepping, frames and Pick This, missing images, previews that never load images, and their accessibility.
- `visual-identity`: mock-ups in `DESIGN.md`.
- `claude-code-plugin`: the skill covers mock-ups.
- `service-lifecycle`: migration 11 adds the asset tables, and the requirements that name the latest schema version say 11.

## Impact

- **Rust:** new `crates/ao-core/src/assets.rs` (sniffing, limits, the store's asset calls) and `crates/ao-core/src/migrations/0011_assets.sql`; `crates/ao-core/src/{db,lib,shapes,pages}.rs`; `crates/agent-office/src/service/{agent_api,browser_api,mod}.rs` (`shell.rs` and its CSP copies change only if the owner later chooses to change the CSP, D7); new `crates/agent-office/src/cli/asset.rs`, with `cli/{mod,client}.rs`. No new crate dependency.
- **Web:** new `web/src/mockups/` (fetch and decode, the canvas, the thumbnail, the full-size view); `web/src/api.ts`; `web/src/pages/{shapes,defaults,OptionCard,QuestionCard,Decisions}.{ts,vue}`; `web/src/blocks/{items.ts,ChoiceInput.vue,MultiInput.vue,BlockList.vue}` and new `ImageBlock.vue`; `web/src/views/PageView.vue` (provides the page id to the images, through new `web/src/mockups/scope.ts`); new `web/src/mockups/mockups.css` (imported in `web/src/main.ts`); `web/src/icons/map.ts` (the `Image` icon).
- **Plugin:** `plugin/skills/agent-office/SKILL.md`.
- **Tests:** `crates/ao-core/tests/{db,pages,assets}.rs` (`assets.rs` new) and test images built in code (new `crates/ao-core/tests/common/mod.rs` and `common/images.rs`); `crates/agent-office/tests/{service,browser_api,cli,plugin_files}.rs`; new `web/src/mockups/*.test.ts` and `web/e2e/mockups.spec.ts`; additions in `web/e2e/{a11y,preview}.spec.ts`, `web/src/pages/defaults.test.ts`, `web/src/blocks/items.test.ts`, `web/src/icons/Icon.test.ts`, `web/src/no-html-sinks.test.ts`, `web/e2e/harness.ts`, `web/src/design/tokens.test.ts`.
- **Docs:** `docs/architecture/{concepts,storage,security,README,runtime,flows}.md`, `docs/guide.md`, `docs/operations.md` (backups hold images), `DESIGN.md`, `docs/roadmap.md`.
- **Security:** a new socket route that takes raw bytes, a new browser route that serves them, and a check of the CSP make the branch T3 (design, Review Focus).
- **Schema:** migration 11, a plain migration. `origin/main` is at 10; recheck before merging (AGENTS.md, Migration Numbers).
