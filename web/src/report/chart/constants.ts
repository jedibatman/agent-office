// Chart limits and layout numbers. The spec limits mirror the service's
// checks (`shapes.rs` in the ao-core crate); change both together.

/** A chart's id: it keys chart state. */
export const CHART_ID = /^[a-z0-9-]{1,64}$/
export const MAX_SERIES = 8
export const MAX_SCATTER_SERIES = 3
export const MAX_BAR_CATEGORIES = 100
export const MAX_POINTS_PER_SERIES = 50_000
/** Lengths in characters (Unicode scalar values), as the service counts them. */
export const MAX_CHART_TITLE_CHARS = 200
export const MAX_AXIS_LABEL_CHARS = 80
export const MAX_UNIT_CHARS = 24
export const MAX_SERIES_NAME_CHARS = 80
export const MAX_CATEGORY_CHARS = 80

// UI only.

/** Plot height in px; the waiting and "can't be drawn" boxes take it too. */
export const CHART_HEIGHT = 240
/** Plot width in px until the host is measured. */
export const CHART_FALLBACK_WIDTH = 640
/** About one x tick per this many px. */
export const X_TICK_SPACING = 96
/** About this many y ticks. */
export const Y_TICKS = 5
/** How near, in px, the pointer must be to pick a scatter point. */
export const HOVER_RADIUS = 24
/** Least vertical space, in px, between line-end labels. */
export const END_LABEL_GAP = 14
/** Most of the plot's width the line-end labels may take. */
export const END_LABEL_MAX_SHARE = 0.25
/** A label's estimated width per character, in em of its font size. */
export const LABEL_CHAR_EM = 0.6
/** A line is thinned when it has more than this many points per px of width. */
export const THIN_FACTOR = 2
