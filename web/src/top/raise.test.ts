import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { keepOnTop } from './raise'

// When the pinned block is raised (reload-after-update D2). jsdom has no top
// layer, no `ToggleEvent` and no `:modal`, so all three are stubbed: the top
// layer is a list, last on top. The real layering is checked in the browser
// (`top.spec.ts`).

/** What is in the top layer, the last one on top. */
let layer: Element[]
/** The modal dialogs. */
let modals: Set<Element>
let block: HTMLElement
let link: HTMLElement
let kept: ReturnType<typeof keepOnTop> | undefined

const query = document.querySelector.bind(document)
const proto = HTMLElement.prototype
const saved = { show: proto.showPopover, hide: proto.hidePopover }

beforeAll(() => {
  proto.showPopover = function () {
    layer.push(this)
    // jsdom knows no open popover, and focuses nothing in one it takes for closed.
    this.style.display = 'block'
  }
  proto.hidePopover = function () {
    layer = layer.filter((el) => el !== this)
  }
})
afterAll(() => {
  proto.showPopover = saved.show
  proto.hidePopover = saved.hide
})

beforeEach(() => {
  layer = []
  modals = new Set()
  vi.spyOn(document, 'querySelector').mockImplementation((selector: string) =>
    selector === 'dialog:modal' ? ([...modals].find((d) => d.isConnected) ?? null) : query(selector),
  )
  document.body.innerHTML = '<div id="block" popover="manual"><a href="/">All Pages</a><a href="/settings">Settings</a></div><button>Outside</button>'
  block = query('#block') as HTMLElement
  link = query('#block a') as HTMLElement
})
afterEach(() => {
  kept?.stop()
  kept = undefined
  vi.restoreAllMocks()
})

/** A `toggle`, which doesn't bubble, as the browser sends it. */
function toggled(el: Element, newState: 'open' | 'closed'): void {
  el.dispatchEvent(Object.assign(new Event('toggle'), { newState }))
}

function openCard(): HTMLElement {
  const card = document.createElement('div')
  card.setAttribute('popover', 'manual')
  document.body.append(card)
  card.showPopover()
  toggled(card, 'open')
  return card
}

function openDialog(): HTMLElement {
  const dialog = document.createElement('dialog')
  dialog.open = true
  dialog.innerHTML = '<button>OK</button>'
  document.body.append(dialog)
  modals.add(dialog)
  layer.push(dialog)
  toggled(dialog, 'open')
  return dialog
}

/** Closes a dialog; its `close` comes after, and doesn't bubble. */
function closeDialog(dialog: Element): void {
  modals.delete(dialog)
  layer = layer.filter((el) => el !== dialog)
  dialog.dispatchEvent(new Event('close'))
}

const onTop = () => layer.at(-1)

describe('keepOnTop', () => {
  it('shows the block, and raises it when another popover opens', () => {
    kept = keepOnTop(block)
    expect(layer).toEqual([block])
    const card = openCard()
    expect(layer).toEqual([card, block])
  })

  it("isn't raised by a popover that closes, by its own toggle, or by a dialog's", () => {
    kept = keepOnTop(block)
    const hide = vi.spyOn(block, 'hidePopover')
    const card = document.createElement('div')
    card.setAttribute('popover', 'manual')
    const details = document.createElement('details')
    document.body.append(card, details)
    toggled(card, 'closed')
    toggled(block, 'open')
    toggled(details, 'open')
    openDialog()
    expect(hide).not.toHaveBeenCalled()
  })

  it('waits until no modal dialog is left', () => {
    kept = keepOnTop(block)
    const [first, second] = [openDialog(), openDialog()]
    const card = openCard()
    expect(onTop()).toBe(card)
    closeDialog(second)
    expect(onTop()).toBe(card)
    closeDialog(first)
    expect(layer).toEqual([card, block])
  })

  it('is left alone by a dialog that closes with nothing to raise it for', () => {
    kept = keepOnTop(block)
    const hide = vi.spyOn(block, 'hidePopover')
    closeDialog(openDialog())
    kept.recheck()
    expect(hide).not.toHaveBeenCalled()
  })

  it('waits until focus leaves the block', () => {
    kept = keepOnTop(block)
    link.focus()
    const card = openCard()
    expect(onTop()).toBe(card)
    // On to the block's next link: still in it.
    ;(block.lastElementChild as HTMLElement).focus()
    expect(onTop()).toBe(card)
    // The window lost focus: the link still has it when the window comes back.
    block.lastElementChild?.dispatchEvent(new FocusEvent('focusout', { bubbles: true }))
    expect(onTop()).toBe(card)
    ;(query('button') as HTMLElement).focus()
    expect(layer).toEqual([card, block])
  })

  it('waits for a dialog that took the focus from the block', () => {
    kept = keepOnTop(block)
    link.focus()
    const card = openCard()
    const dialog = openDialog()
    ;(dialog.firstElementChild as HTMLElement).focus()
    expect(layer).toEqual([block, card, dialog])
    closeDialog(dialog)
    expect(layer).toEqual([card, block])
  })

  it('is raised after a screen change that took the dialog away', () => {
    kept = keepOnTop(block)
    const dialog = openDialog()
    const card = openCard()
    kept.recheck()
    expect(onTop()).toBe(card)
    // Taken from the page while open: it leaves the top layer, and no `close` comes.
    dialog.remove()
    layer = layer.filter((el) => el !== dialog)
    kept.recheck()
    expect(layer).toEqual([card, block])
  })

  it('stops', () => {
    keepOnTop(block).stop()
    const card = openCard()
    expect(onTop()).toBe(card)
  })
})
