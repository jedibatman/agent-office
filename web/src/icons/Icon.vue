<script lang="ts">
import { type PropType, defineComponent, h } from 'vue'
import { ICONS, type IconName } from './map'

/**
 * A Lucide icon drawn as SVG elements from its icon node, never from an
 * HTML string. Without a label it is decoration (`aria-hidden`); with one it
 * is a named image. Sizes per add-visual-identity D5: 16 in rows, toolbar and
 * buttons, 18 in the top bar, 20 in page headers; 12 for the warning over an
 * agent's icon.
 */
export default defineComponent({
  name: 'Icon',
  props: {
    name: { type: String as PropType<IconName>, required: true },
    size: { type: Number as PropType<12 | 16 | 18 | 20>, default: 16 },
    label: { type: String as PropType<string | undefined>, default: undefined },
  },
  setup(props) {
    return () =>
      h(
        'svg',
        {
          class: 'icon',
          xmlns: 'http://www.w3.org/2000/svg',
          width: props.size,
          height: props.size,
          viewBox: '0 0 24 24',
          fill: 'none',
          stroke: 'currentColor',
          'stroke-width': 2,
          'stroke-linecap': 'round',
          'stroke-linejoin': 'round',
          focusable: 'false',
          ...(props.label ? { role: 'img', 'aria-label': props.label } : { 'aria-hidden': 'true' }),
        },
        ICONS[props.name].map(([tag, attrs]) => h(tag, attrs)),
      )
  },
})
</script>
