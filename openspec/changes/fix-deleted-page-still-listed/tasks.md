## 1. Drop the Page at Once (Review Tier T1)

- [x] 1.1 In `web/e2e/delete.spec.ts`, add `deleted_page_is_gone_from_the_list_you_land_on`, which holds the listing read back with the pointer on a row; in `web/src/live.test.ts`, add `dropped_page_stays_out_of_older_listings` and `dropped_page_is_forgotten_once_a_listing_lacks_it`. All three fail before 1.2.
- [x] 1.2 In `web/src/live.ts`, add `dropDeleted` (D2, D3), and call it from `web/src/views/PageView.vue` once the service confirms the delete. Test: the three tests in 1.1 and the rest of `web/e2e/delete.spec.ts` pass.

## 2. Acceptance

- [x] 2.1 Run and record in `design.md`:
  - `delete_page_from_header_with_confirm` in `web/e2e/delete.spec.ts`, 240 runs with six runners at once
  - `pnpm --dir web typecheck`
  - `pnpm --dir web test`
  - `pnpm --dir web build`, then `cargo build`
  - `cargo test`
  - `pnpm --dir web e2e`
  - `pnpm --dir web design:lint`
  - `sh scripts/docs/check-links.sh`
  - `openspec validate fix-deleted-page-still-listed --strict`
