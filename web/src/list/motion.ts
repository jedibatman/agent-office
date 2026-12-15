// The card grid's click guard (add-card-layout D5): how long a tile that moved
// or arrived ignores pointer clicks after a release.

/** A tile that moved or arrived ignores pointer clicks this long after its move ends. */
export const TILE_CLICK_GUARD_MS = 300
/** How long a tile's slide lasts: `--ao-motion-move` in theme.css (checked by `tokens.test.ts`). */
export const TILE_MOVE_MS = 200
