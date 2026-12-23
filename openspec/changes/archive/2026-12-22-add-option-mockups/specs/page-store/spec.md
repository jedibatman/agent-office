## MODIFIED Requirements

### Requirement: Content Blocks
Content blocks SHALL be `text` (`body`, light Markdown), `callout` (`tone` `info`, `warning` or `risk`; `body`), `table` (`columns`, `rows`, `caption?`; each row as long as `columns`, cells strings, numbers or `null`), `code` (`language`, `source`, `title?`), `diff` (`patch`, `title?`), `image` (`images`, `caption?`; see Image Block Fields) and `group` (`title`, `blocks` 1 or more, `folded` default false).

#### Scenario: Bad content blocks (`rejects_bad_content_blocks`)
- **WHEN** a callout has tone `danger`, a table row is shorter than its columns, or a group holds no blocks
- **THEN** each publish fails with `InvalidData` naming the offending path

### Requirement: Page Deletion
Deleting a page SHALL remove, in one transaction, its page row, every stored version, its state, every reply on the page, every answer of the page whatever its status, every record of which image its versions use, and every image left unused (Image Retention), and SHALL record the id with its last version number in a deleted-page record. A failed delete SHALL change nothing. Unattended runs in `runs` SHALL be kept. A delete of an id with no page SHALL fail with `NotFound`.

#### Scenario: Everything goes together (`delete_removes_page_versions_state_and_answers`)
- **WHEN** a page with three versions, patched state and Taken and SetAside answers, whose session has a closed run recorded, is deleted by its owning session
- **THEN** the page, its versions, its state and its answers are gone, the run row is unchanged, the page no longer appears in the page list or in Waiting on You, and a read of the page fails with `NotFound`

#### Scenario: Unknown page (`delete_unknown_page_is_not_found`)
- **WHEN** a session deletes an id that has no page
- **THEN** it fails with `NotFound` and nothing is written

#### Scenario: Refusal writes nothing (`refused_delete_changes_nothing`)
- **WHEN** a delete is refused for any reason
- **THEN** the page, its versions, its state, its answers and the deleted-page records are unchanged and no event is sent

#### Scenario: Replies go with the page (`delete_removes_replies`)
- **WHEN** a page with a thread (a message, two replies and a reply-back) is deleted, and a page is then published again under the same id
- **THEN** the replies and the thread's answers are gone, the new page lists no replies, and a reply that reuses an old reply's client id on the new page is stored as new

#### Scenario: Images go with the page (`delete_removes_page_images_in_the_same_transaction`)
- **WHEN** page A uses images X and Y, page B uses Y, X is added again just before the delete, and A is deleted
- **THEN** in the same transaction X's bytes (re-added or not) and every record of A's image use are gone, Y is still stored and B still serves it, a delete refused for answers pending leaves X, Y and every use record unchanged, and `PRAGMA foreign_key_check` returns no rows after each step

## ADDED Requirements

### Requirement: Images on Options and Asks
Every option (in options, plan and draft questions and in block `choice` and `multi` inputs) and every decisions-page ask SHALL accept an optional `images` list of 1 to 4 frames, checked as Image Frame Fields says. Data SHALL be stored as published, and answers SHALL still name options by id only.

#### Scenario: Images publish on every option kind and on asks (`publishes_images_on_options_asks_and_block_inputs`)
- **WHEN** an options page, a plan page, a draft page's question, a blocks page's `choice` and `multi` inputs and a decisions page's ask each carry one frame of an uploaded image, one option carries three labelled frames, and the blocks page also holds an `image` block inside a group
- **THEN** every publish succeeds and the data reads back exactly as published

### Requirement: Image Frame Fields
A frame SHALL be `{asset, alt, label?}`: `asset` 64 lowercase hexadecimal characters (an uploaded image's SHA-256); `alt` 1–500 code points; `label` 1–40 code points; both holding more than white space. In a list of two or more frames every frame SHALL have a `label`, and the labels SHALL differ. An empty list, an unknown field or a bad value SHALL fail with `InvalidData` naming the path, such as `questions[0].options[1].images[0].alt`.

#### Scenario: Bad frames refused (`rejects_bad_image_frames`)
- **WHEN** an option has `images: []`, five frames, a frame without `alt`, a blank `alt`, an `alt` of 501 code points, an `asset` of 63 characters or with an upper-case letter, two frames with no `label`, two frames with the same `label`, a `label` of 41 code points, or an unknown field `src`
- **THEN** each publish fails with `InvalidData` at that field's path and nothing is written

### Requirement: Image Block Fields
An `image` block SHALL hold `images` (1 to 4 frames, checked as Image Frame Fields says) and `caption?` (1–200 code points holding more than white space), with the usual `id` and `showIf`. It SHALL be a content block: no value, never required.

#### Scenario: Image block checked (`rejects_bad_image_blocks`)
- **WHEN** an image block has no `images`, a blank `caption`, or a `caption` of 201 code points
- **THEN** each publish fails with `InvalidData` at that field's path, such as `blocks[0].images`

### Requirement: Image References Exist at Publish
Every `asset` a publish names SHALL be an image the store holds at the moment of the publish, checked in the publish's own transaction. The first unknown one, in reading order, SHALL fail the publish with `InvalidData` naming its path, such as `asks[2].images[0].asset`, and nothing SHALL be written.

#### Scenario: Unknown image refused (`rejects_publish_naming_an_unknown_image`)
- **WHEN** an options page names an `asset` that was never uploaded, or one the prune or a page delete has removed
- **THEN** the publish fails with `InvalidData{path:"questions[0].options[0].images[0].asset"}` and no page, version, state or image-use row is written

### Requirement: Image Upload Checks
The store SHALL accept an image only when its first bytes are a PNG, JPEG or WebP signature, whatever name or type the sender gives, reading its width and height from its header. An image SHALL be at most 2 MiB (2,097,152 bytes) and 4,096 pixels a side. Another type, or a header that can't be read, SHALL fail with `InvalidData{path:"body"}`; too many bytes with `TooLarge{what:"asset"}`; a side over 4,096 with `TooLarge{what:"asset_pixels"}`. A refusal SHALL write nothing.

#### Scenario: Type by magic bytes (`asset_type_comes_from_magic_bytes`)
- **WHEN** a PNG, a baseline JPEG, a progressive JPEG and the three WebP kinds (lossy, lossless and extended) are added, and then a GIF, an SVG, a PDF, a text file and a PNG cut off inside its header
- **THEN** the first six are stored with `image/png`, `image/jpeg` and `image/webp` and their true width and height, and each of the rest fails with `InvalidData{path:"body"}`

#### Scenario: Size and sides (`asset_limits_are_2_mib_and_4096_px`)
- **WHEN** a PNG of exactly 2,097,152 bytes, one of 2,097,153 bytes, one 4,096 by 4,096 pixels and one 4,097 by 1 pixels are added
- **THEN** the first and third are stored, the second fails with `TooLarge{what:"asset"}`, the fourth with `TooLarge{what:"asset_pixels"}`, and nothing is written for either refusal

### Requirement: Images Stored Once by Content
An image SHALL be stored once, keyed by the SHA-256 of its bytes, whichever pages use it. Adding bytes the store already holds SHALL store nothing new, SHALL restart that image's 24-hour clock (Image Retention), and SHALL return the same id with `existing` true.

#### Scenario: Same bytes, one copy (`same_bytes_are_stored_once`)
- **WHEN** the same PNG is added twice and two pages use it
- **THEN** both adds return the same id, the second with `existing: true`, and the store holds one copy

### Requirement: Image Retention
An image SHALL be kept while any kept version of any page uses it. When a publish prunes versions, or a delete removes a page, every image those versions used that no kept version now uses SHALL be removed in that transaction, even one added again since. The hourly prune SHALL remove an image no kept version uses 24 hours after it was last added. A page SHALL never serve an image its kept versions don't use.

#### Scenario: Kept while a kept version uses it (`image_is_kept_while_a_kept_version_uses_it`)
- **WHEN** version 1 of a page uses image X and versions 2 to 10 don't, and then version 11 is published
- **THEN** X is stored through version 10, and the publish of version 11, which prunes version 1, removes X in its own transaction

#### Scenario: Shared images survive (`image_used_by_another_page_survives_a_prune`)
- **WHEN** image X is used by page A's version 1 and by page B, and A's version 1 is pruned
- **THEN** X is still stored and B still uses it

#### Scenario: Unused uploads go after 24 hours (`prune_removes_unused_uploads_after_24_hours`)
- **WHEN**, with times passed to `add_asset_at` and `prune_assets`, image X is added and never used, image Y is added and used, image Z is added 25 hours before the prune and again 1 hour before it, and, after all the adds, the prune runs 24 hours and 1 minute after X was added
- **THEN** a prune at 23 hours and 59 minutes after X's add removes nothing; the prune at 24 hours and 1 minute removes X and keeps Y and Z; and a prune of nothing removes nothing and writes nothing

### Requirement: Page Image Budget
The distinct images a page's kept versions use SHALL add up to at most 16 MiB (16,777,216 bytes), counted after the publish's own pruning. A publish over it SHALL fail with `TooLarge{what:"page_assets"}` and nothing SHALL be written.

#### Scenario: Budget counted across kept versions (`page_image_budget_counts_distinct_images_in_kept_versions`)
- **WHEN** a page's versions use eight different 2 MiB images in total, then a new version adds a ninth, and then another page publishes the same nine
- **THEN** the eighth image's publish succeeds at exactly 16 MiB, the ninth's fails with `TooLarge{what:"page_assets"}` and writes nothing, a version that reuses images already counted adds nothing, and the other page fails the same way while the first page is untouched
