<script lang="ts">
import { type FunctionalComponent, type VNode, h, render } from 'vue'
import { drawIcon } from '../icons/Icon.vue'
import type { Item } from './items'

/** The icon's drawing, made once and copied into every button: the browser copies one far faster than Vue draws it. */
let drawing: Node | undefined
function addIcon({ el }: VNode): void {
  if (!drawing) {
    const holder = document.createElement('span')
    render(drawIcon('comment'), holder)
    drawing = holder.firstElementChild ?? holder
  }
  ;(el as Element).append(drawing.cloneNode(true))
}

/**
 * An item's icon, Comment, inside its top right corner
 * (add-comments-everywhere D3, simplify-comment-threads D1). A page can have hundreds, so they are plain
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
  const button = h('button', {
    type: 'button',
    'aria-label': `Comment on ${name}`,
    tabindex: item.kind === 'option' ? -1 : 0,
    onVnodeBeforeMount: addIcon,
  })
  return h('span', { class: 'comment-tools', role: 'toolbar', 'aria-label': `Comments on ${name}`, 'data-ao-ui': '' }, [button])
}
CommentTools.props = ['item', 'name']

export default CommentTools
</script>
