import { ref } from 'vue'
import type { QuestionOption } from '../pages/shapes'
import { useMockupList } from './scope'

/** What an option card gives back to its list. */
interface OptionCardHandle {
  optionId: string
  focusMockup(): void
}

/**
 * The full-size view for a list of option cards, under the list's staged
 * key. `cards` is the cards' template ref; `enlarge` opens the view on an
 * option. `pick` is told whether the option is picked now.
 */
export function useOptionMockups(
  key: string,
  list: {
    options: () => QuestionOption[]
    pickable: () => boolean
    picked: (id: string) => boolean
    pick: (id: string, picked: boolean) => void
  },
) {
  const cards = ref<OptionCardHandle[]>([])
  const enlarge = useMockupList(key, {
    items: () => list.options().map(({ id, name, images = [] }) => ({ id, name, images })),
    pickable: list.pickable,
    picked: list.picked,
    pick: (id) => list.pick(id, list.picked(id)),
    closed: (id) => cards.value.find((card) => card.optionId === id)?.focusMockup(),
  })
  return { cards, enlarge }
}
