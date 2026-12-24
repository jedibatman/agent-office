/** What comments can be made in (add-comments-everywhere D15). */
export interface Root {
  node: ShadowRoot | HTMLElement
  /** The element the root is drawn in. */
  host: HTMLElement
  /** The whole root is a report's body. */
  body: boolean
}

/**
 * How a report was drawn: its body written, its code coloured (which
 * replaces text nodes), or its charts redrawn (the text is the same, but a
 * chart's height may not be).
 */
export type Drawn = 'filled' | 'recoloured' | 'charted'
