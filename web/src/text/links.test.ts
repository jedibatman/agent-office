import { describe, expect, it } from 'vitest'
import { safeHref } from './links'

describe('safeHref', () => {
  it('allows_http_https_mailto_only', () => {
    for (const url of [
      'http://example.com/a?b=c#d',
      'https://example.com/',
      'HTTPS://EXAMPLE.COM/',
      'Http://example.com',
      'mailto:someone@example.com',
      'MAILTO:someone@example.com',
    ]) {
      expect(safeHref(url)).toBe(url)
    }
    for (const url of ['ftp://example.com/', 'file:///etc/passwd', 'ws://example.com/', 'tel:123', 'blob:https://x/y']) {
      expect(safeHref(url)).toBeNull()
    }
  })

  it('refuses_javascript_data_relative_and_leading_space', () => {
    for (const url of [
      'javascript:alert(1)',
      'JavaScript:alert(1)',
      'java\tscript:alert(1)',
      'vbscript:msgbox(1)',
      'data:text/html,<script>alert(1)</script>',
      '/api/pair',
      '//evil.example/',
      'pages/x',
      '#top',
      '?q=1',
      '',
      ' https://example.com/',
      '\thttps://example.com/',
      '\nhttps://example.com/',
      '\u0000https://example.com/',
      'https',
      // A scheme without `//` is relative to this site.
      'http:/api/pair',
      'http:foo',
      'HTTP:relative',
      'https:example.com',
      'https:/x',
    ]) {
      expect(safeHref(url)).toBeNull()
    }
    for (const value of [undefined, null, 42, {}, ['https://example.com/']]) {
      expect(safeHref(value)).toBeNull()
    }
  })
})
