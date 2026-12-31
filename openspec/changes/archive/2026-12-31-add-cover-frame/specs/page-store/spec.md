## MODIFIED Requirements

### Requirement: Image Frame Fields
A frame SHALL be `{asset, alt, label?, cover?}`: `asset` 64 lowercase hexadecimal characters (an uploaded image's SHA-256); `alt` 1–500 code points; `label` 1–40 code points; both holding more than white space; `cover` a boolean. In a list of two or more frames every frame SHALL have a `label`, and the labels SHALL differ. An empty list, an unknown field or a bad value SHALL fail with `InvalidData` naming the path, such as `questions[0].options[1].images[0].alt`.

#### Scenario: Bad frames refused (`rejects_bad_image_frames`)
- **WHEN** an option has `images: []`, five frames, a frame without `alt`, a blank `alt`, an `alt` of 501 code points, an `asset` of 63 characters or with an upper-case letter, two frames with no `label`, two frames with the same `label`, a `label` of 41 code points, a `cover` of `"yes"`, `1` or `null`, or an unknown field `src`
- **THEN** each publish fails with `InvalidData` at that field's path and nothing is written

### Requirement: Image Block Fields
An `image` block SHALL hold `images` (1 to 4 frames, checked as Image Frame Fields says) and `caption?` (1–200 code points holding more than white space), with the usual `id` and `showIf`. No frame of it SHALL have `cover` `true`. It SHALL be a content block: no value, never required.

#### Scenario: Image block checked (`rejects_bad_image_blocks`)
- **WHEN** an image block has no `images`, a blank `caption`, a `caption` of 201 code points, or a second frame with `cover` `true`
- **THEN** each publish fails with `InvalidData` at that field's path, such as `blocks[0].images` or `blocks[0].images[1].cover`

## ADDED Requirements

### Requirement: One Cover per List
At most one frame of an option's or ask's `images` SHALL have `cover` `true`, which marks the frame its card shows. A second SHALL fail with `InvalidData` at its own path, such as `questions[0].options[1].images[2].cover`. `false` SHALL mean the same as leaving `cover` out, and a cover on an only frame SHALL be accepted.

#### Scenario: A cover publishes (`publishes_a_cover_on_options_and_asks`)
- **WHEN** an option of each kind and a decisions-page ask carry the frames Before and After with `cover` `true` on After, another has `cover` `false` on both, and another has one frame with `cover` `true`
- **THEN** every publish succeeds and the data reads back exactly as published

#### Scenario: Two covers refused (`rejects_a_second_cover`)
- **WHEN** an option's or ask's first and third frames both have `cover` `true`
- **THEN** the publish fails with `InvalidData` at the third frame's `cover` and nothing is written
