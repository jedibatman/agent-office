// Staged block values as the page reads them: with each `number`, `date`
// and `toggle` default filled in where nothing is staged (add-block-pages D2,
// Builder Decisions). Visibility, the checks and the payload all read
// values through `effectiveValues`, so a default counts the same everywhere.

import type { Block, BlockInput, BlockValue } from '../pages/shapes'
import { inputKey } from '../pages/stage'

/** Every input on the page, in reading order, groups included. */
export function blockInputs(blocks: readonly Block[]): BlockInput[] {
  return blocks.flatMap((b): BlockInput[] => {
    if (b.type === 'group') return blockInputs(b.blocks)
    if (b.type === 'text' || b.type === 'callout' || b.type === 'table') return []
    return [b]
  })
}

/**
 * Each input's value by input id: what is staged under `i:<id>` in `inputs`
 * (a staged `null`, an input you cleared, stays `null`), else its default for
 * `number`, `date` and `toggle`. `choice` and `multi` never start picked.
 * Inputs with neither have no key; keys for no input on the page are left out.
 */
export function effectiveValues(
  blocks: readonly Block[],
  inputs: Readonly<Record<string, BlockValue>> | undefined,
): Record<string, BlockValue> {
  const entries: [string, BlockValue][] = []
  for (const input of blockInputs(blocks)) {
    const key = inputKey(input.id)
    if (inputs !== undefined && Object.hasOwn(inputs, key)) entries.push([input.id, inputs[key] as BlockValue])
    else if ((input.type === 'number' || input.type === 'date' || input.type === 'toggle') && input.default !== undefined) {
      entries.push([input.id, input.default])
    }
  }
  // fromEntries defines own keys, so an input id such as `__proto__` is just a key.
  return Object.fromEntries(entries)
}
