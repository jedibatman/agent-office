/** The parts of a `KeyboardEvent` the message box decides on. */
export interface KeyLike {
  key: string
  shiftKey: boolean
  metaKey: boolean
  ctrlKey: boolean
  altKey: boolean
  isComposing: boolean
  keyCode: number
}

/**
 * What a key press in the message box does: plain Enter sends, Enter with
 * any modifier is a new line, and anything else (including Enter while an
 * input method is composing, which some browsers report as key code 229) is
 * left to the browser.
 */
export function messageKey(e: KeyLike): 'send' | 'newline' | 'default' {
  if (e.key !== 'Enter' || e.isComposing || e.keyCode === 229) return 'default'
  return e.shiftKey || e.metaKey || e.ctrlKey || e.altKey ? 'newline' : 'send'
}
