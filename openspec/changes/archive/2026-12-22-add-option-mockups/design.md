# Design: Add Option Mock-Ups

## Context

See the proposal for why. What the code does today, read on `main` at `1df155b` on 12/17/2026 and rechecked at `991f034` on 12/22/2026:

- **Option and ask shapes.** `QuestionOption` (`id`, `name`, `summary?`, `pros`, `cons`, `cost?`, `recommended`) and `Ask` are in `crates/ao-core/src/shapes.rs`, both `deny_unknown_fields`. One `QuestionOption` serves options pages, plan and draft questions (`Question.options`) and block `choice` and `multi` inputs (`ChoiceInput.options`, `MultiInput.options`). Options-page ids are checked by `check_questions`; block options by `check_options`. `parse_data` is pure: it never reads the store.
- **The TS twin.** `web/src/pages/shapes.ts` mirrors the shapes, but `web/src/pages/defaults.ts` rebuilds each option and ask field by field (`option()`, `ask()`), so a field it doesn't copy is dropped before any component sees it. A block of an unknown type is dropped by `block()`.
- **Change marks.** `fingerprints` in `web/src/answer/staged.ts` hashes each item's whole JSON, so any change to an option's data, an `images` list included, marks it changed once `defaults.ts` passes the field through.
- **Drawing options.** `web/src/pages/OptionCard.vue` draws every option card, for `QuestionCard.vue`, `blocks/ChoiceInput.vue` and `blocks/MultiInput.vue`. A click anywhere on the card picks it, unless it lands on `a, button, input, textarea, select, label` (`pickCard`). `pages/Decisions.vue` draws asks. Previews draw the same components under `provideStill()` (`web/src/preview/scope.ts`), which components read with `useStill()`.
- **Storage.** One SQLite file, JSON as text, no binary data anywhere. Migrations `0001` to `0010` in `crates/ao-core/src/migrations/`, listed in `MIGRATIONS` in `db.rs`; `SCHEMA_VERSION` is their count, 10. Publish inserts the version and deletes versions older than `VERSIONS_KEPT` (10) in one transaction (`pages.rs`). `delete_page` removes `replies`, `answers`, `page_versions`, `page_state` and `pages` rows and writes `deleted_pages`, in one transaction. The hourly prune, on the store thread, has three parts, each run even if another fails: answers, browser sessions and pairing codes, runs (`serve` in `crates/agent-office/src/service/mod.rs`).
- **Socket.** `socket_router` in `service/agent_api.rs`: JSON routes, `DefaultBodyLimit` 4 MiB, the peer and token check on every route. `parse_body` accepts one JSON object only. The CLI's `Client` (`cli/client.rs`) sends JSON only.
- **Browser.** `tcp_router`: the `guard` (Host, Origin, and `X-Agent-Office: 1` on every `/api` request, GET included), then the cookie check (`browser_auth.rs`), then `browser_api::router()`; bodies capped at 64 KiB. `shell::headers` puts the CSP, `nosniff`, `no-referrer`, `DENY`, COOP and `Cache-Control: no-store` on every reply except hashed assets, which keep `immutable`.
- **CSP.** `CSP` in `shell.rs`, copied in `crates/agent-office/tests/browser_api.rs` and `web/e2e/live.spec.ts`, stated in browser-access Strict CSP: `img-src 'self'`, Trusted Types policies `dompurify` and `vue` only, no frames.
- **Sinks.** `web/src/no-html-sinks.test.ts` fails on any `href` or `src` word outside `text/SafeLink.ts`, `text/Markdown.ts` and three exact uses in `report/sanitize.ts`; comments count.
- **E2E.** Playwright starts a real service per suite through `web/e2e/harness.ts` (`startService`, `pair`, `publish`, `cli`, `socket`), so the real CSP and headers apply; `web/e2e/code.spec.ts` already checks the CSP in a page this way.

Where the code differs from what the request assumed:

- **A page delete touches five tables, not four:** `replies` joined `answers`, `page_versions`, `page_state` and `pages` in `add-message-replies`, and `deleted_pages` is written too.
- **The cookie would reach a plain image.** It is `Path=/api`, so a browser sends it with `<img src="/api/...">`. What stops the load is the guard: no `X-Agent-Office: 1` header, so 403 `forbidden`. The conclusion holds: the UI must fetch bytes itself.
- **`defaults.ts` drops unknown fields.** Without a change there, `images` never reaches the cards (Context, above).
- **"Cache headers" are fixed by middleware.** `shell::headers` writes `no-store` on any reply that isn't the exact `immutable` string. This plan keeps `no-store` (D16), so no middleware change.
- **The Browser Routes requirement already lists only some routes** (pin, stop, previews and updates have their own requirements), so the image route gets a requirement of its own and Browser Routes is not modified.
- **Migration number.** `add-open-in-claude` took 10 (`0010_host_ref.sql`, a nullable `sessions.host_ref`) after this plan was approved. `origin/main` at `991f034` ends there and no other local or remote branch has a `0011` (checked 12/22/2026), so this change takes 11.

## Goals / Non-Goals

**Goals**
- The owner sees each option's mock-up on the option, can enlarge it, step through the options and pick from there.
- Agents attach images with two commands and no chat paste.
- The CSP and every browser guard stay as they are; if the canvas can't meet that, the owner decides (D7).
- Image bytes live and die with the pages that use them, inside the store's existing transactions and backups.

**Non-Goals**
- Agent HTML, CSS or SVG on a page (D1; a later row).
- Images in reports. Report images stay replaced by their alt text.
- Zoom and pan beyond fit-to-window and actual size; image editing, cropping or annotation.
- Comments on images (D6).
- Stripping image metadata (EXIF and the like): the files are the agent's own renders.
- Animated images: an animated PNG or WebP is accepted and shows its first frame.
- A browser upload path. Only agents add images, over the socket.

## Decisions

### D1. Images Now, a Locked Frame Later (Owner, 12/17/2026)

Agents attach finished images. Agent HTML and CSS in a locked frame (sandboxed, no script, its own origin) is the later step, added to the roadmap as "Open-ended pages 5: agent HTML in a locked frame".

Why: images need no change to what the page will run, and agents already render mock-ups to images today.

Passed over for now:
- **Sanitised SVG:** a second sanitiser path for agent markup, with its own risks (external references, CSS in SVG).
- **A wireframe block drawn by our code:** limits what an agent can show; it may come later.

### D2. Three Attach Points (Owner, 12/17/2026)

1. **Every option:** one optional `images` field on `QuestionOption` (Rust) and its TS twin, so options pages, plan and draft questions, and block `choice` and `multi` inputs all get it at once.
2. **Every decisions-page ask:** the same field on `Ask`.
3. **A standalone `image` content block** on block pages (`images`, `caption?`).

Answers still carry option ids only; no answer shape changes.

### D3. Compare in Place, Enlarge to Step and Pick (Owner, 12/17/2026)

Each card shows a thumbnail. Enlarge opens a full-size view that steps through the question's options with the arrow keys and has a Pick This control that selects the option shown, only while the page is answerable. Cards keep their stacked layout. The enlarge control is a button, because `pickCard` leaves button clicks alone, so enlarging never picks.

### D4. Up to Four Labelled Frames (Owner, 12/17/2026)

An option or ask holds up to 4 frames, each with a short `label` (such as Before, After or Hover). The first frame is the thumbnail; the full-size view switches frames.

### D5. Limits and Retention (Owner, 12/17/2026)

- PNG, JPEG and WebP only, the type read from the magic bytes, never the name.
- 2 MiB and 4,096 px per side per image; 16 MiB per page across its kept versions.
- An image is kept while any kept version (the last 10) uses it; it goes with the page, in the delete's transaction; an upload no page uses goes after 24 hours, in the hourly prune.
- Bytes are stored in SQLite as a BLOB, so backups and page delete cover them.
- Page-list cards show an icon and never load the image.
- `alt` text is required.

### D6. Before Comments Everywhere; Anchors Skip Images (Owner, 12/17/2026)

This change lands before "Comments on any line" reaches options, decisions and block pages (now `add-comments-everywhere`; see Ordering and Overlap). Comment anchors must skip images as they skip chart text: a canvas holds no text, and every text this change adds around an image is marked `data-ao-ui`: the thumbnail's hidden `alt` copy, the frame count, the frame buttons, Previous, Next, Pick This, Close, the place ("n of m"), the live region, the status texts "Mock-up no longer kept", "Mock-up didn't load" and "This mock-up was removed in a new version.", Try Again, and the preview's "Mock-up". `data-ao-ui` is the attribute the report anchor walker already rejects (`NOT_TEXT` in `web/src/report/anchor.ts`). The caption under an image block is agent text and stays page text.

### D7. Pixels on a Canvas; If the Spike Fails, Stop and Ask (Owner, 12/17/2026)

A plain `<img>` can't load an `/api` image (Context). The UI fetches the bytes with the header, then draws them on a canvas: `createImageBitmap(blob)` and `drawImage` onto a `<canvas role="img">`. No URL is loaded, so `img-src` never applies and the CSP stays exactly as it is.

Group 1 proves this under the real CSP in Chromium (the e2e suite's browser, which is the owner's browser family), with a control test showing that an object-URL image is refused, so violations are seen. If the canvas draws with no violation, the specs stand as written, including the browser-access rule that no UI code makes an object URL. If it fails, group 1 records the result under Spike Result, reports it, and stops: no later group starts, and nothing changes the CSP, `shell.rs` or the sink test, until the owner decides.

The alternative the owner would be asked about: an object URL (`URL.createObjectURL(blob)`) into an `<img>`. It needs `img-src 'self' blob:` in the CSP (in `shell.rs`, `crates/agent-office/tests/browser_api.rs` and `web/e2e/live.spec.ts`), a MODIFIED Strict CSP in this change's browser-access delta, Mock-Ups Draw Under the Strict CSP rewritten for object URLs, and a tested exemption in `no-html-sinks.test.ts` for the one file that sets the image's source.

Group 6 is T3 either way (it edits `api.ts`, `mockups/images.ts` and `no-html-sinks.test.ts`).

Why: the owner wants the CSP unchanged and any change to it to be the owner's own call; a canvas gets there without a new sink. A canvas also keeps "save image" and drag-out off agent images, which nobody needs here.

### D8. One Store of Images by Content, Uses per Kept Version (Planning, 12/17/2026)

Images are stored once by SHA-256 (`assets`), and a second table records which kept version of which page uses which image (`page_version_assets`). An upload is not tied to a session or a page.

Why: the same "today" screenshot often appears on several options and pages; storing by content dedupes it, and the id is checkable by anyone holding the file. Uses per version make retention exact: an image is needed exactly while a row points at it.

Passed over: images scoped to a session or a page (copies of the same bytes, and an upload must name a page that may not exist yet).

### D9. The Frame Shape (Planning, 12/17/2026)

`images: [{asset, alt, label?}]`, 1 to 4 frames (D4). `asset` is the bare SHA-256 as 64 lowercase hex characters. `alt` 1–500 code points; `label` 1–40; both more than white space. Two or more frames: every frame labelled, labels distinct, so the frame buttons have names. An empty list is refused rather than read as none, so a typo can't hide an image list. The `image` block's `caption` is 1–200 code points, like other titles.

Rust: `images: Option<Vec<ImageRef>>` on `QuestionOption` and `Ask` (absent and `[]` must differ), `ImageBlock { images: Vec<ImageRef>, caption: Option<String> }` through `content_block!`.

### D10. Upload Before Publish: `POST /assets` and `agent-office asset add` (Planning, 12/17/2026)

The agent adds each file, gets its id, and names the id in page data. `POST /assets` on the socket takes the raw body (no JSON, no multipart, any `Content-Type`), with its own 2 MiB body limit layered on the route. The reply is `{asset, media_type, width, height, bytes, existing}`. `agent-office asset add <FILE|->` reads the file (refusing locally past 2 MiB), sends it with a new `Client::post_bytes`, and prints the reply. No session: an upload belongs to no one until a page uses it.

Passed over: images inline in page data as base64 (the 512 KiB page limit, and every page read would carry them); a path the service reads (the service would read arbitrary files the agent names).

### D11. Publish Checks References, Budget and Orphans in Its Own Transaction (Planning, 12/17/2026)

`parse_data` stays pure; it checks frame shapes (D9) and `PageData::asset_refs` lists `(path, asset)` in reading order. `Store::publish` refuses the first asset the store lacks with `InvalidData` at its path as the first step of its write transaction: right after `self.write_tx()` and before the `existing` page query (`pages.rs`, around lines 80–81 at `991f034`), so a refused publish has run no insert, update or delete. After it inserts the version and its `page_version_assets` rows and prunes versions past 10 (their use rows first, since a foreign key holds them), it removes the images those pruned versions leave unused, by D14's rule, then sums the page's distinct images and refuses past 16 MiB with `TooLarge{what:"page_assets"}`. A refusal drops the transaction, so nothing is written. Because the check comes first, a `create_only` publish that collides with an existing page and also names an unknown asset now fails with `InvalidData`, not `Exists`. One store thread means no other writer can slip between the check and the insert.

### D12. Sniffing by Hand, No New Crate (Planning, 12/17/2026)

`assets::sniff` reads the signature (PNG `89 50 4E 47 0D 0A 1A 0A`; JPEG `FF D8 FF`; WebP `RIFF` then four bytes then `WEBP`) and the sides: PNG from `IHDR`; JPEG by walking markers to the first `SOF0`–`SOF15` other than `DHT` (`C4`), `JPG` (`C8`) and `DAC` (`CC`); WebP from the `VP8 ` frame header, `VP8L`'s packed 14-bit sides, or `VP8X`'s 24-bit sides plus one. Every read is bounds-checked; a short or odd header is `InvalidData{path:"body"}`. A side of 0 is refused the same way.

Why: about a hundred lines against a small, fixed set of formats, with no new dependency, licence entry or supply-chain review. The browser does the real decode.

Passed over: the `image` crate (large, full decoders); `imagesize` (small, but a new dependency for what fits in one file).

### D13. No Cap on Pending Uploads (Owner, 12/17/2026)

Uploads that no kept version uses have no total limit. Only the per-image limits and the hourly prune, which removes them 24 hours after their last add (D5), bound them.

Why: the owner picked no cap over a 64 MiB one, so an agent is never refused an upload for what other agents left lying around. The cost is in Risks.

### D14. Delete and Prune Remove Unused Images at Once (Owner, 12/17/2026)

A page delete removes the page's use rows and then every image those rows named that no kept version of any page still uses, in the delete's transaction (D5). The same rule runs when publish prunes versions (D11). An image added again since does not change this. So `drop_unused` takes the images the removed rows named and removes each one no `page_version_assets` row still names. The hourly prune adds a fourth part, `prune_assets`, removing images no kept version uses whose `uploaded_ms` is more than 24 hours old; like the other parts it runs even if another fails.

The race this accepts: agent B adds bytes already stored for page A (dedupe, `existing: true`), page A is deleted before B publishes, and B's publish is refused for an unknown asset at the field's path. B adds the file again and publishes. The skill says so (D21).

Why: the owner picked removal at once, so a deleted page's images never outlive it, over keeping re-added images up to 24 hours.

### D15. Migration 11 (Planning, 12/17/2026; Renumbered 12/22/2026)

`0011_assets.sql`, plain (no rebuild, no backup):

```sql
CREATE TABLE assets (
    sha256      TEXT    PRIMARY KEY NOT NULL
                        CHECK (length(sha256) = 64 AND sha256 NOT GLOB '*[^0-9a-f]*'),
    media_type  TEXT    NOT NULL CHECK (media_type IN ('image/png', 'image/jpeg', 'image/webp')),
    size        INTEGER NOT NULL CHECK (size BETWEEN 1 AND 2097152),
    width       INTEGER NOT NULL CHECK (width BETWEEN 1 AND 4096),
    height      INTEGER NOT NULL CHECK (height BETWEEN 1 AND 4096),
    uploaded_ms INTEGER NOT NULL,
    bytes       BLOB    NOT NULL CHECK (length(bytes) = size)
) STRICT;

CREATE TABLE page_version_assets (
    page_id TEXT    NOT NULL,
    version INTEGER NOT NULL,
    sha256  TEXT    NOT NULL REFERENCES assets (sha256),
    PRIMARY KEY (page_id, version, sha256),
    FOREIGN KEY (page_id, version) REFERENCES page_versions (page_id, version)
) STRICT, WITHOUT ROWID;

CREATE INDEX page_version_assets_by_asset ON page_version_assets (sha256);
```

`assets` keeps its rowid (SQLite advises against `WITHOUT ROWID` for large rows). `bytes` is the last column, so the prune reads `uploaded_ms` without walking each image's pages (changed in group 2, 12/22/2026: with it before `uploaded_ms`, a scan of 400 MiB of images took 69 ms against 0.3 ms). No `ON DELETE CASCADE`: deletes run in a fixed order, and the foreign keys make a forgotten step fail loudly, as `replies` does. The number is rechecked against `origin/main` before merge (AGENTS.md).

### D16. The Serve Route Is Page-Scoped and `no-store` (Planning, 12/17/2026)

`GET /api/pages/{id}/assets/{asset}` serves an image only if a kept version of that page uses it, so a page serves exactly what it shows and nothing pruned. Not found and not used look the same (404). Headers: the stored `Content-Type`, `Content-Length`, `Cross-Origin-Resource-Policy: same-origin`, plus what `shell::headers` adds to every reply (`nosniff`, `no-store` among them). The UI caches bytes in memory per page view (D17), so `no-store` costs nothing and leaves no copy of a deleted page's images in the browser's disk cache.

### D17. Fetch Once, Decode at Drawn Size, Release on Leave (Planning, 12/17/2026)

`web/src/mockups/images.ts` keeps one `Promise<Blob>` per `(page, asset)` while the version on screen names the image, and no longer than the page view, fetched with `fetchAsset` in `api.ts` (the header, same-origin credentials). `decode` first decodes at full size with `createImageBitmap(blob)`, which gives the natural width and height after the browser's default EXIF orientation (`imageOrientation: 'from-image'`). When that is larger than the box (drawn size times `devicePixelRatio`; for the full-size view, the size it shows), it makes a second bitmap with `createImageBitmap(full, {resizeWidth, resizeHeight, resizeQuality: 'high'})`, keeping the shape, and closes the full one; otherwise it keeps the full one, so nothing is upscaled. The sides stored at upload are read from the header before orientation and are used only for the limits, never for drawing. Each canvas `close()`s its bitmap once it has drawn it, since the canvas keeps its own copy, and one that unmounts or changes image mid-decode closes the bitmap undrawn. A page's kept versions use at most 16 MiB of images, and the view holds only those its version on screen names, so holding them is cheap. Every decode, thumbnail or full-size view, decodes the full image first, which is up to 64 MiB for 4,096 by 4,096 pixels; and since a flat-colour image that size compresses to about 65 KB, the 16 MiB page budget can hold about 250 of them. So every decode in the page view goes through one queue in `images.ts` and runs one at a time: the next starts only after the current one has made its resized bitmap and closed its full one. A full-size view decode goes to the front of the queue (behind only the decode already running), so opening the view never waits on a page of thumbnails. At most one full bitmap exists for decoding at any moment; what the full-size view shows is its canvas's own copy.

As built (group 7's review, 12/22/2026): a canvas is also drawn again when the screen's pixel ratio changes, as when the window moves to another screen, from the bytes already in memory.

As built (the branch review, 12/22/2026): the view first kept the bytes of every image it had shown, so a page left open through many versions could hold more than 16 MiB. Now, when a new version arrives, `keepNamed` lets go of each image its data doesn't name; one a later version brings back is fetched again. A fetch or decode on its way for one that went ends as it does when its canvas goes: nothing is drawn, its bitmap is closed and its bytes aren't kept. The full-size view open on it says it was removed (D18). A canvas whose image is no longer kept (a 404) looks again on each new version, saying so until it is drawn; one that failed another way still waits for Try Again. Both hear of a new version from `version` in `MockupPage`: the page's creation time and version, so reading the same version again does nothing.

The page id reaches the cards through `provideAssetPage(id, page)` in `PageView.vue` and `useMockupPage()`, as `provideStill` does for previews, so no page component gains a prop.

### D18. The Full-Size View (Planning, 12/17/2026)

A native `<dialog>` shown with `showModal()`, as `ConfirmDialog.vue` and `Finder.vue` are: the backdrop, the inert page and the top layer come from the browser. Role `dialog`, named by its heading (the item's name). Focus starts on Close. Escape, Close and a backdrop click close it (a viewer, not a confirm step). Contents, top to bottom: heading and place ("2 of 3"); an image block's heading is its `caption`, else its first frame's `alt`; the canvas, fitted to the dialog's content box and never above the image's own size; the caption (the frame's `alt`, which names the canvas through `aria-labelledby`); frame buttons (`aria-pressed`); Previous, Pick This, Next, Close.

Stepping covers the items of the same list that have images: a question's options, a decisions page's asks, a block input's options; an image block has none. Left and Right step without wrapping; 1–4 pick a frame. Pick This calls the same handler as the card (`choose` in `QuestionCard.vue` and `ChoiceInput.vue`, the toggle in `MultiInput.vue`), so staging, limits and Other work as before; it shows only while the option's control is enabled, and never on asks, whose choices are a separate question (Approve, Reject, Defer). Pick This keeps its name and shows the picked state with `aria-pressed` only (no relabel to "Picked"). The view stays open after Pick This. Each step updates a visually hidden `aria-live="polite"` region with the item's name and place ("Option two, 2 of 3"); focus stays where it was. Close returns focus to the thumbnail of the item shown last. Agent changes follow the page Delete dialog's rule (browser-ui Modal Confirm Dialogs): the view never moves on its own.

As built (group 6, 12/22/2026): the page has one view, drawn by `PageView.vue` beside the page as the Delete dialog is, not one per card. A view inside a card would close when a new version moves or removes the card's question, or the page is deleted. Each card's list registers under its staged key; a question listed in two plan sections has two under one key. The view stays with the list it was opened from while that is drawn, then follows the newest left under the key. A closed page's option controls are disabled one by one instead of by their `<fieldset>`, which would disable the thumbnails with them.

As built (group 7, 12/22/2026): an image block registers under its item key, `c:<id>`, or `c:<parent key>/<index>` without an id, so no two share one. A block with an id is followed wherever it moves on the page. One without is its place, as it is for Changed marks: moved, the view says it was removed; and another image block without an id that takes its place is drawn there. The view opens on the first frame whichever one the block shows (browser-ui, Stepping and Frames).

### D19. The Thumbnail Is the Button (Planning, 12/17/2026)

The whole thumbnail is one `<button>` holding the canvas, so a click on the picture enlarges instead of picking (D3). Its name is "Enlarge mock-up of <name>", and the first frame's `alt` describes it (`aria-describedby` to a visually hidden copy), since a button's content is presentational. An image block's name is its `caption`, else its first frame's `alt`. The box is at most 20 rem wide and 12 rem tall, the image contained in it; the frame count ("3 frames") sits in its corner. These carry `data-ao-ui` (D6): the thumbnail's hidden `alt` copy, the frame count, the frame buttons, Previous, Next, Pick This, Close, the place ("n of m"), the live region, the status texts "Mock-up no longer kept", "Mock-up didn't load" and "This mock-up was removed in a new version.", Try Again, and the preview's "Mock-up". It sits under the card's heading line, above the summary.

As built (group 7, 12/22/2026): the frame count is drawn over the button, not inside it. Axe asks that words seen inside a button be in its name (`label-content-name-mismatch`, serious), and the name is fixed. It still describes the button.

### D20. Previews Draw an Icon (Owner D5; Details by Planning, 12/17/2026)

Under `useStill()`, the thumbnail and the image block draw Lucide's `image` icon and "Mock-up" in a box of the same size, and never call `images.ts`. Previews are already inert and hidden from assistive technology, so the icon needs no name.

### D21. The Skill (Owner Need, 12/17/2026)

`plugin/skills/agent-office/SKILL.md` gains a Mock-Ups section: for a UI or UX choice, render each option's mock-up, `agent-office asset add` each file, attach the id to the option's `images` with `alt`, use labelled frames for before and after or states, never paste mock-ups into chat instead, the limits and the 24-hour rule, and that a publish refused for an unknown `asset` after a page delete means adding the file again and publishing again (D14). The type table's options and decisions rows and the Block Pages table name `images` and `image`. The skill's `examples/` don't change: an example naming an asset id wouldn't publish on a fresh home, so the flow is tested from the CLI (`asset_add_then_publish_options_with_mockups`).

### D22. Docs (12/17/2026)

Each group updates what its own work describes (AGENTS.md, Keeping Docs Current):

- `docs/architecture/concepts.md`: Agent to Office Service gains an Images bullet (add image bytes, get an id, name it in page data; refused past the limits); Owner UI to Office Service notes reading a page's images; the Glossary gains Image (asset). No role or rule changes, so the context diagram doesn't change.
- `docs/architecture/storage.md`: the two tables in the diagram and table list, migration 11 in the migrations table, `SCHEMA_VERSION` 11, retention rows for both tables, the prune's four parts.
- `docs/architecture/security.md`: the upload route's checks, the serve route's scope and headers, and in Agent Text and Reports that images are drawn from fetched bytes on a canvas, never from a URL.
- `docs/architecture/README.md`: the Component Map (`assets.rs`, `cli/asset.rs`, `web/src/mockups/`) and the CLI command list; Known Gaps rechecked.
- `docs/architecture/runtime.md`: the prune row names images. `docs/architecture/flows.md`: the publish step names the image checks.
- `docs/guide.md`: mock-ups on options and asks, the full-size view, the image block. `docs/operations.md`: Back Up says images are inside the database file.
- `DESIGN.md`: a Mock-Ups entry under Components.
- The binding pages (`bindings/agent-host/`, `bindings/platform/`) don't change: no must-provide changes.

### D23. One Change, Groups Reviewed One by One, T3 Branch (Planning, 12/17/2026)

One change, built in the groups of `tasks.md`, each reviewed at its tier before the next starts, then a T3 branch review (six reviewers and a verifier). T3: a socket route that takes raw bytes, a browser route that serves them, a schema migration with retention rules, and a check of the CSP.

## Global Constraints

- **Types:** `image/png`, `image/jpeg`, `image/webp`, by signature only (D12).
- **Per image:** at most 2,097,152 bytes; each side 1 to 4,096 px.
- **Per page:** at most 16,777,216 bytes of distinct images across its kept versions (`VERSIONS_KEPT` 10), counted after the publish's own pruning.
- **Pending:** no cap on images no kept version uses (D13); the 24-hour prune bounds them.
- **Unused images:** removed by the hourly prune once `uploaded_ms` is more than 86,400,000 ms old; re-adding restarts the clock. A publish or delete that leaves an image unused removes it at once, re-added or not (D14).
- **Frames:** 1–4 per `images`; `alt` 1–500 code points; `label` 1–40 code points, required and distinct when there are 2 or more; `caption` 1–200 code points; all more than white space.
- **Asset id:** the SHA-256 of the bytes, 64 lowercase hex characters, named `asset` in data and replies.
- **Refusals:** `invalid_data: body` (empty, wrong type, unreadable header, side 0), `too_large: asset`, `too_large: asset_pixels`, `too_large: page_assets`, `invalid_data: <path>.asset` (unknown at publish), `invalid_data: asset` (serve route, malformed id), `not_found` (serve route). No new error code or variant.
- **Routes:** socket `POST /assets` (body limit 2,097,152 bytes); TCP `GET /api/pages/{id}/assets/{asset}`.
- **CLI:** `agent-office asset add <FILE|->`, one JSON line `{"asset", "media_type", "width", "height", "bytes", "existing"}`.
- **Serve headers:** `Content-Type` as stored, `Content-Length`, `Cross-Origin-Resource-Policy: same-origin`, and `shell::headers`' set (`no-store`).
- **CSP:** unchanged, exactly browser-access Strict CSP's string. A change happens only if the owner chooses it after a failed spike (D7).
- **Migration:** `0011_assets.sql`, plain; `SCHEMA_VERSION` 11.
- **Dependencies:** none added, in Rust or in `web/package.json`.
- **UI strings:** "Enlarge mock-up of <name>", "<n> frames", "<n> of <m>", "Previous", "Next", "Pick This" (picked state by `aria-pressed`), "Close", "Mock-up no longer kept", "Mock-up didn't load", "Try Again", "This mock-up was removed in a new version.", and "Mock-up" in previews.
- **Keys in the view:** Left and Right step items (no wrap); 1–4 pick a frame; Escape closes.
- **Sizes:** thumbnail box at most 20 rem by 12 rem, image contained; image block up to the column's width and never above the image's own width; full-size image fitted to the dialog's content box, never above its own size.
- **Attributes:** `data-ao-ui` (D6) on the thumbnail's hidden `alt` copy, the frame count, the frame buttons, Previous, Next, Pick This, Close, the place ("n of m"), the live region, the status texts "Mock-up no longer kept", "Mock-up didn't load" and "This mock-up was removed in a new version.", Try Again, and the preview's "Mock-up"; `data-ao-mockup` on each drawn image with `loading`, `drawn`, `missing` or `failed`, for tests.
- **Unchanged:** answer shapes, `web_src_has_no_html_sinks` (with `createObjectURL` added to `SINKS`), `page_load_p95_under_200ms`, every existing anchor, report and preview test.
- **Clean room:** nothing from It's source, binary or repository.

## Interfaces per Task Group

### Group 1: Spike

- **Consumes:** the harness (`startService`, `pair`, `publish`), `CSP` in `shell.rs`.
- **Produces:** `web/e2e/mockups.spec.ts` with `bitmap_from_fetched_bytes_draws_under_the_csp` and `blob_image_url_is_refused_under_the_csp`; the result recorded under Spike Result below; on a failure, a stop for the owner's decision (D7).

### Group 2: Asset Store and Migration 11

- **Consumes:** `Store`, `WriteTx`, `now_ms` (`store.rs`); `MIGRATIONS` (`db.rs`); `sha2` (already an `ao-core` dependency).
- **Produces:**
  - `crates/ao-core/src/migrations/0011_assets.sql` (D15) and its `MIGRATIONS` entry.
  - `crates/ao-core/src/assets.rs`, re-exported from `lib.rs`:
    ```rust
    pub const MAX_ASSET_BYTES: usize = 2 * 1024 * 1024;
    pub const MAX_ASSET_SIDE: u32 = 4_096;
    pub const MAX_PAGE_ASSET_BYTES: u64 = 16 * 1024 * 1024;
    pub const UNUSED_ASSET_TTL_MS: i64 = 24 * 60 * 60 * 1000;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    pub enum MediaType { Png, Jpeg, Webp }
    impl MediaType { pub fn as_str(self) -> &'static str; pub fn parse(s: &str) -> Option<Self>; }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ImageInfo { pub media_type: MediaType, pub width: u32, pub height: u32 }
    /// Signature and sides only (D12). `InvalidData{path:"body"}`, `TooLarge{what:"asset"|"asset_pixels"}`.
    pub fn sniff(bytes: &[u8]) -> Result<ImageInfo, Error>;

    /// 64 lowercase hex characters.
    #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
    pub struct AssetId(String);
    impl AssetId { pub fn parse(s: &str) -> Result<Self, Error>; pub fn of(bytes: &[u8]) -> Self; pub fn as_str(&self) -> &str; }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    pub struct Added { pub asset: AssetId, pub media_type: &'static str, pub width: u32, pub height: u32, pub bytes: u64, pub existing: bool }

    impl Store {
        /// `add_asset_at(bytes, now_ms())`.
        pub fn add_asset(&self, bytes: &[u8]) -> Result<Added, Error>;
        /// Sniff, then store with `uploaded_ms = now_ms` or set an existing image's `uploaded_ms` to it.
        /// Public so tests set the clock, as `prune_assets` does.
        pub fn add_asset_at(&self, bytes: &[u8], now_ms: i64) -> Result<Added, Error>;
        /// The image, if a kept version of `page` uses it; else `NotFound`.
        pub fn page_asset(&self, page: &PageId, asset: &AssetId) -> Result<(MediaType, Vec<u8>), Error>;
        /// Fourth prune part: unused and older than `UNUSED_ASSET_TTL_MS`. Returns the count.
        pub fn prune_assets(&self, now_ms: i64) -> Result<usize, Error>;
    }
    ```
  - In group 2, the public `prune_assets` is called by nothing yet; group 4 adds `drop_unused` with its callers (a `pub(crate)` function with no caller would fail `clippy -D warnings` on `dead_code`) and wires the prune in.
  - `crates/ao-core/tests/common/mod.rs` (new: `#![allow(dead_code)]`, `pub mod images;`) and `crates/ao-core/tests/common/images.rs`: the test image builders (Group 4 says how).

### Group 3: Upload Route and CLI

- **Consumes:** `Store::add_asset`, `Added`; `socket_router`; `Client`.
- **Produces:** `POST /assets` (`upload_asset` in `agent_api.rs`, a route-level `DefaultBodyLimit::max(MAX_ASSET_BYTES)`; a 413 rejection maps to `too_large: asset`); `Client::post_bytes(&self, path: &str, body: Vec<u8>) -> Result<Value, CliError>` (`Content-Type: application/octet-stream`); `crates/agent-office/src/cli/asset.rs` with `AssetArgs { command: AssetCommand::Add { file: String } }` and `Command::Asset` in `cli/mod.rs`.

### Group 4: Shapes, Publish Checks and Retention

- **Consumes:** groups 2 and 3.
- **Produces:**
  - `shapes.rs`: `ImageRef { asset: String, alt: String, label: Option<String> }` (`objects_only!`); `images: Option<Vec<ImageRef>>` on `QuestionOption` and `Ask`; `ImageBlock` via `content_block!`, `Block::Image` with every match arm (`id`, `show_if`, `is_optional`, `is_input`), `parse_block`'s `"image"`; `MAX_IMAGES` 4, `MAX_ALT_CHARS` 500, `MAX_FRAME_LABEL_CHARS` 40; `check_images(at, &[ImageRef])` called from `check_questions`, `check_options`, the asks loop and `BlockWalk`; `impl PageData { pub fn asset_refs(&self) -> Vec<(String, &str)> }` in reading order.
  - `crates/ao-core/src/assets.rs` gains, with its two callers:
    ```rust
    /// In a write transaction: drop each image in `candidates` that no row of `page_version_assets` names (D14).
    pub(crate) fn drop_unused(tx: &Transaction, candidates: &[String]) -> Result<(), Error>;
    ```
  - `pages.rs` `publish`: the D11 steps. `delete_page`: `DELETE FROM page_version_assets WHERE page_id = ?1` before `page_versions`, then `drop_unused` over the images it named (D14). `serve` in `service/mod.rs`: `prune_assets` as the prune's fourth part.
  - `crates/ao-core/tests/fixtures/blocks.json` doesn't change: an `image` block must name an uploaded image, and that fixture is published as is by several suites. Image blocks are covered by `publishes_images_on_options_asks_and_block_inputs` and `rejects_bad_image_blocks`.
  - Test images are built in code, never checked in: `crates/ao-core/tests/common/images.rs` (group 2) makes a valid PNG of any size with stored deflate blocks (one fixed-Huffman run above 1 MiB of pixel data), padded with an ancillary chunk to an exact byte count, and JPEG and WebP headers of the three kinds; `assets.rs`, `pages.rs` and `db.rs` use it through `mod common;`, and `crates/agent-office/tests/common/` reaches it with a `#[path]` module. The e2e suite builds PNGs with Node's `zlib` in `harness.ts` (`pngBytes(width, height, rgba)`).

### Group 5: Serve Route

- **Consumes:** `Store::page_asset`; `browser_api::router()`.
- **Produces:** `GET /api/pages/{id}/assets/{asset}` (`get_asset` in `browser_api.rs`), returning `Response` with the D16 headers.

### Group 6: Images in the UI

- **Consumes:** the serve route; `HEADERS` in `api.ts`; `useStill()`; `OptionCard.vue`; `Icon.vue` and `web/src/icons/map.ts`.
- **Produces:**
  - `web/src/pages/shapes.ts`: `export interface ImageRef { asset: string; alt: string; label?: string }`; `images?: ImageRef[]` on `QuestionOption` and `Ask`; `defaults.ts` copies them in `option()` and `ask()`.
  - `web/src/api.ts`: `export async function fetchAsset(pageId: string, asset: string): Promise<Blob>` (rejects with `ApiError`, 404 as `not_found`).
  - `web/src/mockups/scope.ts`: `provideAssetPage(id: MaybeRefOrGetter<string>, page?): void` (the page view is reused from page to page; it calls `forgetPage` on a change of id and on leaving, and `keepNamed` on a new version of `page`), `ViewerItem`, `useMockupPage()`, and `useMockupList(key: string, list: MockupList): (id: string) => void`, where `MockupList` is `{ items: () => ViewerItem[]; pickable; picked; pick: (id) => void; closed: (lastId) => void }` and the result opens the view on that list; a key can hold several lists, and each removes only itself.
  - `web/src/mockups/images.ts`: `export type ImageState = 'loading' | 'drawn' | 'missing' | 'failed'`; `export function assetBlob(pageId: string, asset: string): Promise<Blob>` (one per pair; `keepNamed(pageId, data)` on a new version, `forgetPage(pageId)` on leave); `export function decode(blob: Blob, box: { width: number; height: number }): Promise<ImageBitmap>` (D17: decode full, read the natural sides, resize down to `box` × `devicePixelRatio` only when larger, close the full bitmap after a resize). `decode(blob, box, { front?: boolean })`: every call joins one queue per page view and runs one at a time; `front: true` (the full-size view) joins at the head, behind only the running decode. An optional `signal` drops a decode whose canvas has gone; `forgetAsset(pageId, asset)` lets go of bytes that won't decode, so Try Again fetches them again.
  - `web/src/mockups/MockupCanvas.vue`: props `{ asset: string; alt?: string; labelledBy?: string; box: { width: number; height: number } }`; a `canvas` (`role="img"` with `aria-label` or `aria-labelledby` when `alt` or `labelledBy` is given, else presentational), `data-ao-mockup`, the missing and failed states, Try Again; closes its bitmap as soon as it is drawn. Also `front?: boolean`, emits `state: [ImageState]`, exposes `retry()`. The states' texts are `MockupStatus.vue`, which the thumbnail draws beside its button, since a button can't hold Try Again.
  - `web/src/mockups/MockupThumb.vue`: props `{ name: string; images: ImageRef[] }`, emits `open`; the D19 button; group 7 adds `frame?: number` and `wide?: boolean`, an image block's picture; under `useStill()`, the D20 icon.
  - `web/src/mockups/MockupViewer.vue`: props `{ items: ViewerItem[]; pickable: (id: string) => boolean; picked: (id: string) => boolean }`, emits `pick: [id: string]`, `closed: [lastId: string]`; exposes `open(id: string): void`; where `interface ViewerItem { id: string; name: string; images: ImageRef[] }`.
  - `OptionCard.vue`: draws `MockupThumb` when `option.images`, emits `enlarge: [id: string]`. It exposes `focusMockup()` and `optionId`. `QuestionCard.vue`, `blocks/ChoiceInput.vue`, `blocks/MultiInput.vue`: `useOptionMockups` (`mockups/options.ts`, over `useMockupList`), wired to their pick handlers. `views/PageView.vue`: `provideAssetPage(id, page)` and `MockupHost.vue`, which draws the page's one `MockupViewer` (D18, As built).
  - `web/src/no-html-sinks.test.ts`: `createObjectURL` in `SINKS`.
  - `web/src/icons/map.ts`: Lucide's `Image` added as `mockup`, for the preview icon (D20).
  - `web/e2e/harness.ts`: `addAsset(svc: Service, bytes: Buffer): Promise<string>` writes the bytes to a temp file under `svc.tmp`, runs `cli(svc, 'asset', 'add', file)` (which spawns with stdin ignored, so no `-`), and returns the `asset` from its JSON line.
  - `DESIGN.md` Mock-Ups; styles in `web/src/mockups/mockups.css` (imported in `main.ts`) from `--ao-*` only.

### Group 7: Asks and the Image Block

- **Consumes:** group 6's components.
- **Produces:** `Decisions.vue` draws `MockupThumb` per ask with images and registers its asks with `useMockupList` (no pick); `shapes.ts` `ImageBlock { type: 'image'; images: ImageRef[]; caption?: string }` in `ContentBlock`; `defaults.ts` `block()` case `'image'`; `blocks/items.ts` `CONTENT_TYPES` gains `image`; new `web/src/blocks/ImageBlock.vue` (its name, for the enlarge button and the view's heading, is `caption ?? images[0].alt`; `useMockupList` with a single item and no pick); `BlockList.vue` draws it.

### Group 8: Skill and Docs

- **Consumes:** every limit and command above.
- **Produces:** `SKILL.md`'s Mock-Ups section and table rows (D21); the D22 docs not done in earlier groups.

## Review Focus

- **Upload path (group 3, T3):** the body limit applies before the body is buffered past 2 MiB; the store is never called for a refused body; sniffing never panics or reads past the end on short, truncated or hostile headers (bounds on every index; JPEG marker lengths under 2; a `VP8X` with zero-sized fields); the type comes only from the signature; logs carry the route, asset id and code only, checked by the log assertion in `asset_upload_refusals_over_socket` (the CLI never sends the file name).
- **Serve path (group 5, T3):** only images a kept version of that page uses; 404 alike for "no page" and "not used", so ids can't be probed across pages; the exact stored `Content-Type`; `nosniff`, `no-store` and CORP present; no route serves an image by id alone; the guard's header and cookie checks run first.
- **CSP (group 1, T3):** the canvas path runs under the exact CSP with no violation; the control test proves violations are seen; the CSP string is unchanged in its three copies and nothing creates an object URL or sets an image source; a failed spike stops the work (D7).
- **Size and abuse limits (groups 2–4):** 2 MiB, 4,096 px, 16 MiB per page counted on distinct images after pruning, no cap on unused uploads (D13); a 4,096 × 4,096 full decode (64 MiB) is the most one image costs, and the decode queue keeps it to one at a time.
- **Transactions (groups 2 and 4, T3):** publish checks, inserts, prunes, drops orphans and checks the budget in one transaction; a refused publish or delete writes nothing; the delete order satisfies the foreign keys; `PRAGMA foreign_key_check` stays empty after every test.
- **Prune (group 4):** the fourth part runs even when another fails and logs counts only (`prune_assets_runs_when_another_part_fails`, `sweep_and_prune_log_their_counts`).
- **Retention (groups 2 and 4):** an image used by any kept version of any page is never dropped; one used by a pruned version only is dropped in that publish, re-added or not (D14); an unused upload goes after 24 hours and not before; re-adding restarts the clock.
- **Accessibility (groups 6 and 7):** `alt` reaches assistive technology in every state (thumbnail description, canvas name, caption); the view's focus start, trap, Escape and return; Left and Right don't fire while focus is in a text field; Pick This announces its pressed state; axe in both modes.
- **Agent text (groups 6 and 7):** `alt`, `label`, `caption` and names only ever become text nodes or ARIA attributes; no `style` attribute (canvas size through classes and the CSSOM only).

## Assumptions

- The owner's browser is Chromium-family, as the e2e suite is; `createImageBitmap` with resize options works there.
- `createImageBitmap` applies EXIF orientation by default (`from-image`), so drawn sides can differ from the stored, pre-orientation sides; the stored sides serve only the limits (D17).
- The browser decodes JPEG and WebP as it does PNG. The e2e suite draws PNGs built in code; the service's own tests cover all three types' headers, and the hands-on check draws a JPEG and a WebP.
- Agents render mock-ups at sizes that fit 2 MiB as PNG or WebP; a full-page render that doesn't can be saved as JPEG or WebP.
- The SQLite file grows by the images it holds, at most 16 MiB per page plus whatever unused uploads the last 24 hours brought (D13); `VACUUM` is not run, so freed pages are reused rather than returned to the disk.

Planning decisions the owner accepted with the plan (12/17/2026, plan page v1), each in its decision:

- The serve route is `no-store`, with an in-memory cache (D16, D17).
- No Pick This on asks; the view stays open after Pick This (D18).
- The thumbnail as the enlarge button, at most 20 rem by 12 rem, under the heading line (D19).
- Frame labels required when there are two or more frames (D9).
- Hand-written sniffing, no new crate (D12).

## Risks / Trade-offs

- [The canvas path fails under the CSP in some browser state] → Group 1 proves it first in the real browser and service, and a failure stops the work for the owner's decision; D7 writes down the object-URL alternative and what it would change.
- [A large page of images is slow to open or heavy on memory] → Bytes load after the page draws; every decode, thumbnails included, decodes the full image first, but one at a time through one queue, and each thumbnail keeps only its small resized bitmap; the full-size view's decode jumps the queue; `page_load_p95_under_200ms` must pass unchanged.
- [The database grows] → The per-page cap, retention tied to kept versions, and the 24-hour prune bound it; deleted pages free their images in the same transaction.
- [A looping agent uploads without publishing] → With no cap on unused uploads (D13), it can grow the database for up to 24 hours, at up to 2 MiB per distinct image, until the hourly prune removes them; the owner accepted this over a cap. The upload log names each asset id, so the source shows.
- [Dedupe race on delete] → An agent that re-added bytes a deleted page used gets `invalid_data` at the asset's path on publish (D14); the skill tells it to add the file again and publish again.
- [A hostile file crashes a parser] → The service reads headers only, with bounds checks and tests on cut files; the browser's decoder does the rest, in the renderer's sandbox.
- [Decoding a 4,096 × 4,096 image costs 64 MiB] → One at a time through the decode queue, thumbnails included; each full bitmap is closed after resizing.
- [Two branches take migration 11] → The AGENTS.md recheck before merge; it already moved this change from 10 to 11 (Ordering and Overlap).
- [A build older than this one can't open schema 11] → As for every migration: fail forward, no downgrade (Migration Plan).

## Migration Plan

- Migration 11 is plain: it adds two empty tables and an index, with no backup file. Opening an existing database moves it to schema 11 in the same transaction as any other pending plain migration.
- Going back a release isn't possible after the move: older builds refuse a schema newer than their own, and the self-update start guard puts a failed new build back only while the schema hasn't moved. This change fails forward, as the repo does.
- Pages published before the change are unchanged: no field is added to stored data.
- After merge, with the owner's yes (it changes the machine): install the release and run the hands-on check (`tasks.md`).

## Ordering and Overlap

Checked 12/22/2026, when work started. This branch was cut from `origin/main` at `1df155b` and has merged it at `991f034`. `git branch -r` lists only `origin/main`; `gh pr list` shows no open PR; no other session is working in this repo.

- **What merged since the plan was approved:** `add-comment-popover` (report comments; browser only), `spike-session-push` (docs) and `add-open-in-claude` (migration 10, `host_ref`, `POST /api/pages/{id}/open-session`, a control in `PageHeader.vue`, `PageRow.vue` and `PageTile.vue`). None changes the option or ask shapes, `pages.rs`, `defaults.ts`, `OptionCard.vue`, `Decisions.vue`, `shell.rs` or the CSP. The one plan change is the migration number, with the database tests (task 2.1) and the service-lifecycle requirements that name the latest version.
- **`add-comments-everywhere` (not yet proposed)** brings comments to every page type. This change lands before it, and its anchors must skip images (D6).
- **Migration number.** 11 (Context). Task 9.2 rechecks it.
- **Rechecked when the build finished (12/22/2026).** `origin/main` is still `991f034`, already merged here, and its latest migration is 10, so 11 is free.
- **Task 0.1** lists `git branch -r` and open PRs again and records any that touch `shapes.rs`, `pages.rs`, `db.rs`, `agent_api.rs`, `browser_api.rs`, `shell.rs`, `OptionCard.vue`, `Decisions.vue` or the migrations folder.

## Open Questions

None. The owner approved the plan on 12/17/2026 and decided D7, D13 and D14.

## Spike Result

12/22/2026, on top of `1bebd4c`, Chromium 159.0.8154.6 (Playwright), against the real service and its unchanged CSP:

- `bitmap_from_fetched_bytes_draws_under_the_csp` passed: the pixel read back has the PNG's colour, and no violation fired.
- `blob_image_url_is_refused_under_the_csp` passed: the image failed to load, and one violation named `img-src`.

The canvas path stands (D7), and the CSP doesn't change.

## Baseline

| Run | Commit | Result |
|---|---|---|
| Before any code (12/22/2026) | `6ae1a5d` | Every Acceptance command passed: `cargo test --workspace` 893 passed, 3 ignored; `pnpm --dir web test` 416 passed; `pnpm --dir web e2e` 340 passed (three shards). No pre-existing failure |
| All eight groups (12/22/2026) | `adfbcce` | Every Acceptance command passed: `cargo test --workspace` 929 passed, 3 ignored; `pnpm --dir web test` 448 passed; `pnpm --dir web e2e` 378 passed (three shards). In an earlier run, on `fa7feec`, `modified_enter_adds_a_new_line` (`web/e2e/status.spec.ts`) failed once; it also failed 1 of 40 runs with `origin/main`'s UI, so this change didn't cause it |

## Hands-On Check

Passed on 12/23/2026 on `0.1.0-pre.1035`, in the owner's Chrome.

- **Install:** the updater installed the release by itself (from `0.1.0-pre.1002`). A read-only query showed schema 11 and a clean integrity check. `agent-office service check` wasn't run, since it is refused while the service holds the home.
- **Images:** two PNGs, a JPEG and a WebP were added and drew, on an options page, a decisions page and a blocks page.
- **Options:** thumbnails sat under the option names and the cards stayed stacked. Enlarging picked nothing. Right went from the first option to the third, passing the one without an image; 1 and 2 switched frames; Pick This picked and showed as pressed; Escape put focus on the last option's thumbnail.
- **Closed pages, the ask and the image block:** mock-ups opened, without Pick This.
- **Previews:** the page grid and the finder showed the icon and fetched no image.
- **Dark and light:** dark was checked on all three pages. Light was checked on the options page and its full-size view only, by removing the dark styles in the test tab.
- **Not tried by hand:** Pick This on the block page's `choice` input, whose page was published closed so it wouldn't notify. The browser tests cover it.
- **Clean-up:** after the three pages were deleted, no images were left in the database.

## Review Record

| Round | Reviewer | Material Findings | Changes |
|---|---|---|---|
| 1 | Fresh plan reviewer (12/17/2026) | 8 material: (1) D14 removed re-added images at once, against the 24-hour rule; (2) the 24-hour prune scenario couldn't be built on the real clock; (3) two `addAsset` signatures, and the harness CLI has no stdin; (4) D17 had no source for the natural size; (5) group 6 below T3 while editing sensitive files; (6) the image block had no name; (7) "before any insert" not pinned in `publish`, and no foreign-key check on delete; (8) the 64 MiB pending cap read as settled. 7 minor: `data-ao-ui` on the hidden `alt` copy and controls, one Pick This name, a live region for stepping, the icon map, test binaries in 3.2, the comments roadmap row, the upload log rule | All fixed: D14 rewritten with the re-add exception and scenario `readded_image_survives_its_page_delete`, race and skill re-add rule removed; `add_asset_at`; one `addAsset(svc, bytes)` in group 6; D17 decode-then-resize; group 6 T3; image block named by `caption`, else first `alt`; D11 and task 4.3 pin the check after `write_tx()`, foreign-key check added; D13 and D14 marked as waiting on the owner (since decided: see the Owner row); minor points in D18, D19, specs, tasks 3.1, 3.2, 6.4 and the roadmap |
| 2 | Fresh plan reviewer (12/17/2026) | 2 material: (1) `drop_unused` placed in group 2 with no caller, so group 2's `clippy -D warnings` would fail on `dead_code`; (2) the decode queue, the author's own addition in round 1, was under-specified and untested, and Risks still said full decodes happen only in the full-size view. 7 minor: one `data-ao-ui` list everywhere, D14 marked as waiting on the owner in Global Constraints plus an if-no list, ties keep the image, the image block in `previews_never_load_mockups`, the 23 h 59 min prune case, a test for the prune's fourth part, the proposal's Impact list | All fixed: `drop_unused` moved to group 4 (Interfaces, tasks 2.3 and 4.3); D17, Interfaces and new requirement Decodes Run One at a Time with `decodes_run_one_at_a_time` (tasks 6.1, 6.3), the full-size decode at the queue's head, Risks and Review Focus corrected; new requirement Mock-Up Interface Text Marked holds the one list, repeated verbatim in D6, D19 and Global Constraints; D14 tie rule and if-no list; spec and tasks 4.1, 4.4, 6.1, 7.1, 7.3; `prune_assets_runs_when_another_part_fails`; proposal Impact |
| 3 | Fresh plan reviewer (12/17/2026) | 2 material: (1) the tie rule kept images in the tests that expect removal, since `add_asset` and `publish` share the real clock; (2) `mockup_interface_text_is_marked` checked an image block caption in group 6, before image blocks exist. 5 minor: the decode Risks line, no `crates/ao-core/tests/common/mod.rs`, literal `9` schema asserts, `create_only` plus unknown asset now `InvalidData`, Image Block Fields pointing at the wrong requirement | All fixed: removal tests add with `add_asset_at(bytes, 1_000)` (task 4.1, Group 4 Interfaces) and D14 notes a production tie only lingers up to 24 hours; the caption half moves to task 7.1 and the scenario names the blocks page; Risks reworded; `common/mod.rs` in task 2.1, Group 2 and the proposal; task 2.1 names the literal asserts; D11 notes the `create_only` case; Image Block Fields points to Image Frame Fields |
| 4 | Fresh plan reviewer, confirmation (12/17/2026) | 1 material: task 2.1 listed 7 of the 13 latest-version `user_version` asserts and missed that migration 10's tables break `without_later_tables` and `migration_0009_adds_update_tables` | Fixed in task 2.1: all 13 lines listed, `LATER` gains both tables, `rest` leaves them out. No further material findings |
| Owner | Owner plan approval (12/17/2026, plan page v1) | D7 stop and ask, D13 no cap, D14 remove at once | Applied: D7, D13 and D14 rewritten as owner decisions; the Pending Upload Limit requirement, `pending_uploads_stop_at_64_mib` and `too_large: pending_assets` removed; `readded_image_survives_its_page_delete` removed and the race and the skill's re-add rule restored; `drop_unused` back to `&[String]`; group 1 stops on a failed spike; round 3's `add_asset_at(bytes, 1_000)` removal tests back to `add_asset`, tie rule gone |
| 5 | Fresh plan reviewer, confirmation of the owner's picks (12/17/2026) | 1 material: the Group 2 Interfaces still declared `MAX_PENDING_ASSET_BYTES` | Removed; minor wording fixed (scenarios for the re-add delete and prune order, the skill limits rule, the roadmap status). No further material findings |
| 6 | Fresh plan reviewer, the refresh onto `991f034` (12/22/2026) | 1 material: the service-lifecycle delta left six requirements saying the latest schema is 10. 2 minor: three foreign key rows, not two, in `open_creates_schema_v1`; the icon map's exact-list test not named | Fixed: the six requirements are MODIFIED to 11; task 2.1; tasks 6.1, 6.4 and 6.5 and the proposal name the `mockup` icon and its test. Confirmation on `fe239f6`: no further material findings |
| 7 | Fresh task reviewer, Group 1 (T3), `fec7e4e` (12/22/2026) | None. 1 minor: the CSP the test compared wasn't read from the page's own reply | Fixed in `d471041` |
| 8 | Fresh task reviewer, Group 2 (T3), `2214b4f` (12/22/2026) | None. 2 minor: rarer image headers untested; plan wording | Fixed in `e93a1b9`; image bytes moved to the last column in `8968a97` |
| 9 | Fresh task reviewer, Group 3 (T3), `06150ba` (12/22/2026) | 1 material: no test proved the route's own 2 MiB limit, since the early type check gives the same refusal. 2 minor: bytes logged as numbers passed the log test; a 401 during a large upload can show as unreachable | First two fixed in `c05e261`; the third left as it is (nothing is stored, and adding again is safe). Confirmed |
| 10 | Fresh task reviewer, Group 4 (T3), `ed32279` (12/22/2026) | 1 material: `concepts.md` said an image stays a day after its last use, against D14. 3 minor: four untested cases, a comment | Fixed in `de106b3`. Confirmed |
| 11 | Fresh task reviewer, Group 5 (T3), `a95e09a` (12/22/2026) | None. 2 minor: the 422 log lines' text unchecked; a stale comment | Fixed in `d2634f2` |
| 12 | Fresh task reviewer, Group 6 (T3), `ac293c1` (12/22/2026) | 1 material: a plan question listed in two sections registered twice under one key, so focus returned to the wrong card and the view could wrongly say the mock-up was removed. 6 minor: untested behaviours, plan wording, a low window opening scrolled past the picture. The one view per page and the controls disabled one by one were accepted | Fixed in `311f1b0`. Confirmed |
| 13 | Fresh task reviewer, Group 7 (T2), `9cabd6c` (12/22/2026) | None. 4 minor: a click on the frame count and the Changed tag untested, a dead rule, no redraw on a new pixel ratio | Fixed in `fa7feec`, with a guard for a late `close` event found on the way |
| 14 | Fresh task reviewer, Group 8 (T1), `d2d0b5c` (12/22/2026) | None. 5 minor: the limits test let wrong numbers pass; three omissions in the skill; the damaged-image gap unlisted | Fixed in `adfbcce` |
| 15 | Branch review at T3: six fresh reviewers, then a verifier, at `e95633a` (12/22/2026) | 1 material (1 of 6, confirmed by the verifier): Change Answer focused the first button in the form, so a mock-up before the choices took the focus. Partly older: a code block's Copy did the same. 5 minor: an open page kept replaced images; a canvas that got a 404 never looked again; `page_assets` missing from an error comment; `asset` missing from the operations guide; `db.rs` missing from the PR text | Fixed in `ab4b8ac` and `d937011` |
| 16 | Fresh confirmation reviewer, at `d937011` (12/22/2026) | None. 1 minor: with every question folded away, focus went to the page's note, not the group | Fixed: the group's toggle comes before the note |
| 17 | Fresh confirmation reviewer over the last fix and the archive, at `c751c2b` (12/22/2026) | None. 2 minor: the Change Answer requirement and `DESIGN.md` still said "first control"; the archive move broke the proposal's roadmap link | Fixed: both now say where focus goes, with a scenario; the link is right |
| Verdict | Branch review, tier T3 | No further material findings | Human approval required. Sensitive paths: `crates/ao-core/src/migrations/0011_assets.sql`, `crates/ao-core/src/{db,assets,pages,shapes}.rs`, `crates/agent-office/src/service/{agent_api,browser_api}.rs`, `web/src/api.ts`, `web/src/mockups/`, `web/src/no-html-sinks.test.ts` |
