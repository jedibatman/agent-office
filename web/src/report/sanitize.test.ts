// @vitest-environment-options { "url": "https://ui.example/pages/r" }
import { describe, expect, it } from 'vitest'
import { sanitizeReport } from './sanitize'

/** Every element in the fragment, by tag name. */
function tags(f: DocumentFragment): string[] {
  return [...f.querySelectorAll('*')].map((e) => e.localName)
}

/** Every attribute name on every element in the fragment. */
function attributes(f: DocumentFragment): string[] {
  return [...f.querySelectorAll('*')].flatMap((e) => e.getAttributeNames())
}

const anchors = (f: DocumentFragment) => [...f.querySelectorAll('a')]

describe('sanitizeReport', () => {
  it('strips_scripts_handlers_forms_frames_svg_math_style_link_meta_base', () => {
    const f = sanitizeReport(
      [
        '<p onclick="x()" onmouseover="x()">Kept <b>bold</b></p>',
        '<script>window.__pwned = 1</script>',
        '<noscript><p>hidden</p></noscript>',
        '<form action="/api/pair"><input name="code"><button>Go</button><select><option>a</option></select><textarea>t</textarea></form>',
        '<iframe src="https://example.com/"></iframe><frameset></frameset><frame>',
        '<object data="x"></object><embed src="x">',
        '<svg onload="x()"><circle r="1"></circle><foreignObject><p>in svg</p></foreignObject></svg>',
        '<math><mi>x</mi></math>',
        '<style>body { display: none }</style>',
        '<link rel="stylesheet" href="https://example.com/x.css">',
        '<meta http-equiv="refresh" content="0;url=https://example.com/">',
        '<base href="https://example.com/">',
        '<template><p>t</p></template>',
        '<details ontoggle="x()" open><summary>More</summary>Inside</details>',
        '<video src="x"></video><audio src="x"></audio><canvas></canvas>',
      ].join(''),
    )
    const found = tags(f)
    for (const banned of [
      'script', 'noscript', 'form', 'input', 'button', 'select', 'option', 'textarea', 'iframe', 'frameset', 'frame',
      'object', 'embed', 'svg', 'circle', 'foreignobject', 'math', 'mi', 'style', 'link', 'meta', 'base', 'template',
      'video', 'audio', 'canvas',
    ]) {
      expect(found, banned).not.toContain(banned)
    }
    // No handler of any kind, and no `open` (not on the allow-list).
    expect(attributes(f).filter((a) => a.startsWith('on') || a === 'open')).toEqual([])
    // What is allowed stays.
    expect(found).toEqual(expect.arrayContaining(['p', 'b', 'details', 'summary']))
    expect(f.textContent).toContain('Kept bold')
    expect(f.textContent).not.toContain('__pwned')
  })

  it('drops_style_id_name_class_attributes', () => {
    const f = sanitizeReport(
      '<p style="color: red" id="x" name="n" class="c" data-x="1" aria-label="l" role="button" lang="en">Text</p>' +
        '<img src="https://example.com/a.png" srcset="a.png 1x" alt="pic" style="width: 1px">' +
        '<table><tr><td colspan="2" rowspan="3" width="9" style="x">cell</td></tr></table>' +
        '<ol start="3" type="a" title="t"><li>three</li></ol>' +
        '<a name="anchor" id="top" href="https://example.com/" title="ok">link</a>',
    )
    const attrs = attributes(f)
    for (const banned of ['style', 'id', 'name', 'class', 'data-x', 'aria-label', 'role', 'lang', 'src', 'srcset', 'width', 'type']) {
      expect(attrs, banned).not.toContain(banned)
    }
    // The allow-list is kept.
    const td = f.querySelector('td')
    expect(td?.getAttribute('colspan')).toBe('2')
    expect(td?.getAttribute('rowspan')).toBe('3')
    expect(f.querySelector('ol')?.getAttribute('start')).toBe('3')
    expect(f.querySelector('ol')?.getAttribute('title')).toBe('t')
    expect(f.querySelector('a')?.getAttribute('title')).toBe('ok')
    // A link attribute survives only on a link: anywhere else it goes, whatever it points at.
    const off = sanitizeReport('<div href="/api/pair">d</div><span href="https://example.com/">s</span><p href="mailto:x@example.com">p</p>')
    expect(attributes(off)).toEqual([])
    expect(off.textContent).toBe('dsp')
  })

  it('keeps_only_absolute_http_https_mailto_links_with_noopener', () => {
    const f = sanitizeReport(
      [
        '<a href="https://example.com/a">https</a>',
        '<a href="http://example.org/b">http</a>',
        '<a href="mailto:someone@example.com">mail</a>',
        '<a href="HTTPS://EXAMPLE.NET/c" target="_self" rel="opener">upper</a>',
        '<a href="/relative">relative</a>',
        '<a href="relative/path">bare</a>',
        '<a href="//example.com/proto">protocol-relative</a>',
        '<a href="#frag">fragment</a>',
        '<a href="javascript:alert(1)">js</a>',
        '<a href=" javascript:alert(1)">js space</a>',
        '<a href="data:text/html,x">data</a>',
        '<a href="http:example.com">no slashes</a>',
        '<a href="ftp://example.com/">ftp</a>',
        '<a>no href</a>',
      ].join(''),
    )
    const kept = anchors(f).filter((a) => a.hasAttribute('href'))
    expect(kept.map((a) => a.textContent)).toEqual(['https', 'http', 'mail', 'upper'])
    for (const a of kept) {
      expect(a.getAttribute('target')).toBe('_blank')
      expect(a.getAttribute('rel')).toBe('noopener noreferrer')
    }
    // The rest keep their text, with no href, target or rel.
    for (const a of anchors(f).filter((x) => !x.hasAttribute('href'))) {
      expect(a.hasAttribute('target')).toBe(false)
      expect(a.hasAttribute('rel')).toBe(false)
    }
    expect(anchors(f)).toHaveLength(14)
  })

  it('drops_same_origin_and_loopback_links', () => {
    // This file runs on https://ui.example, so the first link is dropped for being the site's own, not loopback.
    expect(location.origin).toBe('https://ui.example')
    const f = sanitizeReport(
      [
        `<a href="${location.origin}/api/pair">same origin</a>`,
        '<a href="http://127.0.0.1:4790/api/pair">loopback ip</a>',
        '<a href="http://127.1/">short loopback</a>',
        '<a href="http://2130706433/">numeric loopback</a>',
        '<a href="https://localhost/">localhost</a>',
        '<a href="http://LOCALHOST.:8080/">localhost dot</a>',
        '<a href="http://app.localhost/">dot localhost</a>',
        '<a href="http://[::1]:4790/">ipv6 loopback</a>',
        '<a href="http://[::ffff:127.0.0.1]/">mapped loopback</a>',
        '<a href="http://0.0.0.0:4790/">any address</a>',
        '<a href="http://[::ffff:0.0.0.0]/">mapped any address</a>',
        '<a href="http://[::127.0.0.1]/">compatible loopback</a>',
        '<a href="https://example.com/ok">external</a>',
      ].join(''),
    )
    const kept = anchors(f).filter((a) => a.hasAttribute('href'))
    expect(kept.map((a) => a.textContent)).toEqual(['external'])
    expect(anchors(f)).toHaveLength(13)
  })

  it('replaces_images_with_alt_text', () => {
    const f = sanitizeReport('<p>Before <img src="https://example.com/c.png" alt="chart" onerror="x()"> after <img src="y"></p>')
    expect(f.querySelectorAll('img')).toHaveLength(0)
    expect(f.querySelector('p')?.textContent).toBe('Before chart after ')
  })

  it('returns_fragment_not_string', () => {
    const f: unknown = sanitizeReport('<p>Hello <em>there</em></p>')
    expect(typeof f).not.toBe('string')
    expect(f).toBeInstanceOf(DocumentFragment)
    const frag = f as DocumentFragment
    expect(frag.querySelector('em')?.textContent).toBe('there')
    // Empty and text-only input still give a fragment.
    expect(sanitizeReport('')).toBeInstanceOf(DocumentFragment)
    expect(sanitizeReport('plain text').textContent).toBe('plain text')
  })
})
