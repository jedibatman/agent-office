// Markdown fields drawn as elements. `marked` only splits the text into
// tokens; this file builds each element with `h()`, and agent text only ever
// becomes text children. Raw HTML tokens show as literal text, images as a
// link to the image, and a link that fails `safeHref` as its text. A fenced
// or indented code block draws as a code view (`CodeView`), in the language
// its info string's first word names, without line numbers; a `diff` or
// `patch` fence draws as a diff view (`DiffView`). Their text only ever
// becomes text nodes.

import { Lexer, type Token, type Tokens } from 'marked'
import { type VNode, defineComponent, h, isVNode } from 'vue'
import CodeView from '../code/CodeView.vue'
import DiffView from '../code/DiffView.vue'
import { isDiffFence } from '../code/patch'
import { useStill } from '../preview/scope'
import { safeHref } from './links'

type Child = VNode | string

const LINK = { target: '_blank', rel: 'noopener noreferrer' } as const

function link(href: string, title: string | null | undefined, children: Child[]): Child[] {
  const safe = safeHref(href)
  if (safe === null) return children
  return [h('a', { href: safe, title: title || undefined, ...LINK }, children)]
}

function alignClass(align: 'center' | 'left' | 'right' | null): string | undefined {
  return align ? `align-${align}` : undefined
}

function inline(tokens: Token[] | undefined): Child[] {
  return (tokens ?? []).flatMap((t): Child[] => {
    switch (t.type) {
      case 'text': {
        const text = t as Tokens.Text
        return text.tokens ? inline(text.tokens) : [text.text]
      }
      case 'escape':
        return [(t as Tokens.Escape).text]
      case 'strong':
        return [h('strong', inline((t as Tokens.Strong).tokens))]
      case 'em':
        return [h('em', inline((t as Tokens.Em).tokens))]
      case 'del':
        return [h('del', inline((t as Tokens.Del).tokens))]
      case 'codespan':
        return [h('code', (t as Tokens.Codespan).text)]
      case 'br':
        return [h('br')]
      case 'link': {
        const l = t as Tokens.Link
        return link(l.href, l.title, inline(l.tokens))
      }
      case 'image': {
        // Never an <img>: a link to the image, labelled with its alt text.
        const img = t as Tokens.Image
        return link(img.href, img.title, [img.text || img.href])
      }
      case 'checkbox':
        return [(t as Tokens.Checkbox).raw]
      default:
        // `html` and anything unknown: the source, as text.
        return [t.raw]
    }
  })
}

/** A fence's language: its info string's first word, if any. */
function fenceLanguage(info: string | undefined): string | undefined {
  return info?.trim().split(/\s+/)[0] || undefined
}

function blocks(tokens: Token[] | undefined, interactive: boolean): Child[] {
  return (tokens ?? []).flatMap((t): Child[] => {
    switch (t.type) {
      case 'space':
      case 'def':
        return []
      case 'paragraph':
        return [h('p', inline((t as Tokens.Paragraph).tokens))]
      case 'text': {
        // A tight list item's text, or a run of text at the top.
        const text = t as Tokens.Text
        return [h('span', text.tokens ? inline(text.tokens) : [text.text])]
      }
      case 'heading': {
        const head = t as Tokens.Heading
        return [h(`h${Math.min(Math.max(head.depth, 1), 6)}`, inline(head.tokens))]
      }
      case 'code': {
        const code = t as Tokens.Code
        const language = fenceLanguage(code.lang)
        if (isDiffFence(language)) return [h(DiffView, { patch: code.text, interactive })]
        return [h(CodeView, { code: code.text, language, numbers: false, interactive })]
      }
      case 'blockquote':
        return [h('blockquote', blocks((t as Tokens.Blockquote).tokens, interactive))]
      case 'hr':
        return [h('hr')]
      case 'list': {
        const list = t as Tokens.List
        const items = list.items.map((item) => h('li', blocks(item.tokens, interactive)))
        if (!list.ordered) return [h('ul', items)]
        const start = typeof list.start === 'number' && list.start !== 1 ? list.start : undefined
        return [h('ol', { start }, items)]
      }
      case 'table': {
        const table = t as Tokens.Table
        const head = h('thead', [
          h(
            'tr',
            table.header.map((cell) => h('th', { class: alignClass(cell.align) }, inline(cell.tokens))),
          ),
        ])
        const body = h(
          'tbody',
          table.rows.map((row) => h('tr', row.map((cell) => h('td', { class: alignClass(cell.align) }, inline(cell.tokens))))),
        )
        return [h('table', [head, body])]
      }
      case 'checkbox':
        // A task item's box: its source text, inline before the item's text.
        return [(t as Tokens.Checkbox).raw]
      case 'html':
        // Raw HTML stays text.
        return [h('p', { class: 'md-raw' }, (t as Tokens.HTML).text)]
      default:
        return [h('p', inline([t]))]
    }
  })
}

function draw(text: string, interactive: boolean): Child[] {
  try {
    return blocks(Lexer.lex(text, { gfm: true, breaks: false }), interactive)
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
