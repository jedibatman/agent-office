import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type Ref, defineComponent, effectScope, h, nextTick, ref } from 'vue'
import { NEAR_SCREEN_MARGIN, useNearScreen } from './nearScreen'

/** Stands in for the browser's `IntersectionObserver`; the test reports intersections by hand. */
class FakeObserver {
  static made: FakeObserver[] = []
  readonly observed = new Set<Element>()
  readonly unobserved: Element[] = []
  disconnected = false

  constructor(
    readonly callback: IntersectionObserverCallback,
    readonly options: IntersectionObserverInit | undefined,
  ) {
    FakeObserver.made.push(this)
  }

  observe(el: Element): void {
    this.observed.add(el)
  }

  unobserve(el: Element): void {
    this.observed.delete(el)
    this.unobserved.push(el)
  }

  disconnect(): void {
    this.observed.clear()
    this.disconnected = true
  }

  takeRecords(): IntersectionObserverEntry[] {
    return []
  }

  /** Tells the composables `el` is (or isn't) within the margin of the screen. */
  report(el: Element, isIntersecting: boolean): void {
    const entry = { target: el, isIntersecting } as IntersectionObserverEntry
    this.callback([entry], this as unknown as IntersectionObserver)
  }
}

/** A component with one element whose nearness it shows as text. */
const Probe = defineComponent({
  setup() {
    const el = ref<HTMLElement>()
    const near: Ref<boolean> = useNearScreen(el)
    return () => h('div', { ref: el, class: 'probe' }, near.value ? 'near' : 'far')
  },
})

describe('useNearScreen', () => {
  beforeEach(() => {
    FakeObserver.made = []
    vi.stubGlobal('IntersectionObserver', FakeObserver)
  })
  afterEach(() => {
    vi.unstubAllGlobals()
    document.body.innerHTML = ''
  })

  it('near_screen_follows_intersection', async () => {
    const w = mount(Probe, { attachTo: document.body })
    await nextTick()
    expect(w.text()).toBe('far')
    const observer = FakeObserver.made[0]!
    const el = w.find('.probe').element
    expect(observer.observed.has(el)).toBe(true)
    observer.report(el, true)
    await nextTick()
    expect(w.text()).toBe('near')
    observer.report(el, false)
    await nextTick()
    expect(w.text()).toBe('far')
    w.unmount()
  })

  it('near_screen_shares_one_observer_with_margin', async () => {
    expect(NEAR_SCREEN_MARGIN).toBe('100% 0px')
    const one = mount(Probe, { attachTo: document.body })
    const two = mount(Probe, { attachTo: document.body })
    await nextTick()
    expect(FakeObserver.made).toHaveLength(1)
    const observer = FakeObserver.made[0]!
    // The viewport is the root, widened by a screen above and below.
    expect(observer.options?.root ?? null).toBeNull()
    expect(observer.options?.rootMargin).toBe('100% 0px')
    const a = one.find('.probe').element
    const b = two.find('.probe').element
    expect([...observer.observed]).toEqual([a, b])
    // Each report reaches only its own element.
    observer.report(b, true)
    await nextTick()
    expect([one.text(), two.text()]).toEqual(['far', 'near'])
    one.unmount()
    expect(observer.unobserved).toEqual([a])
    expect([...observer.observed]).toEqual([b])
    two.unmount()
    expect(observer.unobserved).toEqual([a, b])
    expect(observer.observed.size).toBe(0)
    expect(observer.disconnected).toBe(true)
  })

  it('near_screen_shares_what_it_knows_with_a_second_listener', async () => {
    const el = ref<HTMLElement>()
    let second: Ref<boolean> | undefined
    const Two = defineComponent({
      setup() {
        const first = useNearScreen(el)
        return () => h('div', { ref: el, class: 'probe' }, first.value ? 'near' : 'far')
      },
    })
    const w = mount(Two, { attachTo: document.body })
    await nextTick()
    const observer = FakeObserver.made[0]!
    observer.report(w.find('.probe').element, true)
    await nextTick()
    expect(w.text()).toBe('near')
    // A later listener on the same element hears its last state at once.
    const scope = effectScope()
    scope.run(() => {
      second = useNearScreen(el)
    })
    await nextTick()
    expect(second!.value).toBe(true)
    expect(FakeObserver.made).toHaveLength(1)
    expect(observer.observed.size).toBe(1)
    scope.stop()
    expect(observer.observed.size).toBe(1)
    w.unmount()
    expect(observer.disconnected).toBe(true)
  })

  it('near_screen_starts_over_when_the_element_comes_back', async () => {
    const shown = ref(true)
    const Toggle = defineComponent({
      setup() {
        const el = ref<HTMLElement>()
        const near = useNearScreen(el)
        return () => h('section', [shown.value ? h('div', { ref: el, class: 'probe' }) : null, h('p', near.value ? 'near' : 'far')])
      },
    })
    const w = mount(Toggle, { attachTo: document.body })
    await nextTick()
    const first = FakeObserver.made[0]!
    first.report(w.find('.probe').element, true)
    await nextTick()
    expect(w.text()).toBe('near')
    // Hidden: no element, not near, and the last observer let go.
    shown.value = false
    await nextTick()
    expect(w.text()).toBe('far')
    expect(first.disconnected).toBe(true)
    expect(first.observed.size).toBe(0)
    // Shown again: a fresh observer watches the one new element, not near until it says so.
    shown.value = true
    await nextTick()
    await nextTick()
    expect(w.text()).toBe('far')
    expect(FakeObserver.made).toHaveLength(2)
    const second = FakeObserver.made[1]!
    expect([...second.observed]).toEqual([w.find('.probe').element])
    w.unmount()
  })
})
