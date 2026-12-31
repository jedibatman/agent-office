// The one mapping from Markdown tokens to elements (add-rendered-diff D15).
// `marked` only splits the text into tokens; this file builds each element
// with `h()`, and agent text only ever becomes text children. Raw HTML tokens
// show as literal text, images as a link to the image, and a link that fails
// `safeHref` as its text. How a run of text and a block of code are drawn is
// the caller's (`Draw`): a Markdown field draws plain text and code views, a
// rendered diff text that knows its place in the patch.

import type { Token, Tokens } from 'marked'
import { type VNode, h } from 'vue'
import { safeHref } from './links'

export type Child = VNode | string

/** An element around inline text. Wraps with the same key format it the same way. */
export interface Wrap {
  key: string
  draw(kids: Child[]): VNode
}

/** A run of inline text with one formatting, or a line break (`br`). */
export interface Leaf {
  text: string
  /** The token it is the text of. */
  token: Token
  /** The elements around it, outermost first. */
  path: readonly Wrap[]
  /** The addresses it is drawn without, since we don't open them: its link's, then its image's. */
  to?: string
  br?: true
}

export interface Draw {
  /** The element that `~~text~~` draws as. */
  strike: 'del' | 's'
  text(text: string, token: Token): Child[]
  code(token: Tokens.Code): Child[]
  /** What a table becomes, where it needs more than its element. */
  table?(table: VNode): VNode
}

const LINK = { target: '_blank', rel: 'noopener noreferrer' } as const

const STRONG: Wrap = { key: 'strong', draw: (kids) => h('strong', kids) }
const EM: Wrap = { key: 'em', draw: (kids) => h('em', kids) }
const CODE: Wrap = { key: 'code', draw: (kids) => h('code', kids) }

/** The path inside a link: the same when its address isn't one we open. */
function linked(path: readonly Wrap[], href: string, title: string | null | undefined): readonly Wrap[] {
  const safe = safeHref(href)
  if (safe === null) return path
  return [...path, { key: `link ${safe} ${title ?? ''}`, draw: (kids) => h('a', { href: safe, title: title || undefined, ...LINK }, kids) }]
}

/** What is inside a link or an image, with its address when we don't open it. */
const pointing = (inside: Leaf[], href: string): Leaf[] => (safeHref(href) === null ? inside.map((leaf) => ({ ...leaf, to: `${href} ${leaf.to ?? ''}` })) : inside)

/** Inline tokens as runs of text, each with its formatting. */
export function leaves(tokens: Token[] | undefined, strike: Draw['strike'], path: readonly Wrap[] = []): Leaf[] {
  return (tokens ?? []).flatMap((t): Leaf[] => {
    const inside = (kids: Token[] | undefined, wrap: Wrap) => leaves(kids, strike, [...path, wrap])
    switch (t.type) {
      case 'text': {
        const text = t as Tokens.Text
        return text.tokens ? leaves(text.tokens, strike, path) : [{ text: text.text, token: t, path }]
      }
      case 'escape':
        return [{ text: (t as Tokens.Escape).text, token: t, path }]
      case 'strong':
        return inside((t as Tokens.Strong).tokens, STRONG)
      case 'em':
        return inside((t as Tokens.Em).tokens, EM)
      case 'del':
        return inside((t as Tokens.Del).tokens, { key: 'strike', draw: (kids) => h(strike, kids) })
      case 'codespan':
        return [{ text: (t as Tokens.Codespan).text, token: t, path: [...path, CODE] }]
      case 'br':
        return [{ text: '\n', token: t, path, br: true }]
      case 'link': {
        const l = t as Tokens.Link
        return pointing(leaves(l.tokens, strike, linked(path, l.href, l.title)), l.href)
      }
      case 'image': {
        // Never an <img>: a link to the image, labelled with its alt text.
        const img = t as Tokens.Image
        return pointing([{ text: img.text || img.href, token: t, path: linked(path, img.href, img.title) }], img.href)
      }
      default:
        // A task's box, `html` and anything unknown: the source, as text.
        return [{ text: t.raw, token: t, path }]
    }
  })
}

/**
 * Runs of text inside the elements their paths name: neighbours whose wraps
 * are the `same` share one element. `draw` draws a run with no more wraps.
 */
export function nest<T extends Leaf>(
  items: readonly T[],
  same: (a: Wrap, b: Wrap) => boolean,
  draw: (run: readonly T[]) => Child[],
  depth = 0,
): Child[] {
  const out: Child[] = []
  for (let i = 0; i < items.length; ) {
    const wrap = items[i]!.path[depth]
    let end = i + 1
    for (; end < items.length; end++) {
      const next = items[end]!.path[depth]
      if (wrap === undefined ? next !== undefined : next === undefined || !same(wrap, next)) break
    }
    const run = items.slice(i, end)
    if (wrap === undefined) out.push(...draw(run))
    else out.push(wrap.draw(nest(run, same, draw, depth + 1)))
    i = end
  }
  return out
}

export function drawInline(tokens: Token[] | undefined, draw: Draw): Child[] {
  return nest(
    leaves(tokens, draw.strike),
    (a, b) => a === b,
    (run) => run.flatMap((leaf) => (leaf.br ? [h('br')] : draw.text(leaf.text, leaf.token))),
  )
}

export function alignClass(align: 'center' | 'left' | 'right' | null | undefined): string | undefined {
  return align ? `align-${align}` : undefined
}

/** A heading's element. */
export const headingTag = (depth: number) => `h${Math.min(Math.max(depth, 1), 6)}`

/** A numbered list's `start`, when it isn't 1. */
export const listStart = (list: Tokens.List) => (typeof list.start === 'number' && list.start !== 1 ? list.start : undefined)

export function drawBlocks(tokens: Token[] | undefined, draw: Draw): Child[] {
  return (tokens ?? []).flatMap((t): Child[] => {
    switch (t.type) {
      case 'space':
      case 'def':
        return []
      case 'paragraph':
        return [h('p', drawInline((t as Tokens.Paragraph).tokens, draw))]
      case 'text':
        // A tight list item's text, or a run of text at the top.
        return [h('span', drawInline([t], draw))]
      case 'heading': {
        const head = t as Tokens.Heading
        return [h(headingTag(head.depth), drawInline(head.tokens, draw))]
      }
      case 'code':
        return draw.code(t as Tokens.Code)
      case 'blockquote':
        return [h('blockquote', drawBlocks((t as Tokens.Blockquote).tokens, draw))]
      case 'hr':
        return [h('hr')]
      case 'list': {
        const list = t as Tokens.List
        const items = list.items.map((item) => h('li', drawBlocks(item.tokens, draw)))
        return [list.ordered ? h('ol', { start: listStart(list) }, items) : h('ul', items)]
      }
      case 'table': {
        const table = t as Tokens.Table
        const cells = (tag: 'th' | 'td', row: Tokens.TableCell[]) =>
          h(
            'tr',
            row.map((cell) => h(tag, { class: alignClass(cell.align) }, drawInline(cell.tokens, draw))),
          )
        const drawn = h('table', [
          h('thead', [cells('th', table.header)]),
          h(
            'tbody',
            table.rows.map((row) => cells('td', row)),
          ),
        ])
        return [draw.table?.(drawn) ?? drawn]
      }
      case 'checkbox':
        // A task item's box: its source text, inline before the item's text.
        return draw.text(t.raw, t)
      case 'html':
        // Raw HTML stays text.
        return [h('p', { class: 'md-raw' }, draw.text((t as Tokens.HTML).text, t))]
      default:
        return [h('p', drawInline([t], draw))]
    }
  })
}

/** A fence's language: its info string's first word, if any. */
export function fenceLanguage(info: string | undefined): string | undefined {
  return info?.trim().split(/\s+/)[0] || undefined
}
