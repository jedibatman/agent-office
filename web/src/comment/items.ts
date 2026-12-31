// What comments can be on: a page's items, each with its name and its parts'
// text as drawn (add-comments-everywhere D11, D16). The service reads the
// same items from the same data; `comment_items.json` holds both to one
// table. Whether an item exists is asked here, of the page's data, never of
// the DOM, so a block a condition hides still exists (D17).

import { cellText } from '../blocks/context'
import { isContentBlock } from '../blocks/items'
import { parsePatch } from '../code/patch'
import {
  answerData,
  blocksData,
  checksState,
  commonData,
  decisionsData,
  draftData,
  draftIsMarkdown,
  optionsData,
  planData,
  questionState,
} from '../pages/defaults'
import type { Ask, Block, BlockInput, Cell, Draft, Question, QuestionOption, ResultBlock, Section, Step } from '../pages/shapes'
import { markdownText } from '../text/Markdown'
import type { PageWithAnswers } from '../types'

export type Item =
  | { kind: 'summary' }
  | { kind: 'question'; id: string }
  /** `of` is the question, or a blocks page's choice or multi input. */
  | { kind: 'option'; of: string; id: string }
  | { kind: 'ask'; id: string }
  | { kind: 'section'; index: number; heading: string }
  | { kind: 'draft'; id: string }
  | { kind: 'input'; id: string }
  | { kind: 'block'; id: string }
  /** A block with no id: its type, and its position in each group from the top. */
  | { kind: 'block'; type: string; path: number[] }
  | { kind: 'step'; id: string }
  | { kind: 'result' }

export interface ItemInfo {
  key: string
  item: Item
  /** What a comment on the whole item quotes. */
  name: string
  /** Each part with text in it, as drawn, in the table's order (D11). */
  parts: Readonly<Record<string, string>>
  /** Its text changes within a version: a step or the result (D6). */
  live: boolean
}

/** Longest step id a comment may name, in characters; the service refuses a longer one. */
const MAX_STEP_ID_CHARS = 200
/** Whether a comment may name this step. */
export const isStepId = (id: string) => id !== '' && Array.from(id).length <= MAX_STEP_ID_CHARS
/** How much of a text stands in for a missing name, and how much of a real name is quoted (D11), in characters. */
const STAND_IN_CHARS = 80
const NAME_CHARS = 500

const EDGES = /^\p{White_Space}+|\p{White_Space}+$/gu
/** Cuts by Unicode code points, as the service counts. */
const cut = (text: string, chars: number) => Array.from(text).slice(0, chars).join('')
/** Whether a text has nothing but white space, as the service judges it. */
export const isBlankText = (text: string) => !/\P{White_Space}/u.test(text)

/** A key for an item: the same for the same item, different for any other. */
export function itemKey(item: Item): string {
  switch (item.kind) {
    case 'summary':
    case 'result':
      return JSON.stringify([item.kind])
    case 'option':
      return JSON.stringify([item.kind, item.of, item.id])
    case 'section':
      return JSON.stringify([item.kind, item.index, item.heading])
    case 'block':
      return JSON.stringify('id' in item ? [item.kind, item.id] : [item.kind, item.type, item.path])
    default:
      return JSON.stringify([item.kind, item.id])
  }
}

/** An item as the service sent it, if it has the right shape. */
export function readItem(raw: unknown): Item | undefined {
  if (typeof raw !== 'object' || raw === null) return undefined
  const { kind, id, of, index, heading, type, path } = raw as Record<string, unknown>
  switch (kind) {
    case 'summary':
    case 'result':
      return { kind }
    case 'question':
    case 'ask':
    case 'draft':
    case 'input':
    case 'step':
      return typeof id === 'string' ? { kind, id } : undefined
    case 'option':
      return typeof of === 'string' && typeof id === 'string' ? { kind, of, id } : undefined
    case 'section':
      return typeof index === 'number' && typeof heading === 'string' ? { kind, index, heading } : undefined
    case 'block': {
      if (typeof id === 'string') return { kind, id }
      const isPath = Array.isArray(path) && path.every((n) => typeof n === 'number')
      return typeof type === 'string' && isPath ? { kind, type, path } : undefined
    }
    default:
      return undefined
  }
}

/** The item of a block: an input, or a content block by its id, or by its type and place. */
export function blockItem(block: Block, path: number[]): Item {
  if (block.type !== 'group' && !isContentBlock(block)) return { kind: 'input', id: block.id }
  return block.id !== undefined ? { kind: 'block', id: block.id } : { kind: 'block', type: block.type, path }
}

/** An item's own name as comments quote it; undefined when it has none, or none in what a quote can hold. */
function ownName(name: string | undefined): string | undefined {
  const own = cut(name ?? '', NAME_CHARS)
  return isBlankText(own) ? undefined : own
}

/**
 * An item's name for its icon, the same as `ItemInfo.name`: `info`, which
 * reads all its texts, is asked only when it has no name of its own.
 */
export const nameOf = (name: string | undefined, info: () => ItemInfo | undefined): string => ownName(name) ?? info()?.name ?? ''

/** An item from its texts, the blank ones dropped; `name` is its own name, if it has one. */
function info(item: Item, name: string | undefined, texts: Record<string, string | undefined>): ItemInfo {
  const parts: Record<string, string> = {}
  for (const [part, text] of Object.entries(texts)) if (text !== undefined && !isBlankText(text)) parts[part] = text
  const standIn = Object.values(parts)[0] ?? item.kind.charAt(0).toUpperCase() + item.kind.slice(1)
  return {
    key: itemKey(item),
    item,
    name: ownName(name) ?? cut(standIn.replace(EDGES, ''), STAND_IN_CHARS),
    parts,
    live: item.kind === 'step' || item.kind === 'result',
  }
}

const markdown = (text: string | undefined) => (text === undefined ? undefined : markdownText(text))
const cellsText = (columns: string[], rows: Cell[][]) => [...columns, ...rows.flat().map(cellText)].join('')

export const summaryInfo = (summary: string) => info({ kind: 'summary' }, undefined, { summary: markdownText(summary) })

export const optionInfo = (of: string, o: QuestionOption) =>
  info({ kind: 'option', of, id: o.id }, o.name, {
    name: o.name,
    summary: markdown(o.summary),
    why: markdown(o.why),
    pros: o.pros.join(''),
    cons: o.cons.join(''),
    cost: o.cost,
  })
const optionItems = (of: string, options: QuestionOption[]) => options.map((o) => optionInfo(of, o))

export const questionInfo = (q: Question) =>
  info({ kind: 'question', id: q.id }, q.title, { title: q.title, why: markdown(q.why) })
const questionItems = (q: Question) => [questionInfo(q), ...optionItems(q.id, q.options)]

export const sectionInfo = (s: Section, index: number) =>
  info({ kind: 'section', index, heading: s.heading }, s.heading, { heading: s.heading, body: markdown(s.body) })

export const askInfo = (a: Ask) =>
  info({ kind: 'ask', id: a.id }, a.name, {
    name: a.name,
    change: markdown(a.change),
    reason: markdown(a.reason),
    ifRejected: markdown(a.ifRejected),
    risk: markdown(a.risk),
    choices: a.named?.map((c) => `${c.name}${markdownText(c.effect)}${markdown(c.why) ?? ''}`).join(''),
  })

export const draftInfo = (d: Draft) =>
  info({ kind: 'draft', id: d.id }, d.name, {
    name: d.name,
    why: markdown(d.why),
    text: draftIsMarkdown(d) ? markdownText(d.text) : d.text,
  })

export const stepInfo = (id: string, step: Step) =>
  info({ kind: 'step', id }, step.name, { name: step.name, detail: markdown(step.detail) })

export function resultInfo(result: ResultBlock): ItemInfo {
  const rows = result.rows.map((r) => `${r.name}${r.outcome}${r.note ?? ''}`).join('')
  return info({ kind: 'result' }, result.heading, { heading: result.heading, text: markdownText(result.text), rows })
}

/** A plan's sections, each with its questions at their first listing, then the other questions: as drawn. */
function planItems(raw: unknown): ItemInfo[] {
  const { sections, questions } = planData(raw)
  const left = new Map(questions.map((q) => [q.id, q]))
  const out: ItemInfo[] = []
  sections.forEach((s, index) => {
    out.push(sectionInfo(s, index))
    for (const id of s.questions) {
      const q = left.get(id)
      if (q) out.push(...questionItems(q))
      left.delete(id)
    }
  })
  return [...out, ...[...left.values()].flatMap(questionItems)]
}

/** An input's own item, without its options'. */
export function inputInfo(block: BlockInput): ItemInfo {
  const cells = block.type === 'rows' ? cellsText(block.columns, block.rows.map((r) => r.cells)) : undefined
  return info({ kind: 'input', id: block.id }, block.label, { label: block.label, help: markdown(block.help), cells })
}

/** One content block's item; none for an image without a caption, since pictures take no comment. */
export function contentInfo(block: Block, path: number[]): ItemInfo | undefined {
  const item = blockItem(block, path)
  switch (block.type) {
    case 'text':
    case 'callout':
      return info(item, undefined, { body: markdown(block.body) })
    case 'table': {
      const named = block.caption !== undefined && !isBlankText(block.caption)
      const texts = { caption: block.caption, cells: cellsText(block.columns, block.rows) }
      return info(item, named ? block.caption : block.columns.join(', '), texts)
    }
    case 'code':
      return info(item, block.title, { source: block.source })
    case 'diff': {
      const file = parsePatch(block.patch)?.files[0]
      const named = block.title !== undefined && !isBlankText(block.title)
      return info(item, named ? block.title : (file?.newPath ?? file?.oldPath), { patch: block.patch })
    }
    case 'image':
      return block.caption === undefined || isBlankText(block.caption) ? undefined : info(item, block.caption, { caption: block.caption })
    case 'group':
      return info(item, block.title, {})
    default:
      return undefined
  }
}

/** A block's name for its icon; undefined when it is no item. */
export function blockName(block: Block, path: number[]): string | undefined {
  if (block.type !== 'group' && !isContentBlock(block)) return nameOf(block.label, () => inputInfo(block))
  if (block.type === 'image') return contentInfo(block, path)?.name
  const own = block.type === 'table' ? block.caption : 'title' in block ? block.title : undefined
  return nameOf(own, () => contentInfo(block, path))
}

/** Blocks in reading order: a group before its own, a choice or multi before its options. */
function blockItems(blocks: Block[], at: number[]): ItemInfo[] {
  return blocks.flatMap((block, i): ItemInfo[] => {
    const path = [...at, i]
    if (block.type === 'group' || isContentBlock(block)) {
      const own = contentInfo(block, path)
      return [...(own ? [own] : []), ...(block.type === 'group' ? blockItems(block.blocks, path) : [])]
    }
    return [inputInfo(block), ...(block.type === 'choice' || block.type === 'multi' ? optionItems(block.id, block.options) : [])]
  })
}

function stepItems(raw: unknown): ItemInfo[] {
  const { order, steps } = checksState(raw)
  const ids = [...new Set([...order.filter((id) => Object.hasOwn(steps, id)), ...Object.keys(steps)])]
  return ids.flatMap((id) => {
    const step = steps[id]
    return step && isStepId(id) ? [stepInfo(id, step)] : []
  })
}

function bodyItems(page: ItemsPage): ItemInfo[] {
  switch (page.page_type) {
    case 'options':
      return optionsData(page.data).questions.flatMap(questionItems)
    case 'decisions':
      return decisionsData(page.data).asks.map(askInfo)
    case 'plan':
      return planItems(page.data)
    case 'draft': {
      const { questions, drafts } = draftData(page.data)
      return [
        ...questions.flatMap(questionItems),
        ...drafts.map(draftInfo),
      ]
    }
    case 'checks':
      return stepItems(page.state)
    case 'blocks':
      return blockItems(blocksData(page.data).blocks, [])
    default:
      return []
  }
}

type ItemsPage = Pick<PageWithAnswers, 'page_type' | 'data' | 'state'>

/** Every item of a page a comment can be on, in the order they are drawn. */
export function itemsOf(page: ItemsPage): ItemInfo[] {
  const { summary } = commonData(page.data)
  // A type you answer has a result; the others have none (D11).
  const result = answerData(page.page_type, page.data) ? questionState(page.state).result : undefined
  const out: ItemInfo[] = []
  if (summary !== undefined && !isBlankText(summary)) out.push(summaryInfo(summary))
  if (result) out.push(resultInfo(result))
  return [...out, ...bodyItems(page)]
}
