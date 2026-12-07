// What every input component works out the same way: its staged key, its
// element ids, its message, whether your submitted answer holds a value for
// it, and the ids that describe its control.

import { computed } from 'vue'
import type { BlockInput } from '../pages/shapes'
import { inputKey } from '../pages/stage'
import { useBlocks } from './context'
import { isBlank } from './showIf'

export function useInput(props: { input: BlockInput; path: string }) {
  const ctx = useBlocks()
  const key = computed(() => inputKey(props.input.id))
  const ids = computed(() => ({
    control: ctx.id(props.path, 'control'),
    label: ctx.id(props.path, 'label'),
    help: ctx.id(props.path, 'help'),
    hint: ctx.id(props.path, 'hint'),
    message: ctx.id(props.path, 'message'),
    sent: ctx.id(props.path, 'sent'),
    unit: ctx.id(props.path, 'unit'),
  }))
  const message = computed(() => ctx.messageFor(props.input))
  /** Your submitted answer's value for this input, if it holds one. */
  const sentValue = computed(() => {
    const inputs = ctx.submitted.value?.inputs ?? {}
    const v = Object.hasOwn(inputs, key.value) ? inputs[key.value] : undefined
    return isBlank(v) ? undefined : v
  })
  /** The ids describing the input: its help, a hint line when it has one, its message. */
  const describedBy = (hint = false) => {
    const list = [props.input.help ? ids.value.help : '', hint ? ids.value.hint : '', message.value ? ids.value.message : '']
    return list.filter((id) => id !== '').join(' ') || undefined
  }
  /** `describedBy`, then a unit shown after the control (`unit`), then the Submitted tag when it shows: for a single control. */
  const controlDescribedBy = (sent: boolean, unit = false) =>
    [describedBy(), unit ? ids.value.unit : undefined, sent ? ids.value.sent : undefined]
      .filter((id) => id !== undefined)
      .join(' ') || undefined
  /** `aria-*` for a control (or a group) that holds the value. */
  const aria = computed(() => ({
    'aria-required': props.input.optional ? undefined : ('true' as const),
    'aria-invalid': message.value ? ('true' as const) : ('false' as const),
  }))
  /** Listeners only off a preview. */
  const on = (handlers: Record<string, (e: Event) => void>) => (ctx.interactive ? handlers : {})
  return { ctx, key, ids, message, sentValue, describedBy, controlDescribedBy, aria, on }
}
