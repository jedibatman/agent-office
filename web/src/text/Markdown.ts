// Markdown fields drawn as elements. `marked` splits the text into tokens
// and `tokens.ts` builds each element, so agent text only ever becomes text
// children. A fenced or indented code block draws as a code view
// (`CodeView`), in the language its info string's first word names, without
// line numbers; a `diff` or `patch` fence draws as a diff view (`DiffView`).
// Their text only ever becomes text nodes.

import { Lexer, type Tokens } from 'marked'
import { defineComponent, h, isVNode } from 'vue'
import CodeView from '../code/CodeView.vue'
import DiffView from '../code/DiffView.vue'
import { isDiffFence } from '../code/patch'
import { useStill } from '../preview/scope'
import { type Child, drawBlocks, fenceLanguage } from './tokens'

function draw(text: string, interactive: boolean): Child[] {
  try {
    return drawBlocks(Lexer.lex(text, { gfm: true, breaks: false }), {
      strike: 'del',
      text: (text) => [text],
      code: (code: Tokens.Code) => {
        const language = fenceLanguage(code.lang)
        if (isDiffFence(language)) return [h(DiffView, { patch: code.text, interactive })]
        return [h(CodeView, { code: code.text, language, numbers: false, interactive })]
      },
    })
  } catch {
    // The lexer gave up: show the source as typed.
    return [h('p', text)]
  }
}

/** The text of drawn children, code views read as the text they draw. */
function textOf(kids: unknown): string {
  if (typeof kids === 'string') return kids
  if (Array.isArray(kids)) return kids.map(textOf).join('')
  if (!isVNode(kids)) return ''
  if (kids.type === CodeView) return String(kids.props?.code)
  if (kids.type === DiffView) return String(kids.props?.patch)
  return textOf(kids.children)
}

/** A Markdown field's text as drawn: its text nodes joined, without the parts a code view adds. */
export function markdownText(text: string): string {
  return textOf(draw(text, true))
}

/**
 * A Markdown field drawn as elements, never as HTML. `interactive` false draws
 * its code views still; left out, it is false inside a preview and true elsewhere.
 */
export const Markdown = defineComponent({
  name: 'Markdown',
  props: { text: { type: String, required: true }, interactive: { type: Boolean, default: undefined } },
  setup(props) {
    const still = useStill()
    return () => h('div', { class: 'md' }, draw(props.text, props.interactive ?? !still))
  },
})
