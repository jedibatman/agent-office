import { type PropType, defineComponent, h } from 'vue'
import { safeHref } from './links'

/**
 * A link from agent data: an `<a>` that opens in a new tab when `href`
 * passes `safeHref`, otherwise its content as plain text.
 */
export const SafeLink = defineComponent({
  name: 'SafeLink',
  props: {
    href: { type: String as PropType<string | null | undefined>, default: undefined },
  },
  setup(props, { slots }) {
    return () => {
      const href = safeHref(props.href)
      const content = slots.default?.()
      return href === null ? h('span', content) : h('a', { href, target: '_blank', rel: 'noopener noreferrer' }, content)
    }
  },
})
