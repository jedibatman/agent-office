// @vitest-environment-options { "url": "https://ui.example/pages/r" }
import DOMPurify from 'dompurify'
import { describe, expect, it } from 'vitest'
import { chartSpecText, codeFence, sanitizeReport } from './sanitize'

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

  it('sanitiser_marks_only_markdown_chart_blocks', () => {
    const spec = '{"id":"loss","type":"line","title":"Loss <b>&amp;</b> more"}'
    const escaped = spec.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
    const html = [
      `<pre><code class="language-chart">${escaped}</code></pre>`,
      '<pre><code class="language-json">{"not":"a chart"}</code></pre>',
      '<pre><code class="language-chart x">{"id":"x"}</code></pre>',
      '<p><code class="language-chart">{"id":"inline"}</code></p>',
      // Agent markup can't forge a host: not with a data attribute, and not with the title a marker might use.
      '<div data-ao-chart="">{"id":"forged-div"}</div>',
      '<pre title="ao-chart"><code>{"id":"forged-title"}</code></pre>',
      '<pre data-ao-chart=""><code class="language-json">{"id":"forged-pre"}</code></pre>',
    ].join('\n')

    const on = sanitizeReport(html, { charts: true })
    const hosts = [...on.querySelectorAll('[data-ao-chart]')]
    expect(hosts).toHaveLength(1)
    const [host] = hosts as [Element]
    // An empty div of our own, where the first block was: its text is kept out of the DOM.
    expect(host.localName).toBe('div')
    expect(host.getAttributeNames()).toEqual(['data-ao-chart'])
    expect(host.childNodes).toHaveLength(0)
    expect(host.parentNode).toBe(on)
    expect(on.firstElementChild).toBe(host)
    expect(chartSpecText(host)).toBe(spec)
    expect(on.textContent).not.toContain('"loss"')
    // The others stay as they were drawn, as code or text, with no host and no spec text.
    expect(on.querySelectorAll('pre')).toHaveLength(4)
    expect(on.querySelectorAll('pre code')).toHaveLength(4)
    for (const id of ['not', 'x', 'inline', 'forged-div', 'forged-title', 'forged-pre']) expect(on.textContent).toContain(`"${id}"`)
    for (const el of on.querySelectorAll('*')) if (el !== host) expect(chartSpecText(el)).toBeUndefined()
    // No class and no marker survive anywhere; the forged title stays a plain title on a plain pre.
    expect(attributes(on).filter((a) => a === 'class' || a.startsWith('data-'))).toEqual(['data-ao-chart'])
    expect([...on.querySelectorAll('[title="ao-chart"]')].map((e) => e.textContent)).toEqual(['{"id":"forged-title"}'])

    // Off, the default, nothing is marked: the chart block stays code.
    for (const off of [sanitizeReport(html), sanitizeReport(html, { charts: false })]) {
      expect(off.querySelectorAll('[data-ao-chart]')).toHaveLength(0)
      expect(off.querySelectorAll('pre')).toHaveLength(5)
      expect(off.querySelector('pre')?.textContent).toBe(spec)
      expect(attributes(off).filter((a) => a === 'class' || a.startsWith('data-'))).toEqual([])
      for (const el of off.querySelectorAll('*')) expect(chartSpecText(el)).toBeUndefined()
    }

    // A block inside other markup becomes a host in place; the hook is gone after each call.
    const nested = sanitizeReport(`<blockquote><pre><code class="language-chart">{}</code></pre></blockquote>`, { charts: true })
    expect(nested.querySelector('blockquote > [data-ao-chart]')).not.toBeNull()
    expect(sanitizeReport(`<pre><code class="language-chart">{}</code></pre>`).querySelectorAll('[data-ao-chart]')).toHaveLength(0)
    // No chart hook is left on the shared DOMPurify: removing one finds none (the report's own hook is a different entry point).
    sanitizeReport(`<pre><code class="language-chart">{}</code></pre>`, { charts: true })
    expect(DOMPurify.removeHook('beforeSanitizeAttributes')).toBeUndefined()
  })

  it('sanitiser_marks_markdown_code_fences_with_their_language', () => {
    const rust = 'fn main() {\n    println!("<b>&amp;</b>");\n}\n'
    const escaped = rust.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
    const html = [
      `<pre><code class="language-rust">${escaped}</code></pre>`,
      '<pre><code>plain text\n</code></pre>',
      '<pre><code class="language-chart">{"id":"c"}</code></pre>',
      '<pre><code class="language-rust x">two classes</code></pre>',
      '<p><code class="language-rust">inline</code></p>',
      // Agent markup can't forge a host.
      '<div data-ao-code="">forged div</div>',
      '<pre data-ao-code=""><code class="language-json">{"forged":"pre"}</code></pre>',
      '<blockquote><pre><code class="language-ts">nested</code></pre></blockquote>',
    ].join('\n')

    const on = sanitizeReport(html, { charts: true, code: true })
    const hosts = [...on.querySelectorAll('[data-ao-code]')]
    // The rust fence, the plain one, the nested one, and the forged pre, which is a real fence: its marker is gone and its host is ours.
    expect(hosts.map((h) => codeFence(h))).toEqual([
      { language: 'rust', text: rust },
      { text: 'plain text\n' },
      { language: 'json', text: '{"forged":"pre"}' },
      { language: 'ts', text: 'nested' },
    ])
    for (const host of hosts) {
      // An empty div of our own: the text is kept out of the DOM until a view draws it.
      expect(host.localName).toBe('div')
      expect(host.getAttributeNames()).toEqual(['data-ao-code'])
      expect(host.childNodes).toHaveLength(0)
    }
    expect(hosts[3]!.parentElement?.localName).toBe('blockquote')
    // The chart is a chart host; the two-class block and the inline code stay as sanitised.
    expect(on.querySelectorAll('[data-ao-chart]')).toHaveLength(1)
    expect([...on.querySelectorAll('pre')].map((p) => p.textContent)).toEqual(['two classes'])
    expect(on.querySelector('p code')?.textContent).toBe('inline')
    expect(on.textContent).toContain('forged div')
    // No class and no marker survive but our hosts'.
    expect(attributes(on).filter((a) => a === 'class' || a.startsWith('data-')).sort()).toEqual(
      [...hosts.map(() => 'data-ao-code'), 'data-ao-chart'].sort(),
    )
    for (const el of on.querySelectorAll('*')) if (!hosts.includes(el)) expect(codeFence(el)).toBeUndefined()

    // Markdown off (an HTML report): nothing is marked, every block stays code.
    for (const off of [sanitizeReport(html), sanitizeReport(html, { charts: false, code: false })]) {
      expect(off.querySelectorAll('[data-ao-code], [data-ao-chart]')).toHaveLength(0)
      expect(off.querySelectorAll('pre')).toHaveLength(6)
      expect(off.querySelector('pre')?.textContent).toBe(rust)
      expect(attributes(off).filter((a) => a === 'class' || a.startsWith('data-'))).toEqual([])
    }
    // Code without charts marks fences but not charts; the hook is gone after each call.
    const codeOnly = sanitizeReport(html, { code: true })
    expect(codeOnly.querySelectorAll('[data-ao-code]')).toHaveLength(4)
    expect(codeOnly.querySelectorAll('[data-ao-chart]')).toHaveLength(0)
    expect(sanitizeReport(html).querySelectorAll('[data-ao-code]')).toHaveLength(0)
  })
})
