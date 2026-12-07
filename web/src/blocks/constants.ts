// Block page limits, the same values as the service's `shapes.rs` in
// `ao-core` (design Global Constraints). `constants.test.ts` checks they match.

/** Most blocks on one page, counted across groups. */
export const MAX_BLOCKS = 300
/** Most inputs on one page, counted across groups. */
export const MAX_INPUTS = 100
/** Deepest nesting of groups. */
export const MAX_GROUP_DEPTH = 3
/** Most options on one `choice` or `multi`. */
export const MAX_OPTIONS = 50
/** Most columns on a `table` or a `rows` input. */
export const MAX_TABLE_COLUMNS = 20
/** Most rows on a `table`. */
export const MAX_TABLE_ROWS = 500
/** Most rows on a `rows` input. */
export const MAX_INPUT_ROWS = 200
/** Most choices a `rows` input offers per row. */
export const MAX_ROW_CHOICES = 8
/** Longest `field` value, row note or Other text, in code points. */
export const MAX_FIELD_CHARS = 4_000
/** Longest input label, in code points. */
export const MAX_LABEL_CHARS = 200
/** Longest `number` unit, in code points. */
export const MAX_UNIT_CHARS = 24
/** Longest block, option or row id. */
export const MAX_ID_CHARS = 64
/** How far a number may sit from a step, measured in steps. */
export const STEP_TOLERANCE = 1e-9
/** Largest magnitude of any number on a block page. */
export const MAX_NUMBER = 1e15

/** A block, option or row id: 1 to `MAX_ID_CHARS` of `a-z`, `0-9`, `-` and `_`. */
export const BLOCK_ID = /^[a-z0-9_-]{1,64}$/
