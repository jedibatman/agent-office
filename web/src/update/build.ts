// Which web app is this (reload-after-update D1)? The build names every
// script and style sheet by its content, so the set of names in the app shell
// tells one web app from another. The shell is read as text, never parsed.

/** The app's scripts and style sheets named in `html`, each once, sorted. */
export const assetsIn = (html: string): string[] => [...new Set(html.match(/\/assets\/[\w.-]+\.(?:js|css)\b/g))].sort()

/**
 * Those `doc` names now: at start, before a part loaded later adds a link, those of the shell it came from.
 * A browser extension may have added its own by then, from an address that isn't ours but can hold `/assets/`.
 */
export const ownAssets = (doc: Document): string[] =>
  assetsIn(
    [...doc.querySelectorAll('script, link')]
      .flatMap((el) => [...el.attributes].map((a) => a.value))
      .filter((value) => value.startsWith('/assets/'))
      .join('\n'),
  )

/** Whether the two are different web apps: a shell that names nothing says nothing. */
export const differs = (own: string[], served: string[]): boolean =>
  own.length > 0 && served.length > 0 && own.join() !== served.join()
