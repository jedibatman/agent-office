import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { SafeLink } from './SafeLink'

const draw = (href: string | undefined) => mount(SafeLink, { props: { href }, slots: { default: () => 'the name' } })

describe('SafeLink', () => {
  it('opens_allowed_links_in_a_new_tab_without_opener', () => {
    const a = draw('https://example.com/x').find('a')
    expect(a.attributes('href')).toBe('https://example.com/x')
    expect(a.attributes('target')).toBe('_blank')
    expect(a.attributes('rel')).toBe('noopener noreferrer')
    expect(a.text()).toBe('the name')
  })

  it('draws_refused_or_missing_links_as_text', () => {
    for (const href of ['javascript:alert(1)', 'http:/api/pair', '/pages/x', undefined]) {
      const w = draw(href)
      expect(w.find('a').exists()).toBe(false)
      expect(w.find('[href]').exists()).toBe(false)
      expect(w.text()).toBe('the name')
    }
  })
})
