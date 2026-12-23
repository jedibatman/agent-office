<script lang="ts">
import { type FunctionalComponent, type VNode, h, render } from 'vue'
import { drawIcon } from '../icons/Icon.vue'
import type { Item } from './items'
import { VERBS, type Verb } from './verbs'

/** Each verb's drawing, made once and copied into every button: the browser copies one far faster than Vue draws it. */
const drawings = new Map<Verb, Node>()
function drawing(verb: Verb): Node {
  let node = drawings.get(verb)
  if (!node) {
    const holder = document.createElement('span')
    render(drawIcon(verb), holder)
    node = holder.firstElementChild ?? holder
    drawings.set(verb, node)
  }
  return node.cloneNode(true)
}
const addComment = ({ el }: VNode) => (el as Element).append(drawing('comment'))
const addAsk = ({ el }: VNode) => (el as Element).append(drawing('ask'))

/**
 * An item's two icons, Comment and Ask, inside its top right corner
 * (add-comments-everywhere D3). A page can have hundreds, so they are plain
 * buttons: no state, no listener and no tooltip of their own. The comment
 * surface hears their presses, keys and hovers on the page's article, and
 * finds the item by the `data-ao-item` around them. app.css shows them for
 * the item under the pointer, or with focus in them.
 *
 * Drawn outside every part and every label. The toolbar's own padding is the
 * margin that never picks. An option's icons start out of the Tab order: its
 * question's are the stop they share (`roving.ts`).
 */
const CommentTools: FunctionalComponent<{ item: Item; name: string }> = ({ item, name }) => {
  const button = (verb: Verb, tabindex: number) =>
    h('button', {
      type: 'button',
      'data-verb': verb,
      'aria-label': `${VERBS[verb].on} ${name}`,
      tabindex,
      onVnodeBeforeMount: verb === 'ask' ? addAsk : addComment,
    })
  return h('span', { class: 'comment-tools', role: 'toolbar', 'aria-label': `Comments on ${name}`, 'data-ao-ui': '' }, [
    button('comment', item.kind === 'option' ? -1 : 0),
    button('ask', -1),
  ])
}
CommentTools.props = ['item', 'name']

export default CommentTools
</script>
