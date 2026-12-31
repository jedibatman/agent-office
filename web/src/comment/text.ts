// The text comments count offsets in: text nodes in document order, without
// what the UI draws. A chart's ticks, labels and table, and a code or diff
// view's controls, aren't the agent's words and change as they redraw
// (add-report-charts D7, add-code-blocks D15). A Markdown file shown Rendered
// is drawn a second time, beside its rows; the rows are the text
// (add-rendered-diff D4).

/** The attributes of what isn't counted: chart hosts (`sanitize.ts`), a view's parts (`CodeView.vue`), and a file shown Rendered (`RenderedDiff.ts`). */
const NOT_TEXT = ['data-ao-chart', 'data-ao-ui', 'data-ao-rendered']
const NOT_TEXT_SELECTOR = NOT_TEXT.map((a) => `[${a}]`).join(', ')

/** Skips each of those with everything in it; walks through every other element to its text. */
function counted(node: Node): number {
  if (node.nodeType !== Node.ELEMENT_NODE) return NodeFilter.FILTER_ACCEPT
  return NOT_TEXT.some((a) => (node as Element).hasAttribute(a)) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_SKIP
}

/** Whether `node` is one of those, or inside one. */
export function isUncounted(node: Node): boolean {
  const el = node instanceof Element ? node : node.parentElement
  return el?.closest(NOT_TEXT_SELECTOR) != null
}

/** The text nodes under `root` in document order that offsets count. */
export function textNodes(root: ShadowRoot | Element): Text[] {
  const walker = root.ownerDocument.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, counted)
  const out: Text[] = []
  for (let node = walker.nextNode(); node; node = walker.nextNode()) out.push(node as Text)
  return out
}

/** The text node and the offset in it where `at` falls; the end of the last node for the very end. */
export function pointAt(nodes: readonly Text[], at: number): [Text, number] | undefined {
  let total = 0
  for (const node of nodes) {
    if (at < total + node.length) return [node, at - total]
    total += node.length
  }
  const last = nodes[nodes.length - 1]
  return last && at === total ? [last, last.length] : undefined
}
