// The marks that say which text on a page can be commented on
// (add-comments-everywhere D16): an item's key on its element, and a part's
// name on each element that holds only that part's text. A component asks for
// them here, so under no provider (a preview) it draws none.

import { type InjectionKey, inject, provide } from 'vue'
import { type Item, itemKey } from './items'

type Attrs = Record<string, string>

export interface CommentMarks {
  /** Whether comments can be made here, so items have their icons. */
  on: boolean
  item(item: Item): Attrs
  part(name: string): Attrs
}

const MARKS: InjectionKey<CommentMarks> = Symbol('comments')
const NONE: CommentMarks = { on: false, item: () => ({}), part: () => ({}) }
const DRAWN: CommentMarks = {
  on: true,
  item: (item) => ({ 'data-ao-item': itemKey(item) }),
  part: (name) => ({ 'data-ao-part': name }),
}

/** Lets every component under this one mark its items: the page's view, never a preview. */
export function provideComments(): void {
  provide(MARKS, DRAWN)
}

/** What marks an item and its parts; nothing where no comments can be made. Call it in a component's setup. */
export function useComments(): CommentMarks {
  return inject(MARKS, NONE)
}
